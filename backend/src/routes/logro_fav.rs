use crate::{handlers::logro_fav, state::AppState};
use axum::{Router, routing::get};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/logros_fav",
            get(logro_fav::get_all_logros_fav)
                .post(logro_fav::create_logro_fav)
                .put(logro_fav::replace_logros_fav),
        )
        .route(
            "/logros_fav/{id}",
            get(logro_fav::get_by_id_logros_fav).delete(logro_fav::delete_logro_fav),
        )
}
