use super::{
    builders::{ConsultaInsert, ConsultaSelect, ConsultaUpdate},
    error::ErrorConsulta,
    identifiers::{escribir_columnas, escribir_identificador, resolver_columna_tipada},
    types::{CriteriosOrden, Ordenamiento, ValorColumna},
};
use crate::models::tabla::{Columna, Tabla, TipoColumna};

/// Columna usada por las tablas con posición manual.
pub(crate) const COLUMNA_ORDEN: &str = "orden";

fn clave_primaria_i64(tabla: &'static Tabla) -> Result<&'static Columna, ErrorConsulta> {
    resolver_columna_tipada(tabla, tabla.clave_primaria().nombre(), TipoColumna::I64)
}

pub(crate) fn sql_obtener_todos(
    tabla: &'static Tabla,
    orden: impl CriteriosOrden,
) -> Result<String, ErrorConsulta> {
    orden.aplicar_orden(|criterios| ConsultaSelect::de(tabla).ordenar(criterios).construir())
}

pub(crate) fn sql_obtener_por_id(
    tabla: &'static Tabla,
    para_actualizar: bool,
) -> Result<String, ErrorConsulta> {
    let consulta = ConsultaSelect::de(tabla).donde_igual::<i64>(tabla.clave_primaria().nombre());

    if para_actualizar {
        consulta.para_actualizar().construir()
    } else {
        consulta.construir()
    }
}

pub(crate) fn sql_obtener_donde<V: ValorColumna + ?Sized>(
    tabla: &'static Tabla,
    columna: &'static str,
    orden: impl CriteriosOrden,
) -> Result<String, ErrorConsulta> {
    orden.aplicar_orden(|criterios| {
        ConsultaSelect::de(tabla)
            .donde_igual::<V>(columna)
            .ordenar(criterios)
            .construir()
    })
}

pub(crate) fn sql_obtener_con_limite(
    tabla: &'static Tabla,
    orden: impl CriteriosOrden,
) -> Result<String, ErrorConsulta> {
    orden.aplicar_orden(|criterios| {
        ConsultaSelect::de(tabla)
            .ordenar(criterios)
            .limitar()
            .construir()
    })
}

pub(crate) fn sql_existe_por_id(tabla: &'static Tabla) -> Result<String, ErrorConsulta> {
    let clave = clave_primaria_i64(tabla)?;
    let mut sql = String::from("SELECT EXISTS (SELECT 1 FROM ");

    escribir_identificador(&mut sql, tabla.nombre());
    sql.push_str(" WHERE ");
    escribir_identificador(&mut sql, clave.nombre());
    sql.push_str(" = $1)");

    Ok(sql)
}

pub(crate) fn sql_eliminar_por_id(
    tabla: &'static Tabla,
    retornando: bool,
) -> Result<String, ErrorConsulta> {
    let clave = clave_primaria_i64(tabla)?;
    let mut sql = String::from("DELETE FROM ");

    escribir_identificador(&mut sql, tabla.nombre());
    sql.push_str(" WHERE ");
    escribir_identificador(&mut sql, clave.nombre());
    sql.push_str(" = $1");

    if retornando {
        sql.push_str(" RETURNING ");
        escribir_columnas(&mut sql, tabla.columnas());
    }

    Ok(sql)
}

pub(crate) fn sql_insertar(
    tabla: &'static Tabla,
    columnas: &[&'static str],
    retornar_todo: bool,
) -> Result<String, ErrorConsulta> {
    let mut consulta = ConsultaInsert::en(tabla).columnas(columnas.iter().copied());
    if retornar_todo {
        consulta = consulta.retornar_todo();
    }
    consulta.construir()
}

pub(crate) fn sql_insertar_retornando(
    tabla: &'static Tabla,
    columnas: &[&'static str],
    retornando: &[&'static str],
) -> Result<String, ErrorConsulta> {
    ConsultaInsert::en(tabla)
        .columnas(columnas.iter().copied())
        .retornando(retornando.iter().copied())
        .construir()
}

pub(crate) fn sql_actualizar_coalesce_por_id(
    tabla: &'static Tabla,
    columnas: &[&'static str],
    retornar_todo: bool,
) -> Result<String, ErrorConsulta> {
    let mut consulta = ConsultaUpdate::en(tabla);
    for &col in columnas {
        consulta = consulta.asignar_coalesce(col);
    }
    consulta = consulta.donde_clave_primaria();
    if retornar_todo {
        consulta = consulta.retornar_todo();
    }
    consulta.construir()
}

pub(crate) fn sql_actualizar_coalesce_con_timestamp_por_id(
    tabla: &'static Tabla,
    columnas: &[&'static str],
    columna_timestamp: &'static str,
    retornar_todo: bool,
) -> Result<String, ErrorConsulta> {
    let mut consulta = ConsultaUpdate::en(tabla);
    for &col in columnas {
        consulta = consulta.asignar_coalesce(col);
    }
    consulta = consulta
        .asignar_ahora(columna_timestamp)
        .donde_clave_primaria();
    if retornar_todo {
        consulta = consulta.retornar_todo();
    }
    consulta.construir()
}

#[allow(dead_code)]
pub(crate) fn sql_actualizar_directo_por_id(
    tabla: &'static Tabla,
    columnas: &[&'static str],
    retornar_todo: bool,
) -> Result<String, ErrorConsulta> {
    let mut consulta = ConsultaUpdate::en(tabla);
    for &col in columnas {
        consulta = consulta.asignar(col);
    }
    consulta = consulta.donde_clave_primaria();
    if retornar_todo {
        consulta = consulta.retornar_todo();
    }
    consulta.construir()
}

pub(crate) fn sql_bloquear_tabla(tabla: &'static Tabla) -> String {
    let mut sql = String::from("LOCK TABLE ");
    escribir_identificador(&mut sql, tabla.nombre());
    sql.push_str(" IN EXCLUSIVE MODE");
    sql
}

pub(crate) fn sql_contar(tabla: &'static Tabla) -> String {
    let mut sql = String::from("SELECT COUNT(*) FROM ");
    escribir_identificador(&mut sql, tabla.nombre());
    sql
}

pub(crate) fn sql_orden_maximo(tabla: &'static Tabla) -> Result<String, ErrorConsulta> {
    let orden = resolver_columna_tipada(tabla, COLUMNA_ORDEN, TipoColumna::I64)?;
    let mut sql = String::from("SELECT COALESCE(MAX(");

    escribir_identificador(&mut sql, orden.nombre());
    sql.push_str("), $1) + $2 FROM ");
    escribir_identificador(&mut sql, tabla.nombre());

    Ok(sql)
}

pub(crate) fn sql_asignar_orden(tabla: &'static Tabla) -> Result<String, ErrorConsulta> {
    let clave = clave_primaria_i64(tabla)?;
    let orden = resolver_columna_tipada(tabla, COLUMNA_ORDEN, TipoColumna::I64)?;
    let mut sql = String::from("UPDATE ");

    escribir_identificador(&mut sql, tabla.nombre());
    sql.push_str(" SET ");
    escribir_identificador(&mut sql, orden.nombre());
    sql.push_str(" = $1 WHERE ");
    escribir_identificador(&mut sql, clave.nombre());
    sql.push_str(" = $2");

    Ok(sql)
}

fn consulta_ordenes(tabla: &'static Tabla) -> ConsultaSelect {
    ConsultaSelect::de(tabla).columnas([tabla.clave_primaria().nombre(), COLUMNA_ORDEN])
}

pub(crate) fn sql_ordenes_para_actualizar(tabla: &'static Tabla) -> Result<String, ErrorConsulta> {
    consulta_ordenes(tabla)
        .donde_en::<i64>(tabla.clave_primaria().nombre())
        .para_actualizar()
        .construir()
}

pub(crate) fn sql_ordenes_posteriores_para_actualizar(
    tabla: &'static Tabla,
) -> Result<String, ErrorConsulta> {
    consulta_ordenes(tabla)
        .donde_mayor::<i64>(COLUMNA_ORDEN)
        .ordenar(&[Ordenamiento::asc(COLUMNA_ORDEN)])
        .para_actualizar()
        .construir()
}
