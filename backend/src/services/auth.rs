use crate::{
    auth::{jwt, password},
    error::{ApiError, ApiResult},
    models::user::{LoginRequest, LoginResponse},
    repositories,
    state::AppState,
};
use std::time::Duration;

const LOGIN_HASH_WAIT_TIMEOUT: Duration = Duration::from_secs(10);

pub(crate) async fn login(state: &AppState, request: LoginRequest) -> ApiResult<LoginResponse> {
    let user = repositories::user::get_by_username(&state.db, &request.username)
        .await?
        .ok_or(ApiError::Unauthorized)?;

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

    let valid =
        password::verify_password_with_permit(permit, request.password, user.password_hash.clone())
            .await?;

    if !valid {
        return Err(ApiError::Unauthorized);
    }

    let token = jwt::generate_token(user.id, user.auth_version, &state.jwt_secret)
        .map_err(|_| ApiError::InternalServerError)?;

    Ok(LoginResponse {
        token,
        username: user.username,
        name: user.name,
        last_name: user.last_name,
        role_name: user.role_name,
        email: user.email,
    })
}
