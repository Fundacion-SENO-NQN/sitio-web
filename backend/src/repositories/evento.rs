use crate::{
    error::{ApiError, ApiResult},
    models::evento::{ChangeOrderEvento, CreateEvento, Evento, UpdateEvento, UrlEventoPatch},
    repositories::{base, tablas::EVENTOS},
};
use sqlx::{PgExecutor, PgPool, Postgres, Transaction};

macro_rules! select_evento {
    ($clause:literal) => {
        concat!(
            "SELECT e.id, e.created_at, e.titulo, e.descripcion, e.orden, ",
            "e.lugar, e.fecha, e.horario, e.cant_img, e.url_id, u.url, u.titulo AS url_titulo ",
            "FROM eventos e LEFT JOIN url_eventos u ON u.id = e.url_id ",
            $clause
        )
    };
}

async fn fetch_evento_by_id<'c>(
    executor: impl PgExecutor<'c>,
    id: i64,
    for_update: bool,
) -> Result<Option<Evento>, sqlx::Error> {
    let sql = if for_update {
        select_evento!("WHERE e.id = $1 FOR UPDATE OF e")
    } else {
        select_evento!("WHERE e.id = $1")
    };
    sqlx::query_as::<_, Evento>(sql)
        .bind(id)
        .fetch_optional(executor)
        .await
}

pub(crate) async fn get_all(db: &PgPool) -> ApiResult<Vec<Evento>> {
    let eventos = sqlx::query_as::<_, Evento>(select_evento!("ORDER BY e.orden"))
        .fetch_all(db)
        .await?;

    Ok(eventos)
}

pub(crate) async fn get_by_id(db: &PgPool, id: i64) -> ApiResult<Option<Evento>> {
    Ok(fetch_evento_by_id(db, id, false).await?)
}

pub(crate) async fn create(db: &PgPool, data: CreateEvento) -> ApiResult<Evento> {
    let mut tx = db.begin().await?;

    // Prevent concurrent creations from calculating the same MAX(orden) + 1 value.
    base::bloquear_tabla(&mut *tx, &EVENTOS).await?;

    let url_id = match data.url {
        Some(url_data) => {
            let id = sqlx::query_scalar::<_, i64>(
                "INSERT INTO url_eventos (url, titulo) VALUES ($1, $2) RETURNING id",
            )
            .bind(url_data.url)
            .bind(url_data.titulo)
            .fetch_one(&mut *tx)
            .await?;

            Some(id)
        }
        None => None,
    };

    let evento_id = sqlx::query_scalar::<_, i64>(
        r#"
        INSERT INTO eventos (
            titulo, descripcion, orden, lugar, fecha, horario, cant_img, url_id
        )
        SELECT
            $1, $2, COALESCE(MAX(orden), -1) + 1, $3, $4, $5, $6, $7
        FROM eventos
        RETURNING id
        "#,
    )
    .bind(data.titulo)
    .bind(data.descripcion)
    .bind(data.lugar)
    .bind(data.fecha)
    .bind(data.horario)
    .bind(data.cant_img)
    .bind(url_id)
    .fetch_one(&mut *tx)
    .await?;

    let evento = fetch_evento_by_id(&mut *tx, evento_id, false)
        .await?
        .ok_or(ApiError::InternalServerError)?;

    tx.commit().await?;

    Ok(evento)
}

