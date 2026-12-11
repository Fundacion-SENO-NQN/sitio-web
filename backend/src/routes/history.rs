use crate::{handlers::history, state::AppState};
use axum::{
    Router,
    http::{HeaderValue, header::CACHE_CONTROL},
    routing::get,
};
use std::sync::Arc;
use tower_http::set_header::SetResponseHeaderLayer;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/history", get(history::get_history))
        .route(
            "/history/service/{service_name}",
            get(history::get_service_history),
        )
        .route("/history/{id}", get(history::get_history_by_id))
        .layer(SetResponseHeaderLayer::overriding(
            CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
}
