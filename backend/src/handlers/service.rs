use crate::{models::service::Service, repositories, state::AppState};
use axum::{Json, extract::State, http::StatusCode};
use std::sync::Arc;

pub(crate) async fn get_all_services(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<Service>>, StatusCode> {
    let services = repositories::service::get_all(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(services))
}
