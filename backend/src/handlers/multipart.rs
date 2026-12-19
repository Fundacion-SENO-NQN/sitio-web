use crate::{
    constants::multipart::{
        MAX_LONG_TEXT_FIELD_BYTES, MAX_SHORT_TEXT_FIELD_BYTES, MAX_TEXT_FIELDS,
        MAX_TOTAL_TEXT_BYTES,
    },
    error::{ApiError, ApiResult},
    infra::{
        image::convert_to_avif_blocking,
        multipart::{read_field_bytes_limited, read_field_text_limited},
    },
    models::metodo_donacion::{sanitize_svg, validate_svg_file_metadata},
    state::AppState,
    utils::validation::{normalize_nullable, validate_required_text},
};
use axum::extract::Multipart;
use std::collections::HashMap;
use tokio::sync::OwnedSemaphorePermit;
use tracing::warn;

pub enum MediaRule<'a> {
    None,
    Avif {
        state: &'a AppState,
        fields: &'a [&'a str],
        max_count: usize,
        max_size: usize,
        valid_types: Option<&'a [&'a str]>,
        context: &'static str,
    },
    Svg {
        fields: &'a [&'a str],
        max_size: usize,
    },
}

pub struct MultipartForm {
    fields: HashMap<String, String>,
    pub images: Vec<Vec<u8>>,
    pub svg: Option<Vec<u8>>,
    pub media_permit: Option<OwnedSemaphorePermit>,
}

impl MultipartForm {
    pub async fn parse(
        mut multipart: Multipart,
        long_text_fields: &[&str],
        media_rule: MediaRule<'_>,
    ) -> ApiResult<Self> {
        let mut fields = HashMap::new();
        let mut text_field_count: usize = 0;
        let mut total_text_bytes: usize = 0;
        let mut images = Vec::new();
        let mut svg = None;
        let mut media_permit = None;

        while let Some(mut field) = multipart.next_field().await.map_err(|err| {
            warn!(error = %err, "Invalid multipart body");
            ApiError::BadRequest("Cuerpo multiparte no válido.".into())
        })? {
            let Some(name) = field.name().map(str::to_owned) else {
                continue;
            };

            match &media_rule {
                MediaRule::Avif {
                    state,
                    fields: img_fields,
                    max_count,
                    max_size,
                    valid_types,
                    context,
                } if img_fields.contains(&name.as_str()) => {
                    if images.len() >= *max_count {
                        return Err(ApiError::BadRequest(format!(
                            "Se permiten como máximo {max_count} imágenes."
                        )));
                    }
                    if let (Some(allowed), Some(ct)) = (valid_types, field.content_type())
                        && !allowed.contains(&ct)
                    {
                        return Err(ApiError::BadRequest(
                            "Una de las imágenes tiene un formato no permitido.".into(),
                        ));
                    }
                    if media_permit.is_none() {
                        media_permit = Some(state.acquire_media_slot().await?);
                    }
                    let raw = read_field_bytes_limited(
                        &mut field,
                        *max_size,
                        "No se pudo leer la imagen.",
                        "La imagen está vacía.",
                        "La imagen supera el tamaño máximo permitido.",
                    )
                    .await?;
                    images.push(
                        convert_to_avif_blocking(raw, context, "Una imagen no se pudo procesar.")
                            .await?,
                    );
                }
                MediaRule::Svg {
                    fields: svg_fields,
                    max_size,
                } if svg_fields.contains(&name.as_str()) => {
                    validate_svg_file_metadata(field.file_name(), field.content_type())?;
                    let bytes = read_field_bytes_limited(
                        &mut field,
                        *max_size,
                        "No se pudo leer el ícono SVG.",
                        "El archivo SVG está vacío.",
                        "El ícono SVG supera el tamaño máximo permitido.",
                    )
                    .await?;
                    svg = Some(sanitize_svg(&bytes)?);
                }
                _ => {
                    if text_field_count >= MAX_TEXT_FIELDS {
                        return Err(ApiError::BadRequest(
                            "El formulario supera la cantidad máxima de campos de texto permitidos."
                                .into(),
                        ));
                    }
                    let err_msg = format!("Campo '{name}' inválido.");
                    let field_max = if long_text_fields.contains(&name.as_str()) {
                        MAX_LONG_TEXT_FIELD_BYTES
                    } else {
                        MAX_SHORT_TEXT_FIELD_BYTES
                    };
                    let remaining_bytes = MAX_TOTAL_TEXT_BYTES.saturating_sub(total_text_bytes);
                    let val = read_field_text_limited(
                        &mut field,
                        field_max.min(remaining_bytes),
                        &err_msg,
                    )
                    .await?;
                    text_field_count += 1;
                    total_text_bytes = total_text_bytes.saturating_add(val.len());
                    fields.insert(name, val);
                }
            }
        }

        Ok(Self {
            fields,
            images,
            svg,
            media_permit,
        })
    }

    // --- Helpers de lectura ---
    pub fn raw_text(&self, key: &str) -> Option<String> {
        self.fields.get(key).cloned()
    }

    pub fn text_or_default(&self, key: &str) -> String {
        self.fields.get(key).cloned().unwrap_or_default()
    }

    pub fn has(&self, key: &str) -> bool {
        self.fields.contains_key(key)
    }

    pub fn required_text(&self, key: &str, msg: &str) -> ApiResult<String> {
        validate_required_text(self.text_or_default(key), msg)
    }

    pub fn optional_text(&self, key: &str) -> Option<String> {
        self.fields.get(key).cloned().and_then(normalize_nullable)
    }

    pub fn patch_non_empty(&self, key: &str, msg: &str) -> ApiResult<Option<String>> {
        self.fields
            .get(key)
            .map(|raw| validate_required_text(raw.clone(), msg))
            .transpose()
    }

    pub fn patch_nullable(&self, key: &str) -> Option<Option<String>> {
        self.fields
            .get(key)
            .map(|raw| normalize_nullable(raw.clone()))
    }

    pub fn bool_flag(&self, key: &str, default: bool) -> bool {
        self.fields.get(key).map(|v| v == "true").unwrap_or(default)
    }

    pub fn require_single_image(&mut self, msg: &str) -> ApiResult<Vec<u8>> {
        self.images
            .drain(..)
            .next()
            .ok_or_else(|| ApiError::BadRequest(msg.into()))
    }

    pub fn require_images(&mut self, msg: &str) -> ApiResult<Vec<Vec<u8>>> {
        if self.images.is_empty() {
            return Err(ApiError::BadRequest(msg.into()));
        }
        Ok(std::mem::take(&mut self.images))
    }

    pub fn patch_parsed<T>(
        &self,
        key: &str,
        parser: impl FnOnce(&str) -> ApiResult<T>,
    ) -> ApiResult<Option<T>> {
        self.fields.get(key).map(|raw| parser(raw)).transpose()
    }

    pub fn required_parsed<T>(
        &self,
        key: &str,
        missing_msg: &str,
        parser: impl FnOnce(&str) -> ApiResult<T>,
    ) -> ApiResult<T> {
        let raw = self
            .fields
            .get(key)
            .ok_or_else(|| ApiError::BadRequest(missing_msg.into()))?;
        parser(raw)
    }

    pub fn optional_parsed<T>(
        &self,
        key: &str,
        default: T,
        parser: impl FnOnce(&str) -> ApiResult<T>,
    ) -> ApiResult<T> {
        match self.fields.get(key) {
            Some(raw) => parser(raw),
            None => Ok(default),
        }
    }
}
