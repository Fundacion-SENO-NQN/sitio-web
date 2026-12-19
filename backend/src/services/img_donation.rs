use crate::{
    error::{ApiError, ApiResult},
    infra::image::convert_to_instagram_jpeg,
    models::{
        history::HistoryMethod,
        img_donation::{BatchResult, BatchStatus, DonationBatchInput, batch_history_snapshot},
        instagram::InstagramConnection,
    },
    repositories,
    state::AppState,
};
use serde_json::json;
use tokio::sync::OwnedSemaphorePermit;
use tracing::error;
use uuid::Uuid;

struct BatchContext<'a> {
    user_id: i64,
    service_id: i64,
    request_id: Uuid,
    publish: bool,
    comments: bool,
    title: &'a str,
    description: &'a str,
}

pub(crate) async fn upload_single(
    state: &AppState,
    user_id: i64,
    service_id: i64,
    converted_image: Vec<u8>,
) -> ApiResult<()> {
    let mut transaction = state.db.begin().await?;

    // Row stays locked until R2 upload succeeds so concurrent requests cannot overwrite the same slot.
    let slot = repositories::img_donation::reserve_next_slot(&mut transaction).await?;
    let image_key = repositories::img_donation::donation_image_key(slot);

    state
        .r2
        .upload_avif(&image_key, converted_image)
        .await
        .map_err(|err| {
            error!(key = %image_key, error = %err, "Could not upload donation image to R2");
            ApiError::InternalServerError
        })?;

    transaction.commit().await?;

    repositories::history::record(
        &state.db,
        user_id,
        service_id,
        HistoryMethod::Put,
        Some(json!({
            "_recurso": "imagen_donacion",
            "slot": slot,
            "next_index": slot,
        })),
        Some(json!({
            "_recurso": "imagen_donacion",
            "slot": slot,
            "image_key": image_key,
            "next_index": (slot + 1) % 10,
        })),
    )
    .await;

    if let Err(err) = state.frontend_rebuild.mark_pending().await {
        error!(error = %err, "Donation image uploaded, but frontend rebuild could not be scheduled");
    }

    Ok(())
}

pub(crate) async fn upload_batch(
    state: &AppState,
    user_id: i64,
    service_id: i64,
    input: DonationBatchInput,
    media_permit: Option<OwnedSemaphorePermit>,
) -> ApiResult<BatchResult> {
    let DonationBatchInput {
        avif_images,
        title,
        description,
        publish_instagram: publish,
        instagram_comments_enabled: comments,
        request_id,
    } = input;

    let ctx = BatchContext {
        user_id,
        service_id,
        request_id,
        publish,
        comments,
        title: &title,
        description: &description,
    };

    let connection = resolve_instagram_connection(state, &ctx).await?;

    let inserted = repositories::instagram::start_publication(&state.db, request_id).await?;
    if !inserted {
        return Err(ApiError::Conflict(
            "Este envío ya se recibió. Consultá el resultado antes de intentarlo de nuevo".into(),
        ));
    }

    let mut uploaded_slots = Vec::new();
    let mut temporary_keys = Vec::new();
    let mut instagram_urls = Vec::new();

    // Process and upload one image at a time while holding `media_permit`,
    // releasing each JPEG and AVIF buffer immediately after its R2 upload.
    for (index, avif) in avif_images.into_iter().enumerate() {
        let avif = if publish {
            let conversion = tokio::task::spawn_blocking(move || {
                let jpeg = convert_to_instagram_jpeg(&avif)?;
                Ok::<_, image::ImageError>((avif, jpeg))
            })
            .await
            .map_err(|_| ApiError::InternalServerError)?;

            let (avif, jpeg) = match conversion {
                Ok(pair) => pair,
                Err(err) => {
                    error!(index, error = %err, "Could not convert donation image for Instagram");
                    let result = record_batch_failure(
                        state,
                        &ctx,
                        &uploaded_slots,
                        "No se pudo procesar una imagen para Instagram",
                    )
                    .await;
                    return Ok(result);
                }
            };

            let key = format!("instagram-temp/{request_id}/{index}.jpg");
            if let Err(err) = state.r2.upload_jpeg(&key, jpeg).await {
                error!(key = %key, error = %err, "R2 Instagram JPEG upload failed");
                let result = record_batch_failure(
                    state,
                    &ctx,
                    &uploaded_slots,
                    "No se pudo guardar la imagen para Instagram",
                )
                .await;
                return Ok(result);
            }
            instagram_urls.push(state.instagram.image_url(&key));
            temporary_keys.push(key);
            avif
        } else {
            avif
        };

        let mut transaction = state.db.begin().await?;
        let slot = repositories::img_donation::reserve_next_slot(&mut transaction).await?;
        let key = repositories::img_donation::donation_image_key(slot);
        if let Err(err) = state.r2.upload_avif(&key, avif).await {
            error!(key = %key, error = %err, "R2 donation image upload failed");
            let result = record_batch_failure(
                state,
                &ctx,
                &uploaded_slots,
                "No se pudo guardar una imagen en la web",
            )
            .await;
            return Ok(result);
        }
        transaction.commit().await?;
        uploaded_slots.push(slot);
    }

    // All image buffers are uploaded and dropped; release the media slot before
    // waiting on external Instagram Graph API polling.
    drop(media_permit);

    if let Err(err) = state.frontend_rebuild.mark_pending().await {
        error!(error = %err, "Frontend rebuild could not be scheduled");
    }

    let result = finalize_publication(
        state,
        &ctx,
        connection.as_ref(),
        uploaded_slots.len(),
        &instagram_urls,
        &temporary_keys,
    )
    .await;

    record_batch_history(state, &ctx, &uploaded_slots, &result).await;

    Ok(result)
}

