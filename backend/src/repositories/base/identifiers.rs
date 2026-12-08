use super::error::ErrorConsulta;
use crate::models::tabla::{Columna, Tabla, TipoColumna};
use std::fmt::Write;

/// Palabras reservadas de PostgreSQL (incluye las que sólo pueden ser
/// nombres de función o tipo). Ordenadas para búsqueda binaria.
const PALABRAS_RESERVADAS: &[&str] = &[
    "all",
    "analyse",
    "analyze",
    "and",
    "any",
    "array",
    "as",
    "asc",
    "asymmetric",
    "authorization",
    "binary",
    "both",
    "case",
    "cast",
    "check",
    "collate",
    "collation",
    "column",
    "concurrently",
    "constraint",
    "create",
    "cross",
    "current_catalog",
    "current_date",
    "current_role",
    "current_schema",
    "current_time",
    "current_timestamp",
    "current_user",
    "default",
    "deferrable",
    "desc",
    "distinct",
    "do",
    "else",
    "end",
    "except",
    "false",
    "fetch",
    "for",
    "foreign",
    "freeze",
    "from",
    "full",
    "grant",
    "group",
    "having",
    "ilike",
    "in",
    "initially",
    "inner",
    "intersect",
    "into",
    "is",
    "isnull",
    "join",
    "lateral",
    "leading",
    "left",
    "like",
    "limit",
    "localtime",
    "localtimestamp",
    "natural",
    "not",
    "notnull",
    "null",
    "offset",
    "on",
    "only",
    "or",
    "order",
    "outer",
    "overlaps",
    "placing",
    "primary",
    "references",
    "returning",
    "right",
    "select",
    "session_user",
    "similar",
    "some",
    "symmetric",
    "system_user",
    "table",
    "tablesample",
    "then",
    "to",
    "trailing",
    "true",
    "union",
    "unique",
    "user",
    "using",
    "variadic",
    "verbose",
    "when",
    "where",
    "window",
    "with",
];

/// Escribe un identificador ya validado por los metadatos.
///
/// Sólo contiene `[a-z0-9_]`, así que citarlo no requiere escapar nada.
pub(crate) fn escribir_identificador(sql: &mut String, nombre: &'static str) {
    if PALABRAS_RESERVADAS.binary_search(&nombre).is_ok() {
        sql.push('"');
        sql.push_str(nombre);
        sql.push('"');
    } else {
        sql.push_str(nombre);
    }
}

pub(crate) fn escribir_columnas(
    sql: &mut String,
    columnas: impl IntoIterator<Item = &'static Columna>,
) {
    for (indice, columna) in columnas.into_iter().enumerate() {
        if indice > 0 {
            sql.push_str(", ");
        }

        escribir_identificador(sql, columna.nombre());
    }
}

pub(super) fn escribir_parametro(sql: &mut String, numero: usize) {
    let _ = write!(sql, "${numero}");
}

pub(crate) fn resolver_columna(
    tabla: &'static Tabla,
    nombre: &'static str,
) -> Result<&'static Columna, ErrorConsulta> {
    tabla
        .columna(nombre)
        .ok_or(ErrorConsulta::ColumnaDesconocida {
            tabla: tabla.nombre(),
            columna: nombre,
        })
}

pub(crate) fn resolver_columna_insertable(
    tabla: &'static Tabla,
    nombre: &'static str,
) -> Result<&'static Columna, ErrorConsulta> {
    let columna = resolver_columna(tabla, nombre)?;

    if !columna.es_insertable() {
        return Err(ErrorConsulta::ColumnaNoInsertable {
            tabla: tabla.nombre(),
            columna: nombre,
        });
    }

    Ok(columna)
}

pub(crate) fn resolver_columna_actualizable(
    tabla: &'static Tabla,
    nombre: &'static str,
) -> Result<&'static Columna, ErrorConsulta> {
    let columna = resolver_columna(tabla, nombre)?;

    if !columna.es_actualizable() {
        return Err(ErrorConsulta::ColumnaNoActualizable {
            tabla: tabla.nombre(),
            columna: nombre,
        });
    }

    Ok(columna)
}

pub(super) fn resolver_columna_tipada(
    tabla: &'static Tabla,
    nombre: &'static str,
    tipo: TipoColumna,
) -> Result<&'static Columna, ErrorConsulta> {
    let columna = resolver_columna(tabla, nombre)?;

    if columna.tipo() != tipo {
        return Err(ErrorConsulta::TipoIncompatible {
            tabla: tabla.nombre(),
            columna: columna.nombre(),
            declarado: columna.tipo(),
            recibido: tipo,
        });
    }

    Ok(columna)
}

/// Lista explícita de columnas de una tabla (`id, nombre, ...`).
#[allow(dead_code)]
pub(crate) fn lista_columnas(tabla: &'static Tabla) -> String {
    let mut sql = String::new();
    escribir_columnas(&mut sql, tabla.columnas());
    sql
}
