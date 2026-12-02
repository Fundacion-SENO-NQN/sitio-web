use crate::{AppState, Arc, Router, handlers::logro};
use axum::{
    extract::DefaultBodyLimit,
    handler::Handler,
    routing::{get, put},
};

const MAX_LOGRO_BODY: usize = 37 * 1024 * 1024;

pub fn routes() -> Router<Arc<AppState>> {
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
