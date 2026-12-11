use crate::{
    auth::{AuthUser, permissions::ADMIN_USERS},
    error::ApiResult,
    models::role::{CreateRoleRequest, PatchRoleRequest, Role, RoleWithServices},
    services,
    state::AppState,
};
use axum::{
    Json,
    extract::{Path, State},
};
use std::sync::Arc;

pub(crate) async fn get_all_roles(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<Vec<Role>>> {
    admin.require(ADMIN_USERS)?;
    Ok(Json(services::role::list_all(&state).await?))
}

pub(crate) async fn get_all_roles_with_services(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<Vec<RoleWithServices>>> {
    admin.require(ADMIN_USERS)?;
    Ok(Json(services::role::list_all_with_services(&state).await?))
}

pub(crate) async fn get_role_with_service_by_id(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<RoleWithServices>> {
    admin.require(ADMIN_USERS)?;
    Ok(Json(services::role::get_by_id(&state, id).await?))
}

pub(crate) async fn post_role(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateRoleRequest>,
) -> ApiResult<Json<RoleWithServices>> {
    let service_id = admin.require_service(ADMIN_USERS)?;
    let role = services::role::create(&state, admin.id, service_id, request).await?;
    Ok(Json(role))
}

pub(crate) async fn patch_role(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Json(request): Json<PatchRoleRequest>,
) -> ApiResult<Json<RoleWithServices>> {
    let service_id = admin.require_service(ADMIN_USERS)?;
    let role = services::role::update(&state, admin.id, service_id, id, request).await?;
    Ok(Json(role))
}

pub(crate) async fn delete_role(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Role>> {
    let service_id = admin.require_service(ADMIN_USERS)?;
    let deleted = services::role::delete(&state, admin.id, service_id, id).await?;
    Ok(Json(deleted))
}
