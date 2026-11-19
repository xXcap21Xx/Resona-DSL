//! Tabla de símbolos de la fase léxica.
//!
//! Según la especificación, cada vez que el analizador reconoce un `ID`
//! inserta su lexema aquí. En esta fase solo se guarda el nombre, dónde
//! apareció por primera vez y cuántas veces se usa. Las fases posteriores
//! agregarán más datos (qué es: masa, resorte, amortiguador; su valor; ...).

use crate::token::Pos;

#[derive(Debug, Clone, PartialEq)]
pub struct Simbolo {
    pub nombre: String,
    /// Posición de la primera aparición.
    pub pos: Pos,
    /// Cuántas veces aparece en el programa.
    pub usos: u32,
}

/// `Default` permite crear la tabla vacía con `TablaSimbolos::default()`.
#[derive(Debug, Default)]
pub struct TablaSimbolos {
    /// Se usa un `Vec` (lista) para conservar el orden de aparición.
    simbolos: Vec<Simbolo>,
}

impl TablaSimbolos {
    /// Inserta el identificador si es nuevo; si ya existía, solo cuenta el uso.
    pub fn insertar(&mut self, nombre: &str, pos: Pos) {
        for simbolo in &mut self.simbolos {
            if simbolo.nombre == nombre {
                simbolo.usos += 1;
                return;
            }
        }
        self.simbolos.push(Simbolo {
            nombre: String::from(nombre),
            pos,
            usos: 1,
        });
    }

    /// Los símbolos en orden de aparición.
    pub fn lista(&self) -> &[Simbolo] {
        &self.simbolos
    }
}
