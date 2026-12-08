use crate::{
    auth::{AuthUser, permissions::ADMIN_EVENTOS},
    error::{ApiError, ApiResult},
    infra::{
        image::convert_to_avif_blocking,
        multipart::{read_field_bytes_limited, read_long_text, read_short_text},
    },
    models::evento::{
        ChangeOrderEvento, CreateEvento, Evento, MAX_EVENT_IMAGES, MAX_IMAGE_BYTES, UpdateEvento,
        build_create_url, build_url_patch,
    },
    services,
    state::AppState,
    utils::validation::{normalize_nullable, validate_required_text},
};
use axum::{
    Json,
    extract::{Multipart, Path, State},
    http::StatusCode,
};
use std::sync::Arc;
use tracing::warn;

pub(crate) async fn get_all_eventos(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<Vec<Evento>>> {
    Ok(Json(services::evento::list_all(&state).await?))
}

pub(crate) async fn get_evento_by_id(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Evento>> {
    Ok(Json(services::evento::get_by_id(&state, id).await?))
}

pub(crate) async fn create_evento(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    multipart: Multipart,
) -> ApiResult<(StatusCode, Json<Evento>)> {
    let service_id = user.require_service(ADMIN_EVENTOS)?;
    let (data, avif_images) = parse_create_multipart(&state, multipart).await?;
    let evento = services::evento::create(&state, user.id, service_id, data, avif_images).await?;
    Ok((StatusCode::CREATED, Json(evento)))
}

pub(crate) async fn patch_evento(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    multipart: Multipart,
) -> ApiResult<Json<Evento>> {
    let service_id = user.require_service(ADMIN_EVENTOS)?;
    let current_event = services::evento::get_by_id(&state, id).await?;
    let (update, avif_images) = parse_patch_multipart(&state, multipart).await?;

    let evento = services::evento::update(
        &state,
        user.id,
        service_id,
        id,
        current_event,
        update,
        avif_images,
    )
    .await?;

    Ok(Json(evento))
}

pub(crate) async fn change_order_eventos(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Json(request): Json<Vec<ChangeOrderEvento>>,
) -> ApiResult<StatusCode> {
    let service_id = user.require_service(ADMIN_EVENTOS)?;
    services::evento::change_order(&state, user.id, service_id, request).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn delete_evento(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Evento>> {
    let service_id = user.require_service(ADMIN_EVENTOS)?;
    let evento = services::evento::delete(&state, user.id, service_id, id).await?;
    Ok(Json(evento))
}

async fn parse_create_multipart(
    state: &AppState,
    mut multipart: Multipart,
) -> ApiResult<(CreateEvento, Vec<Vec<u8>>)> {
    let mut titulo = String::new();
    let mut descripcion = String::new();
    let mut lugar: Option<String> = None;
    let mut fecha: Option<String> = None;
    let mut horario: Option<String> = None;
    let mut url: Option<String> = None;
    let mut url_titulo: Option<String> = None;
    let mut avif_images: Vec<Vec<u8>> = Vec::new();
    let mut media_permit = None;

    while let Some(mut field) = multipart.next_field().await.map_err(|err| {
        warn!(error = %err, "Invalid event multipart body");
        ApiError::BadRequest("Cuerpo multiparte no válido.".into())
    })? {
        match field.name() {
            Some("titulo") => {
                titulo = read_short_text(&mut field, "Título inválido.").await?;
            }
            Some("descripcion") => {
                descripcion = read_long_text(&mut field, "Descripción inválida.").await?;
            }
            Some("lugar") => {
                lugar = normalize_nullable(read_short_text(&mut field, "Lugar inválido.").await?);
            }
            Some("fecha") => {
                fecha = normalize_nullable(read_short_text(&mut field, "Fecha inválida.").await?);
            }
            Some("horario") => {
                horario =
                    normalize_nullable(read_short_text(&mut field, "Horario inválido.").await?);
            }
            Some("url") => {
                url = normalize_nullable(read_short_text(&mut field, "URL inválida.").await?);
            }
            Some("url_titulo") => {
                url_titulo = normalize_nullable(
                    read_short_text(&mut field, "Título del enlace inválido.").await?,
                );
            }
            Some("image") | Some("imagen") | Some("images") => {
                read_event_image(state, &mut field, &mut avif_images, &mut media_permit).await?;
            }
            _ => {}
        }
    }
    drop(media_permit);

    let titulo = validate_required_text(titulo, "El título es requerido.")?;
    let descripcion = validate_required_text(descripcion, "La descripción es requerida.")?;
    if avif_images.is_empty() {
        return Err(ApiError::BadRequest(
            "Debe proporcionar al menos una imagen.".into(),
        ));
    }
    let url_data = build_create_url(url, url_titulo)?;

    let data = CreateEvento {
        titulo,
        descripcion,
        lugar,
        fecha,
        horario,
        cant_img: avif_images.len() as i64,
        url: url_data,
    };

    Ok((data, avif_images))
}

async fn parse_patch_multipart(
    state: &AppState,
    mut multipart: Multipart,
) -> ApiResult<(UpdateEvento, Vec<Vec<u8>>)> {
    let mut update = UpdateEvento::default();
    let mut url_was_sent = false;
    let mut url_value: Option<String> = None;
    let mut url_title_was_sent = false;
    let mut url_title_value: Option<String> = None;
    let mut avif_images: Vec<Vec<u8>> = Vec::new();
    let mut media_permit = None;

    while let Some(mut field) = multipart.next_field().await.map_err(|err| {
        warn!(error = %err, "Invalid event multipart body");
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
            Some("descripcion") => {
                let raw = read_long_text(&mut field, "Descripción inválida.").await?;
                update.descripcion = Some(validate_required_text(
                    raw,
                    "La descripción no puede estar vacía.",
                )?);
            }
            Some("lugar") => {
                update.lugar = Some(normalize_nullable(
                    read_short_text(&mut field, "Lugar inválido.").await?,
                ));
            }
            Some("fecha") => {
                update.fecha = Some(normalize_nullable(
                    read_short_text(&mut field, "Fecha inválida.").await?,
                ));
            }
            Some("horario") => {
                update.horario = Some(normalize_nullable(
                    read_short_text(&mut field, "Horario inválido.").await?,
                ));
            }
            Some("url") => {
                url_was_sent = true;
                url_value = normalize_nullable(read_short_text(&mut field, "URL inválida.").await?);
            }
            Some("url_titulo") => {
                url_title_was_sent = true;
                url_title_value = normalize_nullable(
                    read_short_text(&mut field, "Título del enlace inválido.").await?,
                );
            }
            Some("image") | Some("imagen") | Some("images") => {
                read_event_image(state, &mut field, &mut avif_images, &mut media_permit).await?;
            }
            _ => {}
        }
    }
    drop(media_permit);

    update.url = build_url_patch(url_was_sent, url_value, url_title_was_sent, url_title_value)?;

    Ok((update, avif_images))
}

async fn read_event_image(
    state: &AppState,
    field: &mut axum::extract::multipart::Field<'_>,
    avif_images: &mut Vec<Vec<u8>>,
    media_permit: &mut Option<tokio::sync::OwnedSemaphorePermit>,
) -> ApiResult<()> {
    if avif_images.len() >= MAX_EVENT_IMAGES {
        return Err(ApiError::BadRequest(format!(
            "Un evento puede tener como máximo {MAX_EVENT_IMAGES} imágenes.",
        )));
    }

    if media_permit.is_none() {
        *media_permit = Some(state.acquire_media_slot().await?);
    }

    let image_index = avif_images.len();
    let raw_image = read_field_bytes_limited(
        field,
        MAX_IMAGE_BYTES,
        "Imagen inválida.",
        "La imagen está vacía.",
        "Cada imagen puede pesar como máximo 12 MB.",
    )
    .await?;

    let avif = convert_to_avif_blocking(
        raw_image,
        &format!("Event image {image_index}"),
        &format!("No se pudo procesar la imagen {}.", image_index + 1),
    )
    .await?;

    avif_images.push(avif);
    Ok(())
}
