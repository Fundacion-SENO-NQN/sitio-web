use crate::{constants::body::MAX_BODY_LARGE, handlers::evento, state::AppState};
use axum::{
    Router,
    extract::DefaultBodyLimit,
    handler::Handler,
    routing::{get, put},
};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/eventos/order", put(evento::change_order_eventos))
        .route(
            "/eventos",
            get(evento::get_all_eventos)
                .post(evento::create_evento.layer(DefaultBodyLimit::max(MAX_BODY_LARGE))),
        )
        .route(
            "/eventos/{id}",
            get(evento::get_evento_by_id)
                .patch(evento::patch_evento.layer(DefaultBodyLimit::max(MAX_BODY_LARGE)))
                .delete(evento::delete_evento),
        )
}
