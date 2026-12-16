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

    /// El patrón del token como expresión regular (ER): la columna «Patrón»
    /// de la tabla de tokens. Solo describe la clase; quien reconoce los
    /// lexemas es el autómata escrito a mano en `lexer.rs`.
    ///
    /// `r"..."` es un texto donde `\` se escribe tal cual, sin duplicarla;
    /// con `r#"..."#` además puede llevar comillas adentro.
    pub fn patron(&self) -> &'static str {
        match self {
            TokenKind::PrSistema => "sistema",
            TokenKind::PrMasa => "masa",
            TokenKind::PrResorte => "resorte",
            TokenKind::PrAmortiguador => "amortiguador",
            TokenKind::PrEntre => "entre",
            TokenKind::PrY => "y",
            TokenKind::PrSuelo => "suelo",
            TokenKind::PrSi => "si",
            TokenKind::PrAlerta => "alerta",
            TokenKind::PrSimular => "simular",
            TokenKind::PrPaso => "paso",
            TokenKind::Unidad(_) => "kg|g|m|cm|mm|s|ms|N|kN|Hz",
            TokenKind::Id(_) => "[A-Za-z_][A-Za-z_0-9]*",
            TokenKind::Real(_) => r"[0-9]+(\.[0-9]+([eE][+-]?[0-9]+)?|[eE][+-]?[0-9]+)",
            TokenKind::Entero(_) => "[0-9]+",
            TokenKind::Cadena(_) => r#""([^"\\\n]|\\[nt"\\])*""#,
            TokenKind::OpRel(_) => "==|!=|<=|>=|<|>",
            TokenKind::OpLog(_) => r"&&|\|\||!",
            TokenKind::OpAsig => "=",
            TokenKind::OpArit(_) => r"[+\-*/^]",
            TokenKind::LlaveA => r"\{",
            TokenKind::LlaveC => r"\}",
            TokenKind::ParA => r"\(",
            TokenKind::ParC => r"\)",
            TokenKind::PuntoComa => ";",
            TokenKind::Punto => r"\.",
            // No tiene una ER: se emite cuando ya no quedan caracteres.
            TokenKind::Eof => "fin de archivo",
            // `.` es cualquier carácter que no inicia otro patrón (error 101);
            // los demás errores léxicos (102 a 108) marcan un lexema inválido.
            TokenKind::ErrorLex => ". (cualquier otro) o lexema inválido",
        }
    }

    /// Lo que hace el analizador léxico al reconocer este token: la columna
    /// «Acción» de la tabla de tokens. Siempre es devolver el token con su
    /// lexema: `return Token(ID, lexema)`. EOF no tiene lexema, y ERROR_LEX
    /// además reporta el error (con línea y columna).
    pub fn accion(&self) -> String {
        match self {
            TokenKind::Eof => String::from("return Token(EOF, \"\")"),
            TokenKind::ErrorLex => String::from("reportar error; return Token(ERROR_LEX, lexema)"),
            _ => format!("return Token({}, lexema)", self.nombre()),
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

/// Una fila de la tabla de tokens: una clase y los lexemas del programa que
/// pertenecen a ella.
#[derive(Debug, Clone)]
pub struct FilaToken {
    /// 1 es la más alta. Varias clases pueden compartirla.
    pub prioridad: usize,
    /// La clase. Su atributo va vacío: la fila no es de un lexema concreto.
    /// `None` es la fila de ESPACIO, que el analizador descarta sin emitir
    /// un token; por eso no existe en `TokenKind`.
    pub kind: Option<TokenKind>,
    /// Los lexemas de esta clase, sin repetir y en orden de aparición.
    pub lexemas: Vec<String>,
}

impl FilaToken {
    /// Columna «Token».
    pub fn nombre(&self) -> &'static str {
        self.kind.as_ref().map_or("ESPACIO", TokenKind::nombre)
    }

    /// Columna «Patrón (ER)».
    pub fn patron(&self) -> &'static str {
        self.kind.as_ref().map_or(r"[ \t\n\r]+", TokenKind::patron)
    }

    /// Columna «Acción».
    pub fn accion(&self) -> String {
        match &self.kind {
            Some(kind) => kind.accion(),
            None => String::from("descartar (ignorar)"),
        }
    }

    /// Columna «Lexemas en tu código»: `p1, p2, k1`, o `—` si no hay ninguno.
    pub fn texto_lexemas(&self) -> String {
        if self.kind.is_none() {
            String::from("— (no genera token)")
        } else if self.lexemas.is_empty() {
            String::from("—")
        } else {
            self.lexemas.join(", ")
        }
    }
}

