use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

pub(crate) const MAX_IMAGES: usize = 10;
pub(crate) const MAX_IMAGE_SIZE: usize = 12 * 1024 * 1024;
pub(crate) const VALID_IMAGE_TYPES: [&str; 4] =
    ["image/jpeg", "image/png", "image/webp", "image/avif"];

#[derive(Debug, Clone, Serialize, FromRow)]
pub(crate) struct Noticia {
    pub(crate) id: i64,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) fecha: String,
    pub(crate) titulo: String,
    pub(crate) orden: i64,
    pub(crate) contenido: String,
    pub(crate) cant_img: i64,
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
}

#[derive(Default)]
pub(crate) struct NoticiaMultipart {
    pub(crate) titulo: Option<String>,
    pub(crate) contenido: Option<String>,
    pub(crate) fecha: Option<String>,
    pub(crate) images: Vec<Vec<u8>>,
}

pub(crate) fn noticia_image_key(noticia_id: i64, index: usize) -> String {
    format!("img_noticias/{noticia_id}/{index}.avif")
}
