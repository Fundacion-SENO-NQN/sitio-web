use super::{
    sql::{
        sql_asignar_orden, sql_bloquear_tabla, sql_contar, sql_eliminar_por_id, sql_existe_por_id,
        sql_obtener_con_limite, sql_obtener_donde, sql_obtener_por_id, sql_obtener_todos,
        sql_orden_maximo, sql_ordenes_para_actualizar, sql_ordenes_posteriores_para_actualizar,
    },
    types::{CriteriosOrden, Entidad, ValorColumna},
};
use crate::models::tabla::Tabla;
use sqlx::{AssertSqlSafe, Encode, PgExecutor, Postgres, Type};

pub(crate) async fn obtener_todos<'c, T: Entidad>(
    ejecutor: impl PgExecutor<'c>,
    orden: impl CriteriosOrden,
) -> Result<Vec<T>, sqlx::Error> {
    let sql = sql_obtener_todos(T::TABLA, orden)?;

    sqlx::query_as::<_, T>(AssertSqlSafe(sql))
        .fetch_all(ejecutor)
        .await
}

pub(crate) async fn obtener_por_id<'c, T: Entidad>(
    ejecutor: impl PgExecutor<'c>,
    id: i64,
) -> Result<Option<T>, sqlx::Error> {
    let sql = sql_obtener_por_id(T::TABLA, false)?;

    sqlx::query_as::<_, T>(AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(ejecutor)
        .await
}

pub(crate) async fn obtener_por_id_para_actualizar<'c, T: Entidad>(
    ejecutor: impl PgExecutor<'c>,
    id: i64,
) -> Result<Option<T>, sqlx::Error> {
    let sql = sql_obtener_por_id(T::TABLA, true)?;

    sqlx::query_as::<_, T>(AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(ejecutor)
        .await
}

pub(crate) async fn obtener_donde<'c, T, V>(
    ejecutor: impl PgExecutor<'c>,
    columna: &'static str,
    valor: V,
    orden: impl CriteriosOrden,
) -> Result<Vec<T>, sqlx::Error>
where
    T: Entidad,
    V: ValorColumna + for<'q> Encode<'q, Postgres> + Type<Postgres> + Send,
{
    let sql = sql_obtener_donde::<V>(T::TABLA, columna, orden)?;

    sqlx::query_as::<_, T>(AssertSqlSafe(sql))
        .bind(valor)
        .fetch_all(ejecutor)
        .await
}

#[allow(dead_code)]
pub(crate) async fn obtener_con_limite<'c, T: Entidad>(
    ejecutor: impl PgExecutor<'c>,
    orden: impl CriteriosOrden,
    limite: i64,
) -> Result<Vec<T>, sqlx::Error> {
    let sql = sql_obtener_con_limite(T::TABLA, orden)?;

    sqlx::query_as::<_, T>(AssertSqlSafe(sql))
        .bind(limite)
        .fetch_all(ejecutor)
        .await
}

pub(crate) async fn existe_por_id<'c>(
    ejecutor: impl PgExecutor<'c>,
    tabla: &'static Tabla,
    id: i64,
) -> Result<bool, sqlx::Error> {
    let sql = sql_existe_por_id(tabla)?;

    sqlx::query_scalar::<_, bool>(AssertSqlSafe(sql))
        .bind(id)
        .fetch_one(ejecutor)
        .await
}

pub(crate) async fn eliminar_por_id<'c>(
    ejecutor: impl PgExecutor<'c>,
    tabla: &'static Tabla,
    id: i64,
) -> Result<u64, sqlx::Error> {
    let sql = sql_eliminar_por_id(tabla, false)?;

    Ok(sqlx::query(AssertSqlSafe(sql))
        .bind(id)
        .execute(ejecutor)
        .await?
        .rows_affected())
}

pub(crate) async fn eliminar_por_id_retornando<'c, T: Entidad>(
    ejecutor: impl PgExecutor<'c>,
    id: i64,
) -> Result<Option<T>, sqlx::Error> {
    let sql = sql_eliminar_por_id(T::TABLA, true)?;

    sqlx::query_as::<_, T>(AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(ejecutor)
        .await
}

pub(crate) async fn bloquear_tabla<'c>(
    ejecutor: impl PgExecutor<'c>,
    tabla: &'static Tabla,
) -> Result<(), sqlx::Error> {
    sqlx::query(AssertSqlSafe(sql_bloquear_tabla(tabla)))
        .execute(ejecutor)
        .await?;

    Ok(())
}

pub(crate) async fn contar<'c>(
    ejecutor: impl PgExecutor<'c>,
    tabla: &'static Tabla,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar::<_, i64>(AssertSqlSafe(sql_contar(tabla)))
        .fetch_one(ejecutor)
        .await
}

pub(crate) async fn orden_maximo<'c>(
    ejecutor: impl PgExecutor<'c>,
    tabla: &'static Tabla,
    si_vacia: i64,
    incremento: i64,
) -> Result<i64, sqlx::Error> {
    let sql = sql_orden_maximo(tabla)?;

    sqlx::query_scalar::<_, i64>(AssertSqlSafe(sql))
        .bind(si_vacia)
        .bind(incremento)
        .fetch_one(ejecutor)
        .await
}

pub(crate) async fn obtener_ordenes_para_actualizar<'c>(
    ejecutor: impl PgExecutor<'c>,
    tabla: &'static Tabla,
    ids: &[i64],
) -> Result<Vec<(i64, i64)>, sqlx::Error> {
    let sql = sql_ordenes_para_actualizar(tabla)?;

    sqlx::query_as::<_, (i64, i64)>(AssertSqlSafe(sql))
        .bind(ids)
        .fetch_all(ejecutor)
        .await
}

pub(crate) async fn obtener_ordenes_posteriores_para_actualizar<'c>(
    ejecutor: impl PgExecutor<'c>,
    tabla: &'static Tabla,
    orden: i64,
) -> Result<Vec<(i64, i64)>, sqlx::Error> {
    let sql = sql_ordenes_posteriores_para_actualizar(tabla)?;

    sqlx::query_as::<_, (i64, i64)>(AssertSqlSafe(sql))
        .bind(orden)
        .fetch_all(ejecutor)
        .await
}

pub(crate) async fn asignar_orden<'c>(
    ejecutor: impl PgExecutor<'c>,
    tabla: &'static Tabla,
    id: i64,
    orden: i64,
) -> Result<u64, sqlx::Error> {
    let sql = sql_asignar_orden(tabla)?;

    Ok(sqlx::query(AssertSqlSafe(sql))
        .bind(orden)
        .bind(id)
        .execute(ejecutor)
        .await?
        .rows_affected())
}
