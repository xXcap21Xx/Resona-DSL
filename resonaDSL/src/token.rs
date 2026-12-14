//! Tokens de Resona (sección 3 de la especificación léxica).
//!
//! Recordatorio de los tres conceptos:
//! - **Token**: la clase (por ejemplo `REAL`).
//! - **Patrón**: la expresión regular que describe la clase.
//! - **Lexema**: el texto concreto del programa (por ejemplo `2.5e5`).

/// Posición en el código fuente. La primera línea y la primera columna son 1.
///
/// `#[derive(...)]` le pide a Rust que escriba por nosotros funciones comunes:
/// `Debug` (imprimir con `{:?}`), `Clone`/`Copy` (copiar el valor),
/// `PartialEq`/`Eq` (comparar con `==`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pos {
    pub line: u32,
    pub col: u32,
}

/// La clase de un token, con su atributo cuando lo tiene.
///
/// Un `enum` de Rust es una lista de variantes; cada variante puede cargar
/// datos. Por ejemplo `Real(f64)` es "un token REAL que lleva un número".
#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // --- 3.1 Palabras reservadas ---
    PrSistema,
    PrMasa,
    PrResorte,
    PrAmortiguador,
    PrEntre,
    PrY,
    PrSuelo,
    PrSi,
    PrAlerta,
    PrSimular,
    PrPaso,
    /// Unidad física; el atributo es su símbolo: `kg`, `N`, `m`, ...
    Unidad(String),

    // --- 3.2 Identificadores y literales ---
    /// Identificador; el atributo es el nombre (también va a la tabla de símbolos).
    Id(String),
    /// Entero ya convertido a número.
    Entero(i64),
    /// Real ya convertido a número (`2.5e5` se guarda como `250000.0`).
    Real(f64),
    /// Cadena sin comillas y con los escapes ya resueltos.
    Cadena(String),

    // --- 3.3 Operadores ---
    /// `+`, `-`, `*`, `/` o `^`.
    OpArit(char),
    /// `==`, `!=`, `<`, `<=`, `>` o `>=`.
    OpRel(String),
    /// `&&`, `||` o `!`.
    OpLog(String),
    /// `=`.
    OpAsig,

    // --- 3.4 Delimitadores ---
    LlaveA,
    LlaveC,
    ParA,
    ParC,
    PuntoComa,
    Punto,

    /// Lexema que no corresponde a ningún patrón (`ERROR_LEX` en la
    /// especificación). El texto culpable queda en el campo `lexema` del token
    /// y la explicación en la lista de errores del analizador.
    ErrorLex,

    /// Fin del archivo. No está en la especificación léxica: lo agrega el
    /// analizador para que la fase sintáctica sepa dónde termina la entrada.
    Eof,
}

