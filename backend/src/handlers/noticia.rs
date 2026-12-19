use crate::{
    auth::{AuthUser, permissions::ADMIN_NOTICIAS},
    constants::media::{MAX_IMAGE_BYTES, MAX_IMAGES, VALID_IMAGE_TYPES},
    error::ApiResult,
    handlers::multipart::{MediaRule, MultipartForm},
    models::{
        media::ProxyImageQuery,
        noticia::{ChangeOrderNoticia, Noticia, NoticiaMultipart},
    },
    services,
    state::AppState,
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
    let (payload, _media_permit) = parse_multipart(&state, multipart).await?;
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
    let (payload, _media_permit) = parse_multipart(&state, multipart).await?;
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
    multipart: Multipart,
) -> ApiResult<(NoticiaMultipart, Option<OwnedSemaphorePermit>)> {
    let media = MediaRule::Avif {
        state,
        fields: &["images", "imagenes", "image"],
        max_count: MAX_IMAGES,
        max_size: MAX_IMAGE_BYTES,
        valid_types: Some(&VALID_IMAGE_TYPES),
        context: "News",
    };
    let form = MultipartForm::parse(multipart, &["contenido"], media).await?;

    let payload = NoticiaMultipart {
        titulo: form.raw_text("titulo"),
        contenido: form.raw_text("contenido"),
        fecha: form.raw_text("fecha"),
        images: form.images,
    };

    Ok((payload, form.media_permit))
}
