use crate::{handlers::logro, state::AppState};
use axum::{
    Router,
    extract::DefaultBodyLimit,
    handler::Handler,
    routing::{get, put},
};
use std::sync::Arc;

const MAX_LOGRO_BODY: usize = 37 * 1024 * 1024;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/logros/proxy-image", get(logro::proxy_image))
        .route(
            "/logros",
            get(logro::get_all_logros)
                .post(logro::create_logro.layer(DefaultBodyLimit::max(MAX_LOGRO_BODY))),
        )
        .route(
            "/logros/{id}",
            get(logro::get_logro_by_id)
                .delete(logro::delete_logro)
                .patch(logro::patch_logro.layer(DefaultBodyLimit::max(MAX_LOGRO_BODY))),
        )
        .route("/logros/order", put(logro::change_order_logros))
}
