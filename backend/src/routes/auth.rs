use crate::{
    handlers::{auth, password_reset},
    state::AppState,
};
use axum::{Router, extract::DefaultBodyLimit, routing::post};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/login",
            post(auth::login).layer(DefaultBodyLimit::max(4096)),
        )
        .route(
            "/auth/forgot-password",
            post(password_reset::forgot).layer(DefaultBodyLimit::max(4096)),
        )
        .route(
            "/auth/reset-password",
            post(password_reset::reset).layer(DefaultBodyLimit::max(4096)),
        )
}
