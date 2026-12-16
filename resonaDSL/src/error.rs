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

    /// Resumen de una lista de errores, contados por fase:
    /// `1 error léxico`, `3 errores sintácticos` o
    /// `4 errores: 2 léxicos y 2 sintácticos`.
    /// Las dos fases corren siempre, así que puede haber errores de ambas.
    pub fn resumen(errores: &[CompileError]) -> String {
        let lexicos = errores.iter().filter(|e| e.phase == "léxico").count();
        let sintacticos = errores.len() - lexicos;
        // "léxico" → "léxicos", pero "error" → "errores".
        let plural = |n: usize| if n == 1 { "" } else { "s" };
        let errores_de = |n: usize| if n == 1 { "error" } else { "errores" };
        match (lexicos, sintacticos) {
            (n, 0) => format!("{n} {} léxico{}", errores_de(n), plural(n)),
            (0, n) => format!("{n} {} sintáctico{}", errores_de(n), plural(n)),
            (l, s) => format!(
                "{} errores: {l} léxico{} y {s} sintáctico{}",
                l + s,
                plural(l),
                plural(s)
            ),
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
