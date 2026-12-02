use crate::{
    AppState,
    auth::{self, auth_user::AuthUser, password::validate_password, services::ADMIN_USERS},
    error::api_error::{ApiError, ApiResult},
    models::{
        history::{HistoryMethod, to_tagged_json},
        role::{CreateRoleRequest, PatchRoleRequest, Role, RoleWithServices},
        service::Service,
        user::{ChangePasswordRequest, CreateUserRequest, PatchUserRequest, UserResponse},
    },
    repositories::{self, user::delete},
};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};

const USER_HASH_WAIT_TIMEOUT: Duration = Duration::from_secs(10);

fn role_snapshot(role: &RoleWithServices) -> Value {
    json!({
        "_recurso": "rol",
        "id": role.id,
        "name": role.name,
        "services": role
            .services
            .iter()
            .map(|service| {
                json!({
                    "id": service.id,
                    "name": service.name,
                    "titulo": service.titulo,
                })
            })
            .collect::<Vec<_>>(),
    })
}

pub async fn get_all_users(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<Vec<UserResponse>>> {
    admin.require(ADMIN_USERS)?;
    let users = repositories::user::get_all(&state.db)
        .await?
        .into_iter()
        .map(UserResponse::from)
        .collect();
    Ok(Json(users))
}

pub async fn create_user(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateUserRequest>,
) -> ApiResult<(StatusCode, Json<UserResponse>)> {
    let service_id = admin.require_service(ADMIN_USERS)?;

    validate_password(&request.password)?;

    let permit = state
        .password_reset
        .acquire_hash_slot(USER_HASH_WAIT_TIMEOUT)
        .await
        .ok_or_else(|| {
            ApiError::ServiceUnavailable(
                "Hay varias operaciones de contraseña en curso. Volvé a intentar en un momento."
                    .into(),
            )
        })?;
    let raw_password = request.password;
    let password_hash = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        auth::password::hash_password(&raw_password)
    })
    .await
    .map_err(|_| ApiError::InternalServerError)??;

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
        admin.id,
        service_id,
        HistoryMethod::Post,
        None,
        to_tagged_json("usuario", &user),
    )
    .await;

    Ok((StatusCode::CREATED, Json(user)))
}

pub async fn get_user_by_id(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> ApiResult<Json<UserResponse>> {
    admin.require(ADMIN_USERS)?;

    let user = repositories::user::get_by_id(&state.db, id)
        .await?
        .ok_or(crate::error::api_error::ApiError::NotFound)?;

    Ok(Json(user.into()))
}

pub async fn get_user_by_username(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    axum::extract::Path(username): axum::extract::Path<String>,
) -> ApiResult<Json<UserResponse>> {
    admin.require(ADMIN_USERS)?;

    let user = repositories::user::get_by_username(&state.db, &username)
        .await?
        .ok_or(crate::error::api_error::ApiError::NotFound)?;

    Ok(Json(user.into()))
}

pub async fn get_user_permissions(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> ApiResult<Json<Vec<Service>>> {
    admin.require(ADMIN_USERS)?;

    let user = repositories::user::get_by_id(&state.db, id)
        .await?
        .ok_or(crate::error::api_error::ApiError::NotFound)?;

    let permissions = repositories::user::get_permissions(&state.db, user.role_id).await?;

    Ok(Json(permissions))
}

pub async fn get_user_permissions_by_username(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    axum::extract::Path(username): axum::extract::Path<String>,
) -> ApiResult<Json<Vec<Service>>> {
    admin.require(ADMIN_USERS)?;

    let user = repositories::user::get_by_username(&state.db, &username)
        .await?
        .ok_or(crate::error::api_error::ApiError::NotFound)?;
    let permissions = repositories::user::get_permissions(&state.db, user.role_id).await?;
    Ok(Json(permissions))
}

pub async fn patch_user_active(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    axum::extract::Path(id): axum::extract::Path<i64>,
    Json(active): Json<bool>,
) -> ApiResult<(StatusCode, Json<UserResponse>)> {
    let service_id = admin.require_service(ADMIN_USERS)?;

    if admin.id == id {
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
        admin.id,
        service_id,
        HistoryMethod::Patch,
        to_tagged_json("usuario", &before_user),
        to_tagged_json("usuario", &updated_user),
    )
    .await;

    Ok((StatusCode::OK, Json(updated_user)))
}

pub async fn patch_user_password(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Json(payload): Json<ChangePasswordRequest>,
) -> ApiResult<(StatusCode, Json<UserResponse>)> {
    let service_id = admin.require_service(ADMIN_USERS)?;

    let user = repositories::user::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;

    /*
     * El usuario autenticado solamente puede cambiar
     * su propia contraseña.
     */
    if user.username != admin.username {
        return Err(ApiError::Unauthorized);
    }

    if !user.active {
        return Err(ApiError::BadRequest(
            "No se puede cambiar la contraseña de un usuario desactivado.".into(),
        ));
    }

    let new_password = payload.password;

    validate_password(&new_password)?;

    /*
     * Evita guardar nuevamente la contraseña actual y ejecuta Argon2
     * fuera del executor async con concurrencia acotada.
     */
    let permit = state
        .password_reset
        .acquire_hash_slot(USER_HASH_WAIT_TIMEOUT)
        .await
        .ok_or_else(|| {
            ApiError::ServiceUnavailable(
                "Hay varias operaciones de contraseña en curso. Volvé a intentar en un momento."
                    .into(),
            )
        })?;
    let current_hash = user.password_hash.clone();
    let new_password_hash = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        if auth::password::verify_password(&new_password, &current_hash) {
            return Err(ApiError::BadRequest(
                "La nueva contraseña debe ser diferente a la actual.".into(),
            ));
        }
        Ok(auth::password::hash_password(&new_password)?)
    })
    .await
    .map_err(|_| ApiError::InternalServerError)??;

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

    Ok((StatusCode::OK, Json(user.into())))
}

