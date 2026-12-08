mod builders;
mod error;
mod executors;
mod identifiers;
mod sql;
mod types;

#[allow(unused_imports)]
pub(crate) use builders::{ConsultaInsert, ConsultaSelect, ConsultaUpdate, ModoAsignacion};
pub(crate) use error::ErrorConsulta;
#[allow(unused_imports)]
pub(crate) use executors::{
    asignar_orden, bloquear_tabla, contar, eliminar_por_id, eliminar_por_id_retornando,
    existe_por_id, obtener_con_limite, obtener_donde, obtener_ordenes_para_actualizar,
    obtener_ordenes_posteriores_para_actualizar, obtener_por_id, obtener_por_id_para_actualizar,
    obtener_todos, orden_maximo,
};
#[allow(unused_imports)]
pub(crate) use identifiers::{
    escribir_columnas, escribir_identificador, lista_columnas, resolver_columna,
    resolver_columna_actualizable, resolver_columna_insertable,
};
#[allow(unused_imports)]
pub(crate) use sql::{
    COLUMNA_ORDEN, sql_actualizar_coalesce_con_timestamp_por_id, sql_actualizar_coalesce_por_id,
    sql_actualizar_directo_por_id, sql_asignar_orden, sql_bloquear_tabla, sql_contar,
    sql_eliminar_por_id, sql_existe_por_id, sql_insertar, sql_insertar_retornando,
    sql_obtener_con_limite, sql_obtener_donde, sql_obtener_por_id, sql_obtener_todos,
    sql_orden_maximo, sql_ordenes_para_actualizar, sql_ordenes_posteriores_para_actualizar,
};
#[allow(unused_imports)]
pub(crate) use types::{CriteriosOrden, DireccionOrden, Entidad, Ordenamiento, ValorColumna};

#[cfg(test)]
#[path = "../base_tests.rs"]
mod tests;
