use crate::error::{ApiError, ApiResult};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use std::{collections::HashSet, path::Path as FilePath};
use tracing::warn;

pub(crate) const MAX_ICON_SIZE: usize = 512 * 1024;
pub(crate) const MAX_METHOD_NAME_LENGTH: usize = 150;
pub(crate) const MAX_METHOD_DESCRIPTION_LENGTH: usize = 2_000;
pub(crate) const MAX_INFORMATION_TITLE_LENGTH: usize = 100;
pub(crate) const MAX_INFORMATION_VALUE_LENGTH: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub(crate) struct MetodoDonacion {
    pub(crate) id: i64,
    pub(crate) nombre: String,
    pub(crate) descripcion: String,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub(crate) struct InformacionDonacion {
    pub(crate) id: i64,
    pub(crate) titulo: String,
    pub(crate) valor: String,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct MetodoDonacionResponse {
    pub(crate) id: i64,
    pub(crate) nombre: String,
    pub(crate) descripcion: String,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) updated_at: DateTime<Utc>,
    pub(crate) informacion: Vec<InformacionDonacion>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CreateMetodoDonacionRequest {
    pub(crate) nombre: String,
    pub(crate) descripcion: String,
    pub(crate) informacion: Vec<CreateInformacionDonacionRequest>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CreateInformacionDonacionRequest {
    pub(crate) titulo: String,
    pub(crate) valor: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PatchMetodoDonacionRequest {
    pub(crate) nombre: Option<String>,
    pub(crate) descripcion: Option<String>,
    pub(crate) informacion: Option<Vec<PatchInformacionDonacionRequest>>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PatchInformacionDonacionRequest {
    pub(crate) id: Option<i64>,
    pub(crate) titulo: String,
    pub(crate) valor: String,
}

#[derive(Default)]
pub(crate) struct MetodoDonacionMultipart {
    pub(crate) nombre: Option<String>,
    pub(crate) descripcion: Option<String>,
    pub(crate) informacion_json: Option<String>,
    pub(crate) icon: Option<Vec<u8>>,
}

pub(crate) fn donation_method_icon_key(method_id: i64) -> String {
    format!("img_metodos_donacion/{method_id}.svg")
}

pub(crate) fn validate_svg_file_metadata(
    file_name: Option<&str>,
    content_type: Option<&str>,
) -> ApiResult<()> {
    let file_name = file_name
        .ok_or_else(|| ApiError::BadRequest("El ícono debe tener un nombre de archivo.".into()))?;

    let extension = FilePath::new(file_name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();

    if !extension.eq_ignore_ascii_case("svg") {
        return Err(ApiError::BadRequest(
            "El ícono debe estar en formato SVG.".into(),
        ));
    }

    if let Some(content_type) = content_type {
        let mime = content_type.split(';').next().unwrap_or_default().trim();

        if !mime.is_empty() && !mime.eq_ignore_ascii_case("image/svg+xml") {
            return Err(ApiError::BadRequest(
                "El tipo de archivo del ícono no es válido.".into(),
            ));
        }
    }

    Ok(())
}

pub(crate) fn sanitize_svg(bytes: &[u8]) -> ApiResult<Vec<u8>> {
    if bytes.is_empty() {
        return Err(ApiError::BadRequest("El archivo SVG está vacío.".into()));
    }

    if bytes.len() > MAX_ICON_SIZE {
        return Err(ApiError::BadRequest(
            "El ícono SVG no puede superar los 512 KB.".into(),
        ));
    }

    let mut input = bytes;
    let mut output = Vec::new();
    let filter = svg_hush::Filter::new();

    filter.filter(&mut input, &mut output).map_err(|err| {
        warn!(error = %err, "Could not sanitize SVG");
        ApiError::BadRequest(
            "El archivo SVG no es válido o contiene contenido no permitido.".into(),
        )
    })?;

    if output.is_empty() {
        return Err(ApiError::BadRequest(
            "El archivo SVG no contiene una imagen válida.".into(),
        ));
    }

    if output.len() > MAX_ICON_SIZE {
        return Err(ApiError::BadRequest(
            "El SVG procesado supera los 512 KB.".into(),
        ));
    }

    Ok(output)
}

pub(crate) fn validate_create_information(
    information: &[CreateInformacionDonacionRequest],
) -> ApiResult<()> {
    let mut titles = HashSet::new();

    for item in information {
        validate_information_item(&item.titulo, &item.valor, &mut titles)?;
    }

    Ok(())
}

pub(crate) fn validate_patch_information(
    information: &[PatchInformacionDonacionRequest],
) -> ApiResult<()> {
    let mut titles = HashSet::new();
    let mut ids = HashSet::new();

    for item in information {
        if let Some(id) = item.id {
            if id <= 0 {
                return Err(ApiError::BadRequest(
                    "Uno de los datos tiene un id inválido.".into(),
                ));
            }

            if !ids.insert(id) {
                return Err(ApiError::BadRequest(
                    "Hay datos repetidos en la petición.".into(),
                ));
            }
        }

        validate_information_item(&item.titulo, &item.valor, &mut titles)?;
    }

    Ok(())
}

fn validate_information_item(
    title: &str,
    value: &str,
    titles: &mut HashSet<String>,
) -> ApiResult<()> {
    let title = title.trim();
    let value = value.trim();

    if title.is_empty() {
        return Err(ApiError::BadRequest(
            "El título de cada dato es requerido.".into(),
        ));
    }

    if value.is_empty() {
        return Err(ApiError::BadRequest(
            "El valor de cada dato es requerido.".into(),
        ));
    }

    if title.chars().count() > MAX_INFORMATION_TITLE_LENGTH {
        return Err(ApiError::BadRequest(format!(
            "El título de un dato no puede superar los {MAX_INFORMATION_TITLE_LENGTH} caracteres."
        )));
    }

    if value.chars().count() > MAX_INFORMATION_VALUE_LENGTH {
        return Err(ApiError::BadRequest(format!(
            "El valor de un dato no puede superar los {MAX_INFORMATION_VALUE_LENGTH} caracteres."
        )));
    }

    let normalized_title = title.to_lowercase();

    if !titles.insert(normalized_title) {
        return Err(ApiError::BadRequest(format!(
            "El dato “{title}” está repetido dentro del método."
        )));
    }

    Ok(())
}
