use crate::{error::ApiResult, utils::validation::validate_order_entries};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub(crate) const MAX_MEMBER_IMAGE_BYTES: usize = 12 * 1024 * 1024;

#[derive(Serialize, Clone, Deserialize, Debug, sqlx::FromRow)]
pub(crate) struct Equipo {
    pub(crate) id: i64,
    pub(crate) orden: i64,
    pub(crate) nombre: String,
    pub(crate) apellido: String,
    pub(crate) puesto: String,
    pub(crate) descripcion: String,
    pub(crate) created_at: DateTime<Utc>,
}

#[derive(Debug)]
pub(crate) struct CreateEquipo {
    pub(crate) nombre: String,
    pub(crate) apellido: String,
    pub(crate) puesto: String,
    pub(crate) descripcion: String,
}

#[derive(Default)]
pub(crate) struct UpdateEquipo {
    pub(crate) orden: Option<i64>,
    pub(crate) nombre: Option<String>,
    pub(crate) apellido: Option<String>,
    pub(crate) puesto: Option<String>,
    pub(crate) descripcion: Option<String>,
}

impl UpdateEquipo {
    pub(crate) fn is_empty(&self) -> bool {
        self.orden.is_none()
            && self.nombre.is_none()
            && self.apellido.is_none()
            && self.puesto.is_none()
            && self.descripcion.is_none()
    }
}

#[derive(Deserialize, Debug)]
pub(crate) struct ChangeOrderEquipo {
    pub(crate) id: i64,
    pub(crate) orden: i64,
}

pub(crate) fn member_image_key(member_id: i64) -> String {
    format!("img_equipo/{member_id}.avif")
}

pub(crate) fn validate_order_items(items: &[ChangeOrderEquipo]) -> ApiResult<()> {
    validate_order_entries(
        items.iter().map(|item| (item.id, item.orden)),
        false,
        "Debe proporcionar al menos un miembro.",
        "El id del miembro no es válido.",
        "Id de miembro duplicado.",
    )
}
