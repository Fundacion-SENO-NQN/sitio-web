use crate::{
    error::ApiResult,
    models::password_reset::{ForgotPassword, Message, ResetPassword},
    services::password_reset::{self, REQUEST_MESSAGE},
    state::AppState,
};
use axum::{Json, extract::State, http::StatusCode};
use std::sync::Arc;

pub(crate) async fn forgot(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ForgotPassword>,
) -> ApiResult<(StatusCode, Json<Message>)> {
    password_reset::request_recovery(state, request)?;
    Ok((
        StatusCode::ACCEPTED,
        Json(Message {
            message: REQUEST_MESSAGE,
        }),
    ))
}

pub(crate) async fn reset(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ResetPassword>,
) -> ApiResult<Json<Message>> {
    password_reset::complete_reset(state, request).await?;
    Ok(Json(Message {
        message: "Tu contraseña fue actualizada. Iniciá sesión con la nueva contraseña.",
    }))
}
