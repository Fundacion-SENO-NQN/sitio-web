use crate::{
    auth::{AuthUser, permissions::ADMIN_NOTICIAS},
    error::{ApiError, ApiResult},
    infra::{
        image::convert_to_avif_blocking,
        multipart::{read_field_bytes_limited, read_long_text, read_short_text},
    },
    models::{
        media::ProxyImageQuery,
        noticia::{
            ChangeOrderNoticia, MAX_IMAGE_SIZE, MAX_IMAGES, Noticia, NoticiaMultipart,
            VALID_IMAGE_TYPES,
        },
    },
    services,
    state::AppState,
};
use axum::{
    Json,
    body::Body,
    extract::{Multipart, Path, Query, State},
    http::{StatusCode, header::CONTENT_TYPE},
    response::IntoResponse,
};
use std::sync::Arc;

pub(crate) async fn get_all(State(state): State<Arc<AppState>>) -> ApiResult<Json<Vec<Noticia>>> {
    Ok(Json(services::noticia::list_all(&state).await?))
}

pub(crate) async fn get_latest_news(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<Vec<Noticia>>> {
    Ok(Json(services::noticia::list_latest(&state).await?))
}

pub(crate) async fn get_by_id(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Noticia>> {
    Ok(Json(services::noticia::get_by_id(&state, id).await?))
}

pub(crate) async fn proxy_image(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Query(query): Query<ProxyImageQuery>,
) -> ApiResult<impl IntoResponse> {
    admin.require(ADMIN_NOTICIAS)?;
    let bytes = services::noticia::get_image_bytes(&state, query.id, query.index).await?;
    Ok((
        StatusCode::OK,
        [(CONTENT_TYPE, "image/avif")],
        Body::from(bytes),
    ))
}

pub(crate) async fn create(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    multipart: Multipart,
) -> ApiResult<impl IntoResponse> {
    let service_id = admin.require_service(ADMIN_NOTICIAS)?;
    let payload = parse_multipart(&state, multipart).await?;
    let noticia = services::noticia::create(&state, admin.id, service_id, payload).await?;
    Ok((StatusCode::CREATED, Json(noticia)))
}

pub(crate) async fn update(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    multipart: Multipart,
) -> ApiResult<Json<Noticia>> {
    let service_id = admin.require_service(ADMIN_NOTICIAS)?;
    let payload = parse_multipart(&state, multipart).await?;
    let updated = services::noticia::update(&state, admin.id, service_id, id, payload).await?;
    Ok(Json(updated))
}

pub(crate) async fn delete_by_id(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<StatusCode> {
    let service_id = admin.require_service(ADMIN_NOTICIAS)?;
    services::noticia::delete(&state, admin.id, service_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn change_order(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Json(changes): Json<Vec<ChangeOrderNoticia>>,
) -> ApiResult<StatusCode> {
    let service_id = admin.require_service(ADMIN_NOTICIAS)?;
    services::noticia::change_order(&state, admin.id, service_id, changes).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn parse_multipart(
    state: &AppState,
    mut multipart: Multipart,
) -> ApiResult<NoticiaMultipart> {
    let mut payload = NoticiaMultipart::default();
    let mut media_permit = None;

    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|_| ApiError::BadRequest(String::from("El formulario multipart no es válido.")))?
    {
        match field.name() {
            Some("titulo") => {
                payload.titulo =
                    Some(read_short_text(&mut field, "El campo titulo no es válido.").await?);
            }
            Some("contenido") => {
                payload.contenido =
                    Some(read_long_text(&mut field, "El campo contenido no es válido.").await?);
            }
            Some("fecha") => {
                payload.fecha =
                    Some(read_short_text(&mut field, "El campo fecha no es válido.").await?);
            }
            Some("images") | Some("imagenes") | Some("image") => {
                if payload.images.len() >= MAX_IMAGES {
                    return Err(ApiError::BadRequest(format!(
                        "Se permiten como máximo {MAX_IMAGES} imágenes.",
                    )));
                }

                if let Some(content_type) = field.content_type()
                    && !VALID_IMAGE_TYPES.contains(&content_type)
                {
                    return Err(ApiError::BadRequest(String::from(
                        "Una de las imágenes tiene un formato no permitido.",
                    )));
                }

                if media_permit.is_none() {
                    media_permit = Some(state.acquire_media_slot().await?);
                }

                let raw_bytes = read_field_bytes_limited(
                    &mut field,
                    MAX_IMAGE_SIZE,
                    "No se pudo leer una de las imágenes.",
                    "Una de las imágenes está vacía.",
                    "Una de las imágenes supera el límite de 12 MB.",
                )
                .await?;

                let avif = convert_to_avif_blocking(
                    raw_bytes,
                    "News",
                    "Una de las imágenes no es válida.",
                )
                .await?;

                payload.images.push(avif);
            }
            _ => {}
        }
    }

    Ok(payload)
}
