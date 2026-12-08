use crate::{
    auth::{AuthUser, permissions::UPLOAD_IMG_DONATION},
    error::ApiResult,
    models::instagram::{InstagramCallback, InstagramConnectUrl, InstagramStatus},
    services,
    state::AppState,
};
use axum::{
    Json,
    extract::{Query, State},
    http::StatusCode,
    response::Redirect,
};
use std::sync::Arc;

pub(crate) async fn status(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<InstagramStatus>> {
    user.require(UPLOAD_IMG_DONATION)?;
    Ok(Json(services::instagram::get_status(&state).await))
}

pub(crate) async fn connect(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<InstagramConnectUrl>> {
    user.require(UPLOAD_IMG_DONATION)?;
    Ok(Json(
        services::instagram::start_connect(&state, user.id).await?,
    ))
}

pub(crate) async fn callback(
    State(state): State<Arc<AppState>>,
    Query(params): Query<InstagramCallback>,
) -> Redirect {
    let redirect_uri = services::instagram::handle_callback(&state, params).await;
    Redirect::to(&redirect_uri)
}

pub(crate) async fn disconnect(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
) -> ApiResult<StatusCode> {
    let service_id = user.require_service(UPLOAD_IMG_DONATION)?;
    services::instagram::disconnect(&state, user.id, service_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
