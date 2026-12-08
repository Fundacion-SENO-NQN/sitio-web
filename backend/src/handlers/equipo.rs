use crate::{
    auth::{AuthUser, permissions::ADMIN_MIEMBROS},
    error::{ApiError, ApiResult},
    infra::{
        image::convert_to_avif_blocking,
        multipart::{read_field_bytes_limited, read_long_text, read_short_text},
    },
    models::equipo::{
        ChangeOrderEquipo, CreateEquipo, Equipo, MAX_MEMBER_IMAGE_BYTES, UpdateEquipo,
    },
    services,
    state::AppState,
    utils::validation::validate_required_text,
};
use axum::{
    Json,
    extract::{Multipart, Path, State},
    http::StatusCode,
};
use std::sync::Arc;
use tracing::warn;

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

async fn parse_create_multipart(
    state: &AppState,
    mut multipart: Multipart,
) -> ApiResult<(CreateEquipo, Vec<u8>)> {
    let mut nombre = String::new();
    let mut apellido = String::new();
    let mut puesto = String::new();
    let mut descripcion = String::new();
    let mut avif_image: Option<Vec<u8>> = None;
    let mut media_permit = None;

    while let Some(mut field) = multipart.next_field().await.map_err(|err| {
        warn!(error = %err, "Invalid member multipart body");
        ApiError::BadRequest("Cuerpo multiparte no válido".into())
    })? {
        match field.name() {
            Some("nombre") => {
                nombre = read_short_text(&mut field, "Nombre inválido").await?;
            }
            Some("apellido") => {
                apellido = read_short_text(&mut field, "Apellido inválido").await?;
            }
            Some("puesto") => {
                puesto = read_short_text(&mut field, "Puesto inválido").await?;
            }
            Some("descripcion") => {
                descripcion = read_long_text(&mut field, "Descripción inválida").await?;
            }
            Some("image") => {
                read_member_image(state, &mut field, &mut avif_image, &mut media_permit).await?;
            }
            _ => {}
        }
    }
    drop(media_permit);

    let nombre = validate_required_text(nombre, "El nombre es requerido")?;
    let apellido = validate_required_text(apellido, "El apellido es requerido")?;
    let puesto = validate_required_text(puesto, "El puesto es requerido")?;
    let descripcion = validate_required_text(descripcion, "La descripción es requerida")?;
    let avif_image =
        avif_image.ok_or_else(|| ApiError::BadRequest("La imagen es requerida".into()))?;

    Ok((
        CreateEquipo {
            nombre,
            apellido,
            puesto,
            descripcion,
        },
        avif_image,
    ))
}

async fn parse_patch_multipart(
    state: &AppState,
    mut multipart: Multipart,
) -> ApiResult<(UpdateEquipo, Option<Vec<u8>>)> {
    let mut update = UpdateEquipo::default();
    let mut avif_image: Option<Vec<u8>> = None;
    let mut media_permit = None;

    while let Some(mut field) = multipart.next_field().await.map_err(|err| {
        warn!(error = %err, "Invalid member multipart body");
        ApiError::BadRequest("Cuerpo multiparte no válido".into())
    })? {
        match field.name() {
            Some("nombre") => {
                let raw = read_short_text(&mut field, "Nombre inválido").await?;
                update.nombre = Some(validate_required_text(
                    raw,
                    "El nombre no puede estar vacío",
                )?);
            }
            Some("apellido") => {
                let raw = read_short_text(&mut field, "Apellido inválido").await?;
                update.apellido = Some(validate_required_text(
                    raw,
                    "El apellido no puede estar vacío",
                )?);
            }
            Some("puesto") => {
                let raw = read_short_text(&mut field, "Puesto inválido").await?;
                update.puesto = Some(validate_required_text(
                    raw,
                    "El puesto no puede estar vacío",
                )?);
            }
            Some("descripcion") => {
                let raw = read_long_text(&mut field, "Descripción inválida").await?;
                update.descripcion = Some(validate_required_text(
                    raw,
                    "La descripción no puede estar vacía",
                )?);
            }
            Some("image") => {
                read_member_image(state, &mut field, &mut avif_image, &mut media_permit).await?;
            }
            _ => {}
        }
    }
    drop(media_permit);

    Ok((update, avif_image))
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
        MAX_MEMBER_IMAGE_BYTES,
        "Imagen inválida",
        "La imagen está vacía",
        "La fotografía supera el límite de 12 MB.",
    )
    .await?;

    *avif_image =
        Some(convert_to_avif_blocking(raw_bytes, "Member", "No se pudo procesar la imagen").await?);
    Ok(())
}
