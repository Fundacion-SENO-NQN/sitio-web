use crate::{handlers::service, state::AppState};
use axum::{Router, routing::get};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new().route("/services", get(service::get_all_services))
}
