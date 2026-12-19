use crate::{
    auth::{AuthUser, permissions::ADMIN_EVENTOS},
    constants::media::{MAX_IMAGE_BYTES, MAX_IMAGES},
    error::ApiResult,
    handlers::multipart::{MediaRule, MultipartForm},
    models::evento::{
        ChangeOrderEvento, CreateEvento, Evento, UpdateEvento, build_create_url, build_url_patch,
    },
    services,
    state::AppState,
};
use axum::{
    Json,
    extract::{Multipart, Path, State},
    http::StatusCode,
};
use std::sync::Arc;
use tokio::sync::OwnedSemaphorePermit;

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
    let (data, avif_images, _media_permit) = parse_create_multipart(&state, multipart).await?;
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
    let (update, avif_images, _media_permit) = parse_patch_multipart(&state, multipart).await?;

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

const EVENTO_MEDIA: fn(&AppState) -> MediaRule<'_> = |state| MediaRule::Avif {
    state,
    fields: &["image", "imagen", "images"],
    max_count: MAX_IMAGES,
    max_size: MAX_IMAGE_BYTES,
    valid_types: None,
    context: "Event",
};

async fn parse_create_multipart(
    state: &AppState,
    multipart: Multipart,
) -> ApiResult<(CreateEvento, Vec<Vec<u8>>, Option<OwnedSemaphorePermit>)> {
    let mut form = MultipartForm::parse(multipart, &["descripcion"], EVENTO_MEDIA(state)).await?;
    let avif_images = form.require_images("Debe proporcionar al menos una imagen.")?;

    let data = CreateEvento {
        titulo: form.required_text("titulo", "El título es requerido.")?,
        descripcion: form.required_text("descripcion", "La descripción es requerida.")?,
        lugar: form.optional_text("lugar"),
        fecha: form.optional_text("fecha"),
        horario: form.optional_text("horario"),
        cant_img: avif_images.len() as i64,
        url: build_create_url(form.optional_text("url"), form.optional_text("url_titulo"))?,
    };

    Ok((data, avif_images, form.media_permit))
}

async fn parse_patch_multipart(
    state: &AppState,
    multipart: Multipart,
) -> ApiResult<(UpdateEvento, Vec<Vec<u8>>, Option<OwnedSemaphorePermit>)> {
    let form = MultipartForm::parse(multipart, &["descripcion"], EVENTO_MEDIA(state)).await?;

    let update = UpdateEvento {
        titulo: form.patch_non_empty("titulo", "El título no puede estar vacío.")?,
        descripcion: form.patch_non_empty("descripcion", "La descripción no puede estar vacía.")?,
        lugar: form.patch_nullable("lugar"),
        fecha: form.patch_nullable("fecha"),
        horario: form.patch_nullable("horario"),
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
