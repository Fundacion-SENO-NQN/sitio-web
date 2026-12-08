use crate::{
    handlers::img_donation::{batch_status, upload_donation_batch, upload_donation_image},
    state::AppState,
};
use axum::{
    Router,
    extract::DefaultBodyLimit,
    handler::Handler,
    routing::{get, post, put},
};
use std::sync::Arc;

const MAX_DONATION_UPLOAD_BODY: usize = 13 * 1024 * 1024;
const MAX_DONATION_BATCH_BODY: usize = 125 * 1024 * 1024;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/donaciones/img",
            put(upload_donation_image.layer(DefaultBodyLimit::max(MAX_DONATION_UPLOAD_BODY))),
        )
        .route(
            "/donaciones/img/lote",
            post(upload_donation_batch.layer(DefaultBodyLimit::max(MAX_DONATION_BATCH_BODY))),
        )
        .route("/donaciones/img/lote/{request_id}", get(batch_status))
}
