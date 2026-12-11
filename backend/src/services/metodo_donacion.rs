use crate::{
    constants::donation_methods::{MAX_METHOD_DESCRIPTION_LENGTH, MAX_METHOD_NAME_LENGTH},
    error::{ApiError, ApiResult},
    models::{
        history::{HistoryMethod, to_json, to_json_with_flag},
        metodo_donacion::{
            CreateInformacionDonacionRequest, CreateMetodoDonacionRequest, MetodoDonacionMultipart,
            MetodoDonacionResponse, PatchInformacionDonacionRequest, PatchMetodoDonacionRequest,
            donation_method_icon_key, validate_create_information, validate_patch_information,
        },
    },
    repositories,
    state::AppState,
    utils::validation::{clean_optional_text_max, clean_required_text_max},
};
use tracing::{error, warn};

pub(crate) async fn list_all(state: &AppState) -> ApiResult<Vec<MetodoDonacionResponse>> {
    repositories::metodo_donacion::get_all(&state.db).await
}

pub(crate) async fn get_by_id(state: &AppState, id: i64) -> ApiResult<MetodoDonacionResponse> {
    repositories::metodo_donacion::get_by_id(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)
}

pub(crate) async fn create(
    state: &AppState,
    admin_id: i64,
    service_id: i64,
    multipart: MetodoDonacionMultipart,
) -> ApiResult<MetodoDonacionResponse> {
    let nombre = clean_required_text_max(
        multipart.nombre,
        "El nombre del método es requerido.",
        MAX_METHOD_NAME_LENGTH,
    )?;

    let descripcion = clean_required_text_max(
        multipart.descripcion,
        "La descripción del método es requerida.",
        MAX_METHOD_DESCRIPTION_LENGTH,
    )?;

    let informacion_json = multipart
        .informacion_json
        .ok_or_else(|| ApiError::BadRequest("La información del método es requerida.".into()))?;

    let informacion: Vec<CreateInformacionDonacionRequest> =
        serde_json::from_str(&informacion_json).map_err(|err| {
            warn!(error = %err, "Invalid donation method information JSON");
            ApiError::BadRequest("La información del método no es válida.".into())
        })?;

    validate_create_information(&informacion)?;

    let icon = multipart
        .icon
        .ok_or_else(|| ApiError::BadRequest("El ícono SVG del método es requerido.".into()))?;

    let request = CreateMetodoDonacionRequest {
        nombre,
        descripcion,
        informacion,
    };

    let metodo = repositories::metodo_donacion::create(&state.db, request).await?;
    let icon_key = donation_method_icon_key(metodo.id);

    if let Err(err) = state.r2.upload_svg(&icon_key, icon).await {
        error!(method_id = metodo.id, error = %err, "Could not upload donation method icon to R2");

        if let Err(rollback_err) = repositories::metodo_donacion::delete(&state.db, metodo.id).await
        {
            error!(
                method_id = metodo.id,
                error = ?rollback_err,
                "Could not roll back donation method after R2 upload failure"
            );
        }

        return Err(ApiError::InternalServerError);
    }

    repositories::history::record(
        &state.db,
        admin_id,
        service_id,
        HistoryMethod::Post,
        None,
        to_json(&metodo),
    )
    .await;

    Ok(metodo)
}

pub(crate) async fn update(
    state: &AppState,
    admin_id: i64,
    service_id: i64,
    id: i64,
    before_metodo: MetodoDonacionResponse,
    multipart: MetodoDonacionMultipart,
) -> ApiResult<MetodoDonacionResponse> {
    let nombre = clean_optional_text_max(
        multipart.nombre,
        "El nombre no puede estar vacío.",
        MAX_METHOD_NAME_LENGTH,
    )?;

    let descripcion = clean_optional_text_max(
        multipart.descripcion,
        "La descripción no puede estar vacía.",
        MAX_METHOD_DESCRIPTION_LENGTH,
    )?;

    let informacion = match multipart.informacion_json {
        Some(information_json) => {
            let parsed: Vec<PatchInformacionDonacionRequest> =
                serde_json::from_str(&information_json).map_err(|err| {
                    warn!(error = %err, "Invalid donation method patch information");
                    ApiError::BadRequest("La información del método no es válida.".into())
                })?;
            validate_patch_information(&parsed)?;
            Some(parsed)
        }
        None => None,
    };

    let icon = multipart.icon;
    if nombre.is_none() && descripcion.is_none() && informacion.is_none() && icon.is_none() {
        return Err(ApiError::BadRequest("No se enviaron cambios.".into()));
    }

    let icon_updated = icon.is_some();

    let metodo = repositories::metodo_donacion::update(
        &state.db,
        id,
        PatchMetodoDonacionRequest {
            nombre,
            descripcion,
            informacion,
        },
    )
    .await?;

    if let Some(icon) = icon {
        let icon_key = donation_method_icon_key(metodo.id);
        state.r2.upload_svg(&icon_key, icon).await.map_err(|err| {
            error!(method_id = metodo.id, error = %err, "Could not replace donation method icon");
            ApiError::InternalServerError
        })?;
    }

    repositories::history::record(
        &state.db,
        admin_id,
        service_id,
        HistoryMethod::Patch,
        to_json(&before_metodo),
        to_json_with_flag(&metodo, "icono_actualizado", icon_updated),
    )
    .await;

    Ok(metodo)
}

pub(crate) async fn delete(
    state: &AppState,
    admin_id: i64,
    service_id: i64,
    id: i64,
) -> ApiResult<MetodoDonacionResponse> {
    let metodo = repositories::metodo_donacion::delete(&state.db, id).await?;
    let icon_key = donation_method_icon_key(metodo.id);

    if let Err(err) = state.r2.delete_object(&icon_key).await {
        error!(method_id = metodo.id, error = %err, "Could not delete R2 icon for donation method");
    }

    repositories::history::record(
        &state.db,
        admin_id,
        service_id,
        HistoryMethod::Delete,
        to_json(&metodo),
        None,
    )
    .await;

    Ok(metodo)
}
