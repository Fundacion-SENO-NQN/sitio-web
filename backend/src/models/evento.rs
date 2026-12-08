use crate::{
    error::{ApiError, ApiResult},
    utils::validation::validate_order_entries,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub(crate) const MAX_EVENT_IMAGES: usize = 10;
pub(crate) const MAX_IMAGE_BYTES: usize = 12 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub(crate) struct Evento {
    pub(crate) id: i64,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) titulo: String,
    pub(crate) descripcion: String,
    pub(crate) orden: i64,
    pub(crate) lugar: Option<String>,
    pub(crate) fecha: Option<String>,
    pub(crate) horario: Option<String>,
    pub(crate) cant_img: i64,
    pub(crate) url_id: Option<i64>,
    pub(crate) url: Option<String>,
    pub(crate) url_titulo: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct UrlEventoInput {
    pub(crate) url: String,
    pub(crate) titulo: Option<String>,
}

#[derive(Debug)]
pub(crate) struct CreateEvento {
    pub(crate) titulo: String,
    pub(crate) descripcion: String,
    pub(crate) lugar: Option<String>,
    pub(crate) fecha: Option<String>,
    pub(crate) horario: Option<String>,
    pub(crate) cant_img: i64,
    pub(crate) url: Option<UrlEventoInput>,
}

#[derive(Debug)]
pub(crate) enum UrlEventoPatch {
    Clear,
    Update {
        url: Option<String>,
        titulo: Option<Option<String>>,
    },
}

#[derive(Debug, Default)]
pub(crate) struct UpdateEvento {
    pub(crate) titulo: Option<String>,
    pub(crate) descripcion: Option<String>,
    pub(crate) lugar: Option<Option<String>>,
    pub(crate) fecha: Option<Option<String>>,
    pub(crate) horario: Option<Option<String>>,
    pub(crate) cant_img: Option<i64>,
    pub(crate) url: Option<UrlEventoPatch>,
}

impl UpdateEvento {
    pub(crate) fn is_empty(&self) -> bool {
        self.titulo.is_none()
            && self.descripcion.is_none()
            && self.lugar.is_none()
            && self.fecha.is_none()
            && self.horario.is_none()
            && self.cant_img.is_none()
            && self.url.is_none()
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct ChangeOrderEvento {
    pub(crate) id: i64,
    pub(crate) orden: i64,
}

pub(crate) fn event_image_key(evento_id: i64, image_index: usize) -> String {
    format!("img_eventos/{evento_id}/{image_index}.avif")
}

pub(crate) fn validate_order_items(items: &[ChangeOrderEvento]) -> ApiResult<()> {
    validate_order_entries(
        items.iter().map(|item| (item.id, item.orden)),
        true,
        "Debe proporcionar al menos un evento.",
        "El id del evento no es válido.",
        "Id de evento duplicado.",
    )
}

pub(crate) fn build_create_url(
    url: Option<String>,
    titulo: Option<String>,
) -> ApiResult<Option<UrlEventoInput>> {
    match url {
        Some(url) => {
            validate_url(&url)?;
            Ok(Some(UrlEventoInput { url, titulo }))
        }
        None => {
            if titulo.is_some() {
                return Err(ApiError::BadRequest(
                    "No puede proporcionar un título de enlace sin una URL.".into(),
                ));
            }
            Ok(None)
        }
    }
}

pub(crate) fn build_url_patch(
    url_was_sent: bool,
    url: Option<String>,
    title_was_sent: bool,
    title: Option<String>,
) -> ApiResult<Option<UrlEventoPatch>> {
    if !url_was_sent && !title_was_sent {
        return Ok(None);
    }

    // Sending an empty URL clears the complete relationship.
    if url_was_sent && url.is_none() {
        if title.is_some() {
            return Err(ApiError::BadRequest(
                "No puede proporcionar un título de enlace al eliminar la URL.".into(),
            ));
        }
        return Ok(Some(UrlEventoPatch::Clear));
    }

    if let Some(url) = &url {
        validate_url(url)?;
    }

    let title_patch = title_was_sent.then_some(title);

    Ok(Some(UrlEventoPatch::Update {
        url,
        titulo: title_patch,
    }))
}

pub(crate) fn validate_url(url: &str) -> ApiResult<()> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err(ApiError::BadRequest(
            "La URL debe comenzar con http:// o https://.".into(),
        ));
    }

    Ok(())
}
