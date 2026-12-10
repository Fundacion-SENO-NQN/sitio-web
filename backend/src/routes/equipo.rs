use crate::{constants::body::MAX_BODY_SMALL, handlers::equipo, state::AppState};
use axum::{
    Router,
    extract::DefaultBodyLimit,
    handler::Handler,
    routing::{get, put},
};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/equipo",
            get(equipo::get_all_equipo)
                .post(equipo::create_equipo.layer(DefaultBodyLimit::max(MAX_BODY_SMALL))),
        )
        .route(
            "/equipo/{id}",
            get(equipo::get_equipo_by_id)
                .delete(equipo::delete_equipo)
                .patch(equipo::patch_equipo.layer(DefaultBodyLimit::max(MAX_BODY_SMALL))),
        )
        .route("/equipo/order", put(equipo::change_order_equipo))
}
