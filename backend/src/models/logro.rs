use crate::{
    error::{ApiError, ApiResult},
    models::history::{OrderSnapshotItem, order_snapshot},
    utils::validation::validate_order_entries,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

pub(crate) const MAX_LOGRO_IMAGES: usize = 3;
pub(crate) const MAX_LOGRO_IMAGE_BYTES: usize = 12 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub(crate) struct Logro {
    pub(crate) id: i64,
    pub(crate) orden: i64,
    pub(crate) titulo: String,
    pub(crate) contenido: String,
    pub(crate) image_count: i16,
    pub(crate) created_at: DateTime<Utc>,
}

#[derive(Debug, Default, Deserialize)]
pub(crate) struct UpdateLogro {
    pub(crate) orden: Option<i64>,
    pub(crate) titulo: Option<String>,
    pub(crate) contenido: Option<String>,
    pub(crate) image_count: Option<i16>,
}

impl UpdateLogro {
    pub(crate) fn has_text_changes(&self) -> bool {
        self.titulo.is_some() || self.contenido.is_some()
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct ChangeOrderLogro {
    pub(crate) id: i64,
    pub(crate) orden: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub(crate) struct LogroFav {
    pub(crate) id: i64,
    pub(crate) logro_id: i64,
    pub(crate) created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CreateLogroFav {
    pub(crate) logro_id: i64,
    pub(crate) orden: i64,
}

pub(crate) fn logro_image_key(logro_id: i64, index: usize) -> String {
    if index == 0 {
        format!("img_logros/{logro_id}.avif")
    } else {
        format!("img_logros/{logro_id}_{}.avif", index + 1)
    }
}

pub(crate) fn validate_order_items(items: &[ChangeOrderLogro]) -> ApiResult<()> {
    validate_order_entries(
        items.iter().map(|item| (item.id, item.orden)),
        false,
        "Debe proporcionar al menos un logro.",
        "El id del logro no es válido.",
        "Id de logro duplicado.",
    )
}

pub(crate) fn featured_snapshot(logros: &[Logro]) -> Value {
    let items = logros
        .iter()
        .enumerate()
        .map(|(index, logro)| OrderSnapshotItem {
            id: logro.id,
            label: logro.titulo.clone(),
            orden: index as i64,
        })
        .collect();

    order_snapshot("logros_destacados", items)
}

pub(crate) fn validate_featured_logros(items: &[CreateLogroFav]) -> ApiResult<()> {
    if items.len() > 3 {
        return Err(ApiError::BadRequest(
            "Solo 3 logros destacados son permitidos.".into(),
        ));
    }

    let mut logro_ids = HashSet::new();
    let mut orders = HashSet::new();

    for item in items {
        if !logro_ids.insert(item.logro_id) {
            return Err(ApiError::BadRequest("Logro duplicado.".into()));
        }

        if !orders.insert(item.orden) {
            return Err(ApiError::BadRequest("Orden duplicado.".into()));
        }

        if item.orden < 0 || item.orden > 2 {
            return Err(ApiError::BadRequest(
                "El orden debe de ser entre 0 y 2.".into(),
            ));
        }
    }

    Ok(())
}
