use crate::{
    constants::noticia::LATEST_NEWS_LIMIT,
    error::{ApiError, ApiResult},
    models::noticia::{ChangeOrderNoticia, CreateNoticia, Noticia, UpdateNoticia, UrlNoticiaPatch},
    repositories::{base, tablas::NOTICIAS},
};
use sqlx::{PgExecutor, PgPool, Postgres, Transaction};
use std::collections::HashSet;

const NOTICIAS_ORDER_LOCK: i64 = 982_451_653;

macro_rules! select_noticia {
    ($clause:literal) => {
        concat!(
            "SELECT n.id, n.created_at, n.fecha, n.titulo, n.orden, ",
            "n.contenido, n.cant_img, n.url_id, u.url, u.titulo AS url_titulo ",
            "FROM noticias n LEFT JOIN url_noticias u ON u.id = n.url_id ",
            $clause
        )
    };
}

async fn fetch_noticia_by_id<'c>(
    executor: impl PgExecutor<'c>,
    id: i64,
    for_update: bool,
) -> Result<Option<Noticia>, sqlx::Error> {
    let sql = if for_update {
        select_noticia!("WHERE n.id = $1 FOR UPDATE OF n")
    } else {
        select_noticia!("WHERE n.id = $1")
    };

    sqlx::query_as::<_, Noticia>(sql)
        .bind(id)
        .fetch_optional(executor)
        .await
}

/* ==========================================================
   OBTENER TODAS
========================================================== */

pub async fn get_all(pool: &PgPool) -> Result<Vec<Noticia>, sqlx::Error> {
    sqlx::query_as::<_, Noticia>(select_noticia!("ORDER BY n.orden ASC"))
        .fetch_all(pool)
        .await
}

/* ==========================================================
   OBTENER POR ID
========================================================== */

pub async fn get_by_id(pool: &PgPool, id: i64) -> Result<Option<Noticia>, sqlx::Error> {
    fetch_noticia_by_id(pool, id, false).await
}

/* ==========================================================
   CREAR
========================================================== */

pub(crate) async fn create(pool: &PgPool, data: CreateNoticia) -> ApiResult<Noticia> {
    let mut transaction = pool.begin().await?;

    /*
     * Evita que dos noticias creadas simultáneamente
     * intenten utilizar el mismo orden.
     */
    sqlx::query(
        r#"
        SELECT pg_advisory_xact_lock($1)
        "#,
    )
    .bind(NOTICIAS_ORDER_LOCK)
    .execute(&mut *transaction)
    .await?;

    let next_order = base::orden_maximo(&mut *transaction, &NOTICIAS, -1, 1).await?;

    let url_id = match data.url {
        Some(url_data) => {
            let id = sqlx::query_scalar::<_, i64>(
                "INSERT INTO url_noticias (url, titulo) VALUES ($1, $2) RETURNING id",
            )
            .bind(url_data.url)
            .bind(url_data.titulo)
            .fetch_one(&mut *transaction)
            .await?;

            Some(id)
        }
        None => None,
    };

    let noticia_id = sqlx::query_scalar::<_, i64>(
        r#"
        INSERT INTO noticias (fecha, titulo, orden, contenido, cant_img, url_id)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id
        "#,
    )
    .bind(data.fecha)
    .bind(data.titulo)
    .bind(next_order)
    .bind(data.contenido)
    .bind(data.cant_img)
    .bind(url_id)
    .fetch_one(&mut *transaction)
    .await?;

    let noticia = fetch_noticia_by_id(&mut *transaction, noticia_id, false)
        .await?
        .ok_or(ApiError::InternalServerError)?;

    transaction.commit().await?;

    Ok(noticia)
}

/* ==========================================================
   ACTUALIZAR
========================================================== */

