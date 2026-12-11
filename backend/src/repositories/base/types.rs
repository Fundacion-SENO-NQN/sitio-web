use crate::models::tabla::{Tabla, TipoColumna};
use sqlx::{FromRow, postgres::PgRow};

/// Modelo que se lee completo desde una única tabla.
///
/// Las columnas seleccionadas son exactamente las declaradas en `TABLA`, en
/// su orden. SQLx (`FromRow`) sigue siendo quien decodifica y comprueba los
/// tipos reales del modelo.
pub(crate) trait Entidad: for<'r> FromRow<'r, PgRow> + Send + Unpin {
    const TABLA: &'static Tabla;
}

/// Asocia un tipo Rust con el `TipoColumna` que le corresponde.
///
/// Permite rechazar filtros cuyo valor no coincide con el tipo declarado de
/// la columna (por ejemplo, filtrar un `BIGINT` con un `String`).
pub(crate) trait ValorColumna {
    const TIPO: TipoColumna;
    const ADMITE_NULO: bool = false;
}

macro_rules! valor_columna {
    ($($rust:ty => $tipo:ident),* $(,)?) => {
        $(impl ValorColumna for $rust {
            const TIPO: TipoColumna = TipoColumna::$tipo;
        })*
    };
}

valor_columna! {
    i16 => I16,
    i32 => I32,
    i64 => I64,
    f32 => F32,
    f64 => F64,
    String => String,
    str => String,
    bool => Bool,
    chrono::NaiveDate => Date,
    chrono::NaiveDateTime => DateTime,
    chrono::DateTime<chrono::Utc> => TimestampTz,
    uuid::Uuid => Uuid,
    serde_json::Value => Json,
}

impl<T: ValorColumna + ?Sized> ValorColumna for &T {
    const TIPO: TipoColumna = T::TIPO;
    const ADMITE_NULO: bool = T::ADMITE_NULO;
}

impl<T: ValorColumna> ValorColumna for Option<T> {
    const TIPO: TipoColumna = T::TIPO;
    const ADMITE_NULO: bool = true;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DireccionOrden {
    Asc,
    Desc,
}

impl DireccionOrden {
    pub(crate) const fn sql(self) -> &'static str {
        match self {
            DireccionOrden::Asc => "ASC",
            DireccionOrden::Desc => "DESC",
        }
    }
}

/// Criterio de ORDER BY. La columna debe estar declarada en la tabla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ordenamiento {
    pub(crate) columna: &'static str,
    pub(crate) direccion: DireccionOrden,
}

impl Ordenamiento {
    pub(crate) const fn asc(columna: &'static str) -> Self {
        Self {
            columna,
            direccion: DireccionOrden::Asc,
        }
    }

    pub(crate) const fn desc(columna: &'static str) -> Self {
        Self {
            columna,
            direccion: DireccionOrden::Desc,
        }
    }
}

/// Abstracción para aceptar ordenamientos opcionales, individuales o múltiples
/// sin asignaciones dinámicas innecesarias.
pub(crate) trait CriteriosOrden {
    fn aplicar_orden<R>(&self, f: impl FnOnce(&[Ordenamiento]) -> R) -> R;
}

impl CriteriosOrden for () {
    fn aplicar_orden<R>(&self, f: impl FnOnce(&[Ordenamiento]) -> R) -> R {
        f(&[])
    }
}

impl CriteriosOrden for Ordenamiento {
    fn aplicar_orden<R>(&self, f: impl FnOnce(&[Ordenamiento]) -> R) -> R {
        f(std::slice::from_ref(self))
    }
}

impl CriteriosOrden for Option<Ordenamiento> {
    fn aplicar_orden<R>(&self, f: impl FnOnce(&[Ordenamiento]) -> R) -> R {
        match self {
            Some(orden) => f(std::slice::from_ref(orden)),
            None => f(&[]),
        }
    }
}

impl CriteriosOrden for &[Ordenamiento] {
    fn aplicar_orden<R>(&self, f: impl FnOnce(&[Ordenamiento]) -> R) -> R {
        f(self)
    }
}

impl<const N: usize> CriteriosOrden for [Ordenamiento; N] {
    fn aplicar_orden<R>(&self, f: impl FnOnce(&[Ordenamiento]) -> R) -> R {
        f(self.as_slice())
    }
}

impl<const N: usize> CriteriosOrden for &[Ordenamiento; N] {
    fn aplicar_orden<R>(&self, f: impl FnOnce(&[Ordenamiento]) -> R) -> R {
        f(self.as_slice())
    }
}

impl CriteriosOrden for Vec<Ordenamiento> {
    fn aplicar_orden<R>(&self, f: impl FnOnce(&[Ordenamiento]) -> R) -> R {
        f(self.as_slice())
    }
}

impl CriteriosOrden for &Vec<Ordenamiento> {
    fn aplicar_orden<R>(&self, f: impl FnOnce(&[Ordenamiento]) -> R) -> R {
        f(self.as_slice())
    }
}