pub(crate) async fn get_batch_status(state: &AppState, request_id: Uuid) -> ApiResult<BatchStatus> {
    repositories::instagram::get_publication_status(&state.db, request_id)
        .await?
        .ok_or(ApiError::NotFound)
}

async fn resolve_instagram_connection(
    state: &AppState,
    ctx: &BatchContext<'_>,
) -> ApiResult<Option<InstagramConnection>> {
    if !ctx.publish {
        return Ok(None);
    }

    let connection = state
        .instagram
        .connection(&state.db)
        .await
        .map_err(ApiError::ServiceUnavailable)?
        .ok_or_else(|| ApiError::BadRequest("Conectá Instagram antes de publicar".into()))?;

    if ctx.title.trim().is_empty() && ctx.description.trim().is_empty() {
        return Err(ApiError::BadRequest(
            "Instagram requiere un título o una descripción".into(),
        ));
    }

    Ok(Some(connection))
}

async fn finalize_publication(
    state: &AppState,
    ctx: &BatchContext<'_>,
    connection: Option<&InstagramConnection>,
    count: usize,
    urls: &[String],
    temporary_keys: &[String],
) -> BatchResult {
    let Some(connection) = connection else {
        let _ = repositories::instagram::mark_publication_skipped(
            &state.db,
            ctx.request_id,
            count as i32,
        )
        .await;
        return BatchResult {
            website_uploaded: count,
            instagram_status: "skipped",
            instagram_media_id: None,
            message: None,
        };
    };

    let caption = [ctx.title.trim(), ctx.description.trim()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");

    match state
        .instagram
        .publish(connection, urls, &caption, ctx.comments)
        .await
    {
        Ok(outcome) => {
            let _ = repositories::instagram::mark_publication_published(
                &state.db,
                ctx.request_id,
                count as i32,
                &outcome.id,
            )
            .await;

            match state.r2.delete_objects(temporary_keys).await {
                Ok(()) => {
                    let _ = repositories::instagram::mark_publication_temp_cleaned(
                        &state.db,
                        ctx.request_id,
                    )
                    .await;
                }
                Err(err) => {
                    error!(error = %err, "Temporary Instagram image cleanup failed");
                }
            }

            BatchResult {
                website_uploaded: count,
                instagram_status: "published",
                instagram_media_id: Some(outcome.id),
                message: outcome.comments_warning.then(|| {
                    "Se publicó, pero no se pudieron desactivar los comentarios. Revisá la publicación en Instagram.".into()
                }),
            }
        }
        Err(err) => {
            error!(request_id = %ctx.request_id, error = %err, "Instagram publication failed or uncertain");
            let message = "La web se actualizó, pero no se confirmó la publicación en Instagram. Revisá la cuenta antes de volver a publicar.";
            let _ = repositories::instagram::mark_publication_unknown(
                &state.db,
                ctx.request_id,
                count as i32,
                message,
            )
            .await;
            BatchResult {
                website_uploaded: count,
                instagram_status: "unknown",
                instagram_media_id: None,
                message: Some(message.into()),
            }
        }
    }
}

async fn record_batch_failure(
    state: &AppState,
    ctx: &BatchContext<'_>,
    uploaded_slots: &[i32],
    message: &str,
) -> BatchResult {
    let count = uploaded_slots.len();
    let _ = repositories::instagram::mark_publication_failed(
        &state.db,
        ctx.request_id,
        count as i32,
        message,
    )
    .await;

    if count > 0 {
        let _ = state.frontend_rebuild.mark_pending().await;
    }

    let result = BatchResult {
        website_uploaded: count,
        instagram_status: "failed",
        instagram_media_id: None,
        message: Some(message.into()),
    };

    if count > 0 {
        record_batch_history(state, ctx, uploaded_slots, &result).await;
    }

    result
}

async fn record_batch_history(
    state: &AppState,
    ctx: &BatchContext<'_>,
    uploaded_slots: &[i32],
    result: &BatchResult,
) {
    repositories::history::record(
        &state.db,
        ctx.user_id,
        ctx.service_id,
        HistoryMethod::Post,
        None,
        Some(batch_history_snapshot(
            ctx.request_id,
            uploaded_slots,
            ctx.publish,
            ctx.title,
            ctx.description,
            ctx.comments,
            result,
        )),
    )
    .await;
}
