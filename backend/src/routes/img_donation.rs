use crate::{
    constants::body::{MAX_BODY_SMALL, MAX_BODY_XLARGE},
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

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/donaciones/img",
            put(upload_donation_image.layer(DefaultBodyLimit::max(MAX_BODY_SMALL))),
        )
        .route(
            "/donaciones/img/lote",
            post(upload_donation_batch.layer(DefaultBodyLimit::max(MAX_BODY_XLARGE))),
        )
        .route("/donaciones/img/lote/{request_id}", get(batch_status))
}
