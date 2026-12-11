use crate::{
    error::ApiResult,
    models::voluntariado::{CreateSolicitudVoluntariado, SolicitudVoluntariadoResponse},
    services,
    state::AppState,
};
use axum::{Json, extract::State, http::StatusCode};
use std::sync::Arc;

pub(crate) async fn create_solicitud(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateSolicitudVoluntariado>,
) -> ApiResult<(StatusCode, Json<SolicitudVoluntariadoResponse>)> {
    let response = services::voluntariado::create_solicitud(&state, payload).await?;
    Ok((StatusCode::CREATED, Json(response)))
}
