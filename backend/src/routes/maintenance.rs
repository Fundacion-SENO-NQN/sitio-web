use crate::{handlers::maintenance, state::AppState};
use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{HeaderValue, header::CACHE_CONTROL},
    routing::post,
};
use std::sync::Arc;
use tower_http::set_header::SetResponseHeaderLayer;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/internal/maintenance/frontend-rebuild",
            post(maintenance::run_frontend_rebuild),
        )
        .route(
            "/internal/maintenance/instagram",
            post(maintenance::run_instagram_maintenance),
        )
        .route(
            "/internal/maintenance/run",
            post(maintenance::run_all_maintenance),
        )
        .layer(DefaultBodyLimit::max(4096))
        .layer(SetResponseHeaderLayer::overriding(
            CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
}
