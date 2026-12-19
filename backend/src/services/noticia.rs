use crate::{
    error::{ApiError, ApiResult},
    models::{
        history::{HistoryMethod, to_json, to_json_with_flag},
        noticia::{
            ChangeOrderNoticia, Noticia, NoticiaMultipart, UpdateNoticia, noticia_image_key,
        },
    },
    repositories::{
        self,
        noticia::{self as repository, ChangeOrderError},
    },
    services::order_history::build_order_snapshots,
    state::AppState,
    utils::{
        date_spanish::fecha_actual_espanol,
        validation::{clean_optional_text, clean_required_text, validate_positive_id},
    },
};
use tracing::error;

pub(crate) async fn list_all(state: &AppState) -> ApiResult<Vec<Noticia>> {
    Ok(repository::get_all(&state.db).await?)
}

pub(crate) async fn list_latest(state: &AppState) -> ApiResult<Vec<Noticia>> {
    Ok(repository::get_latest(&state.db).await?)
}

pub(crate) async fn get_by_id(state: &AppState, id: i64) -> ApiResult<Noticia> {
    validate_positive_id(id, "El id no es válido.")?;

    repository::get_by_id(&state.db, id)
        .await?
        .ok_or_else(|| ApiError::BadRequest(String::from("La noticia no existe.")))
}

pub(crate) async fn get_image_stream(
    state: &AppState,
    noticia_id: i64,
    index: usize,
) -> ApiResult<crate::infra::r2::R2ObjectStream> {
    let image_key = noticia_image_key(noticia_id, index);
    state.r2.get_object_stream(&image_key).await.map_err(|err| {
        error!(noticia_id, index, error = %err, "Error fetching news image from R2");
        ApiError::BadRequest(String::from("La imagen no existe."))
    })
}

pub(crate) async fn create(
    state: &AppState,
    admin_id: i64,
    service_id: i64,
    payload: NoticiaMultipart,
) -> ApiResult<Noticia> {
    let titulo = clean_required_text(payload.titulo, "El título es requerido.")?;
    let contenido = clean_required_text(payload.contenido, "El contenido es requerido.")?;

    if payload.images.is_empty() {
        return Err(ApiError::BadRequest(String::from(
            "Debe enviarse al menos una imagen.",
        )));
    }

    let fecha = match payload.fecha {
        Some(value) if !value.trim().is_empty() => value.trim().to_owned(),
        _ => fecha_actual_espanol(),
    };

    let image_count = payload.images.len();
    let noticia =
        repository::create(&state.db, fecha, titulo, contenido, image_count as i64).await?;

    if let Err(err) = upload_images(state, noticia.id, payload.images).await {
        error!(noticia_id = noticia.id, error = %err, "Error uploading news images");
        let _ = repository::delete(&state.db, noticia.id).await;
        let _ = delete_images(state, noticia.id, image_count).await;

        return Err(ApiError::BadRequest(String::from(
            "No se pudieron guardar las imágenes.",
        )));
    }

    repositories::history::record(
        &state.db,
        admin_id,
        service_id,
        HistoryMethod::Post,
        None,
        to_json(&noticia),
    )
    .await;

    Ok(noticia)
}

