use super::{
    error::ErrorConsulta,
    identifiers::{
        escribir_columnas, escribir_identificador, escribir_parametro, resolver_columna,
        resolver_columna_actualizable, resolver_columna_insertable, resolver_columna_tipada,
    },
    types::{Ordenamiento, ValorColumna},
};
use crate::models::tabla::{Tabla, TipoColumna};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operador {
    Igual,
    Mayor,
    Cualquiera,
}

#[derive(Debug, Clone, Copy)]
struct Condicion {
    columna: &'static str,
    operador: Operador,
    tipo: TipoColumna,
    admite_nulo: bool,
}

/// SELECT sobre una única tabla con columnas explícitas.
#[derive(Debug, Clone)]
pub(crate) struct ConsultaSelect {
    tabla: &'static Tabla,
    columnas: Option<Vec<&'static str>>,
    condiciones: Vec<Condicion>,
    orden: Vec<Ordenamiento>,
    limite: bool,
    para_actualizar: bool,
}

impl ConsultaSelect {
    pub(crate) fn de(tabla: &'static Tabla) -> Self {
        Self {
            tabla,
            columnas: None,
            condiciones: Vec::new(),
            orden: Vec::new(),
            limite: false,
            para_actualizar: false,
        }
    }

    pub(crate) fn columnas(mut self, columnas: impl IntoIterator<Item = &'static str>) -> Self {
        self.columnas = Some(columnas.into_iter().collect());
        self
    }

    pub(crate) fn donde_igual<V: ValorColumna + ?Sized>(self, columna: &'static str) -> Self {
        self.condicion::<V>(columna, Operador::Igual)
    }

    pub(crate) fn donde_mayor<V: ValorColumna + ?Sized>(self, columna: &'static str) -> Self {
        self.condicion::<V>(columna, Operador::Mayor)
    }

    pub(crate) fn donde_en<V: ValorColumna + ?Sized>(self, columna: &'static str) -> Self {
        self.condicion::<V>(columna, Operador::Cualquiera)
    }

    pub(crate) fn ordenar(mut self, orden: &[Ordenamiento]) -> Self {
        self.orden.extend_from_slice(orden);
        self
    }

    pub(crate) fn limitar(mut self) -> Self {
        self.limite = true;
        self
    }

    pub(crate) fn para_actualizar(mut self) -> Self {
        self.para_actualizar = true;
        self
    }

    fn condicion<V: ValorColumna + ?Sized>(
        mut self,
        columna: &'static str,
        operador: Operador,
    ) -> Self {
        self.condiciones.push(Condicion {
            columna,
            operador,
            tipo: V::TIPO,
            admite_nulo: V::ADMITE_NULO,
        });
        self
    }

    pub(crate) fn construir(&self) -> Result<String, ErrorConsulta> {
        let tabla = self.tabla;
        let mut sql = String::from("SELECT ");

        match &self.columnas {
            None => escribir_columnas(&mut sql, tabla.columnas()),
            Some(nombres) => {
                if nombres.is_empty() {
                    return Err(ErrorConsulta::SinColumnas {
                        tabla: tabla.nombre(),
                    });
                }

                let columnas = nombres
                    .iter()
                    .map(|nombre| resolver_columna(tabla, nombre))
                    .collect::<Result<Vec<_>, _>>()?;

                escribir_columnas(&mut sql, columnas);
            }
        }

        sql.push_str(" FROM ");
        escribir_identificador(&mut sql, tabla.nombre());

        let mut parametro = 0;

        for (indice, condicion) in self.condiciones.iter().enumerate() {
            let columna = resolver_columna_tipada(tabla, condicion.columna, condicion.tipo)?;
            let comparacion_nula = condicion.admite_nulo;

            if comparacion_nula && !(columna.nullable() && condicion.operador == Operador::Igual) {
                return Err(ErrorConsulta::NuloNoPermitido {
                    tabla: tabla.nombre(),
                    columna: columna.nombre(),
                });
            }

            sql.push_str(if indice == 0 { " WHERE " } else { " AND " });
            escribir_identificador(&mut sql, columna.nombre());

            parametro += 1;

            match condicion.operador {
                Operador::Igual if comparacion_nula => sql.push_str(" IS NOT DISTINCT FROM "),
                Operador::Igual => sql.push_str(" = "),
                Operador::Mayor => sql.push_str(" > "),
                Operador::Cualquiera => sql.push_str(" = ANY("),
            }

            escribir_parametro(&mut sql, parametro);

            if condicion.operador == Operador::Cualquiera {
                sql.push(')');
            }
        }

        for (indice, criterio) in self.orden.iter().enumerate() {
            let columna = resolver_columna(tabla, criterio.columna)?;

            sql.push_str(if indice == 0 { " ORDER BY " } else { ", " });
            escribir_identificador(&mut sql, columna.nombre());
            sql.push(' ');
            sql.push_str(criterio.direccion.sql());
        }

        if self.limite {
            parametro += 1;
            sql.push_str(" LIMIT ");
            escribir_parametro(&mut sql, parametro);
        }

        if self.para_actualizar {
            sql.push_str(" FOR UPDATE");
        }

        Ok(sql)
    }
}

