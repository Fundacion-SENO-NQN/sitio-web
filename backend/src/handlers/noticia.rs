use crate::{
    auth::{AuthUser, permissions::ADMIN_NOTICIAS},
    constants::media::{MAX_IMAGE_BYTES, MAX_IMAGES, VALID_IMAGE_TYPES},
    error::ApiResult,
    handlers::multipart::{MediaRule, MultipartForm},
    models::{
        media::ProxyImageQuery,
        noticia::{
            ChangeOrderNoticia, CreateNoticia, Noticia, UpdateNoticia, build_create_url,
            build_url_patch,
        },
    },
    services,
    state::AppState,
    utils::{date_spanish::fecha_actual_espanol, validation::validate_positive_id},
};
use axum::{
    Json,
    body::Body,
    extract::{Multipart, Path, Query, State},
    http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{CONTENT_LENGTH, CONTENT_TYPE},
    },
    response::IntoResponse,
};
use std::sync::Arc;
use tokio::sync::OwnedSemaphorePermit;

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
    let object = services::noticia::get_image_stream(&state, query.id, query.index).await?;
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("image/avif"));
    if let Some(len) = object.content_length
        && let Ok(val) = HeaderValue::from_str(&len.to_string())
    {
        headers.insert(CONTENT_LENGTH, val);
    }
    Ok((StatusCode::OK, headers, Body::from_stream(object.stream)))
}

pub(crate) async fn create(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    multipart: Multipart,
) -> ApiResult<impl IntoResponse> {
    let service_id = admin.require_service(ADMIN_NOTICIAS)?;
    let (data, avif_images, _media_permit) = parse_create_multipart(&state, multipart).await?;
    let noticia = services::noticia::create(&state, admin.id, service_id, data, avif_images).await?;
    Ok((StatusCode::CREATED, Json(noticia)))
}

pub(crate) async fn update(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    multipart: Multipart,
) -> ApiResult<Json<Noticia>> {
    let service_id = admin.require_service(ADMIN_NOTICIAS)?;
    validate_positive_id(id, "El id no es válido.")?;
    let (update, avif_images, _media_permit) = parse_patch_multipart(&state, multipart).await?;
    let updated =
        services::noticia::update(&state, admin.id, service_id, id, update, avif_images).await?;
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

const NOTICIA_MEDIA: fn(&AppState) -> MediaRule<'_> = |state| MediaRule::Avif {
    state,
    fields: &["images", "imagenes", "image"],
    max_count: MAX_IMAGES,
    max_size: MAX_IMAGE_BYTES,
    valid_types: Some(&VALID_IMAGE_TYPES),
    context: "News",
};

async fn parse_create_multipart(
    state: &AppState,
    multipart: Multipart,
) -> ApiResult<(CreateNoticia, Vec<Vec<u8>>, Option<OwnedSemaphorePermit>)> {
    let mut form = MultipartForm::parse(multipart, &["contenido"], NOTICIA_MEDIA(state)).await?;
    let titulo = form.required_text("titulo", "El título es requerido.")?;
    let contenido = form.required_text("contenido", "El contenido es requerido.")?;
    let avif_images = form.require_images("Debe enviarse al menos una imagen.")?;
    let fecha = form
        .optional_text("fecha")
        .unwrap_or_else(fecha_actual_espanol);
    let url = build_create_url(form.optional_text("url"), form.optional_text("url_titulo"))?;

    let data = CreateNoticia {
        fecha,
        titulo,
        contenido,
        cant_img: avif_images.len() as i64,
        url,
    };

    Ok((data, avif_images, form.media_permit))
}

async fn parse_patch_multipart(
    state: &AppState,
    multipart: Multipart,
) -> ApiResult<(UpdateNoticia, Vec<Vec<u8>>, Option<OwnedSemaphorePermit>)> {
    let form = MultipartForm::parse(multipart, &["contenido"], NOTICIA_MEDIA(state)).await?;

    let update = UpdateNoticia {
        titulo: form.patch_non_empty("titulo", "El título no puede estar vacío.")?,
        contenido: form.patch_non_empty("contenido", "El contenido no puede estar vacío.")?,
        fecha: form.patch_non_empty("fecha", "La fecha no puede estar vacía.")?,
        url: build_url_patch(
            form.has("url"),
            form.optional_text("url"),
            form.has("url_titulo"),
            form.optional_text("url_titulo"),
        )?,
        cant_img: None,
    };

    Ok((update, form.images, form.media_permit))
}
