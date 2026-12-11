use crate::{constants::body::MAX_BODY_LARGE, handlers::noticia, state::AppState};
use axum::{
    Router,
    extract::DefaultBodyLimit,
    handler::Handler,
    routing::{get, patch},
};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/noticias/proxy-image", get(noticia::proxy_image))
        .route(
            "/noticias",
            get(noticia::get_all)
                .post(noticia::create.layer(DefaultBodyLimit::max(MAX_BODY_LARGE))),
        )
        .route("/noticias/order", patch(noticia::change_order))
        .route(
            "/noticias/{id}",
            get(noticia::get_by_id)
                .patch(noticia::update.layer(DefaultBodyLimit::max(MAX_BODY_LARGE)))
                .delete(noticia::delete_by_id),
        )
        .route("/ultimas_noticias", get(noticia::get_latest_news))
}
