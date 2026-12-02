use crate::{
    AppState,
    auth::{auth_user::AuthUser, services::ADMIN_MIEMBROS},
    error::api_error::{ApiError, ApiResult},
    models::{
        equipo::{ChangeOrderEquipo, Equipo, UpdateEquipo},
        history::{HistoryMethod, OrderSnapshotItem, order_snapshot, to_json, to_json_with_flag},
    },
    repositories,
    utils::{
        self,
        multipart::{
            MAX_LONG_TEXT_FIELD_BYTES, MAX_SHORT_TEXT_FIELD_BYTES, read_field_bytes_limited,
            read_field_text_limited,
        },
    },
};
use axum::{
    Json,
    extract::{Multipart, Path, State},
    http::StatusCode,
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

const MAX_MEMBER_IMAGE_BYTES: usize = 12 * 1024 * 1024;

/* ==========================================================
   GET ALL
========================================================== */

pub async fn get_all_equipo(State(state): State<Arc<AppState>>) -> ApiResult<Json<Vec<Equipo>>> {
    let members = repositories::equipo::get_all(&state.db).await?;

    Ok(Json(members))
}

/* ==========================================================
   GET BY ID
========================================================== */

pub async fn get_equipo_by_id(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Equipo>> {
    let member = repositories::equipo::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;

    Ok(Json(member))
}

/* ==========================================================
   CREATE
========================================================== */

pub async fn create_equipo(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> ApiResult<(StatusCode, Json<Equipo>)> {
    let service_id = user.require_service(ADMIN_MIEMBROS)?;

    let mut nombre = String::new();
    let mut apellido = String::new();
    let mut puesto = String::new();
    let mut descripcion = String::new();

    let mut avif_image: Option<Vec<u8>> = None;
    let mut media_permit = None;

    while let Some(mut field) = multipart.next_field().await.map_err(|error| {
        eprintln!("Invalid member multipart body: {error}",);

        ApiError::BadRequest("Cuerpo multiparte no válido".into())
    })? {
        match field.name() {
            Some("nombre") => {
                nombre = read_field_text_limited(
                    &mut field,
                    MAX_SHORT_TEXT_FIELD_BYTES,
                    "Nombre inválido",
                )
                .await?;
            }

            Some("apellido") => {
                apellido = read_field_text_limited(
                    &mut field,
                    MAX_SHORT_TEXT_FIELD_BYTES,
                    "Apellido inválido",
                )
                .await?;
            }

            Some("puesto") => {
                puesto = read_field_text_limited(
                    &mut field,
                    MAX_SHORT_TEXT_FIELD_BYTES,
                    "Puesto inválido",
                )
                .await?;
            }

            Some("descripcion") => {
                descripcion = read_field_text_limited(
                    &mut field,
                    MAX_LONG_TEXT_FIELD_BYTES,
                    "Descripción inválida",
                )
                .await?;
            }

            Some("image") => {
                if avif_image.is_some() {
                    return Err(ApiError::BadRequest(
                        "Cada miembro admite una sola fotografía.".into(),
                    ));
                }

                if media_permit.is_none() {
                    media_permit = Some(state.acquire_media_slot().await?);
                }

                let raw_bytes = read_field_bytes_limited(
                    &mut field,
                    MAX_MEMBER_IMAGE_BYTES,
                    "Imagen inválida",
                    "La imagen está vacía",
                    "La fotografía supera el límite de 12 MB.",
                )
                .await?;

                let converted =
                    tokio::task::spawn_blocking(move || utils::image::convert_to_avif(raw_bytes))
                        .await
                        .map_err(|error| {
                            eprintln!("Member image task failed: {error}");
                            ApiError::InternalServerError
                        })?
                        .map_err(|error| {
                            eprintln!("Could not convert member image to AVIF: {error}");
                            ApiError::BadRequest("No se pudo procesar la imagen".into())
                        })?;

                avif_image = Some(converted);
            }

            /*
             * The order is calculated automatically by
             * the repository. Unexpected fields are ignored.
             */
            _ => {}
        }
    }
    drop(media_permit);

    let nombre = nombre.trim();
    let apellido = apellido.trim();
    let puesto = puesto.trim();
    let descripcion = descripcion.trim();

    validate_required_text(nombre, "El nombre es requerido")?;

    validate_required_text(apellido, "El apellido es requerido")?;

    validate_required_text(puesto, "El puesto es requerido")?;

    validate_required_text(descripcion, "La descripción es requerida")?;

    let avif_image =
        avif_image.ok_or_else(|| ApiError::BadRequest("La imagen es requerida".into()))?;

    let member =
        repositories::equipo::create(&state.db, nombre, apellido, puesto, descripcion).await?;

    let image_key = member_image_key(member.id);

    /*
     * Convert the R2 error into a String before the rollback
     * await. This also avoids non-Send error values remaining
     * alive across an await point.
     */
    let upload_result = state
        .r2
        .upload_avif(&image_key, avif_image)
        .await
        .map_err(|error| error.to_string());

    if let Err(error_message) = upload_result {
        eprintln!(
            "Could not upload image for member {} to R2: {}",
            member.id, error_message,
        );

        /*
         * Do not leave a member in the database without its
         * required image.
         */
        if let Err(rollback_error) = repositories::equipo::delete(&state.db, member.id).await {
            eprintln!(
                "Could not roll back member {} after R2 \
                 upload failure: {}",
                member.id, rollback_error,
            );
        }

        return Err(ApiError::InternalServerError);
    }

    repositories::history::record(
        &state.db,
        user.id,
        service_id,
        HistoryMethod::Post,
        None,
        to_json(&member),
    )
    .await;

    Ok((StatusCode::CREATED, Json(member)))
}

/* ==========================================================
   PATCH
========================================================== */

pub async fn patch_equipo(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    mut multipart: Multipart,
) -> ApiResult<Json<Equipo>> {
    let service_id = user.require_service(ADMIN_MIEMBROS)?;

    let mut nombre: Option<String> = None;
    let mut apellido: Option<String> = None;
    let mut puesto: Option<String> = None;
    let mut descripcion: Option<String> = None;

    let mut avif_image: Option<Vec<u8>> = None;
    let mut media_permit = None;

    while let Some(mut field) = multipart.next_field().await.map_err(|error| {
        eprintln!("Invalid member multipart body: {error}",);

        ApiError::BadRequest("Cuerpo multiparte no válido".into())
    })? {
        match field.name() {
            Some("nombre") => {
                nombre = Some(
                    read_field_text_limited(
                        &mut field,
                        MAX_SHORT_TEXT_FIELD_BYTES,
                        "Nombre inválido",
                    )
                    .await?,
                );
            }

            Some("apellido") => {
                apellido = Some(
                    read_field_text_limited(
                        &mut field,
                        MAX_SHORT_TEXT_FIELD_BYTES,
                        "Apellido inválido",
                    )
                    .await?,
                );
            }

            Some("puesto") => {
                puesto = Some(
                    read_field_text_limited(
                        &mut field,
                        MAX_SHORT_TEXT_FIELD_BYTES,
                        "Puesto inválido",
                    )
                    .await?,
                );
            }

            Some("descripcion") => {
                descripcion = Some(
                    read_field_text_limited(
                        &mut field,
                        MAX_LONG_TEXT_FIELD_BYTES,
                        "Descripción inválida",
                    )
                    .await?,
                );
            }

            Some("image") => {
                if avif_image.is_some() {
                    return Err(ApiError::BadRequest(
                        "Cada miembro admite una sola fotografía.".into(),
                    ));
                }

                if media_permit.is_none() {
                    media_permit = Some(state.acquire_media_slot().await?);
                }

                let raw_bytes = read_field_bytes_limited(
                    &mut field,
                    MAX_MEMBER_IMAGE_BYTES,
                    "Imagen inválida",
                    "La imagen está vacía",
                    "La fotografía supera el límite de 12 MB.",
                )
                .await?;

                let converted =
                    tokio::task::spawn_blocking(move || utils::image::convert_to_avif(raw_bytes))
                        .await
                        .map_err(|error| {
                            eprintln!("Member image task failed: {error}");
                            ApiError::InternalServerError
                        })?
                        .map_err(|error| {
                            eprintln!("Could not convert member image to AVIF: {error}");
                            ApiError::BadRequest("No se pudo procesar la imagen".into())
                        })?;

                avif_image = Some(converted);
            }

            /*
             * Order changes must use PUT /equipo/order.
             * A PATCH must not modify the member order.
             */
            _ => {}
        }
    }
    drop(media_permit);

    let nombre = clean_optional_text(nombre, "El nombre no puede estar vacío")?;

    let apellido = clean_optional_text(apellido, "El apellido no puede estar vacío")?;

    let puesto = clean_optional_text(puesto, "El puesto no puede estar vacío")?;

    let descripcion = clean_optional_text(descripcion, "La descripción no puede estar vacía")?;

    if nombre.is_none()
        && apellido.is_none()
        && puesto.is_none()
        && descripcion.is_none()
        && avif_image.is_none()
    {
        return Err(ApiError::BadRequest("No se enviaron cambios".into()));
    }

    let before_member = repositories::equipo::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;

    let image_updated = avif_image.is_some();

    let update = UpdateEquipo {
        orden: None,
        nombre,
        apellido,
        puesto,
        descripcion,
    };

    let member = repositories::equipo::update(&state.db, id, update).await?;

    if let Some(avif_image) = avif_image {
        let image_key = member_image_key(member.id);

        state
            .r2
            .upload_avif(&image_key, avif_image)
            .await
            .map_err(|error| {
                eprintln!(
                    "Could not replace image for member {} \
                     in R2: {}",
                    member.id, error,
                );

                ApiError::InternalServerError
            })?;
    }

    repositories::history::record(
        &state.db,
        user.id,
        service_id,
        HistoryMethod::Patch,
        to_json(&before_member),
        to_json_with_flag(&member, "imagen_actualizada", image_updated),
    )
    .await;

    Ok(Json(member))
}

/* ==========================================================
   CHANGE ORDER
========================================================== */

pub async fn change_order_equipo(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Json(request): Json<Vec<ChangeOrderEquipo>>,
) -> ApiResult<StatusCode> {
    let service_id = user.require_service(ADMIN_MIEMBROS)?;

    if request.is_empty() {
        return Err(ApiError::BadRequest(
            "Debe proporcionar al menos un miembro.".into(),
        ));
    }

    let mut ids = HashSet::new();
    let mut orders = HashSet::new();

    for item in &request {
        if item.orden < 0 {
            return Err(ApiError::BadRequest(
                "El orden no puede ser negativo.".into(),
            ));
        }

        if !ids.insert(item.id) {
            return Err(ApiError::BadRequest("Id de miembro duplicado.".into()));
        }

        if !orders.insert(item.orden) {
            return Err(ApiError::BadRequest("Orden duplicado.".into()));
        }
    }

    let existing_members = repositories::equipo::get_all(&state.db).await?;
    let new_orders: HashMap<i64, i64> = request.iter().map(|item| (item.id, item.orden)).collect();
    let before_items: Vec<OrderSnapshotItem> = existing_members
        .iter()
        .filter(|member| new_orders.contains_key(&member.id))
        .map(|member| OrderSnapshotItem {
            id: member.id,
            label: format!("{} {}", member.nombre, member.apellido)
                .trim()
                .to_string(),
            orden: member.orden,
        })
        .collect();
    let after_items: Vec<OrderSnapshotItem> = existing_members
        .iter()
        .filter_map(|member| {
            new_orders.get(&member.id).map(|&orden| OrderSnapshotItem {
                id: member.id,
                label: format!("{} {}", member.nombre, member.apellido)
                    .trim()
                    .to_string(),
                orden,
            })
        })
        .collect();

    repositories::equipo::change_order(&state.db, request).await?;

    repositories::history::record(
        &state.db,
        user.id,
        service_id,
        HistoryMethod::Put,
        Some(order_snapshot("orden_equipo", before_items)),
        Some(order_snapshot("orden_equipo", after_items)),
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

/* ==========================================================
   DELETE
========================================================== */

pub async fn delete_equipo(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Equipo>> {
    let service_id = user.require_service(ADMIN_MIEMBROS)?;

    let member = repositories::equipo::delete(&state.db, id).await?;

    let image_key = member_image_key(member.id);

    /*
     * The database deletion already succeeded. An R2 failure
     * should be logged, but it should not falsely report that
     * the member still exists.
     */
    if let Err(error) = state.r2.delete_object(&image_key).await {
        eprintln!(
            "Could not delete R2 image for member {}: {}",
            member.id, error,
        );
    }

    repositories::history::record(
        &state.db,
        user.id,
        service_id,
        HistoryMethod::Delete,
        to_json(&member),
        None,
    )
    .await;

    Ok(Json(member))
}

/* ==========================================================
   PRIVATE HELPERS
========================================================== */

fn member_image_key(member_id: i64) -> String {
    format!("img_equipo/{member_id}.avif",)
}

fn validate_required_text(value: &str, message: &str) -> ApiResult<()> {
    if value.is_empty() {
        return Err(ApiError::BadRequest(message.to_string()));
    }

    Ok(())
}

fn clean_optional_text(value: Option<String>, empty_message: &str) -> ApiResult<Option<String>> {
    value
        .map(|value| {
            let value = value.trim().to_string();

            if value.is_empty() {
                return Err(ApiError::BadRequest(empty_message.to_string()));
            }

            Ok(value)
        })
        .transpose()
}
