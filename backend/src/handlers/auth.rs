use crate::{
    error::ApiResult,
    models::user::{LoginRequest, LoginResponse},
    services,
    state::AppState,
};
use axum::{Json, extract::State};
use std::sync::Arc;

pub(crate) async fn login(
    State(state): State<Arc<AppState>>,
    Json(request): Json<LoginRequest>,
) -> ApiResult<Json<LoginResponse>> {
    let response = services::auth::login(&state, request).await?;
    Ok(Json(response))
}
