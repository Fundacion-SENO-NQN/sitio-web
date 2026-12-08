use crate::state::AppState;
use axum::{Router, routing::get};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new().route("/health", get(|| async { "OK" }))
}
