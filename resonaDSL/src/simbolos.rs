//! Tabla de símbolos.
//!
//! Tiene **una fila por cada lexema** del programa, con su línea y columna:
//! identificadores, números, unidades, cadenas, palabras reservadas
//! (`sistema`, `masa`...), operadores (`=`, `*`, `>`...) y delimitadores
//! (`;`, `{`...). Solo quedan fuera los comentarios y los espacios, que no
//! son lexemas, y los errores léxicos.
//!
//! Se llena en dos pasos:
//! 1. **Fase léxica.** Según la especificación, el analizador léxico inserta
//!    aquí cada lexema que reconoce. En ese momento solo sabe qué token es,
//!    así que esa es su categoría (`ID`, `ENTERO`, `PR_MASA`, `OP_ASIG`...).
//!    Las reservadas, operadores y delimitadores se quedan con ella.
//! 2. **Fase sintáctica.** El parser sí sabe para qué sirve cada símbolo,
//!    porque sabe en qué regla de la gramática está: `p1` después de `masa`
//!    es una masa declarada; después de `entre` es una masa conectada. Con
//!    eso cambia la categoría (`clasificar`) y anota el valor de cada
//!    declaración (`masa p1 = 500 kg;` → `500 kg`).
//!
//! Si el análisis sintáctico se detiene por un error, lo que no alcanzó a
//! leer se queda con la categoría de la fase léxica.

use crate::token::Pos;

#[derive(Debug, Clone, PartialEq)]
pub struct Simbolo {
    /// El lexema tal como se escribió: `p1`, `2.5e5`, `kg`, `"limite"`.
    pub nombre: String,
    /// Para qué sirve en el programa: `Masa_Declarada`, `Valor_Resorte`, ...
    /// Antes de la fase sintáctica es el nombre del token (`ID`, `REAL`, ...).
    pub categoria: String,
    /// Dónde aparece.
    pub pos: Pos,
    /// Valor asignado en la declaración, escrito como en el código
    /// (`500 kg`, `900 N*s/m`). Solo lo tienen las masas, resortes y
    /// amortiguadores en la línea donde se declaran, y el nombre del sistema,
    /// cuyo valor es lo que contiene (`2 masas, 2 resortes, 1 amortiguador`).
    pub valor: Option<String>,
}

/// Lo que la fase sintáctica descubre de un símbolo: su papel y, si es una
/// declaración, su valor. El parser las junta mientras analiza y al final
/// se aplican a la tabla con `TablaSimbolos::clasificar`.
#[derive(Debug, Clone)]
pub struct Clasificacion {
    /// Posición del símbolo; con ella se encuentra su fila en la tabla.
    pub pos: Pos,
    pub categoria: &'static str,
    pub valor: Option<String>,
}

/// `Default` permite crear la tabla vacía con `TablaSimbolos::default()`.
#[derive(Debug, Default)]
pub struct TablaSimbolos {
    /// Se usa un `Vec` (lista) para conservar el orden de aparición.
    simbolos: Vec<Simbolo>,
}

impl TablaSimbolos {
    /// Agrega una aparición. `token` es el nombre del token (`ID`, `REAL`,
    /// ...), que sirve de categoría hasta que el parser la cambie.
    pub fn insertar(&mut self, nombre: &str, token: &str, pos: Pos) {
        self.simbolos.push(Simbolo {
            nombre: String::from(nombre),
            categoria: String::from(token),
            pos,
            valor: None,
        });
    }

    /// Aplica lo que descubrió la fase sintáctica. Cada aparición tiene una
    /// posición distinta, así que la posición basta para encontrar su fila.
    pub fn clasificar(&mut self, clasificaciones: &[Clasificacion]) {
        for c in clasificaciones {
            // `iter_mut().find(...)`: la primera fila que cumple la condición,
            // para poder modificarla. `if let Some(..)`: si se encontró.
            if let Some(simbolo) = self.simbolos.iter_mut().find(|s| s.pos == c.pos) {
                simbolo.categoria = String::from(c.categoria);
                if c.valor.is_some() {
                    simbolo.valor = c.valor.clone();
                }
            }
        }
    }

    /// Los símbolos en orden de aparición.
    pub fn lista(&self) -> &[Simbolo] {
        &self.simbolos
    }
}
