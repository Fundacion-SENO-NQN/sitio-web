use crate::{
    auth::{AuthUser, permissions::ADMIN_METODO_PAGO_DONACION},
    error::{ApiError, ApiResult},
    infra::multipart::{read_field_bytes_limited, read_long_text, read_short_text},
    models::metodo_donacion::{
        MAX_ICON_SIZE, MetodoDonacionMultipart, MetodoDonacionResponse, sanitize_svg,
        validate_svg_file_metadata,
    },
    services,
    state::AppState,
};
use axum::{
    Json,
    extract::{Multipart, Path, State},
    http::StatusCode,
};
use std::sync::Arc;
use tracing::warn;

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

async fn parse_multipart(mut multipart: Multipart) -> ApiResult<MetodoDonacionMultipart> {
    let mut result = MetodoDonacionMultipart::default();

    while let Some(mut field) = multipart.next_field().await.map_err(|err| {
        warn!(error = %err, "Invalid donation method multipart body");
        ApiError::BadRequest("Cuerpo multiparte no válido.".into())
    })? {
        match field.name() {
            Some("nombre") => {
                result.nombre = Some(read_short_text(&mut field, "Nombre inválido.").await?);
            }
            Some("descripcion") => {
                result.descripcion =
                    Some(read_long_text(&mut field, "Descripción inválida.").await?);
            }
            Some("informacion") => {
                result.informacion_json =
                    Some(read_long_text(&mut field, "Información inválida.").await?);
            }
            Some("icon") | Some("icono") => {
                validate_svg_file_metadata(field.file_name(), field.content_type())?;
                let bytes = read_field_bytes_limited(
                    &mut field,
                    MAX_ICON_SIZE,
                    "No se pudo leer el ícono SVG.",
                    "El archivo SVG está vacío.",
                    "El ícono SVG no puede superar los 512 KB.",
                )
                .await?;
                result.icon = Some(sanitize_svg(&bytes)?);
            }
            _ => {}
        }
    }

    Ok(result)
}