/// Sentencia `INSERT INTO` parametrizada con control de columnas insertables.
#[derive(Debug, Clone)]
pub(crate) struct ConsultaInsert {
    tabla: &'static Tabla,
    columnas: Vec<&'static str>,
    retornar_todo: bool,
    retornando: Option<Vec<&'static str>>,
}

impl ConsultaInsert {
    pub(crate) fn en(tabla: &'static Tabla) -> Self {
        Self {
            tabla,
            columnas: Vec::new(),
            retornar_todo: false,
            retornando: None,
        }
    }

    #[allow(dead_code)]
    pub(crate) fn columna(mut self, columna: &'static str) -> Self {
        self.columnas.push(columna);
        self
    }

    pub(crate) fn columnas(mut self, columnas: impl IntoIterator<Item = &'static str>) -> Self {
        self.columnas.extend(columnas);
        self
    }

    pub(crate) fn retornar_todo(mut self) -> Self {
        self.retornar_todo = true;
        self.retornando = None;
        self
    }

    pub(crate) fn retornando(mut self, columnas: impl IntoIterator<Item = &'static str>) -> Self {
        self.retornando = Some(columnas.into_iter().collect());
        self.retornar_todo = false;
        self
    }

    pub(crate) fn construir(&self) -> Result<String, ErrorConsulta> {
        let tabla = self.tabla;

        if self.columnas.is_empty() {
            return Err(ErrorConsulta::SinColumnas {
                tabla: tabla.nombre(),
            });
        }

        let columnas_resueltas = self
            .columnas
            .iter()
            .map(|&col| resolver_columna_insertable(tabla, col))
            .collect::<Result<Vec<_>, _>>()?;

        let mut sql = String::from("INSERT INTO ");
        escribir_identificador(&mut sql, tabla.nombre());
        sql.push_str(" (");
        escribir_columnas(&mut sql, columnas_resueltas);
        sql.push_str(") VALUES (");

        for indice in 0..self.columnas.len() {
            if indice > 0 {
                sql.push_str(", ");
            }
            escribir_parametro(&mut sql, indice + 1);
        }
        sql.push(')');

        append_returning(
            &mut sql,
            tabla,
            self.retornar_todo,
            self.retornando.as_deref(),
        )?;

        Ok(sql)
    }
}

/// Modo en que se asigna el valor a una columna en una sentencia UPDATE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModoAsignacion {
    Directo,
    Coalesce,
    Ahora,
    Nulo,
}

#[derive(Debug, Clone, Copy)]
struct Asignacion {
    columna: &'static str,
    modo: ModoAsignacion,
}

/// Sentencia `UPDATE` parametrizada con control de columnas actualizables.
#[derive(Debug, Clone)]
pub(crate) struct ConsultaUpdate {
    tabla: &'static Tabla,
    asignaciones: Vec<Asignacion>,
    condiciones: Vec<&'static str>,
    retornar_todo: bool,
    retornando: Option<Vec<&'static str>>,
}

impl ConsultaUpdate {
    pub(crate) fn en(tabla: &'static Tabla) -> Self {
        Self {
            tabla,
            asignaciones: Vec::new(),
            condiciones: Vec::new(),
            retornar_todo: false,
            retornando: None,
        }
    }

    pub(crate) fn asignar(mut self, columna: &'static str) -> Self {
        self.asignaciones.push(Asignacion {
            columna,
            modo: ModoAsignacion::Directo,
        });
        self
    }

    pub(crate) fn asignar_coalesce(mut self, columna: &'static str) -> Self {
        self.asignaciones.push(Asignacion {
            columna,
            modo: ModoAsignacion::Coalesce,
        });
        self
    }

    pub(crate) fn asignar_ahora(mut self, columna: &'static str) -> Self {
        self.asignaciones.push(Asignacion {
            columna,
            modo: ModoAsignacion::Ahora,
        });
        self
    }

