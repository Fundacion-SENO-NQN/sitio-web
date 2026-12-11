use crate::{
    auth::{AuthUser, permissions::ADMIN_MIEMBROS},
    constants::media::MAX_IMAGE_BYTES,
    error::{ApiError, ApiResult},
    handlers::multipart::{MediaRule, MultipartForm},
    infra::{image::convert_to_avif_blocking, multipart::read_field_bytes_limited},
    models::equipo::{ChangeOrderEquipo, CreateEquipo, Equipo, UpdateEquipo},
    services,
    state::AppState,
};
use axum::{
    Json,
    extract::{Multipart, Path, State},
    http::StatusCode,
};
use std::sync::Arc;

pub(crate) async fn get_all_equipo(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<Vec<Equipo>>> {
    Ok(Json(services::equipo::list_all(&state).await?))
}

pub(crate) async fn get_equipo_by_id(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Equipo>> {
    Ok(Json(services::equipo::get_by_id(&state, id).await?))
}

pub(crate) async fn create_equipo(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    multipart: Multipart,
) -> ApiResult<(StatusCode, Json<Equipo>)> {
    let service_id = user.require_service(ADMIN_MIEMBROS)?;
    let (data, avif_image) = parse_create_multipart(&state, multipart).await?;

    let member = services::equipo::create(&state, user.id, service_id, data, avif_image).await?;

    Ok((StatusCode::CREATED, Json(member)))
}

pub(crate) async fn patch_equipo(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    multipart: Multipart,
) -> ApiResult<Json<Equipo>> {
    let service_id = user.require_service(ADMIN_MIEMBROS)?;
    let (update, avif_image) = parse_patch_multipart(&state, multipart).await?;
    let member =
        services::equipo::update(&state, user.id, service_id, id, update, avif_image).await?;
    Ok(Json(member))
}

pub(crate) async fn change_order_equipo(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Json(request): Json<Vec<ChangeOrderEquipo>>,
) -> ApiResult<StatusCode> {
    let service_id = user.require_service(ADMIN_MIEMBROS)?;
    services::equipo::change_order(&state, user.id, service_id, request).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn delete_equipo(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Equipo>> {
    let service_id = user.require_service(ADMIN_MIEMBROS)?;
    let member = services::equipo::delete(&state, user.id, service_id, id).await?;
    Ok(Json(member))
}

const EQUIPO_MEDIA: fn(&AppState) -> MediaRule<'_> = |state| MediaRule::Avif {
    state,
    fields: &["image"],
    max_count: 1,
    max_size: MAX_IMAGE_BYTES,
    valid_types: None,
    context: "Member",
};

async fn parse_create_multipart(
    state: &AppState,
    multipart: Multipart,
) -> ApiResult<(CreateEquipo, Vec<u8>)> {
    let mut form = MultipartForm::parse(multipart, &["descripcion"], EQUIPO_MEDIA(state)).await?;

    let data = CreateEquipo {
        nombre: form.required_text("nombre", "El nombre es requerido")?,
        apellido: form.required_text("apellido", "El apellido es requerido")?,
        puesto: form.required_text("puesto", "El puesto es requerido")?,
        descripcion: form.required_text("descripcion", "La descripción es requerida")?,
    };
    let image = form.require_single_image("La imagen es requerida")?;

    Ok((data, image))
}

async fn parse_patch_multipart(
    state: &AppState,
    multipart: Multipart,
) -> ApiResult<(UpdateEquipo, Option<Vec<u8>>)> {
    let mut form = MultipartForm::parse(multipart, &["descripcion"], EQUIPO_MEDIA(state)).await?;

    let update = UpdateEquipo {
        nombre: form.patch_non_empty("nombre", "El nombre no puede estar vacío")?,
        apellido: form.patch_non_empty("apellido", "El apellido no puede estar vacío")?,
        puesto: form.patch_non_empty("puesto", "El puesto no puede estar vacío")?,
        descripcion: form.patch_non_empty("descripcion", "La descripción no puede estar vacía")?,
        orden: None,
    };

    Ok((update, form.images.into_iter().next()))
}

async fn read_member_image(
    state: &AppState,
    field: &mut axum::extract::multipart::Field<'_>,
    avif_image: &mut Option<Vec<u8>>,
    media_permit: &mut Option<tokio::sync::OwnedSemaphorePermit>,
) -> ApiResult<()> {
    if avif_image.is_some() {
        return Err(ApiError::BadRequest(
            "Cada miembro admite una sola fotografía.".into(),
        ));
    }

    if media_permit.is_none() {
        *media_permit = Some(state.acquire_media_slot().await?);
    }

    let raw_bytes = read_field_bytes_limited(
        field,
        MAX_IMAGE_BYTES,
        "Imagen inválida",
        "La imagen está vacía",
        "La fotografía supera el límite de 12 MB.",
    )
    .await?;

    *avif_image =
        Some(convert_to_avif_blocking(raw_bytes, "Member", "No se pudo procesar la imagen").await?);
    Ok(())
}
