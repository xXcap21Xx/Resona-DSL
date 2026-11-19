//! Fase 1: analizador léxico. Convierte el texto del programa en tokens.
//!
//! Idea general: un cursor (`i`) recorre una lista de caracteres.
//! `peek` mira el carácter actual sin consumirlo; `advance` lo consume y
//! actualiza línea y columna. El `match` de `tokenize` es el estado inicial
//! q0 de la especificación: según el primer carácter elige un subautómata.
//! Los comentarios `q1`, `q7`, ... son los estados de la sección 5.

use crate::error::CompileError;
use crate::simbolos::TablaSimbolos;
use crate::token::{Pos, Token, TokenKind, keyword};

pub struct Lexer {
    /// El programa completo, carácter por carácter.
    chars: Vec<char>,
    /// Índice del siguiente carácter por leer.
    i: usize,
    line: u32,
    col: u32,
    /// Tabla de símbolos: aquí se inserta cada identificador reconocido.
    pub simbolos: TablaSimbolos,
}

/// Estados del autómata de números (sección 5.2).
#[derive(Clone, Copy, PartialEq)]
enum EstadoNum {
    /// Parte entera. Acepta ENTERO.
    Q1,
    /// Se leyó el punto; falta al menos un dígito. No acepta.
    Q2,
    /// Parte decimal. Acepta REAL.
    Q3,
    /// Se leyó `e` o `E`. No acepta.
    Q4,
    /// Se leyó el signo del exponente. No acepta.
    Q5,
    /// Dígitos del exponente. Acepta REAL.
    Q6,
}

