use crate::{
    auth::maintenance::verify_maintenance_secret,
    error::{ApiError, ApiResult},
    models::{instagram::InstagramMaintenanceOutcome, maintenance::MaintenanceRunResponse},
    services::frontend_rebuild::RebuildRunOutcome,
    state::AppState,
};
use axum::{Json, extract::State, http::HeaderMap};
use std::sync::Arc;
use tracing::error;

pub(crate) async fn run_frontend_rebuild(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<RebuildRunOutcome>> {
    verify_maintenance_secret(&state, &headers)?;

    let outcome = state.frontend_rebuild.run_once().await.map_err(|err| {
        error!(error = %err, "Internal frontend rebuild trigger failed");
        ApiError::ServiceUnavailable("No se pudo ejecutar la reconstrucción del frontend.".into())
    })?;

    Ok(Json(outcome))
}

pub(crate) async fn run_instagram_maintenance(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<InstagramMaintenanceOutcome>> {
    verify_maintenance_secret(&state, &headers)?;

    let outcome = state.instagram.run_maintenance(&state.db, &state.r2).await;
    Ok(Json(outcome))
}

pub(crate) async fn run_all_maintenance(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<MaintenanceRunResponse>> {
    verify_maintenance_secret(&state, &headers)?;

    let frontend_rebuild = state.frontend_rebuild.run_once().await.map_err(|err| {
        error!(error = %err, "Internal frontend rebuild trigger failed");
        ApiError::ServiceUnavailable("No se pudo ejecutar la reconstrucción del frontend.".into())
    })?;

    let instagram = state.instagram.run_maintenance(&state.db, &state.r2).await;

    Ok(Json(MaintenanceRunResponse {
        frontend_rebuild,
        instagram,
    }))
}
