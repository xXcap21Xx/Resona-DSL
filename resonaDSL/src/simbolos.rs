//! Tabla de símbolos.
//!
//! Según la especificación, cada vez que el analizador léxico reconoce un
//! `ID` inserta su lexema aquí: el nombre, dónde apareció por primera vez y
//! cuántas veces se usa. El valor todavía no se conoce en esa fase; se
//! agrega después del análisis sintáctico con `registrar_valores`, que
//! recorre el árbol buscando las declaraciones (`masa p1 = 500 kg;`).

use crate::ast::{Elemento, Sistema};
use crate::token::Pos;

#[derive(Debug, Clone, PartialEq)]
pub struct Simbolo {
    pub nombre: String,
    /// Posición de la primera aparición.
    pub pos: Pos,
    /// Cuántas veces aparece en el programa.
    pub usos: u32,
    /// Valor asignado en su declaración, escrito como en el código
    /// (`500 kg`, `900 N*s/m`). `None` si el símbolo no tiene valor (el
    /// nombre del sistema, una propiedad como `desp`) o si todavía no se
    /// hizo el análisis sintáctico.
    pub valor: Option<String>,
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
            valor: None,
        });
    }

    /// Recorre el árbol sintáctico y anota el valor de cada masa, resorte y
    /// amortiguador declarado. Se llama solo si el análisis sintáctico salió bien.
    pub fn registrar_valores(&mut self, sistema: &Sistema) {
        for elemento in &sistema.elementos {
            // `|` junta los tres casos: los tres tienen `nombre` y `valor`.
            let (nombre, valor) = match elemento {
                Elemento::Masa { nombre, valor, .. }
                | Elemento::Resorte { nombre, valor, .. }
                | Elemento::Amortiguador { nombre, valor, .. } => (nombre, valor),
                // `si` y `simular` no declaran nombres.
                Elemento::Si(_) | Elemento::Simular { .. } => continue,
            };
            self.asignar_valor(nombre, valor.infijo());
        }
    }

    /// Guarda el valor del símbolo `nombre`. Si se declaró dos veces se queda
    /// el de la primera declaración, igual que la posición.
    fn asignar_valor(&mut self, nombre: &str, valor: String) {
        for simbolo in &mut self.simbolos {
            if simbolo.nombre == nombre {
                if simbolo.valor.is_none() {
                    simbolo.valor = Some(valor);
                }
                return;
            }
        }
    }

    /// Los símbolos en orden de aparición.
    pub fn lista(&self) -> &[Simbolo] {
        &self.simbolos
    }
}
