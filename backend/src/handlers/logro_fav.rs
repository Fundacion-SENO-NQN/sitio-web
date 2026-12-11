use crate::{
    auth::{AuthUser, permissions::ADMIN_LOGROS},
    error::ApiResult,
    models::logro::{CreateLogroFav, Logro, LogroFav},
    services,
    state::AppState,
};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use std::sync::Arc;

pub(crate) async fn get_all_logros_fav(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<Vec<Logro>>> {
    Ok(Json(services::logro::list_featured(&state).await?))
}

pub(crate) async fn get_by_id_logros_fav(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Logro>> {
    Ok(Json(services::logro::get_featured_by_id(&state, id).await?))
}

pub(crate) async fn create_logro_fav(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateLogroFav>,
) -> ApiResult<(StatusCode, Json<LogroFav>)> {
    let service_id = user.require_service(ADMIN_LOGROS)?;
    let fav = services::logro::create_featured(&state, user.id, service_id, request).await?;
    Ok((StatusCode::CREATED, Json(fav)))
}

pub(crate) async fn delete_logro_fav(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<LogroFav>> {
    let service_id = user.require_service(ADMIN_LOGROS)?;
    let fav = services::logro::delete_featured(&state, user.id, service_id, id).await?;
    Ok(Json(fav))
}

pub(crate) async fn replace_logros_fav(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Json(request): Json<Vec<CreateLogroFav>>,
) -> ApiResult<StatusCode> {
    let service_id = user.require_service(ADMIN_LOGROS)?;
    services::logro::replace_featured(&state, user.id, service_id, request).await?;
    Ok(StatusCode::NO_CONTENT)
}
