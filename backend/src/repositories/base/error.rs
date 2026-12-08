use crate::models::tabla::TipoColumna;
use std::fmt;

/// Error al generar SQL. Indica un error de programación (una columna mal
/// escrita, un tipo de filtro incorrecto, intento de mutar columnas no
/// permitidas), nunca un dato del usuario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ErrorConsulta {
    ColumnaDesconocida {
        tabla: &'static str,
        columna: &'static str,
    },
    ColumnaNoInsertable {
        tabla: &'static str,
        columna: &'static str,
    },
    ColumnaNoActualizable {
        tabla: &'static str,
        columna: &'static str,
    },
    TipoIncompatible {
        tabla: &'static str,
        columna: &'static str,
        declarado: TipoColumna,
        recibido: TipoColumna,
    },
    NuloNoPermitido {
        tabla: &'static str,
        columna: &'static str,
    },
    SinColumnas {
        tabla: &'static str,
    },
    SinAsignaciones {
        tabla: &'static str,
    },
}

impl fmt::Display for ErrorConsulta {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorConsulta::ColumnaDesconocida { tabla, columna } => {
                write!(f, "la columna `{columna}` no está declarada en `{tabla}`")
            }
            ErrorConsulta::ColumnaNoInsertable { tabla, columna } => {
                write!(
                    f,
                    "la columna `{columna}` en `{tabla}` no admite inserciones directas"
                )
            }
            ErrorConsulta::ColumnaNoActualizable { tabla, columna } => {
                write!(
                    f,
                    "la columna `{columna}` en `{tabla}` no admite modificaciones directas"
                )
            }
            ErrorConsulta::TipoIncompatible {
                tabla,
                columna,
                declarado,
                recibido,
            } => write!(
                f,
                "`{tabla}.{columna}` es {} pero se recibió un valor {}",
                declarado.nombre_postgres(),
                recibido.nombre_postgres(),
            ),
            ErrorConsulta::NuloNoPermitido { tabla, columna } => {
                write!(
                    f,
                    "`{tabla}.{columna}` no admite valores o comparaciones NULL"
                )
            }
            ErrorConsulta::SinColumnas { tabla } => {
                write!(f, "la consulta sobre `{tabla}` no especifica columnas")
            }
            ErrorConsulta::SinAsignaciones { tabla } => {
                write!(
                    f,
                    "la sentencia UPDATE sobre `{tabla}` no incluye asignaciones"
                )
            }
        }
    }
}

impl std::error::Error for ErrorConsulta {}

/// Se integra con el manejo existente: los repositorios ya convierten
/// `sqlx::Error` en `ApiError::InternalServerError`.
impl From<ErrorConsulta> for sqlx::Error {
    fn from(error: ErrorConsulta) -> Self {
        sqlx::Error::InvalidArgument(error.to_string())
    }
}
