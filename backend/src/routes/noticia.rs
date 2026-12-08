use crate::{handlers::noticia, state::AppState};
use axum::{
    Router,
    extract::DefaultBodyLimit,
    handler::Handler,
    routing::{get, patch},
};
use std::sync::Arc;

const MAX_NOTICIA_BODY: usize = 122 * 1024 * 1024;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/noticias/proxy-image", get(noticia::proxy_image))
        .route(
            "/noticias",
            get(noticia::get_all)
                .post(noticia::create.layer(DefaultBodyLimit::max(MAX_NOTICIA_BODY))),
        )
        .route("/noticias/order", patch(noticia::change_order))
        .route(
            "/noticias/{id}",
            get(noticia::get_by_id)
                .patch(noticia::update.layer(DefaultBodyLimit::max(MAX_NOTICIA_BODY)))
                .delete(noticia::delete_by_id),
        )
        .route("/ultimas_noticias", get(noticia::get_latest_news))
}
