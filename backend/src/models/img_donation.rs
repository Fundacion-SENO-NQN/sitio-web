use serde::Serialize;
use serde_json::{Value, json};
use uuid::Uuid;

pub(crate) const MAX_DONATION_IMAGE_SIZE: usize = 12 * 1024 * 1024;
pub(crate) const MAX_DONATION_BATCH_IMAGES: usize = 10;

/// One multipart request represents one web update and at most one Instagram post.
#[derive(Serialize)]
pub(crate) struct BatchResult {
    pub(crate) website_uploaded: usize,
    pub(crate) instagram_status: &'static str,
    pub(crate) instagram_media_id: Option<String>,
    pub(crate) message: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct BatchStatus {
    pub(crate) status: String,
    pub(crate) website_count: i32,
    pub(crate) media_id: Option<String>,
    pub(crate) message: Option<String>,
}

pub(crate) struct DonationBatchInput {
    pub(crate) avif_images: Vec<Vec<u8>>,
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) publish_instagram: bool,
    pub(crate) instagram_comments_enabled: bool,
    pub(crate) request_id: Uuid,
}

pub(crate) fn batch_history_snapshot(
    request_id: Uuid,
    slots: &[i32],
    publish_instagram: bool,
    title: &str,
    description: &str,
    instagram_comments_enabled: bool,
    result: &BatchResult,
) -> Value {
    let trimmed_title = title.trim();
    let trimmed_description = description.trim();

    json!({
        "_recurso": "lote_imagenes_donacion",
        "request_id": request_id.to_string(),
        "website_uploaded": result.website_uploaded,
        "slots": slots,
        "publish_instagram": publish_instagram,
        "instagram_status": result.instagram_status,
        "instagram_media_id": result.instagram_media_id,
        "instagram_comments_enabled": publish_instagram.then_some(instagram_comments_enabled),
        "title": (!trimmed_title.is_empty()).then_some(trimmed_title),
        "description": (!trimmed_description.is_empty()).then_some(trimmed_description),
    })
}