pub(crate) async fn update(db: &PgPool, id: i64, update: UpdateEvento) -> ApiResult<Evento> {
    let UpdateEvento {
        titulo,
        descripcion,
        lugar,
        fecha,
        horario,
        cant_img,
        url: url_patch,
    } = update;

    let has_event_changes = titulo.is_some()
        || descripcion.is_some()
        || lugar.is_some()
        || fecha.is_some()
        || horario.is_some()
        || cant_img.is_some();

    if !has_event_changes && url_patch.is_none() {
        return Err(ApiError::BadRequest(
            "No se enviaron cambios para actualizar el evento.".into(),
        ));
    }

    let mut tx = db.begin().await?;

    let current_url_id =
        sqlx::query_scalar::<_, Option<i64>>("SELECT url_id FROM eventos WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(ApiError::NotFound)?;

    if let Some(patch) = url_patch {
        apply_url_patch(&mut tx, id, current_url_id, patch).await?;
    }

    if has_event_changes {
        let lugar_was_sent = lugar.is_some();
        let lugar_value = lugar.flatten();
        let fecha_was_sent = fecha.is_some();
        let fecha_value = fecha.flatten();
        let horario_was_sent = horario.is_some();
        let horario_value = horario.flatten();

        let result = sqlx::query(
            r#"
            UPDATE eventos
            SET
                titulo = COALESCE($1, titulo),
                descripcion = COALESCE($2, descripcion),
                lugar = CASE WHEN $3 THEN $4 ELSE lugar END,
                fecha = CASE WHEN $5 THEN $6 ELSE fecha END,
                horario = CASE WHEN $7 THEN $8 ELSE horario END,
                cant_img = COALESCE($9, cant_img)
            WHERE id = $10
            "#,
        )
        .bind(titulo)
        .bind(descripcion)
        .bind(lugar_was_sent)
        .bind(lugar_value)
        .bind(fecha_was_sent)
        .bind(fecha_value)
        .bind(horario_was_sent)
        .bind(horario_value)
        .bind(cant_img)
        .bind(id)
        .execute(&mut *tx)
        .await?;

        if result.rows_affected() != 1 {
            return Err(ApiError::NotFound);
        }
    }

    let evento = fetch_evento_by_id(&mut *tx, id, false)
        .await?
        .ok_or(ApiError::NotFound)?;

    tx.commit().await?;

    Ok(evento)
}

async fn apply_url_patch(
    tx: &mut Transaction<'_, Postgres>,
    event_id: i64,
    current_url_id: Option<i64>,
    patch: UrlEventoPatch,
) -> ApiResult<()> {
    match patch {
        UrlEventoPatch::Clear => {
            let Some(url_id) = current_url_id else {
                return Ok(());
            };

            // Detach before deleting to avoid triggering ON DELETE CASCADE on eventos.
            let result = sqlx::query("UPDATE eventos SET url_id = NULL WHERE id = $1")
                .bind(event_id)
                .execute(&mut **tx)
                .await?;
            if result.rows_affected() != 1 {
                return Err(ApiError::NotFound);
            }

            sqlx::query(
                r#"
                DELETE FROM url_eventos AS u
                WHERE u.id = $1
                  AND NOT EXISTS (SELECT 1 FROM eventos AS e WHERE e.url_id = u.id)
                "#,
            )
            .bind(url_id)
            .execute(&mut **tx)
            .await?;
        }
        UrlEventoPatch::Update {
            url: new_url,
            titulo: new_url_title,
        } => {
            if new_url.is_none() && new_url_title.is_none() {
                return Err(ApiError::BadRequest(
                    "No se enviaron cambios para el enlace del evento.".into(),
                ));
            }

            if let Some(url_id) = current_url_id {
                let title_was_sent = new_url_title.is_some();
                let title_value = new_url_title.flatten();

                let result = sqlx::query(
                    r#"
                    UPDATE url_eventos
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
                    "INSERT INTO url_eventos (url, titulo) VALUES ($1, $2) RETURNING id",
                )
                .bind(new_url)
                .bind(new_url_title.flatten())
                .fetch_one(&mut **tx)
                .await?;

                let result = sqlx::query("UPDATE eventos SET url_id = $1 WHERE id = $2")
                    .bind(new_url_id)
                    .bind(event_id)
                    .execute(&mut **tx)
                    .await?;

                if result.rows_affected() != 1 {
                    return Err(ApiError::NotFound);
                }
            }
        }
    }

    Ok(())
}

pub(crate) async fn delete(db: &PgPool, id: i64) -> ApiResult<Evento> {
    let mut tx = db.begin().await?;

    base::bloquear_tabla(&mut *tx, &EVENTOS).await?;

    let evento = fetch_evento_by_id(&mut *tx, id, true)
        .await?
        .ok_or(ApiError::NotFound)?;

    let rows_deleted = base::eliminar_por_id(&mut *tx, &EVENTOS, id).await?;
    if rows_deleted != 1 {
        return Err(ApiError::NotFound);
    }

    let following_events =
        base::obtener_ordenes_posteriores_para_actualizar(&mut *tx, &EVENTOS, evento.orden).await?;

    for (following_id, previous_order) in following_events {
        let rows_updated =
            base::asignar_orden(&mut *tx, &EVENTOS, following_id, previous_order - 1).await?;
        if rows_updated != 1 {
            return Err(ApiError::NotFound);
        }
    }

    if let Some(url_id) = evento.url_id {
        sqlx::query("DELETE FROM url_eventos WHERE id = $1")
            .bind(url_id)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;

    Ok(evento)
}

pub(crate) async fn change_order(db: &PgPool, order: Vec<ChangeOrderEvento>) -> ApiResult<()> {
    let mut tx = db.begin().await?;

    base::bloquear_tabla(&mut *tx, &EVENTOS).await?;

    let temporary_base = base::orden_maximo(&mut *tx, &EVENTOS, 0, 1).await?;

    for (index, evento) in order.iter().enumerate() {
        let temporary_order = temporary_base + index as i64;
        let rows = base::asignar_orden(&mut *tx, &EVENTOS, evento.id, temporary_order).await?;
        if rows != 1 {
            return Err(ApiError::NotFound);
        }
    }

    for evento in &order {
        let rows = base::asignar_orden(&mut *tx, &EVENTOS, evento.id, evento.orden).await?;
        if rows != 1 {
            return Err(ApiError::NotFound);
        }
    }

    tx.commit().await?;

    Ok(())
}
