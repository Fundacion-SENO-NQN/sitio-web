use crate::{
    auth::{AuthUser, permissions::UPLOAD_IMG_DONATION},
    constants::media::{MAX_IMAGE_BYTES, MAX_IMAGES},
    error::{ApiError, ApiResult},
    handlers::multipart::{MediaRule, MultipartForm},
    infra::{image::convert_to_avif_blocking, multipart::read_field_bytes_limited},
    models::img_donation::{BatchResult, BatchStatus, DonationBatchInput},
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
use tracing::warn;
use uuid::Uuid;

pub(crate) async fn upload_donation_image(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> ApiResult<StatusCode> {
    let service_id = user.require_service(UPLOAD_IMG_DONATION)?;
    let (converted_image, _media_permit) =
        extract_and_convert_single_image(&state, &mut multipart).await?;
    services::img_donation::upload_single(&state, user.id, service_id, converted_image).await?;
    Ok(StatusCode::OK)
}

pub(crate) async fn upload_donation_batch(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    multipart: Multipart,
) -> ApiResult<Json<BatchResult>> {
    let service_id = user.require_service(UPLOAD_IMG_DONATION)?;
    let (input, media_permit) = parse_batch_multipart(&state, multipart).await?;
    let result =
        services::img_donation::upload_batch(&state, user.id, service_id, input, media_permit)
            .await?;
    Ok(Json(result))
}

pub(crate) async fn batch_status(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(request_id): Path<Uuid>,
) -> ApiResult<Json<BatchStatus>> {
    user.require(UPLOAD_IMG_DONATION)?;
    Ok(Json(
        services::img_donation::get_batch_status(&state, request_id).await?,
    ))
}

async fn extract_and_convert_single_image(
    state: &AppState,
    multipart: &mut Multipart,
) -> ApiResult<(Vec<u8>, Option<OwnedSemaphorePermit>)> {
    let mut converted_image: Option<Vec<u8>> = None;
    let mut media_permit = None;

    while let Some(mut field) = multipart.next_field().await.map_err(|err| {
        warn!(error = %err, "Invalid donation-image multipart body");
        ApiError::BadRequest("El cuerpo multiparte no válido.".into())
    })? {
        if field.name() != Some("image") {
            continue;
        }

        if converted_image.is_some() {
            return Err(ApiError::BadRequest(
                "Cada petición admite una sola imagen.".into(),
            ));
        }

        if media_permit.is_none() {
            media_permit = Some(state.acquire_media_slot().await?);
        }

        let raw_bytes = read_field_bytes_limited(
            &mut field,
            MAX_IMAGE_BYTES,
            "No se pudo leer la imagen enviada.",
            "La imagen está vacía.",
            "La imagen supera el límite de 12 MB.",
        )
        .await?;

        let avif = convert_to_avif_blocking(
            raw_bytes,
            "Donation",
            "La imagen no pudo ser procesada. Verificá que sea JPG, PNG, WebP o AVIF.",
        )
        .await?;

        converted_image = Some(avif);
    }

    let image = converted_image.ok_or_else(|| {
        ApiError::BadRequest("No se proporcionó ninguna imagen en el campo \"image\".".into())
    })?;

    Ok((image, media_permit))
}

async fn parse_batch_multipart(
    state: &AppState,
    multipart: Multipart,
) -> ApiResult<(DonationBatchInput, Option<OwnedSemaphorePermit>)> {
    let media = MediaRule::Avif {
        state,
        fields: &["images"],
        max_count: MAX_IMAGES,
        max_size: MAX_IMAGE_BYTES,
        valid_types: None,
        context: "Donation batch",
    };
    let form = MultipartForm::parse(multipart, &[], media).await?;

    let title = form.text_or_default("title");
    let description = form.text_or_default("description");

    if form.images.is_empty() || title.chars().count() > 120 || description.chars().count() > 1200 {
        return Err(ApiError::BadRequest(
            "Revisá las imágenes, el título y la descripción".into(),
        ));
    }

    let request_id = form
        .raw_text("request_id")
        .and_then(|s| Uuid::parse_str(&s).ok())
        .ok_or_else(|| ApiError::BadRequest("Falta request_id UUID".into()))?;

    let publish_instagram = form.bool_flag("publish_instagram", false);
    let instagram_comments_enabled = form.bool_flag("instagram_comments_enabled", true);

    let input = DonationBatchInput {
        avif_images: form.images,
        title,
        description,
        publish_instagram,
        instagram_comments_enabled,
        request_id,
    };

    Ok((input, form.media_permit))
}
