use crate::{
    auth::jwt, error::ApiError, models::auth::AuthUserData, repositories, state::AppState,
};
use axum::{
    extract::{FromRef, FromRequestParts},
    http::{header::AUTHORIZATION, request::Parts},
};
use std::sync::Arc;

pub(crate) struct AuthUser(pub(crate) AuthUserData);

impl<S> FromRequestParts<S> for AuthUser
where
    Arc<AppState>: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|header| header.to_str().ok())
            .and_then(|header| header.strip_prefix("Bearer "))
            .ok_or(ApiError::Unauthorized)?;

        let state = Arc::<AppState>::from_ref(state);
        let claims = jwt::validate_token(token, &state.jwt_secret)?;
        let user = repositories::user::get_by_id(&state.db, claims.sub)
            .await?
            .ok_or(ApiError::Unauthorized)?;

        if !user.active {
            return Err(ApiError::Forbidden);
        }
        if claims.auth_version != user.auth_version {
            return Err(ApiError::Unauthorized);
        }

        let permissions = repositories::user::get_permissions(&state.db, user.role_id).await?;

        Ok(AuthUser(AuthUserData {
            id: user.id,
            auth_version: user.auth_version,
            username: user.username,
            permissions,
        }))
    }
}
