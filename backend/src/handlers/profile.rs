use crate::{
    auth::AuthUser,
    error::ApiResult,
    models::{
        profile::{ProfileUpdated, UpdatePassword, UpdateProfile},
        service::Service,
        user::UserResponse,
    },
    services,
    state::AppState,
};
use axum::{Json, extract::State, http::StatusCode};
use std::sync::Arc;

pub(crate) async fn get(
    AuthUser(session): AuthUser,
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<UserResponse>> {
    Ok(Json(
        services::profile::get_profile(&state, &session).await?,
    ))
}

pub(crate) async fn permissions(AuthUser(session): AuthUser) -> Json<Vec<Service>> {
    Json(session.permissions)
}

pub(crate) async fn get_settings(
    AuthUser(session): AuthUser,
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        services::profile::get_settings(&state, &session).await?,
    ))
}

pub(crate) async fn update_settings(
    AuthUser(session): AuthUser,
    State(state): State<Arc<AppState>>,
    Json(request): Json<serde_json::Value>,
) -> ApiResult<Json<serde_json::Value>> {
    let updated = services::profile::update_settings(&state, &session, request).await?;
    Ok(Json(updated))
}

pub(crate) async fn update(
    AuthUser(session): AuthUser,
    State(state): State<Arc<AppState>>,
    Json(request): Json<UpdateProfile>,
) -> ApiResult<Json<ProfileUpdated>> {
    let updated = services::profile::update_profile(&state, &session, request).await?;
    Ok(Json(updated))
}

pub(crate) async fn change_password(
    AuthUser(session): AuthUser,
    State(state): State<Arc<AppState>>,
    Json(request): Json<UpdatePassword>,
) -> ApiResult<StatusCode> {
    services::profile::change_password(state, &session, request).await?;
    Ok(StatusCode::NO_CONTENT)
}