/// Qué significa la columna «Prior.»; se muestra encima de la tabla de tokens.
pub const SIGNIFICADO_PRIORIDAD: &str = "Prioridad: orden de evaluación cuando dos patrones coinciden. Mayor prioridad = se evalúa primero (1 es la mayor). Los tokens con el mismo número nunca coinciden entre sí.";

/// Todas las clases de tokens: cada lista interna es un nivel de prioridad,
/// de mayor a menor.
///
/// Primero gana el lexema más largo (`<=` es un solo token, no `<` y `=`). La
/// prioridad desempata cuando dos patrones aceptan el **mismo** lexema: `masa`
/// y `kg` también cumplen el patrón de ID, por eso las reservadas y las
/// unidades van antes. `ERROR_LEX` va al final: solo si no hubo otro.
///
/// Las clases de un nivel comparten prioridad porque entre ellas nunca hay
/// empate: ningún lexema completo cumple dos de sus patrones (`5` es ENTERO y
/// `5.0` es REAL; `=` es OP_ASIG y `==` es OP_REL).
fn clases_por_prioridad() -> Vec<Vec<Option<TokenKind>>> {
    vec![
        // 1: palabras reservadas
        vec![
            Some(TokenKind::PrSistema),
            Some(TokenKind::PrMasa),
            Some(TokenKind::PrResorte),
            Some(TokenKind::PrAmortiguador),
            Some(TokenKind::PrEntre),
            Some(TokenKind::PrY),
            Some(TokenKind::PrSuelo),
            Some(TokenKind::PrSi),
            Some(TokenKind::PrAlerta),
            Some(TokenKind::PrSimular),
            Some(TokenKind::PrPaso),
        ],
        // 2: unidades
        vec![Some(TokenKind::Unidad(String::new()))],
        // 3: identificadores
        vec![Some(TokenKind::Id(String::new()))],
        // 4: números y cadenas
        vec![
            Some(TokenKind::Real(0.0)),
            Some(TokenKind::Entero(0)),
            Some(TokenKind::Cadena(String::new())),
        ],
        // 5: operadores y delimitadores
        vec![
            Some(TokenKind::OpRel(String::new())),
            Some(TokenKind::OpLog(String::new())),
            Some(TokenKind::OpAsig),
            Some(TokenKind::OpArit('+')),
            Some(TokenKind::LlaveA),
            Some(TokenKind::LlaveC),
            Some(TokenKind::ParA),
            Some(TokenKind::ParC),
            Some(TokenKind::PuntoComa),
            Some(TokenKind::Punto),
        ],
        // 6: ESPACIO (no es un token, ver `FilaToken::kind`)
        vec![None],
        // 7 y 8: fin del archivo y errores
        vec![Some(TokenKind::Eof)],
        vec![Some(TokenKind::ErrorLex)],
    ]
}

/// La tabla de tokens: una fila por cada clase, aunque el programa no la use
/// (entonces `lexemas` queda vacío).
pub fn tabla_de_tokens(tokens: &[Token]) -> Vec<FilaToken> {
    let mut filas = Vec::new();
    // `enumerate` entrega cada nivel junto con su número (desde 0).
    for (n, clases) in clases_por_prioridad().into_iter().enumerate() {
        for kind in clases {
            let lexemas = match &kind {
                Some(kind) => lexemas_de(kind, tokens),
                None => Vec::new(),
            };
            filas.push(FilaToken {
                prioridad: n + 1,
                kind,
                lexemas,
            });
        }
    }
    filas
}

/// Los lexemas del programa que son de la clase `kind`, sin repetir.
fn lexemas_de(kind: &TokenKind, tokens: &[Token]) -> Vec<String> {
    let mut lexemas: Vec<String> = Vec::new();
    for t in tokens {
        // `trim_end` quita el `\r` que una cadena sin cerrar arrastra en
        // los archivos de Windows y que descuadra la tabla en la terminal.
        // EOF no tiene lexema: se muestra una descripción en su lugar.
        let lexema = match t.kind {
            TokenKind::Eof => "fin del archivo",
            _ => t.lexema.trim_end(),
        };
        if t.kind.nombre() == kind.nombre() && !lexemas.iter().any(|l| l == lexema) {
            lexemas.push(String::from(lexema));
        }
    }
    lexemas
}