/// Macro `letra = [A-Za-z_]` de la especificación.
fn es_letra(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

impl Lexer {
    pub fn new(src: &str) -> Self {
        Self {
            chars: src.chars().collect(),
            i: 0,
            line: 1,
            col: 1,
            simbolos: TablaSimbolos::default(),
        }
    }

    // ---------- utilidades del cursor ----------

    /// Mira el carácter actual sin consumirlo. `None` significa fin del archivo.
    fn peek(&self) -> Option<char> {
        self.chars.get(self.i).copied()
    }

    fn pos(&self) -> Pos {
        Pos {
            line: self.line,
            col: self.col,
        }
    }

    /// Consume un carácter y actualiza línea y columna.
    fn advance(&mut self) -> Option<char> {
        // El `?` significa: si `peek` dio `None`, sal de la función con `None`.
        let c = self.peek()?;
        self.i += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }

    /// Si el carácter actual es `esperado`, lo consume y devuelve `true`.
    /// Sirve para los operadores de dos caracteres (`==`, `<=`, `&&`, ...).
    fn sigue(&mut self, esperado: char) -> bool {
        if self.peek() == Some(esperado) {
            self.advance();
            true
        } else {
            false
        }
    }

    /// El texto leído desde `inicio` hasta el cursor: el lexema.
    fn lexema(&self, inicio: usize) -> String {
        self.chars[inicio..self.i].iter().collect()
    }

    // ---------- q0: estado inicial ----------

    /// Recorre todo el texto y devuelve los tokens, o TODOS los errores léxicos.
    ///
    /// `Result` es la forma de Rust de decir "salió bien (`Ok`) o salió mal (`Err`)".
    /// Se llama una sola vez por cada `Lexer`. Si devuelve `Ok`, la lista no
    /// contiene ningún `ERROR_LEX`: la fase sintáctica solo recibe tokens válidos.
    pub fn tokenize(&mut self) -> Result<Vec<Token>, Vec<CompileError>> {
        let (tokens, errors) = self.analizar();
        if errors.is_empty() {
            Ok(tokens)
        } else {
            Err(errors)
        }
    }

    /// Igual que `tokenize`, pero entrega a la vez los tokens y los errores.
    /// Lo usan la tabla de tokens y la interfaz gráfica, que muestran ambos.
    /// `(A, B)` es una tupla: dos valores devueltos juntos.
    ///
    /// Manejo de errores: por cada lexema inválido se emite un token
    /// `ERROR_LEX` en la lista de tokens (con el texto culpable) y se guarda
    /// el mensaje en la lista de errores; después el análisis continúa.
    /// Hay exactamente un `ERROR_LEX` por cada error.
    pub fn analizar(&mut self) -> (Vec<Token>, Vec<CompileError>) {
        let mut tokens = Vec::new();
        let mut errors = Vec::new();
        loop {
            self.skip_blank();
            let pos = self.pos();
            let inicio = self.i;
            // `let ... else`: si ya no hay caracteres, se emite EOF y se termina.
            let Some(c) = self.advance() else {
                tokens.push(Token {
                    kind: TokenKind::Eof,
                    lexema: String::new(),
                    pos,
                });
                break;
            };
            // q0 elige el subautómata según el primer carácter (sección 5.1).
            let resultado = match c {
                '0'..='9' => self.number(inicio, pos),
                c if es_letra(c) => Ok(self.word(inicio, pos)),
                '"' => self.string(pos),
                // q20 → q21: `//` inicia un comentario, que se descarta.
                '/' if self.peek() == Some('/') => {
                    self.skip_comment();
                    continue;
                }
                _ => self.symbol(c, pos),
            };
            match resultado {
                Ok(kind) => tokens.push(Token {
                    kind,
                    lexema: self.lexema(inicio),
                    pos,
                }),
                // Se emite ERROR_LEX con lo que se alcanzó a leer, se guarda
                // el mensaje y se sigue con el siguiente carácter.
                Err(e) => {
                    tokens.push(Token {
                        kind: TokenKind::ErrorLex,
                        lexema: self.lexema(inicio),
                        pos,
                    });
                    errors.push(e);
                }
            }
        }
        (tokens, errors)
    }

    // ---------- q27: espacios ----------

    /// ESPACIO = blanco+     donde blanco = ' ' | '\t' | '\r' | '\n'
    /// Se descartan; `advance` cuenta los saltos de línea.
    fn skip_blank(&mut self) {
        while let Some(' ' | '\t' | '\r' | '\n') = self.peek() {
            self.advance();
        }
    }

    // ---------- q21: comentarios ----------

    /// COMENTARIO = '//' no_salto*
    /// Descarta hasta el salto de línea (sin consumirlo) o el fin del archivo.
    fn skip_comment(&mut self) {
        while self.peek().is_some_and(|c| c != '\n') {
            self.advance();
        }
    }

    // ---------- q1 a q6: números ----------

    /// ENTERO = digito+
    /// REAL   = digito+ '.' digito+ exp? | digito+ exp
    /// exp    = ('e' | 'E') ('+' | '-')? digito+
    ///
    /// Aplica la coincidencia más larga (sección 6): recuerda el último estado
    /// de aceptación y, si el autómata se detiene en un estado que no acepta,
    /// retrocede hasta ahí. Por eso `3.x` da ENTERO(3), PUNTO, ID(x).
    fn number(&mut self, inicio: usize, pos: Pos) -> Result<TokenKind, CompileError> {
        // Al entrar ya se consumió el primer dígito: estamos en q1.
        let mut estado = EstadoNum::Q1;
        let mut ultimo_fin = self.i; // cursor en el último estado de aceptación
        let mut es_real = false; // ¿ese estado era de REAL?

        while let Some(c) = self.peek() {
            // Tabla de transición de la sección 5.2: (estado, carácter) → estado.
            let siguiente = match (estado, c) {
                (EstadoNum::Q1, '0'..='9') => EstadoNum::Q1,
                (EstadoNum::Q1, '.') => EstadoNum::Q2,
                (EstadoNum::Q2 | EstadoNum::Q3, '0'..='9') => EstadoNum::Q3,
                (EstadoNum::Q1 | EstadoNum::Q3, 'e' | 'E') => EstadoNum::Q4,
                (EstadoNum::Q4, '+' | '-') => EstadoNum::Q5,
                (EstadoNum::Q4 | EstadoNum::Q5 | EstadoNum::Q6, '0'..='9') => EstadoNum::Q6,
                _ => break, // celda vacía: no hay transición
            };
            self.advance();
            estado = siguiente;
            if estado == EstadoNum::Q1 {
                ultimo_fin = self.i;
            } else if estado == EstadoNum::Q3 || estado == EstadoNum::Q6 {
                ultimo_fin = self.i;
                es_real = true;
            }
        }

        // Retroceso: devolver a la entrada los caracteres leídos de más.
        // Solo pueden ser '.', 'e', 'E', '+' o '-', nunca un salto de línea,
        // así que basta con restar columnas.
        let sobrantes = self.i - ultimo_fin;
        self.i = ultimo_fin;
        self.col -= sobrantes as u32;

        let texto = self.lexema(inicio);
        if es_real {
            // `parse` convierte texto a número; un valor infinito indica desbordamiento.
            match texto.parse::<f64>() {
                Ok(valor) if valor.is_finite() => Ok(TokenKind::Real(valor)),
                _ => Err(CompileError::new(
                    "léxico",
                    format!("el número real '{texto}' está fuera de rango"),
                    pos,
                )),
            }
        } else {
            match texto.parse::<i64>() {
                Ok(valor) => Ok(TokenKind::Entero(valor)),
                Err(_) => Err(CompileError::new(
                    "léxico",
                    format!("el número entero '{texto}' es demasiado grande"),
                    pos,
                )),
            }
        }
    }

    // ---------- q7: identificadores, reservadas y unidades ----------

    /// ID = letra (letra | digito)*
    ///
    /// Primero se lee la palabra completa y después se busca en la tabla de
    /// reservadas. Por eso `entrada` es un ID aunque empiece con `entre`.
    fn word(&mut self, inicio: usize, pos: Pos) -> TokenKind {
        while self.peek().is_some_and(|c| es_letra(c) || c.is_ascii_digit()) {
            self.advance();
        }
        let texto = self.lexema(inicio);
        match keyword(&texto) {
            Some(reservada) => reservada,
            None => {
                self.simbolos.insertar(&texto, pos);
                TokenKind::Id(texto)
            }
        }
    }

    // ---------- q24 a q26: cadenas ----------

    /// CADENA  = '"' (car_cad | escape)* '"'
    /// escape  = '\\' ('n' | 't' | '"' | '\\')
    ///
    /// Devuelve el contenido sin comillas y con los escapes ya resueltos.
    fn string(&mut self, inicio: Pos) -> Result<TokenKind, CompileError> {
        let mut texto = String::new();
        // Si hay un escape inválido se recuerda el error, pero se sigue leyendo
        // hasta la comilla de cierre para no provocar errores en cascada.
        let mut error_escape = None;
        loop {
            // q24
            match self.peek() {
                None | Some('\n') => {
                    return Err(CompileError::new(
                        "léxico",
                        "cadena sin cerrar: falta la comilla '\"' antes del fin de la línea",
                        inicio,
                    ));
                }
                Some('"') => {
                    self.advance(); // q26
                    break;
                }
                Some('\\') => {
                    let pos_escape = self.pos();
                    self.advance(); // q25
                    match self.peek() {
                        Some('n') => texto.push('\n'),
                        Some('t') => texto.push('\t'),
                        Some('"') => texto.push('"'),
                        Some('\\') => texto.push('\\'),
                        // Fin de línea o de archivo: la siguiente vuelta lo reporta.
                        None | Some('\n') => continue,
                        Some(otro) => {
                            if error_escape.is_none() {
                                error_escape = Some(CompileError::new(
                                    "léxico",
                                    format!(
                                        "escape inválido '\\{otro}': solo se permiten \\n, \\t, \\\" y \\\\"
                                    ),
                                    pos_escape,
                                ));
                            }
                        }
                    }
                    self.advance();
                }
                Some(c) => {
                    texto.push(c);
                    self.advance();
                }
            }
        }
        match error_escape {
            Some(error) => Err(error),
            None => Ok(TokenKind::Cadena(texto)),
        }
    }

    // ---------- q8 a q23: operadores y delimitadores ----------

    /// Al entrar ya se consumió `c`. En los operadores de dos caracteres,
    /// `sigue` consume el segundo solo si coincide (coincidencia más larga).
    fn symbol(&mut self, c: char, pos: Pos) -> Result<TokenKind, CompileError> {
        let kind = match c {
            // q8 '=' y q9 '=='
            '=' if self.sigue('=') => TokenKind::OpRel(String::from("==")),
            '=' => TokenKind::OpAsig,
            // q10 '<' y q11 '<='
            '<' if self.sigue('=') => TokenKind::OpRel(String::from("<=")),
            '<' => TokenKind::OpRel(String::from("<")),
            // q12 '>' y q13 '>='
            '>' if self.sigue('=') => TokenKind::OpRel(String::from(">=")),
            '>' => TokenKind::OpRel(String::from(">")),
            // q14 '!' y q15 '!='
            '!' if self.sigue('=') => TokenKind::OpRel(String::from("!=")),
            '!' => TokenKind::OpLog(String::from("!")),
            // q16 '&' no acepta; q17 '&&' sí
            '&' if self.sigue('&') => TokenKind::OpLog(String::from("&&")),
            '&' => {
                return Err(CompileError::new(
                    "léxico",
                    "'&' suelto no es un operador; ¿quisiste escribir '&&'?",
                    pos,
                ));
            }
            // q18 '|' no acepta; q19 '||' sí
            '|' if self.sigue('|') => TokenKind::OpLog(String::from("||")),
            '|' => {
                return Err(CompileError::new(
                    "léxico",
                    "'|' suelto no es un operador; ¿quisiste escribir '||'?",
                    pos,
                ));
            }
            // q20 '/' (el caso '//' ya se atendió en `tokenize`) y q22
            '/' | '+' | '-' | '*' | '^' => TokenKind::OpArit(c),
            // q23: delimitadores
            '{' => TokenKind::LlaveA,
            '}' => TokenKind::LlaveC,
            '(' => TokenKind::ParA,
            ')' => TokenKind::ParC,
            ';' => TokenKind::PuntoComa,
            '.' => TokenKind::Punto,
            // ERROR_LEX: el carácter no inicia ningún patrón.
            otro => {
                return Err(CompileError::new(
                    "léxico",
                    format!("carácter no reconocido {otro:?}"),
                    pos,
                ));
            }
        };
        Ok(kind)
    }
}
