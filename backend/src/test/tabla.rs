use crate::models::tabla::{Columna, Tabla, TipoColumna, es_identificador_valido};

static PRUEBA: Tabla = Tabla::nueva(
    "prueba",
    "id",
    &[
        Columna::inmutable("id", TipoColumna::I64),
        Columna::requerida("nombre", TipoColumna::String),
        Columna::opcional("detalle", TipoColumna::String),
        Columna::solo_insercion("posicion", TipoColumna::I64),
    ],
);

#[test]
fn conserva_orden_y_nulabilidad() {
    let nombres: Vec<_> = PRUEBA.columnas().iter().map(Columna::nombre).collect();

    assert_eq!(nombres, ["id", "nombre", "detalle", "posicion"]);
    assert!(!PRUEBA.columna("nombre").unwrap().nullable());
    assert!(PRUEBA.columna("detalle").unwrap().nullable());
    assert_eq!(PRUEBA.clave_primaria().nombre(), "id");
    assert_eq!(PRUEBA.clave_primaria().tipo(), TipoColumna::I64);
}

#[test]
fn respeta_reglas_de_mutabilidad() {
    let id = PRUEBA.columna("id").unwrap();
    assert!(!id.es_insertable());
    assert!(!id.es_actualizable());

    let nombre = PRUEBA.columna("nombre").unwrap();
    assert!(nombre.es_insertable());
    assert!(nombre.es_actualizable());

    let posicion = PRUEBA.columna("posicion").unwrap();
    assert!(posicion.es_insertable());
    assert!(!posicion.es_actualizable());

    let insertables: Vec<_> = PRUEBA.columnas_insertables().map(Columna::nombre).collect();
    assert_eq!(insertables, ["nombre", "detalle", "posicion"]);

    let actualizables: Vec<_> = PRUEBA
        .columnas_actualizables()
        .map(Columna::nombre)
        .collect();
    assert_eq!(actualizables, ["nombre", "detalle"]);
}

#[test]
fn busca_solo_columnas_declaradas() {
    assert!(PRUEBA.columna("nombre").is_some());
    assert!(PRUEBA.columna("NOMBRE").is_none());
    assert!(PRUEBA.columna("nombre; DROP TABLE prueba").is_none());
}

#[test]
fn valida_identificadores() {
    for valido in ["id", "created_at", "_interno", "col2", "order"] {
        assert!(es_identificador_valido(valido), "{valido}");
    }

    for invalido in [
        "",
        "1col",
        "Nombre",
        "nombre apellido",
        "nombre;",
        "\"id\"",
        "public.bingos",
        "id--",
        "ñandú",
        &"a".repeat(64),
    ] {
        assert!(!es_identificador_valido(invalido), "{invalido}");
    }
}

#[test]
#[should_panic(expected = "columna declarada dos veces")]
fn rechaza_columnas_repetidas() {
    static COLUMNAS: [Columna; 2] = [
        Columna::requerida("id", TipoColumna::I64),
        Columna::requerida("id", TipoColumna::I64),
    ];

    let _ = Tabla::nueva("repetida", "id", &COLUMNAS);
}

#[test]
#[should_panic(expected = "la tabla debe declarar columnas")]
fn rechaza_tabla_sin_columnas() {
    let _ = Tabla::nueva("vacia", "id", &[]);
}

#[test]
#[should_panic(expected = "la clave primaria debe ser una columna declarada")]
fn rechaza_clave_primaria_inexistente() {
    static COLUMNAS: [Columna; 1] = [Columna::requerida("id", TipoColumna::I64)];

    let _ = Tabla::nueva("sin_clave", "codigo", &COLUMNAS);
}

#[test]
#[should_panic(expected = "nombre de tabla inválido")]
fn rechaza_nombre_de_tabla_invalido() {
    static COLUMNAS: [Columna; 1] = [Columna::requerida("id", TipoColumna::I64)];

    let _ = Tabla::nueva("equipo; DROP TABLE equipo", "id", &COLUMNAS);
}
