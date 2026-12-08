use crate::{handlers::equipo, state::AppState};
use axum::{
    Router,
    extract::DefaultBodyLimit,
    handler::Handler,
    routing::{get, put},
};
use std::sync::Arc;

const MAX_EQUIPO_BODY: usize = 13 * 1024 * 1024;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/equipo",
            get(equipo::get_all_equipo)
                .post(equipo::create_equipo.layer(DefaultBodyLimit::max(MAX_EQUIPO_BODY))),
        )
        .route(
            "/equipo/{id}",
            get(equipo::get_equipo_by_id)
                .delete(equipo::delete_equipo)
                .patch(equipo::patch_equipo.layer(DefaultBodyLimit::max(MAX_EQUIPO_BODY))),
        )
        .route("/equipo/order", put(equipo::change_order_equipo))
}
