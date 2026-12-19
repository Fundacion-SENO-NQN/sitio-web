use crate::{handlers::voluntariado::create_solicitud, state::AppState};
use axum::{Router, extract::DefaultBodyLimit, routing::post};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/voluntariado/solicitud", post(create_solicitud))
        .layer(DefaultBodyLimit::max(8 * 1024))
}
