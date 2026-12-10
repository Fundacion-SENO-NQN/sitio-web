use crate::{constants::body::MAX_BODY_MB, handlers::metodo_donacion, state::AppState};
use axum::{Router, extract::DefaultBodyLimit, routing::get};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/metodos_donacion",
            get(metodo_donacion::get_all_metodos_donacion)
                .post(metodo_donacion::create_metodo_donacion),
        )
        .route(
            "/metodos_donacion/{id}",
            get(metodo_donacion::get_metodo_donacion)
                .patch(metodo_donacion::patch_metodo_donacion)
                .delete(metodo_donacion::delete_metodo_donacion),
        )
        .layer(DefaultBodyLimit::max(MAX_BODY_MB))
}
