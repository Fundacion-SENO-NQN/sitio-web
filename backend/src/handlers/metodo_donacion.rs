use crate::{
    auth::{AuthUser, permissions::ADMIN_METODO_PAGO_DONACION},
    constants::media::MAX_ICON_SIZE,
    error::ApiResult,
    handlers::multipart::{MediaRule, MultipartForm},
    models::metodo_donacion::{MetodoDonacionMultipart, MetodoDonacionResponse},
    services,
    state::AppState,
};
use axum::{
    Json,
    extract::{Multipart, Path, State},
    http::StatusCode,
};
use std::sync::Arc;

pub(crate) async fn get_all_metodos_donacion(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<Vec<MetodoDonacionResponse>>> {
    Ok(Json(services::metodo_donacion::list_all(&state).await?))
}

pub(crate) async fn get_metodo_donacion(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<MetodoDonacionResponse>> {
    Ok(Json(
        services::metodo_donacion::get_by_id(&state, id).await?,
    ))
}

pub(crate) async fn create_metodo_donacion(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    multipart: Multipart,
) -> ApiResult<(StatusCode, Json<MetodoDonacionResponse>)> {
    let service_id = admin.require_service(ADMIN_METODO_PAGO_DONACION)?;
    let multipart = parse_multipart(multipart).await?;
    let metodo = services::metodo_donacion::create(&state, admin.id, service_id, multipart).await?;
    Ok((StatusCode::CREATED, Json(metodo)))
}

pub(crate) async fn patch_metodo_donacion(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    multipart: Multipart,
) -> ApiResult<Json<MetodoDonacionResponse>> {
    let service_id = admin.require_service(ADMIN_METODO_PAGO_DONACION)?;
    // Confirm existence before processing optional icon replacement.
    let before_metodo = services::metodo_donacion::get_by_id(&state, id).await?;
    let multipart = parse_multipart(multipart).await?;
    let metodo = services::metodo_donacion::update(
        &state,
        admin.id,
        service_id,
        id,
        before_metodo,
        multipart,
    )
    .await?;
    Ok(Json(metodo))
}

pub(crate) async fn delete_metodo_donacion(
    AuthUser(admin): AuthUser,
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<MetodoDonacionResponse>> {
    let service_id = admin.require_service(ADMIN_METODO_PAGO_DONACION)?;
    let metodo = services::metodo_donacion::delete(&state, admin.id, service_id, id).await?;
    Ok(Json(metodo))
}

async fn parse_multipart(multipart: Multipart) -> ApiResult<MetodoDonacionMultipart> {
    let media = MediaRule::Svg {
        fields: &["icon", "icono"],
        max_size: MAX_ICON_SIZE,
    };
    let form = MultipartForm::parse(multipart, &["descripcion", "informacion"], media).await?;

    Ok(MetodoDonacionMultipart {
        nombre: form.raw_text("nombre"),
        descripcion: form.raw_text("descripcion"),
        informacion_json: form.raw_text("informacion"),
        icon: form.svg,
    })
}
