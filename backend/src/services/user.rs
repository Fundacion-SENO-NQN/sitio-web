use crate::{
    auth::password,
    error::{ApiError, ApiResult},
    models::{
        auth::AuthUserData,
        history::{HistoryMethod, to_tagged_json},
        service::Service,
        user::{ChangePasswordRequest, CreateUserRequest, PatchUserRequest, UserResponse},
    },
    repositories,
    state::AppState,
};
use serde_json::json;
use std::time::Duration;

const USER_HASH_WAIT_TIMEOUT: Duration = Duration::from_secs(10);

pub(crate) async fn list_all(state: &AppState) -> ApiResult<Vec<UserResponse>> {
    let users = repositories::user::get_all(&state.db)
        .await?
        .into_iter()
        .map(UserResponse::from)
        .collect();
    Ok(users)
}

pub(crate) async fn get_by_id(state: &AppState, id: i64) -> ApiResult<UserResponse> {
    let user = repositories::user::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok(user.into())
}

pub(crate) async fn get_by_username(state: &AppState, username: &str) -> ApiResult<UserResponse> {
    let user = repositories::user::get_by_username(&state.db, username)
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok(user.into())
}

pub(crate) async fn get_permissions_by_id(state: &AppState, id: i64) -> ApiResult<Vec<Service>> {
    let user = repositories::user::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok(repositories::user::get_permissions(&state.db, user.role_id).await?)
}

pub(crate) async fn get_permissions_by_username(
    state: &AppState,
    username: &str,
) -> ApiResult<Vec<Service>> {
    let user = repositories::user::get_by_username(&state.db, username)
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok(repositories::user::get_permissions(&state.db, user.role_id).await?)
}

pub(crate) async fn create(
    state: &AppState,
    admin_id: i64,
    service_id: i64,
    request: CreateUserRequest,
) -> ApiResult<UserResponse> {
    password::validate_password(&request.password)?;

    let permit = acquire_user_hash_slot(state).await?;
    let password_hash = password::hash_password_with_permit(permit, request.password).await?;

    let user = repositories::user::create(
        &state.db,
        request.username,
        password_hash,
        request.email,
        request.name,
        request.last_name,
        request.role_id,
    )
    .await?;

    repositories::history::record(
        &state.db,
        admin_id,
        service_id,
        HistoryMethod::Post,
        None,
        to_tagged_json("usuario", &user),
    )
    .await;

    Ok(user)
}

pub(crate) async fn set_active(
    state: &AppState,
    admin_id: i64,
    service_id: i64,
    id: i64,
    active: bool,
) -> ApiResult<UserResponse> {
    if admin_id == id {
        return Err(ApiError::BadRequest(
            "No se puede cambiar su propio estado".into(),
        ));
    }

    let before_user: UserResponse = repositories::user::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?
        .into();

    let updated_user = repositories::user::set_active(&state.db, id, active).await?;

    repositories::history::record(
        &state.db,
        admin_id,
        service_id,
        HistoryMethod::Patch,
        to_tagged_json("usuario", &before_user),
        to_tagged_json("usuario", &updated_user),
    )
    .await;

    Ok(updated_user)
}

pub(crate) async fn change_password(
    state: &AppState,
    admin: &AuthUserData,
    service_id: i64,
    id: i64,
    payload: ChangePasswordRequest,
) -> ApiResult<UserResponse> {
    let user = repositories::user::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;

    // El usuario autenticado solamente puede cambiar su propia contraseña.
    if user.username != admin.username {
        return Err(ApiError::Unauthorized);
    }

    if !user.active {
        return Err(ApiError::BadRequest(
            "No se puede cambiar la contraseña de un usuario desactivado.".into(),
        ));
    }

    let new_password = payload.password;
    password::validate_password(&new_password)?;

    let permit = acquire_user_hash_slot(state).await?;
    let current_hash = user.password_hash.clone();
    let new_password_hash = password::run_with_permit(permit, move || {
        if password::verify_password(&new_password, &current_hash) {
            return Err(ApiError::BadRequest(
                "La nueva contraseña debe ser diferente a la actual.".into(),
            ));
        }
        Ok(password::hash_password(&new_password)?)
    })
    .await?;

    repositories::user::change_password(&state.db, id, new_password_hash).await?;

    repositories::history::record(
        &state.db,
        admin.id,
        service_id,
        HistoryMethod::Patch,
        Some(json!({
            "_recurso": "usuario_contrasena",
            "id": user.id,
            "username": user.username,
            "contrasena_actualizada": false,
        })),
        Some(json!({
            "_recurso": "usuario_contrasena",
            "id": user.id,
            "username": user.username,
            "contrasena_actualizada": true,
        })),
    )
    .await;

    Ok(user.into())
}

pub(crate) async fn update(
    state: &AppState,
    admin_id: i64,
    service_id: i64,
    id: i64,
    user_update: PatchUserRequest,
) -> ApiResult<UserResponse> {
    let before_user: UserResponse = repositories::user::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?
        .into();

    let updated_user = repositories::user::update(&state.db, id, user_update).await?;

    repositories::history::record(
        &state.db,
        admin_id,
        service_id,
        HistoryMethod::Patch,
        to_tagged_json("usuario", &before_user),
        to_tagged_json("usuario", &updated_user),
    )
    .await;

    Ok(updated_user)
}

pub(crate) async fn delete(
    state: &AppState,
    admin_id: i64,
    service_id: i64,
    id: i64,
) -> ApiResult<UserResponse> {
    let user = repositories::user::delete(&state.db, id).await?;

    repositories::history::record(
        &state.db,
        admin_id,
        service_id,
        HistoryMethod::Delete,
        to_tagged_json("usuario", &user),
        None,
    )
    .await;

    Ok(user)
}

async fn acquire_user_hash_slot(state: &AppState) -> ApiResult<tokio::sync::OwnedSemaphorePermit> {
    state
        .password_reset
        .acquire_hash_slot(USER_HASH_WAIT_TIMEOUT)
        .await
        .ok_or_else(|| {
            ApiError::ServiceUnavailable(
                "Hay varias operaciones de contraseña en curso. Volvé a intentar en un momento."
                    .into(),
            )
        })
}
