use crate::{
    AppState, auth,
    error::api_error::ApiError,
    models::user::{LoginRequest, LoginResponse},
};
use axum::{Json, extract::State};
use std::{sync::Arc, time::Duration};

const LOGIN_HASH_WAIT_TIMEOUT: Duration = Duration::from_secs(10);

pub async fn login(
    State(state): State<Arc<AppState>>,
    Json(request): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, ApiError> {
    let user = crate::repositories::user::get_by_username(&state.db, &request.username).await?;
    let user = match user {
        Some(user) => user,
        None => return Err(ApiError::Unauthorized),
    };
    if !user.active {
        return Err(ApiError::Forbidden);
    }
    let permit = state
        .password_reset
        .acquire_hash_slot(LOGIN_HASH_WAIT_TIMEOUT)
        .await
        .ok_or_else(|| {
            ApiError::ServiceUnavailable(
                "Hay varias solicitudes de autenticación en curso. Volvé a intentar en un momento."
                    .into(),
            )
        })?;
    let password = request.password;
    let stored_hash = user.password_hash.clone();
    let valid = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        auth::password::verify_password(&password, &stored_hash)
    })
    .await
    .map_err(|_| ApiError::InternalServerError)?;

    if !valid {
        return Err(ApiError::Unauthorized);
    }
    let token = auth::jwt::generate_token(user.id, user.auth_version, &state.jwt_secret)
        .map_err(|_| ApiError::InternalServerError)?;
    Ok(Json(LoginResponse {
        token,
        username: user.username,
        name: user.name,
        last_name: user.last_name,
        role_name: user.role_name,
        email: user.email,
    }))
}