    #[allow(dead_code)]
    pub(crate) fn asignar_nulo(mut self, columna: &'static str) -> Self {
        self.asignaciones.push(Asignacion {
            columna,
            modo: ModoAsignacion::Nulo,
        });
        self
    }

    pub(crate) fn donde_clave_primaria(mut self) -> Self {
        self.condiciones.push(self.tabla.clave_primaria().nombre());
        self
    }

    #[allow(dead_code)]
    pub(crate) fn donde_igual(mut self, columna: &'static str) -> Self {
        self.condiciones.push(columna);
        self
    }

    pub(crate) fn retornar_todo(mut self) -> Self {
        self.retornar_todo = true;
        self.retornando = None;
        self
    }

    #[allow(dead_code)]
    pub(crate) fn retornando(mut self, columnas: impl IntoIterator<Item = &'static str>) -> Self {
        self.retornando = Some(columnas.into_iter().collect());
        self.retornar_todo = false;
        self
    }

    pub(crate) fn construir(&self) -> Result<String, ErrorConsulta> {
        let tabla = self.tabla;

        if self.asignaciones.is_empty() {
            return Err(ErrorConsulta::SinAsignaciones {
                tabla: tabla.nombre(),
            });
        }

        for asig in &self.asignaciones {
            match asig.modo {
                ModoAsignacion::Ahora => {
                    let col = resolver_columna(tabla, asig.columna)?;
                    if !col.tipo().es_temporal() {
                        return Err(ErrorConsulta::TipoIncompatible {
                            tabla: tabla.nombre(),
                            columna: col.nombre(),
                            declarado: col.tipo(),
                            recibido: TipoColumna::TimestampTz,
                        });
                    }
                }
                ModoAsignacion::Nulo => {
                    let col = resolver_columna(tabla, asig.columna)?;
                    if !col.nullable() {
                        return Err(ErrorConsulta::NuloNoPermitido {
                            tabla: tabla.nombre(),
                            columna: col.nombre(),
                        });
                    }
                }
                ModoAsignacion::Directo | ModoAsignacion::Coalesce => {
                    resolver_columna_actualizable(tabla, asig.columna)?;
                }
            }
        }

        for &cond in &self.condiciones {
            resolver_columna(tabla, cond)?;
        }

        let mut sql = String::from("UPDATE ");
        escribir_identificador(&mut sql, tabla.nombre());
        sql.push_str(" SET ");

        let mut parametro = 0;

        for (indice, asig) in self.asignaciones.iter().enumerate() {
            if indice > 0 {
                sql.push_str(", ");
            }

            escribir_identificador(&mut sql, asig.columna);

            match asig.modo {
                ModoAsignacion::Directo => {
                    parametro += 1;
                    sql.push_str(" = ");
                    escribir_parametro(&mut sql, parametro);
                }
                ModoAsignacion::Coalesce => {
                    parametro += 1;
                    sql.push_str(" = COALESCE(");
                    escribir_parametro(&mut sql, parametro);
                    sql.push_str(", ");
                    escribir_identificador(&mut sql, asig.columna);
                    sql.push(')');
                }
                ModoAsignacion::Ahora => {
                    sql.push_str(" = NOW()");
                }
                ModoAsignacion::Nulo => {
                    sql.push_str(" = NULL");
                }
            }
        }

        for (indice, &cond) in self.condiciones.iter().enumerate() {
            sql.push_str(if indice == 0 { " WHERE " } else { " AND " });
            escribir_identificador(&mut sql, cond);
            parametro += 1;
            sql.push_str(" = ");
            escribir_parametro(&mut sql, parametro);
        }

        append_returning(
            &mut sql,
            tabla,
            self.retornar_todo,
            self.retornando.as_deref(),
        )?;

        Ok(sql)
    }
}

fn append_returning(
    sql: &mut String,
    tabla: &'static Tabla,
    retornar_todo: bool,
    retornando: Option<&[&'static str]>,
) -> Result<(), ErrorConsulta> {
    if retornar_todo {
        sql.push_str(" RETURNING ");
        escribir_columnas(sql, tabla.columnas());
    } else if let Some(columnas_retorno) = retornando {
        if columnas_retorno.is_empty() {
            return Err(ErrorConsulta::SinColumnas {
                tabla: tabla.nombre(),
            });
        }
        let resueltas = columnas_retorno
            .iter()
            .map(|&col| resolver_columna(tabla, col))
            .collect::<Result<Vec<_>, _>>()?;
        sql.push_str(" RETURNING ");
        escribir_columnas(sql, resueltas);
    }
    Ok(())
}