pub(crate) async fn update(
    state: &AppState,
    admin_id: i64,
    service_id: i64,
    id: i64,
    payload: NoticiaMultipart,
) -> ApiResult<Noticia> {
    validate_positive_id(id, "El id no es válido.")?;

    let current = repository::get_by_id(&state.db, id)
        .await?
        .ok_or_else(|| ApiError::BadRequest(String::from("La noticia no existe.")))?;

    let titulo = clean_optional_text(payload.titulo, "El título no puede estar vacío.")?;
    let contenido = clean_optional_text(payload.contenido, "El contenido no puede estar vacío.")?;
    let fecha = clean_optional_text(payload.fecha, "La fecha no puede estar vacía.")?;

    let has_new_images = !payload.images.is_empty();
    let mut new_image_count = None;

    if has_new_images {
        let converted_len = payload.images.len();

        upload_images(state, id, payload.images)
            .await
            .map_err(|err| {
                error!(noticia_id = id, error = %err, "Error replacing news images");
                ApiError::BadRequest(String::from("No se pudieron reemplazar las imágenes."))
            })?;

        if converted_len < current.cant_img as usize {
            let keys: Vec<String> = (converted_len..current.cant_img as usize)
                .map(|index| noticia_image_key(id, index))
                .collect();

            state.r2.delete_objects(&keys).await.map_err(|err| {
                error!(noticia_id = id, error = %err, "Error deleting old news images");
                ApiError::BadRequest(String::from(
                    "No se pudieron eliminar las imágenes anteriores.",
                ))
            })?;
        }

        new_image_count = Some(converted_len as i64);
    }

    let updated = repository::update(
        &state.db,
        id,
        UpdateNoticia {
            titulo,
            contenido,
            fecha,
            cant_img: new_image_count,
        },
    )
    .await?
    .ok_or_else(|| ApiError::BadRequest(String::from("La noticia no existe.")))?;

    repositories::history::record(
        &state.db,
        admin_id,
        service_id,
        HistoryMethod::Patch,
        to_json(&current),
        to_json_with_flag(&updated, "imagenes_actualizadas", has_new_images),
    )
    .await;

    Ok(updated)
}

pub(crate) async fn delete(
    state: &AppState,
    admin_id: i64,
    service_id: i64,
    id: i64,
) -> ApiResult<()> {
    validate_positive_id(id, "El id no es válido.")?;

    let deleted = repository::delete(&state.db, id)
        .await?
        .ok_or_else(|| ApiError::BadRequest(String::from("La noticia no existe.")))?;

    if let Err(err) = delete_images(state, id, deleted.cant_img as usize).await {
        error!(noticia_id = id, error = %err, "Could not delete news images from R2");
    }

    repositories::history::record(
        &state.db,
        admin_id,
        service_id,
        HistoryMethod::Delete,
        to_json(&deleted),
        None,
    )
    .await;

    Ok(())
}

pub(crate) async fn change_order(
    state: &AppState,
    admin_id: i64,
    service_id: i64,
    changes: Vec<ChangeOrderNoticia>,
) -> ApiResult<()> {
    let existing_news = repository::get_all(&state.db).await?;
    let order_pairs: Vec<(i64, i64)> = changes.iter().map(|item| (item.id, item.orden)).collect();
    let (before_snapshot, after_snapshot) = build_order_snapshots(
        "orden_noticias",
        &existing_news,
        &order_pairs,
        |item| item.id,
        |item| item.orden,
        |item| item.titulo.clone(),
    );

    repository::change_order(&state.db, &changes)
        .await
        .map_err(|err| match err {
            ChangeOrderError::Invalid(message) => ApiError::BadRequest(message),
            ChangeOrderError::NotFound => {
                ApiError::BadRequest(String::from("Una de las noticias no existe."))
            }
            ChangeOrderError::Database(db_err) => ApiError::from(db_err),
        })?;

    repositories::history::record(
        &state.db,
        admin_id,
        service_id,
        HistoryMethod::Patch,
        Some(before_snapshot),
        Some(after_snapshot),
    )
    .await;

    Ok(())
}

async fn upload_images(
    state: &AppState,
    noticia_id: i64,
    images: Vec<Vec<u8>>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    for (index, image) in images.into_iter().enumerate() {
        let key = noticia_image_key(noticia_id, index);
        state.r2.upload_avif(&key, image).await?;
    }
    Ok(())
}

async fn delete_images(
    state: &AppState,
    noticia_id: i64,
    amount: usize,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if amount == 0 {
        return Ok(());
    }

    let keys: Vec<String> = (0..amount)
        .map(|index| noticia_image_key(noticia_id, index))
        .collect();
    state.r2.delete_objects(&keys).await
}
