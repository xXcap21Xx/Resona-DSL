//! Errores del compilador, con posición y mensaje en español.

use crate::token::Pos;

#[derive(Debug, Clone)]
pub struct CompileError {
    /// Fase que detectó el error: "léxico", "sintáctico", "semántico"...
    pub phase: &'static str,
    pub msg: String,
    pub pos: Pos,
}

impl CompileError {
    pub fn new(phase: &'static str, msg: impl Into<String>, pos: Pos) -> Self {
        Self {
            phase,
            msg: msg.into(),
            pos,
        }
    }

    /// Muestra el error con la línea del código y un `^` bajo la columna.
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
            "error {}: {}\n  --> {}:{}:{}\n   |\n{:>3}| {}\n   | {}^",
            self.phase, self.msg, file, self.pos.line, self.pos.col, self.pos.line, line, sangria
        )
    }
}
