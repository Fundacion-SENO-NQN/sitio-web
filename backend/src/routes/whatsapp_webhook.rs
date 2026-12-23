use crate::{handlers::whatsapp_webhook, state::AppState};
use axum::{Router, extract::DefaultBodyLimit, routing::get};
use std::sync::Arc;

/// Coexistence `history` webhooks can be larger than the global 256 KiB limit.
const MAX_WEBHOOK_BODY: usize = 4 * 1024 * 1024;

/// Public route (no authentication extractor): Meta calls it directly.
pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new().route(
        "/whatsapp/webhook",
        get(whatsapp_webhook::verify_webhook)
            .post(whatsapp_webhook::receive_webhook)
            .layer(DefaultBodyLimit::max(MAX_WEBHOOK_BODY)),
    )
}