pub async fn patch_user(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    axum::extract::Path(id): axum::extract::Path<i64>,
    Json(user_update): Json<PatchUserRequest>,
) -> ApiResult<Json<UserResponse>> {
    let service_id = admin.require_service(ADMIN_USERS)?;

    let before_user: UserResponse = repositories::user::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?
        .into();

    let updated_user = repositories::user::update(&state.db, id, user_update).await?;

    repositories::history::record(
        &state.db,
        admin.id,
        service_id,
        HistoryMethod::Patch,
        to_tagged_json("usuario", &before_user),
        to_tagged_json("usuario", &updated_user),
    )
    .await;

    Ok(Json(updated_user))
}

pub async fn get_all_roles(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<Vec<Role>>> {
    admin.require(ADMIN_USERS)?;
    let roles = repositories::role::get_all(&state.db)
        .await?
        .into_iter()
        .map(Role::from)
        .collect();
    Ok(Json(roles))
}

pub async fn get_role_with_service_by_id(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> ApiResult<Json<RoleWithServices>> {
    admin.require(ADMIN_USERS)?;

    let role = repositories::role::get_by_id(&state.db, id)
        .await?
        .ok_or(crate::error::api_error::ApiError::NotFound)?;

    Ok(Json(role.into()))
}

pub async fn post_role(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateRoleRequest>,
) -> ApiResult<Json<RoleWithServices>> {
    let service_id = admin.require_service(ADMIN_USERS)?;

    let role = repositories::role::create(&state.db, request).await?;

    repositories::history::record(
        &state.db,
        admin.id,
        service_id,
        HistoryMethod::Post,
        None,
        Some(role_snapshot(&role)),
    )
    .await;

    Ok(Json(role))
}

pub async fn delete_user(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<UserResponse>> {
    let service_id = admin.require_service(ADMIN_USERS)?;

    let user = delete(&state.db, id).await?;

    repositories::history::record(
        &state.db,
        admin.id,
        service_id,
        HistoryMethod::Delete,
        to_tagged_json("usuario", &user),
        None,
    )
    .await;

    Ok(Json(user))
}

pub async fn get_all_roles_with_services(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<Vec<RoleWithServices>>> {
    admin.require(ADMIN_USERS)?;

    let roles = repositories::role::get_all_with_services(&state.db).await?;

    Ok(Json(roles))
}

pub async fn patch_role(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Json(request): Json<PatchRoleRequest>,
) -> ApiResult<Json<RoleWithServices>> {
    let service_id = admin.require_service(ADMIN_USERS)?;

    let before_role = repositories::role::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;

    let role = repositories::role::update(&state.db, id, request).await?;

    repositories::history::record(
        &state.db,
        admin.id,
        service_id,
        HistoryMethod::Patch,
        Some(role_snapshot(&before_role)),
        Some(role_snapshot(&role)),
    )
    .await;

    Ok(Json(role))
}

pub async fn delete_role(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Role>> {
    let service_id = admin.require_service(ADMIN_USERS)?;

    let before_role = repositories::role::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;

    let deleted_role = repositories::role::delete(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;

    repositories::history::record(
        &state.db,
        admin.id,
        service_id,
        HistoryMethod::Delete,
        Some(role_snapshot(&before_role)),
        None,
    )
    .await;

    Ok(Json(deleted_role))
}
