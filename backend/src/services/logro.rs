use crate::{
    constants::media::MAX_LOGRO_IMAGES,
    error::{ApiError, ApiResult},
    models::{
        history::{HistoryMethod, to_json, to_json_with_flag},
        logro::{
            ChangeOrderLogro, CreateLogroFav, Logro, LogroFav, UpdateLogro, featured_snapshot,
            logro_image_key, validate_featured_logros, validate_order_items,
        },
    },
    repositories,
    services::order_history::build_order_snapshots,
    state::AppState,
};
use tracing::error;

pub(crate) async fn list_all(state: &AppState) -> ApiResult<Vec<Logro>> {
    repositories::logro::get_all(&state.db).await
}

pub(crate) async fn get_by_id(state: &AppState, id: i64) -> ApiResult<Logro> {
    repositories::logro::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)
}

pub(crate) async fn create(
    state: &AppState,
    user_id: i64,
    service_id: i64,
    titulo: &str,
    contenido: &str,
    avif_images: Vec<Vec<u8>>,
) -> ApiResult<Logro> {
    let logro =
        repositories::logro::create(&state.db, titulo, contenido, avif_images.len() as i16).await?;

    for (index, avif_image) in avif_images.into_iter().enumerate() {
        let image_key = logro_image_key(logro.id, index);
        if let Err(err) = state.r2.upload_avif(&image_key, avif_image).await {
            error!(logro_id = logro.id, index, error = %err, "Could not upload achievement image to R2");

            if let Err(rollback_err) = repositories::logro::delete(&state.db, logro.id).await {
                error!(
                    logro_id = logro.id,
                    error = ?rollback_err,
                    "Could not roll back achievement after R2 failure"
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
        to_json(&logro),
    )
    .await;

    Ok(logro)
}

pub(crate) async fn update(
    state: &AppState,
    user_id: i64,
    service_id: i64,
    id: i64,
    mut update: UpdateLogro,
    avif_images: Vec<Vec<u8>>,
) -> ApiResult<Logro> {
    let images_updated = !avif_images.is_empty();
    if !update.has_text_changes() && !images_updated {
        return Err(ApiError::BadRequest("No se enviaron cambios.".into()));
    }

    if images_updated {
        update.image_count = Some(avif_images.len() as i16);
    }

    let before_logro = repositories::logro::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;

    let logro = repositories::logro::update(&state.db, id, update).await?;

    if images_updated {
        // Delete old images first to avoid orphans when uploading fewer images than before.
        for i in 0..MAX_LOGRO_IMAGES {
            let old_key = logro_image_key(logro.id, i);
            let _ = state.r2.delete_object(&old_key).await;
        }

        for (index, avif_image) in avif_images.into_iter().enumerate() {
            let image_key = logro_image_key(logro.id, index);
            state
                .r2
                .upload_avif(&image_key, avif_image)
                .await
                .map_err(|err| {
                    error!(logro_id = logro.id, index, error = %err, "Could not replace achievement image in R2");
                    ApiError::InternalServerError
                })?;
        }
    }

    repositories::history::record(
        &state.db,
        user_id,
        service_id,
        HistoryMethod::Patch,
        to_json(&before_logro),
        to_json_with_flag(&logro, "imagenes_actualizadas", images_updated),
    )
    .await;

    Ok(logro)
}

pub(crate) async fn change_order(
    state: &AppState,
    user_id: i64,
    service_id: i64,
    request: Vec<ChangeOrderLogro>,
) -> ApiResult<()> {
    validate_order_items(&request)?;

    let existing_logros = repositories::logro::get_all(&state.db).await?;
    let order_pairs: Vec<(i64, i64)> = request.iter().map(|item| (item.id, item.orden)).collect();
    let (before_snapshot, after_snapshot) = build_order_snapshots(
        "orden_logros",
        &existing_logros,
        &order_pairs,
        |item| item.id,
        |item| item.orden,
        |item| item.titulo.clone(),
    );

    repositories::logro::change_order(&state.db, request).await?;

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
) -> ApiResult<Logro> {
    let logro = repositories::logro::delete(&state.db, id).await?;

    for i in 0..MAX_LOGRO_IMAGES {
        let image_key = logro_image_key(logro.id, i);
        if let Err(err) = state.r2.delete_object(&image_key).await {
            error!(logro_id = logro.id, index = i, error = %err, "Could not delete R2 image for achievement");
        }
    }

    repositories::history::record(
        &state.db,
        user_id,
        service_id,
        HistoryMethod::Delete,
        to_json(&logro),
        None,
    )
    .await;

    Ok(logro)
}

pub(crate) async fn get_image_stream(
    state: &AppState,
    logro_id: i64,
    index: usize,
) -> ApiResult<crate::infra::r2::R2ObjectStream> {
    let image_key = logro_image_key(logro_id, index);
    state.r2.get_object_stream(&image_key).await.map_err(|err| {
        error!(logro_id, index, error = %err, "Error fetching achievement image from R2");
        ApiError::NotFound
    })
}

/* ==========================================================
   FEATURED LOGROS (LOGROS_FAV)
========================================================== */

pub(crate) async fn list_featured(state: &AppState) -> ApiResult<Vec<Logro>> {
    repositories::logro_fav::get_all(&state.db).await
}

pub(crate) async fn get_featured_by_id(state: &AppState, id: i64) -> ApiResult<Logro> {
    repositories::logro_fav::get_by_id(&state.db, id).await
}

pub(crate) async fn create_featured(
    state: &AppState,
    user_id: i64,
    service_id: i64,
    request: CreateLogroFav,
) -> ApiResult<LogroFav> {
    let before = repositories::logro_fav::get_all(&state.db).await?;
    let fav = repositories::logro_fav::create(&state.db, request.logro_id, request.orden).await?;
    let after = repositories::logro_fav::get_all(&state.db)
        .await
        .unwrap_or_default();

    repositories::history::record(
        &state.db,
        user_id,
        service_id,
        HistoryMethod::Post,
        Some(featured_snapshot(&before)),
        Some(featured_snapshot(&after)),
    )
    .await;

    Ok(fav)
}

pub(crate) async fn delete_featured(
    state: &AppState,
    user_id: i64,
    service_id: i64,
    id: i64,
) -> ApiResult<LogroFav> {
    let before = repositories::logro_fav::get_all(&state.db).await?;
    let fav = repositories::logro_fav::delete(&state.db, id).await?;
    let after = repositories::logro_fav::get_all(&state.db)
        .await
        .unwrap_or_default();

    repositories::history::record(
        &state.db,
        user_id,
        service_id,
        HistoryMethod::Delete,
        Some(featured_snapshot(&before)),
        Some(featured_snapshot(&after)),
    )
    .await;

    Ok(fav)
}

pub(crate) async fn replace_featured(
    state: &AppState,
    user_id: i64,
    service_id: i64,
    request: Vec<CreateLogroFav>,
) -> ApiResult<()> {
    validate_featured_logros(&request)?;

    let before = repositories::logro_fav::get_all(&state.db).await?;
    repositories::logro_fav::replace_all(&state.db, request).await?;
    let after = repositories::logro_fav::get_all(&state.db)
        .await
        .unwrap_or_default();

    repositories::history::record(
        &state.db,
        user_id,
        service_id,
        HistoryMethod::Put,
        Some(featured_snapshot(&before)),
        Some(featured_snapshot(&after)),
    )
    .await;

    Ok(())
}
