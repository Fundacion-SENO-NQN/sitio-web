/* ==========================================================
   DEFINICIONES DE TABLAS
   ----------------------------------------------------------
   Único lugar donde se declaran las tablas usadas por las
   operaciones genéricas de `repositories::base`.

   Las columnas, su orden, su tipo y su mutabilidad reflejan
   el esquema existente tal como lo leen los modelos y las
   consultas originales de cada repositorio. Al agregar una
   columna a un modelo `Entidad`, hay que agregarla aquí.

   Al ser `static`, cada `Tabla::nueva` se evalúa al
   compilar: un identificador inválido, una columna repetida
   o una clave primaria inexistente no compilan.
========================================================== */

use super::base::Entidad;
use crate::models::{
    bingo::Bingo,
    equipo::Equipo,
    logro::Logro,
    metodo_donacion::MetodoDonacion,
    role::Role,
    service::Service,
    tabla::{Columna, Tabla, TipoColumna as Tipo},
};

/* ==========================================================
   CONTENIDO INSTITUCIONAL
========================================================== */

pub static EQUIPO: Tabla = Tabla::nueva(
    "equipo",
    "id",
    &[
        Columna::inmutable("id", Tipo::I64),
        Columna::requerida("orden", Tipo::I64),
        Columna::requerida("nombre", Tipo::String),
        Columna::requerida("apellido", Tipo::String),
        Columna::requerida("puesto", Tipo::String),
        Columna::requerida("descripcion", Tipo::String),
        Columna::inmutable("created_at", Tipo::TimestampTz),
    ],
);

/// Sin `Entidad`: `Evento` incluye columnas de `url_eventos` (LEFT JOIN).
pub static EVENTOS: Tabla = Tabla::nueva(
    "eventos",
    "id",
    &[
        Columna::inmutable("id", Tipo::I64),
        Columna::inmutable("created_at", Tipo::TimestampTz),
        Columna::requerida("titulo", Tipo::String),
        Columna::requerida("descripcion", Tipo::String),
        Columna::solo_insercion("orden", Tipo::I64),
        Columna::opcional("lugar", Tipo::String),
        Columna::opcional("fecha", Tipo::String),
        Columna::opcional("horario", Tipo::String),
        Columna::requerida("cant_img", Tipo::I64),
        Columna::opcional("url_id", Tipo::I64),
    ],
);

pub static LOGROS: Tabla = Tabla::nueva(
    "logros",
    "id",
    &[
        Columna::inmutable("id", Tipo::I64),
        Columna::solo_insercion("orden", Tipo::I64),
        Columna::requerida("titulo", Tipo::String),
        Columna::requerida("contenido", Tipo::String),
        Columna::requerida("image_count", Tipo::I16),
        Columna::inmutable("created_at", Tipo::TimestampTz),
    ],
);

/// Sin `Entidad`: los destacados se exponen como `Logro` mediante JOIN.
pub static LOGROS_FAV: Tabla = Tabla::nueva(
    "logros_fav",
    "id",
    &[
        Columna::inmutable("id", Tipo::I64),
        Columna::requerida("logro_id", Tipo::I64),
        Columna::requerida("orden", Tipo::I64),
        Columna::inmutable("created_at", Tipo::TimestampTz),
    ],
);

/// Sin `Entidad`: `Noticia` incluye columnas de `url_noticias` (LEFT JOIN).
pub static NOTICIAS: Tabla = Tabla::nueva(
    "noticias",
    "id",
    &[
        Columna::inmutable("id", Tipo::I64),
        Columna::inmutable("created_at", Tipo::TimestampTz),
        Columna::requerida("fecha", Tipo::String),
        Columna::requerida("titulo", Tipo::String),
        Columna::solo_insercion("orden", Tipo::I64),
        Columna::requerida("contenido", Tipo::String),
        Columna::requerida("cant_img", Tipo::I64),
        Columna::opcional("url_id", Tipo::I64),
    ],
);

/* ==========================================================
   DONACIONES
========================================================== */

pub static METODO_DONACION: Tabla = Tabla::nueva(
    "metodo_donacion",
    "id",
    &[
        Columna::inmutable("id", Tipo::I64),
        Columna::requerida("nombre", Tipo::String),
        Columna::requerida("descripcion", Tipo::String),
        Columna::inmutable("created_at", Tipo::TimestampTz),
        Columna::inmutable("updated_at", Tipo::TimestampTz),
    ],
);

