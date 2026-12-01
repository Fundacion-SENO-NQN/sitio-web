use crate::{
    AppState,
    auth::auth_user::AuthUser,
    error::api_error::{ApiError, ApiResult},
    models::history::{HistoryEntry, HistoryPageResponse, HistoryQuery, ValidatedHistoryFilter},
    repositories,
};
use axum::{
    Json,
    extract::{Path, Query, State},
};
use std::sync::Arc;

/* ==========================================================
   GET /history
========================================================== */

pub async fn get_history(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Query(query): Query<HistoryQuery>,
) -> ApiResult<Json<HistoryPageResponse>> {
    let filter = ValidatedHistoryFilter::from_query(&query)?;

    let service_ids = match query.service.as_deref().map(str::trim) {
        Some(service_name) if !service_name.is_empty() => {
            vec![user.require_service(service_name)?]
        }
        _ => user.permissions.iter().map(|service| service.id).collect(),
    };

    let page = repositories::history::list_for_services(&state.db, &service_ids, &filter).await?;
    Ok(Json(page))
}

/* ==========================================================
   GET /history/service/{service_name}
========================================================== */

pub async fn get_service_history(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(service_name): Path<String>,
    Query(query): Query<HistoryQuery>,
) -> ApiResult<Json<HistoryPageResponse>> {
    let service_id = user.require_service(service_name.trim())?;
    let filter = ValidatedHistoryFilter::from_query(&query)?;

    let page = repositories::history::list_for_services(&state.db, &[service_id], &filter).await?;
    Ok(Json(page))
}

/* ==========================================================
   GET /history/{id}
========================================================== */

pub async fn get_history_by_id(
    AuthUser(user): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<HistoryEntry>> {
    if id <= 0 {
        return Err(ApiError::BadRequest(
            "El identificador del historial no es válido.".into(),
        ));
    }

    let entry = repositories::history::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;

    user.require(&entry.service_name)?;

    Ok(Json(entry))
}
