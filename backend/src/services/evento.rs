use crate::{
    error::{ApiError, ApiResult},
    models::{
        evento::{
            ChangeOrderEvento, CreateEvento, Evento, UpdateEvento, event_image_key,
            validate_order_items,
        },
        history::{HistoryMethod, to_json, to_json_with_flag},
    },
    repositories,
    services::order_history::build_order_snapshots,
    state::AppState,
};
use tracing::error;

pub(crate) async fn list_all(state: &AppState) -> ApiResult<Vec<Evento>> {
    repositories::evento::get_all(&state.db).await
}

pub(crate) async fn get_by_id(state: &AppState, id: i64) -> ApiResult<Evento> {
    repositories::evento::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)
}

pub(crate) async fn create(
    state: &AppState,
    user_id: i64,
    service_id: i64,
    data: CreateEvento,
    avif_images: Vec<Vec<u8>>,
) -> ApiResult<Evento> {
    let evento = repositories::evento::create(&state.db, data).await?;

    for (index, avif_image) in avif_images.into_iter().enumerate() {
        let key = event_image_key(evento.id, index);
        if let Err(err) = state.r2.upload_avif(&key, avif_image).await {
            error!(event_id = evento.id, index, error = %err, "Could not upload event image");
            delete_event_images(state, evento.id, index).await;

            if let Err(rollback_err) = repositories::evento::delete(&state.db, evento.id).await {
                error!(
                    event_id = evento.id,
                    error = ?rollback_err,
                    "Could not roll back event after R2 failure"
                );
            }

            return Err(ApiError::InternalServerError);
        }
    }

    repositories::history::record(
        &state.db,
        user_id,
        service_id,
        HistoryMethod::Post,
        None,
        to_json(&evento),
    )
    .await;

    Ok(evento)
}

pub(crate) async fn update(
    state: &AppState,
    user_id: i64,
    service_id: i64,
    id: i64,
    current_event: Evento,
    mut update: UpdateEvento,
    avif_images: Vec<Vec<u8>>,
) -> ApiResult<Evento> {
    let image_change = !avif_images.is_empty();
    if update.is_empty() && !image_change {
        return Err(ApiError::BadRequest("No se enviaron cambios.".into()));
    }

    let new_image_count = image_change.then_some(avif_images.len() as i64);
    update.cant_img = new_image_count;

    // Upload replacement files before updating cant_img so DB never points to missing objects.
    if image_change {
        for (index, image) in avif_images.into_iter().enumerate() {
            let key = event_image_key(id, index);
            state.r2.upload_avif(&key, image).await.map_err(|err| {
                error!(event_id = id, index, error = %err, "Could not upload replacement event image");
                ApiError::InternalServerError
            })?;
        }
    }

    let evento = repositories::evento::update(&state.db, id, update).await?;

    if let Some(new_count) = new_image_count {
        let new_count = new_count as usize;
        let old_count = current_event.cant_img as usize;
        for index in new_count..old_count {
            let key = event_image_key(id, index);
            if let Err(err) = state.r2.delete_object(&key).await {
                error!(event_id = id, index, error = %err, "Could not delete old event image");
            }
        }
    }

    repositories::history::record(
        &state.db,
        user_id,
        service_id,
        HistoryMethod::Patch,
        to_json(&current_event),
        to_json_with_flag(&evento, "imagenes_actualizadas", image_change),
    )
    .await;

    Ok(evento)
}

pub(crate) async fn change_order(
    state: &AppState,
    user_id: i64,
    service_id: i64,
    request: Vec<ChangeOrderEvento>,
) -> ApiResult<()> {
    validate_order_items(&request)?;

    let existing_events = repositories::evento::get_all(&state.db).await?;
    let order_pairs: Vec<(i64, i64)> = request.iter().map(|item| (item.id, item.orden)).collect();
    let (before_snapshot, after_snapshot) = build_order_snapshots(
        "orden_eventos",
        &existing_events,
        &order_pairs,
        |e| e.id,
        |e| e.orden,
        |e| e.titulo.clone(),
    );

    repositories::evento::change_order(&state.db, request).await?;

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
) -> ApiResult<Evento> {
    let evento = repositories::evento::delete(&state.db, id).await?;
    delete_event_images(state, evento.id, evento.cant_img as usize).await;

    repositories::history::record(
        &state.db,
        user_id,
        service_id,
        HistoryMethod::Delete,
        to_json(&evento),
        None,
    )
    .await;

    Ok(evento)
}

async fn delete_event_images(state: &AppState, evento_id: i64, image_count: usize) {
    for index in 0..image_count {
        let key = event_image_key(evento_id, index);
        if let Err(err) = state.r2.delete_object(&key).await {
            error!(event_id = evento_id, index, error = %err, "Could not delete event image");
        }
    }
}
