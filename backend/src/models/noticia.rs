use crate::error::{ApiError, ApiResult};
pub(crate) use crate::utils::validation::validate_url;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub(crate) struct Noticia {
    pub(crate) id: i64,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) fecha: String,
    pub(crate) titulo: String,
    pub(crate) orden: i64,
    pub(crate) contenido: String,
    pub(crate) cant_img: i64,
    pub(crate) url_id: Option<i64>,
    pub(crate) url: Option<String>,
    pub(crate) url_titulo: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UrlNoticiaInput {
    pub(crate) url: String,
    pub(crate) titulo: Option<String>,
}

#[derive(Debug)]
pub(crate) struct CreateNoticia {
    pub(crate) fecha: String,
    pub(crate) titulo: String,
    pub(crate) contenido: String,
    pub(crate) cant_img: i64,
    pub(crate) url: Option<UrlNoticiaInput>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum UrlNoticiaPatch {
    Clear,
    Update {
        url: Option<String>,
        titulo: Option<Option<String>>,
    },
}

#[derive(Debug, Deserialize)]
pub(crate) struct ChangeOrderNoticia {
    pub(crate) id: i64,
    pub(crate) orden: i64,
}

#[derive(Debug, Default)]
pub(crate) struct UpdateNoticia {
    pub(crate) fecha: Option<String>,
    pub(crate) titulo: Option<String>,
    pub(crate) contenido: Option<String>,
    pub(crate) cant_img: Option<i64>,
    pub(crate) url: Option<UrlNoticiaPatch>,
}

impl UpdateNoticia {
    pub(crate) fn is_empty(&self) -> bool {
        self.fecha.is_none()
            && self.titulo.is_none()
            && self.contenido.is_none()
            && self.cant_img.is_none()
            && self.url.is_none()
    }
}

pub(crate) fn noticia_image_key(noticia_id: i64, index: usize) -> String {
    format!("img_noticias/{noticia_id}/{index}.avif")
}

pub(crate) fn build_create_url(
    url: Option<String>,
    titulo: Option<String>,
) -> ApiResult<Option<UrlNoticiaInput>> {
    match url {
        Some(url) => {
            validate_url(&url)?;
            Ok(Some(UrlNoticiaInput { url, titulo }))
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
) -> ApiResult<Option<UrlNoticiaPatch>> {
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
        return Ok(Some(UrlNoticiaPatch::Clear));
    }

    if let Some(url) = &url {
        validate_url(url)?;
    }

    let title_patch = title_was_sent.then_some(title);

    Ok(Some(UrlNoticiaPatch::Update {
        url,
        titulo: title_patch,
    }))
}
