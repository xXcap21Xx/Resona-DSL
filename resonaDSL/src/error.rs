//! Errores del compilador, con código, posición y mensaje en español.

use crate::diccionario::CodigoError;
use crate::token::Pos;

#[derive(Debug, Clone)]
pub struct CompileError {
    /// Clave del error en el diccionario (`src/diccionario.rs`).
    pub codigo: CodigoError,
    /// Fase que detectó el error: "léxico", "sintáctico", "semántico"...
    pub phase: &'static str,
    pub msg: String,
    pub pos: Pos,
}

impl CompileError {
    /// La fase sale del diccionario: cada código pertenece a una sola fase.
    pub fn new(codigo: CodigoError, msg: impl Into<String>, pos: Pos) -> Self {
        Self {
            codigo,
            phase: codigo.entrada().fase,
            msg: msg.into(),
            pos,
        }
    }

    /// Muestra el error con su código, la línea del código y un `^` bajo la columna.
    pub fn render(&self, src: &str, file: &str) -> String {
        let line = src.lines().nth(self.pos.line as usize - 1).unwrap_or("");
        // Sangría del `^`: se copian los tabuladores de la línea para que
        // el `^` quede alineado aunque el código use tabuladores.
        let sangria: String = line
            .chars()
            .take(self.pos.col as usize - 1)
            .map(|c| if c == '\t' { '\t' } else { ' ' })
            .collect();
        format!(
            "error {} {}: {}\n  --> {}:{}:{}\n   |\n{:>3}| {}\n   | {}^",
            self.phase,
            self.codigo.entrada().codigo,
            self.msg,
            file,
            self.pos.line,
            self.pos.col,
            self.pos.line,
            line,
            sangria
        )
    }
}