pub(crate) async fn update(
    pool: &PgPool,
    id: i64,
    changes: UpdateNoticia,
) -> ApiResult<Option<Noticia>> {
    /*
     * Avoid executing an unnecessary UPDATE when the request
     * does not contain any changes.
     */
    if changes.is_empty() {
        return Ok(fetch_noticia_by_id(pool, id, false).await?);
    }

    let UpdateNoticia {
        fecha,
        titulo,
        contenido,
        cant_img,
        url: url_patch,
    } = changes;

    let has_noticia_changes =
        fecha.is_some() || titulo.is_some() || contenido.is_some() || cant_img.is_some();

    let mut tx = pool.begin().await?;

    let Some(current_url_id) =
        sqlx::query_scalar::<_, Option<i64>>("SELECT url_id FROM noticias WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
    else {
        return Ok(None);
    };

    if let Some(patch) = url_patch {
        apply_url_patch(&mut tx, id, current_url_id, patch).await?;
    }

    if has_noticia_changes {
        let result = sqlx::query(
            r#"
            UPDATE noticias
            SET
                fecha = COALESCE($1, fecha),
                titulo = COALESCE($2, titulo),
                contenido = COALESCE($3, contenido),
                cant_img = COALESCE($4, cant_img)
            WHERE id = $5
            "#,
        )
        .bind(fecha)
        .bind(titulo)
        .bind(contenido)
        .bind(cant_img)
        .bind(id)
        .execute(&mut *tx)
        .await?;

        if result.rows_affected() != 1 {
            return Ok(None);
        }
    }

    let noticia = fetch_noticia_by_id(&mut *tx, id, false).await?;

    tx.commit().await?;

    Ok(noticia)
}

async fn apply_url_patch(
    tx: &mut Transaction<'_, Postgres>,
    noticia_id: i64,
    current_url_id: Option<i64>,
    patch: UrlNoticiaPatch,
) -> ApiResult<()> {
    match patch {
        UrlNoticiaPatch::Clear => {
            let Some(url_id) = current_url_id else {
                return Ok(());
            };

            // Detach before deleting to avoid any foreign-key side effects on noticias.
            let result = sqlx::query("UPDATE noticias SET url_id = NULL WHERE id = $1")
                .bind(noticia_id)
                .execute(&mut **tx)
                .await?;
            if result.rows_affected() != 1 {
                return Err(ApiError::BadRequest(String::from("La noticia no existe.")));
            }

            sqlx::query(
                r#"
                DELETE FROM url_noticias AS u
                WHERE u.id = $1
                  AND NOT EXISTS (SELECT 1 FROM noticias AS n WHERE n.url_id = u.id)
                "#,
            )
            .bind(url_id)
            .execute(&mut **tx)
            .await?;
        }
        UrlNoticiaPatch::Update {
            url: new_url,
            titulo: new_url_title,
        } => {
            if new_url.is_none() && new_url_title.is_none() {
                return Err(ApiError::BadRequest(
                    "No se enviaron cambios para el enlace de la noticia.".into(),
                ));
            }

            if let Some(url_id) = current_url_id {
                let title_was_sent = new_url_title.is_some();
                let title_value = new_url_title.flatten();

                let result = sqlx::query(
                    r#"
                    UPDATE url_noticias
                    SET
                        url = COALESCE($1, url),
                        titulo = CASE WHEN $2 THEN $3 ELSE titulo END
                    WHERE id = $4
                    "#,
                )
                .bind(new_url)
                .bind(title_was_sent)
                .bind(title_value)
                .bind(url_id)
                .execute(&mut **tx)
                .await?;

                if result.rows_affected() != 1 {
                    return Err(ApiError::NotFound);
                }
            } else {
                let new_url = new_url.ok_or_else(|| {
                    ApiError::BadRequest("Debe proporcionar una URL para crear el enlace.".into())
                })?;

                let new_url_id = sqlx::query_scalar::<_, i64>(
                    "INSERT INTO url_noticias (url, titulo) VALUES ($1, $2) RETURNING id",
                )
                .bind(new_url)
                .bind(new_url_title.flatten())
                .fetch_one(&mut **tx)
                .await?;

                let result = sqlx::query("UPDATE noticias SET url_id = $1 WHERE id = $2")
                    .bind(new_url_id)
                    .bind(noticia_id)
                    .execute(&mut **tx)
                    .await?;

                if result.rows_affected() != 1 {
                    return Err(ApiError::BadRequest(String::from("La noticia no existe.")));
                }
            }
        }
    }

    Ok(())
}

/* ==========================================================
   ELIMINAR Y COMPACTAR ORDEN
========================================================== */

pub async fn delete(pool: &PgPool, id: i64) -> Result<Option<Noticia>, sqlx::Error> {
    let mut transaction = pool.begin().await?;

    sqlx::query(
        r#"
        SELECT pg_advisory_xact_lock($1)
        "#,
    )
    .bind(NOTICIAS_ORDER_LOCK)
    .execute(&mut *transaction)
    .await?;

    let noticia = fetch_noticia_by_id(&mut *transaction, id, true).await?;

    let Some(noticia) = noticia else {
        transaction.rollback().await?;

        return Ok(None);
    };

    base::eliminar_por_id(&mut *transaction, &NOTICIAS, id).await?;

    /*
     * Las posiciones superiores se mueven temporalmente
     * fuera del rango utilizado para evitar conflictos
     * con la restricción UNIQUE.
     */
    let temporary_base = base::orden_maximo(&mut *transaction, &NOTICIAS, 0, 1000).await?;

    sqlx::query(
        r#"
        UPDATE noticias
        SET orden = orden + $1
        WHERE orden > $2
        "#,
    )
    .bind(temporary_base)
    .bind(noticia.orden)
    .execute(&mut *transaction)
    .await?;

    sqlx::query(
        r#"
        UPDATE noticias
        SET orden = orden - $1 - 1
        WHERE orden >= $1
        "#,
    )
    .bind(temporary_base)
    .execute(&mut *transaction)
    .await?;

    if let Some(url_id) = noticia.url_id {
        sqlx::query(
            r#"
            DELETE FROM url_noticias AS u
            WHERE u.id = $1
              AND NOT EXISTS (SELECT 1 FROM noticias AS n WHERE n.url_id = u.id)
            "#,
        )
        .bind(url_id)
        .execute(&mut *transaction)
        .await?;
    }

    transaction.commit().await?;

    Ok(Some(noticia))
}

/* ==========================================================
   CAMBIAR ORDEN
========================================================== */

pub async fn change_order(
    pool: &PgPool,
    changes: &[ChangeOrderNoticia],
) -> Result<(), ChangeOrderError> {
    if changes.is_empty() {
        return Err(ChangeOrderError::Invalid(
            "Debe enviarse al menos un cambio.".to_string(),
        ));
    }

    let mut received_ids = HashSet::new();

    let mut received_orders = HashSet::new();

    for change in changes {
        if change.id <= 0 {
            return Err(ChangeOrderError::Invalid(
                "Uno de los ids no es válido.".to_string(),
            ));
        }

        if change.orden < 0 {
            return Err(ChangeOrderError::Invalid(
                "El orden no puede ser negativo.".to_string(),
            ));
        }

        if !received_ids.insert(change.id) {
            return Err(ChangeOrderError::Invalid("Hay ids repetidos.".to_string()));
        }

        if !received_orders.insert(change.orden) {
            return Err(ChangeOrderError::Invalid(
                "Hay órdenes repetidos.".to_string(),
            ));
        }
    }

    let mut transaction = pool.begin().await.map_err(ChangeOrderError::Database)?;

    sqlx::query(
        r#"
        SELECT pg_advisory_xact_lock($1)
        "#,
    )
    .bind(NOTICIAS_ORDER_LOCK)
    .execute(&mut *transaction)
    .await
    .map_err(ChangeOrderError::Database)?;

    let total = base::contar(&mut *transaction, &NOTICIAS)
        .await
        .map_err(ChangeOrderError::Database)?;

    for change in changes {
        if change.orden >= total {
            return Err(ChangeOrderError::Invalid(format!(
                "El orden {} está fuera del rango.",
                change.orden,
            )));
        }
    }

    let ids = changes.iter().map(|change| change.id).collect::<Vec<_>>();

    let current_rows = base::obtener_ordenes_para_actualizar(&mut *transaction, &NOTICIAS, &ids)
        .await
        .map_err(ChangeOrderError::Database)?;

    if current_rows.len() != changes.len() {
        return Err(ChangeOrderError::NotFound);
    }

    /*
     * Para cambiar solamente dos posiciones, los órdenes
     * nuevos deben ser los mismos órdenes que ya ocupaban
     * las noticias seleccionadas.
     *
     * Esto evita pisar una noticia que no fue enviada.
     */
    let current_orders = current_rows
        .iter()
        .map(|(_, order)| *order)
        .collect::<HashSet<_>>();

    if current_orders != received_orders {
        return Err(ChangeOrderError::Invalid(
            "Los órdenes enviados no coinciden con las posiciones actuales.".to_string(),
        ));
    }

    let temporary_base = base::orden_maximo(&mut *transaction, &NOTICIAS, 0, 1000)
        .await
        .map_err(ChangeOrderError::Database)?;

    /*
     * Primero movemos las noticias a posiciones temporales.
     */
    for (index, change) in changes.iter().enumerate() {
        base::asignar_orden(
            &mut *transaction,
            &NOTICIAS,
            change.id,
            temporary_base + index as i64,
        )
        .await
        .map_err(ChangeOrderError::Database)?;
    }

    /*
     * Después aplicamos las posiciones definitivas.
     */
    for change in changes {
        base::asignar_orden(&mut *transaction, &NOTICIAS, change.id, change.orden)
            .await
            .map_err(ChangeOrderError::Database)?;
    }

    transaction
        .commit()
        .await
        .map_err(ChangeOrderError::Database)?;

    Ok(())
}

/* ==========================================================
   ERRORES DE ORDEN
========================================================== */

#[derive(Debug)]
pub enum ChangeOrderError {
    Invalid(String),
    NotFound,
    Database(sqlx::Error),
}

/* ==========================================================
   OBTENER ÚLTIMAS NOTICIAS
========================================================== */

pub async fn get_latest(pool: &PgPool) -> Result<Vec<Noticia>, sqlx::Error> {
    sqlx::query_as::<_, Noticia>(select_noticia!(
        "ORDER BY n.created_at DESC, n.id DESC LIMIT $1"
    ))
    .bind(LATEST_NEWS_LIMIT)
    .fetch_all(pool)
    .await
}
