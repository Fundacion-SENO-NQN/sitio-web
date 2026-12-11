use crate::{
    auth::{AuthUser, permissions::ADMIN_USERS},
    error::ApiResult,
    models::{
        service::Service,
        user::{ChangePasswordRequest, CreateUserRequest, PatchUserRequest, UserResponse},
    },
    services,
    state::AppState,
};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use std::sync::Arc;

pub(crate) async fn get_all_users(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<Vec<UserResponse>>> {
    admin.require(ADMIN_USERS)?;
    Ok(Json(services::user::list_all(&state).await?))
}

pub(crate) async fn create_user(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateUserRequest>,
) -> ApiResult<(StatusCode, Json<UserResponse>)> {
    let service_id = admin.require_service(ADMIN_USERS)?;
    let user = services::user::create(&state, admin.id, service_id, request).await?;
    Ok((StatusCode::CREATED, Json(user)))
}

pub(crate) async fn get_user_by_id(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<UserResponse>> {
    admin.require(ADMIN_USERS)?;
    Ok(Json(services::user::get_by_id(&state, id).await?))
}

pub(crate) async fn get_user_by_username(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(username): Path<String>,
) -> ApiResult<Json<UserResponse>> {
    admin.require(ADMIN_USERS)?;
    Ok(Json(
        services::user::get_by_username(&state, &username).await?,
    ))
}

pub(crate) async fn get_user_permissions(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Vec<Service>>> {
    admin.require(ADMIN_USERS)?;
    Ok(Json(
        services::user::get_permissions_by_id(&state, id).await?,
    ))
}

pub(crate) async fn get_user_permissions_by_username(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(username): Path<String>,
) -> ApiResult<Json<Vec<Service>>> {
    admin.require(ADMIN_USERS)?;
    Ok(Json(
        services::user::get_permissions_by_username(&state, &username).await?,
    ))
}

pub(crate) async fn patch_user_active(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Json(active): Json<bool>,
) -> ApiResult<(StatusCode, Json<UserResponse>)> {
    let service_id = admin.require_service(ADMIN_USERS)?;
    let updated = services::user::set_active(&state, admin.id, service_id, id, active).await?;
    Ok((StatusCode::OK, Json(updated)))
}

pub(crate) async fn patch_user_password(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Json(payload): Json<ChangePasswordRequest>,
) -> ApiResult<(StatusCode, Json<UserResponse>)> {
    let service_id = admin.require_service(ADMIN_USERS)?;
    let user = services::user::change_password(&state, &admin, service_id, id, payload).await?;
    Ok((StatusCode::OK, Json(user)))
}

pub(crate) async fn patch_user(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Json(user_update): Json<PatchUserRequest>,
) -> ApiResult<Json<UserResponse>> {
    let service_id = admin.require_service(ADMIN_USERS)?;
    let updated = services::user::update(&state, admin.id, service_id, id, user_update).await?;
    Ok(Json(updated))
}

pub(crate) async fn delete_user(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<UserResponse>> {
    let service_id = admin.require_service(ADMIN_USERS)?;
    let user = services::user::delete(&state, admin.id, service_id, id).await?;
    Ok(Json(user))
}
