use crate::{handlers::profile, state::AppState};
use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{HeaderValue, header::CACHE_CONTROL},
    routing::{get, patch},
};
use std::sync::Arc;
use tower_http::set_header::SetResponseHeaderLayer;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/profile", get(profile::get).patch(profile::update))
        .route("/profile/permissions", get(profile::permissions))
        .route("/profile/password", patch(profile::change_password))
        .route(
            "/profile/settings",
            get(profile::get_settings).patch(profile::update_settings),
        )
        .layer(DefaultBodyLimit::max(8 * 1024))
        .layer(SetResponseHeaderLayer::overriding(
            CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
}
