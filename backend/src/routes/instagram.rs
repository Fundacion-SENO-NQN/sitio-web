use crate::{handlers::instagram, state::AppState};
use axum::{
    Router,
    routing::{delete, get, post},
};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/instagram/status", get(instagram::status))
        .route("/instagram/connect", post(instagram::connect))
        .route("/auth/instagram/callback", get(instagram::callback))
        .route("/instagram/disconnect", delete(instagram::disconnect))
}
