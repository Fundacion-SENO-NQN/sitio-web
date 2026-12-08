use crate::{
    auth::{AuthUser, permissions::ADMIN_LOGROS},
    error::{ApiError, ApiResult},
    infra::{
        image::convert_to_avif_blocking,
        multipart::{read_field_bytes_limited, read_long_text, read_short_text},
    },
    models::{
        logro::{ChangeOrderLogro, Logro, MAX_LOGRO_IMAGE_BYTES, MAX_LOGRO_IMAGES, UpdateLogro},
        media::ProxyImageQuery,
    },
    services,
    state::AppState,
    utils::validation::validate_required_text,
};
use axum::{
    Json,
    body::Body,
    extract::{Multipart, Path, Query, State},
    http::{StatusCode, header::CONTENT_TYPE},
    response::IntoResponse,
};
use std::sync::Arc;
use tracing::warn;

pub(crate) async fn get_all_logros(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<Vec<Logro>>> {
    Ok(Json(services::logro::list_all(&state).await?))
}

pub(crate) async fn get_logro_by_id(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Logro>> {
    Ok(Json(services::logro::get_by_id(&state, id).await?))
}

pub(crate) async fn create_logro(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    multipart: Multipart,
) -> ApiResult<(StatusCode, Json<Logro>)> {
    let service_id = user.require_service(ADMIN_LOGROS)?;
    let (titulo, contenido, avif_images) = parse_create_multipart(&state, multipart).await?;

    let logro = services::logro::create(
        &state,
        user.id,
        service_id,
        &titulo,
        &contenido,
        avif_images,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(logro)))
}

pub(crate) async fn patch_logro(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    multipart: Multipart,
) -> ApiResult<Json<Logro>> {
    let service_id = user.require_service(ADMIN_LOGROS)?;
    let (update, avif_images) = parse_patch_multipart(&state, multipart).await?;
    let logro =
        services::logro::update(&state, user.id, service_id, id, update, avif_images).await?;
    Ok(Json(logro))
}

pub(crate) async fn change_order_logros(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Json(request): Json<Vec<ChangeOrderLogro>>,
) -> ApiResult<StatusCode> {
    let service_id = user.require_service(ADMIN_LOGROS)?;
    services::logro::change_order(&state, user.id, service_id, request).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn delete_logro(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Logro>> {
    let service_id = user.require_service(ADMIN_LOGROS)?;
    let logro = services::logro::delete(&state, user.id, service_id, id).await?;
    Ok(Json(logro))
}

pub(crate) async fn proxy_image(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Query(query): Query<ProxyImageQuery>,
) -> ApiResult<impl IntoResponse> {
    user.require(ADMIN_LOGROS)?;
    let bytes = services::logro::get_image_bytes(&state, query.id, query.index).await?;
    Ok((
        StatusCode::OK,
        [(CONTENT_TYPE, "image/avif")],
        Body::from(bytes),
    ))
}

async fn parse_create_multipart(
    state: &AppState,
    mut multipart: Multipart,
) -> ApiResult<(String, String, Vec<Vec<u8>>)> {
    let mut titulo = String::new();
    let mut contenido = String::new();
    let mut avif_images: Vec<Vec<u8>> = Vec::new();
    let mut media_permit = None;

    while let Some(mut field) = multipart.next_field().await.map_err(|err| {
        warn!(error = %err, "Invalid achievement multipart body");
        ApiError::BadRequest("Cuerpo multiparte no válido.".into())
    })? {
        match field.name() {
            Some("titulo") => {
                titulo = read_short_text(&mut field, "Título inválido.").await?;
            }
            Some("contenido") => {
                contenido = read_long_text(&mut field, "Contenido inválido.").await?;
            }
            Some("image") | Some("imagen") => {
                read_logro_image(state, &mut field, &mut avif_images, &mut media_permit).await?;
            }
            _ => {}
        }
    }
    drop(media_permit);

    let titulo = validate_required_text(titulo, "El título es requerido.")?;
    let contenido = validate_required_text(contenido, "El contenido es requerido.")?;
    if avif_images.is_empty() {
        return Err(ApiError::BadRequest(
            "Al menos una imagen es requerida.".into(),
        ));
    }

    Ok((titulo, contenido, avif_images))
}

async fn parse_patch_multipart(
    state: &AppState,
    mut multipart: Multipart,
) -> ApiResult<(UpdateLogro, Vec<Vec<u8>>)> {
    let mut update = UpdateLogro::default();
    let mut avif_images: Vec<Vec<u8>> = Vec::new();
    let mut media_permit = None;

    while let Some(mut field) = multipart.next_field().await.map_err(|err| {
        warn!(error = %err, "Invalid achievement multipart body");
        ApiError::BadRequest("Cuerpo multiparte no válido.".into())
    })? {
        match field.name() {
            Some("titulo") => {
                let raw = read_short_text(&mut field, "Título inválido.").await?;
                update.titulo = Some(validate_required_text(
                    raw,
                    "El título no puede estar vacío.",
                )?);
            }
            Some("contenido") => {
                let raw = read_long_text(&mut field, "Contenido inválido.").await?;
                update.contenido = Some(validate_required_text(
                    raw,
                    "El contenido no puede estar vacío.",
                )?);
            }
            Some("image") | Some("imagen") => {
                read_logro_image(state, &mut field, &mut avif_images, &mut media_permit).await?;
            }
            _ => {}
        }
    }
    drop(media_permit);

    Ok((update, avif_images))
}

async fn read_logro_image(
    state: &AppState,
    field: &mut axum::extract::multipart::Field<'_>,
    avif_images: &mut Vec<Vec<u8>>,
    media_permit: &mut Option<tokio::sync::OwnedSemaphorePermit>,
) -> ApiResult<()> {
    if avif_images.len() >= MAX_LOGRO_IMAGES {
        return Err(ApiError::BadRequest(
            "Se admiten como máximo 3 imágenes.".into(),
        ));
    }

    if media_permit.is_none() {
        *media_permit = Some(state.acquire_media_slot().await?);
    }

    let raw_bytes = read_field_bytes_limited(
        field,
        MAX_LOGRO_IMAGE_BYTES,
        "Imagen inválida.",
        "La imagen está vacía.",
        "La imagen supera el límite de 12 MB.",
    )
    .await?;

    let avif = convert_to_avif_blocking(raw_bytes, "Achievement", "No se pudo procesar la imagen.")
        .await?;
    avif_images.push(avif);
    Ok(())
}
