use crate::{handlers::bingo, state::AppState};
use axum::{Router, routing::get};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/bingo",
            get(bingo::get_all_bingo).post(bingo::create_bingo),
        )
        .route(
            "/bingo/{id}",
            get(bingo::get_bingo_by_id)
                .patch(bingo::patch_bingo)
                .delete(bingo::delete_bingo),
        )
}