impl TokenKind {
    /// Nombre del token tal como aparece en la especificación (`PR_MASA`, `ID`, ...).
    ///
    /// `&'static str` es un texto fijo que vive dentro del programa compilado.
    pub fn nombre(&self) -> &'static str {
        match self {
            TokenKind::PrSistema => "PR_SISTEMA",
            TokenKind::PrMasa => "PR_MASA",
            TokenKind::PrResorte => "PR_RESORTE",
            TokenKind::PrAmortiguador => "PR_AMORTIGUADOR",
            TokenKind::PrEntre => "PR_ENTRE",
            TokenKind::PrY => "PR_Y",
            TokenKind::PrSuelo => "PR_SUELO",
            TokenKind::PrSi => "PR_SI",
            TokenKind::PrAlerta => "PR_ALERTA",
            TokenKind::PrSimular => "PR_SIMULAR",
            TokenKind::PrPaso => "PR_PASO",
            TokenKind::Unidad(_) => "UNIDAD",
            TokenKind::Id(_) => "ID",
            TokenKind::Entero(_) => "ENTERO",
            TokenKind::Real(_) => "REAL",
            TokenKind::Cadena(_) => "CADENA",
            TokenKind::OpArit(_) => "OP_ARIT",
            TokenKind::OpRel(_) => "OP_REL",
            TokenKind::OpLog(_) => "OP_LOG",
            TokenKind::OpAsig => "OP_ASIG",
            TokenKind::LlaveA => "LLAVE_A",
            TokenKind::LlaveC => "LLAVE_C",
            TokenKind::ParA => "PAR_A",
            TokenKind::ParC => "PAR_C",
            TokenKind::PuntoComa => "PUNTOCOMA",
            TokenKind::Punto => "PUNTO",
            TokenKind::ErrorLex => "ERROR_LEX",
            TokenKind::Eof => "EOF",
        }
    }

    /// Valor del atributo como texto, o `—` si el token no lleva atributo.
    pub fn atributo(&self) -> String {
        match self {
            // `{s:?}` imprime el texto entre comillas y con los escapes visibles.
            TokenKind::Unidad(s) | TokenKind::Id(s) | TokenKind::Cadena(s) => format!("{s:?}"),
            TokenKind::OpRel(s) | TokenKind::OpLog(s) => format!("{s:?}"),
            TokenKind::OpArit(c) => format!("\"{c}\""),
            TokenKind::Entero(n) => format!("{n}"),
            // `{x:?}` conserva el punto decimal: 250000.0 en lugar de 250000.
            TokenKind::Real(x) => format!("{x:?}"),
            _ => String::from("—"),
        }
    }

    /// Lo que hace el analizador léxico al reconocer este token: la columna
    /// «Acción» de la tabla de tokens de la especificación (sección 3).
    pub fn accion(&self) -> String {
        let base = match self {
            TokenKind::Unidad(_) | TokenKind::OpArit(_) => {
                format!("Emitir {} con el símbolo como atributo", self.nombre())
            }
            TokenKind::OpRel(_) | TokenKind::OpLog(_) => {
                format!("Emitir {} con el operador como atributo", self.nombre())
            }
            TokenKind::Id(_) => String::from("Consultar la tabla de reservadas; si no está, emitir ID"),
            TokenKind::Entero(_) => String::from("Convertir a entero y emitir ENTERO"),
            TokenKind::Real(_) => String::from("Convertir a real y emitir REAL"),
            TokenKind::Cadena(_) => String::from("Quitar las comillas, resolver los escapes y emitir CADENA"),
            TokenKind::ErrorLex => {
                String::from("Reportar error con línea y columna y seguir con el siguiente carácter")
            }
            // EOF no está en la especificación; lo agrega el analizador.
            TokenKind::Eof => String::from("Emitir EOF para avisar a la fase sintáctica"),
            // Palabras reservadas, `=` y delimitadores: solo se emiten.
            _ => format!("Emitir {}", self.nombre()),
        };
        // Todo lexema válido se inserta además en la tabla de símbolos (ver
        // `analizar_crudo` en el lexer). ERROR_LEX y EOF no son lexemas válidos.
        match self {
            TokenKind::ErrorLex | TokenKind::Eof => base,
            _ => format!("{base} e insertar el lexema en la tabla de símbolos"),
        }
    }
}

/// Un token completo: su clase, el lexema original y dónde empieza.
#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub lexema: String,
    pub pos: Pos,
}

/// Tabla de palabras reservadas y unidades (sección 5.3).
///
/// Recibe el lexema completo que reconoció el autómata de identificadores.
/// Devuelve `Some(token)` si es reservada o unidad, y `None` si es un ID común.
/// `Option` es la forma de Rust de decir "puede haber un valor o no".
pub fn keyword(word: &str) -> Option<TokenKind> {
    match word {
        "sistema" => Some(TokenKind::PrSistema),
        "masa" => Some(TokenKind::PrMasa),
        "resorte" => Some(TokenKind::PrResorte),
        "amortiguador" => Some(TokenKind::PrAmortiguador),
        "entre" => Some(TokenKind::PrEntre),
        "y" => Some(TokenKind::PrY),
        "suelo" => Some(TokenKind::PrSuelo),
        "si" => Some(TokenKind::PrSi),
        "alerta" => Some(TokenKind::PrAlerta),
        "simular" => Some(TokenKind::PrSimular),
        "paso" => Some(TokenKind::PrPaso),
        "kg" | "g" | "m" | "cm" | "mm" | "s" | "ms" | "N" | "kN" | "Hz" => {
            Some(TokenKind::Unidad(String::from(word)))
        }
        _ => None,
    }
}
