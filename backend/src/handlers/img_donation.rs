use crate::{
    auth::{AuthUser, permissions::UPLOAD_IMG_DONATION},
    error::{ApiError, ApiResult},
    infra::{
        image::convert_to_avif_blocking,
        multipart::{read_field_bytes_limited, read_short_text},
    },
    models::img_donation::{
        BatchResult, BatchStatus, DonationBatchInput, MAX_DONATION_BATCH_IMAGES,
        MAX_DONATION_IMAGE_SIZE,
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
use tracing::warn;
use uuid::Uuid;

pub(crate) async fn upload_donation_image(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> ApiResult<StatusCode> {
    let service_id = user.require_service(UPLOAD_IMG_DONATION)?;
    let converted_image = extract_and_convert_single_image(&state, &mut multipart).await?;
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
) -> ApiResult<Vec<u8>> {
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
            MAX_DONATION_IMAGE_SIZE,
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

    converted_image.ok_or_else(|| {
        ApiError::BadRequest("No se proporcionó ninguna imagen en el campo \"image\".".into())
    })
}

async fn parse_batch_multipart(
    state: &AppState,
    mut multipart: Multipart,
) -> ApiResult<(DonationBatchInput, Option<OwnedSemaphorePermit>)> {
    let mut avif_images: Vec<Vec<u8>> = Vec::new();
    let mut media_permit = None;
    let mut title = String::new();
    let mut description = String::new();
    let mut publish_instagram = false;
    let mut instagram_comments_enabled = true;
    let mut request_id = None;

    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|_| ApiError::BadRequest("Multipart inválido".into()))?
    {
        match field.name() {
            Some("images") => {
                if avif_images.len() >= MAX_DONATION_BATCH_IMAGES {
                    return Err(ApiError::BadRequest(
                        "Se admiten entre 1 y 10 imágenes de hasta 12 MB".into(),
                    ));
                }
                if media_permit.is_none() {
                    media_permit = Some(state.acquire_media_slot().await?);
                }
                let raw_bytes = read_field_bytes_limited(
                    &mut field,
                    MAX_DONATION_IMAGE_SIZE,
                    "Imagen inválida",
                    "Se admiten entre 1 y 10 imágenes de hasta 12 MB",
                    "Se admiten entre 1 y 10 imágenes de hasta 12 MB",
                )
                .await?;
                let avif = convert_to_avif_blocking(
                    raw_bytes,
                    "Donation batch",
                    "Una imagen no se pudo procesar",
                )
                .await?;
                avif_images.push(avif);
            }
            Some("title") => {
                title = read_short_text(&mut field, "Campo de texto inválido").await?;
            }
            Some("description") => {
                description = read_short_text(&mut field, "Campo de texto inválido").await?;
            }
            Some("publish_instagram") => {
                publish_instagram =
                    read_short_text(&mut field, "Campo de texto inválido").await? == "true";
            }
            Some("instagram_comments_enabled") => {
                instagram_comments_enabled =
                    read_short_text(&mut field, "Campo de texto inválido").await? == "true";
            }
            Some("request_id") => {
                request_id =
                    Uuid::parse_str(&read_short_text(&mut field, "Campo de texto inválido").await?)
                        .ok();
            }
            _ => {}
        }
    }

    if avif_images.is_empty() || title.chars().count() > 120 || description.chars().count() > 1200 {
        return Err(ApiError::BadRequest(
            "Revisá las imágenes, el título y la descripción".into(),
        ));
    }

    let request_id =
        request_id.ok_or_else(|| ApiError::BadRequest("Falta request_id UUID".into()))?;

    Ok((
        DonationBatchInput {
            avif_images,
            title,
            description,
            publish_instagram,
            instagram_comments_enabled,
            request_id,
        },
        media_permit,
    ))
}
