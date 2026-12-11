use crate::{
    error::{ApiError, ApiResult},
    models::{
        equipo::{
            ChangeOrderEquipo, CreateEquipo, Equipo, UpdateEquipo, member_image_key,
            validate_order_items,
        },
        history::{HistoryMethod, to_json, to_json_with_flag},
    },
    repositories,
    services::order_history::build_order_snapshots,
    state::AppState,
};
use tracing::error;

pub(crate) async fn list_all(state: &AppState) -> ApiResult<Vec<Equipo>> {
    repositories::equipo::get_all(&state.db).await
}

pub(crate) async fn get_by_id(state: &AppState, id: i64) -> ApiResult<Equipo> {
    repositories::equipo::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)
}

pub(crate) async fn create(
    state: &AppState,
    user_id: i64,
    service_id: i64,
    data: CreateEquipo,
    avif_image: Vec<u8>,
) -> ApiResult<Equipo> {
    let member = repositories::equipo::create(
        &state.db,
        &data.nombre,
        &data.apellido,
        &data.puesto,
        &data.descripcion,
    )
    .await?;

    let image_key = member_image_key(member.id);
    if let Err(err) = state.r2.upload_avif(&image_key, avif_image).await {
        error!(member_id = member.id, error = %err, "Could not upload image for member to R2");

        // Do not leave a member in the database without its required image.
        if let Err(rollback_err) = repositories::equipo::delete(&state.db, member.id).await {
            error!(
                member_id = member.id,
                error = ?rollback_err,
                "Could not roll back member after R2 upload failure"
            );
        }

        return Err(ApiError::InternalServerError);
    }

    repositories::history::record(
        &state.db,
        user_id,
        service_id,
        HistoryMethod::Post,
        None,
        to_json(&member),
    )
    .await;

    Ok(member)
}

pub(crate) async fn update(
    state: &AppState,
    user_id: i64,
    service_id: i64,
    id: i64,
    update: UpdateEquipo,
    avif_image: Option<Vec<u8>>,
) -> ApiResult<Equipo> {
    if update.is_empty() && avif_image.is_none() {
        return Err(ApiError::BadRequest("No se enviaron cambios".into()));
    }

    let before_member = repositories::equipo::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;

    let image_updated = avif_image.is_some();
    let member = repositories::equipo::update(&state.db, id, update).await?;

    if let Some(avif_image) = avif_image {
        let image_key = member_image_key(member.id);
        state
            .r2
            .upload_avif(&image_key, avif_image)
            .await
            .map_err(|err| {
                error!(member_id = member.id, error = %err, "Could not replace member image in R2");
                ApiError::InternalServerError
            })?;
    }

    repositories::history::record(
        &state.db,
        user_id,
        service_id,
        HistoryMethod::Patch,
        to_json(&before_member),
        to_json_with_flag(&member, "imagen_actualizada", image_updated),
    )
    .await;

    Ok(member)
}

pub(crate) async fn change_order(
    state: &AppState,
    user_id: i64,
    service_id: i64,
    request: Vec<ChangeOrderEquipo>,
) -> ApiResult<()> {
    validate_order_items(&request)?;

    let existing_members = repositories::equipo::get_all(&state.db).await?;
    let order_pairs: Vec<(i64, i64)> = request.iter().map(|item| (item.id, item.orden)).collect();
    let (before_snapshot, after_snapshot) = build_order_snapshots(
        "orden_equipo",
        &existing_members,
        &order_pairs,
        |m| m.id,
        |m| m.orden,
        |m| format!("{} {}", m.nombre, m.apellido).trim().to_owned(),
    );

    repositories::equipo::change_order(&state.db, request).await?;

    repositories::history::record(
        &state.db,
        user_id,
        service_id,
        HistoryMethod::Put,
        Some(before_snapshot),
        Some(after_snapshot),
    )
    .await;

    Ok(())
}

pub(crate) async fn delete(
    state: &AppState,
    user_id: i64,
    service_id: i64,
    id: i64,
) -> ApiResult<Equipo> {
    let member = repositories::equipo::delete(&state.db, id).await?;

    let image_key = member_image_key(member.id);
    if let Err(err) = state.r2.delete_object(&image_key).await {
        error!(member_id = member.id, error = %err, "Could not delete R2 image for member");
    }

    repositories::history::record(
        &state.db,
        user_id,
        service_id,
        HistoryMethod::Delete,
        to_json(&member),
        None,
    )
    .await;

    Ok(member)
}
