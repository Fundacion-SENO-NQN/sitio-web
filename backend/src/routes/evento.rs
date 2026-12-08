use crate::{handlers::evento, state::AppState};
use axum::{
    Router,
    extract::DefaultBodyLimit,
    handler::Handler,
    routing::{get, put},
};
use std::sync::Arc;

const MAX_EVENTO_BODY: usize = 122 * 1024 * 1024;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/eventos/order", put(evento::change_order_eventos))
        .route(
            "/eventos",
            get(evento::get_all_eventos)
                .post(evento::create_evento.layer(DefaultBodyLimit::max(MAX_EVENTO_BODY))),
        )
        .route(
            "/eventos/{id}",
            get(evento::get_evento_by_id)
                .patch(evento::patch_evento.layer(DefaultBodyLimit::max(MAX_EVENTO_BODY)))
                .delete(evento::delete_evento),
        )
}
