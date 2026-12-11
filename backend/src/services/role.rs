use crate::{
    error::{ApiError, ApiResult},
    models::{
        history::HistoryMethod,
        role::{CreateRoleRequest, PatchRoleRequest, Role, RoleWithServices, role_snapshot},
    },
    repositories,
    state::AppState,
};

pub(crate) async fn list_all(state: &AppState) -> ApiResult<Vec<Role>> {
    Ok(repositories::role::get_all(&state.db).await?)
}

pub(crate) async fn list_all_with_services(state: &AppState) -> ApiResult<Vec<RoleWithServices>> {
    Ok(repositories::role::get_all_with_services(&state.db).await?)
}

pub(crate) async fn get_by_id(state: &AppState, id: i64) -> ApiResult<RoleWithServices> {
    repositories::role::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)
}

pub(crate) async fn create(
    state: &AppState,
    admin_id: i64,
    service_id: i64,
    request: CreateRoleRequest,
) -> ApiResult<RoleWithServices> {
    let role = repositories::role::create(&state.db, request).await?;

    repositories::history::record(
        &state.db,
        admin_id,
        service_id,
        HistoryMethod::Post,
        None,
        Some(role_snapshot(&role)),
    )
    .await;

    Ok(role)
}

pub(crate) async fn update(
    state: &AppState,
    admin_id: i64,
    service_id: i64,
    id: i64,
    request: PatchRoleRequest,
) -> ApiResult<RoleWithServices> {
    let before_role = repositories::role::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;

    let role = repositories::role::update(&state.db, id, request).await?;

    repositories::history::record(
        &state.db,
        admin_id,
        service_id,
        HistoryMethod::Patch,
        Some(role_snapshot(&before_role)),
        Some(role_snapshot(&role)),
    )
    .await;

    Ok(role)
}

pub(crate) async fn delete(
    state: &AppState,
    admin_id: i64,
    service_id: i64,
    id: i64,
) -> ApiResult<Role> {
    let before_role = repositories::role::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;

    let deleted_role = repositories::role::delete(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;

    repositories::history::record(
        &state.db,
        admin_id,
        service_id,
        HistoryMethod::Delete,
        Some(role_snapshot(&before_role)),
        None,
    )
    .await;

    Ok(deleted_role)
}