/// Su `Entidad` es la fila privada de `repositories::metodo_donacion`, que
/// incluye `metodo_donacion_id` para agrupar.
pub static INFORMACION_DONACION: Tabla = Tabla::nueva(
    "informacion_donacion",
    "id",
    &[
        Columna::inmutable("id", Tipo::I64),
        Columna::requerida("titulo", Tipo::String),
        Columna::requerida("valor", Tipo::String),
        Columna::inmutable("created_at", Tipo::TimestampTz),
        Columna::inmutable("updated_at", Tipo::TimestampTz),
        Columna::solo_insercion("metodo_donacion_id", Tipo::I64),
    ],
);

/* ==========================================================
   BINGO
========================================================== */

pub static BINGOS: Tabla = Tabla::nueva(
    "bingos",
    "id",
    &[
        Columna::inmutable("id", Tipo::I64),
        Columna::requerida("name", Tipo::String),
        Columna::requerida("last_name", Tipo::String),
        Columna::requerida("phone", Tipo::String),
        Columna::opcional("neighborhood", Tipo::String),
        Columna::opcional("collection_date", Tipo::String),
        Columna::opcional("collection_locate", Tipo::String),
        Columna::requerida("start_month", Tipo::I16),
        Columna::opcional("locality", Tipo::String),
        Columna::requerida("quote", Tipo::I16),
        Columna::requerida("nro_bingo", Tipo::I16),
        Columna::requerida("late_payment_notice", Tipo::I16),
        Columna::opcional("address", Tipo::String),
        Columna::inmutable("created_at", Tipo::TimestampTz),
        Columna::opcional("seller", Tipo::String),
        Columna::requerida("cancelled", Tipo::Bool),
    ],
);

/* ==========================================================
   ROLES Y SERVICIOS
========================================================== */

pub static ROLES: Tabla = Tabla::nueva(
    "roles",
    "id",
    &[
        Columna::inmutable("id", Tipo::I64),
        Columna::requerida("name", Tipo::String),
        Columna::inmutable("created_at", Tipo::TimestampTz),
    ],
);

pub static SERVICES: Tabla = Tabla::nueva(
    "services",
    "id",
    &[
        Columna::inmutable("id", Tipo::I64),
        Columna::requerida("name", Tipo::String),
        Columna::requerida("titulo", Tipo::String),
        Columna::requerida("url", Tipo::String),
        Columna::inmutable("created_at", Tipo::TimestampTz),
    ],
);

pub static USERS: Tabla = Tabla::nueva(
    "users",
    "id",
    &[
        Columna::inmutable("id", Tipo::I64),
        Columna::requerida("username", Tipo::String),
        Columna::requerida("email", Tipo::String),
        Columna::requerida("name", Tipo::String),
        Columna::requerida("last_name", Tipo::String),
        Columna::requerida("password_hash", Tipo::String),
        Columna::requerida("role_id", Tipo::I64),
        Columna::inmutable("auth_version", Tipo::I64),
        Columna::requerida("active", Tipo::Bool),
        Columna::inmutable("created_at", Tipo::TimestampTz),
    ],
);

/* ==========================================================
   VOLUNTARIADO
========================================================== */

pub static SOLICITUDES_VOLUNTARIADO: Tabla = Tabla::nueva(
    "solicitudes_voluntariado",
    "id",
    &[
        Columna::inmutable("id", Tipo::I64),
        Columna::requerida("nombre", Tipo::String),
        Columna::requerida("apellido", Tipo::String),
        Columna::requerida("localidad", Tipo::String),
        Columna::requerida("email", Tipo::String),
        Columna::requerida("tipo", Tipo::String),
        Columna::requerida("descripcion", Tipo::String),
        Columna::requerida("acepta_contacto", Tipo::Bool),
        Columna::requerida("email_estado", Tipo::String),
        Columna::opcional("email_error", Tipo::String),
        Columna::opcional("email_enviado_at", Tipo::TimestampTz),
        Columna::inmutable("created_at", Tipo::TimestampTz),
    ],
);

/* ==========================================================
   MODELOS ASOCIADOS
========================================================== */

impl Entidad for Equipo {
    const TABLA: &'static Tabla = &EQUIPO;
}

impl Entidad for Logro {
    const TABLA: &'static Tabla = &LOGROS;
}

impl Entidad for MetodoDonacion {
    const TABLA: &'static Tabla = &METODO_DONACION;
}

impl Entidad for Bingo {
    const TABLA: &'static Tabla = &BINGOS;
}

impl Entidad for Role {
    const TABLA: &'static Tabla = &ROLES;
}

impl Entidad for Service {
    const TABLA: &'static Tabla = &SERVICES;
}
