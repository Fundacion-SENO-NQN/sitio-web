use crate::{constants::body::MAX_BODY_MEDIUM, handlers::logro, state::AppState};
use axum::{
    Router,
    extract::DefaultBodyLimit,
    handler::Handler,
    routing::{get, put},
};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/logros/proxy-image", get(logro::proxy_image))
        .route(
            "/logros",
            get(logro::get_all_logros)
                .post(logro::create_logro.layer(DefaultBodyLimit::max(MAX_BODY_MEDIUM))),
        )
        .route(
            "/logros/{id}",
            get(logro::get_logro_by_id)
                .delete(logro::delete_logro)
                .patch(logro::patch_logro.layer(DefaultBodyLimit::max(MAX_BODY_MEDIUM))),
        )
        .route("/logros/order", put(logro::change_order_logros))
}
