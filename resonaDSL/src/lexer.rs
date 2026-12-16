//! Fase 1: analizador léxico. Convierte el texto del programa en tokens.
//!
//! Idea general: un cursor (`i`) recorre una lista de caracteres.
//! `peek` mira el carácter actual sin consumirlo; `advance` lo consume y
//! actualiza línea y columna. El `match` de `tokenize` es el estado inicial
//! q0 de la especificación: según el primer carácter elige un subautómata.
//! Los comentarios `q1`, `q7`, ... son los estados de la sección 5.

use crate::diccionario::CodigoError;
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
    /// `true` justo después de leer una cadena sin comilla de cierre.
    cadena_sin_cerrar: bool,
    /// Tabla de símbolos: aquí se inserta cada identificador, número,
    /// unidad y cadena reconocidos (ver `simbolos.rs`).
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

/// Todas las palabras reservadas, para reconocer las que están mal escritas.
const RESERVADAS: [&str; 11] = [
    "sistema",
    "masa",
    "resorte",
    "amortiguador",
    "entre",
    "y",
    "suelo",
    "si",
    "alerta",
    "simular",
    "paso",
];

/// Palabras que se parecen a una reservada (`piso` a `paso`, `mesa` a `masa`)
/// pero que son buenos nombres para una masa o un sistema: siempre son ID.
const NOMBRES_PERMITIDOS: [&str; 4] = ["piso", "peso", "mesa", "casa"];

/// Si `palabra` es una palabra reservada **mal escrita**, devuelve esa reservada.
///
/// Hay dos formas de estar mal escrita:
/// - es un recorte de la reservada: `rete` → `resorte` (ver `es_recorte`);
/// - se convierte en la reservada con muy pocos cambios: `masaa` → `masa`,
///   `rezorte` → `resorte`, `enter` → `entre` (ver `se_parecen`).
///
/// Nunca se revisan los nombres con dígitos o `_` (`masa1`, `masa_a`), los de
/// una sola letra (`x`) ni los `NOMBRES_PERMITIDOS`.
fn reservada_mal_escrita(palabra: &str) -> Option<&'static str> {
    // Las reservadas van en minúsculas: `Masa` también está mal escrita.
    let palabra = palabra.to_ascii_lowercase();
    let solo_letras = palabra.chars().all(|c| c.is_ascii_alphabetic());
    if !solo_letras || palabra.len() == 1 || NOMBRES_PERMITIDOS.contains(&palabra.as_str()) {
        return None;
    }
    // `dedup` quita las letras repetidas seguidas (`masaaa` → `masa`). Ninguna
    // reservada tiene letras dobles, así que una letra doble siempre sobra.
    let mut letras: Vec<char> = palabra.chars().collect();
    letras.dedup();
    // `find`: la primera reservada que cumple la condición.
    RESERVADAS.into_iter().find(|reservada| {
        let original: Vec<char> = reservada.chars().collect();
        es_recorte(&palabra, reservada)
            || se_parecen(&letras, &original, cambios_permitidos(&palabra, reservada))
    })
}

/// El token de la reservada que se quiso escribir con `palabra` (`resort` →
/// `PR_RESORTE`), o `None` si no es una reservada mal escrita. Lo usa la fase
/// sintáctica para seguir analizando después de un error 108.
pub fn reservada_probable(palabra: &str) -> Option<TokenKind> {
    reservada_mal_escrita(palabra).and_then(keyword)
}

/// ¿`palabra` es la reservada con letras borradas? Debe empezar con la misma
/// letra y conservar más de la mitad (`re` no cuenta: son muy pocas letras
/// para saber qué se quiso escribir).
fn es_recorte(palabra: &str, reservada: &str) -> bool {
    palabra.len() < reservada.len()
        && palabra.len() * 2 > reservada.len()
        && palabra.chars().next() == reservada.chars().next()
        && es_subsecuencia(palabra, reservada)
}

/// Cuántos cambios se toleran para decir que `palabra` es `reservada` mal
/// escrita. Mientras más corta es la reservada, menos cambios: con pocos ya
/// es otra palabra (`pisos` está a dos cambios de `paso`).
fn cambios_permitidos(palabra: &str, reservada: &str) -> usize {
    match reservada.len() {
        1 => 0, // y: solo repetida (`yy`)
        // si: con letras de más (`sii`, `sin`) o al revés (`is`). Cambiarle una
        // letra da cualquier nombre de dos letras (`ki`, `sa`): no es error.
        2 => usize::from(palabra.len() > 2 || palabra == "is"),
        3..=6 => 1, // masa, paso, entre, suelo, alerta
        _ => 2,     // sistema, resorte, simular, amortiguador
    }
}

/// ¿Se puede convertir `a` en `b` con `cambios` cambios o menos? Un cambio es
/// quitar, agregar o reemplazar una letra, o intercambiar dos vecinas.
///
/// Es recursiva: si las primeras letras son iguales, se comparan las demás;
/// si no, se gasta un cambio y se prueban las cuatro posibilidades.
fn se_parecen(a: &[char], b: &[char], cambios: usize) -> bool {
    if a.is_empty() || b.is_empty() {
        // Lo que queda de la otra palabra se agrega o se quita letra por letra.
        return a.len() + b.len() <= cambios;
    }
    if a[0] == b[0] {
        return se_parecen(&a[1..], &b[1..], cambios);
    }
    if cambios == 0 {
        return false;
    }
    let al_reves = a.len() > 1 && b.len() > 1 && a[0] == b[1] && a[1] == b[0];
    se_parecen(&a[1..], b, cambios - 1) // quitar la letra de `a`
        || se_parecen(a, &b[1..], cambios - 1) // agregar la letra de `b`
        || se_parecen(&a[1..], &b[1..], cambios - 1) // reemplazarla
        || (al_reves && se_parecen(&a[2..], &b[2..], cambios - 1)) // intercambiarlas
}

/// ¿Se puede obtener `corta` borrando letras de `larga`? Se recorre `larga`
/// una sola vez y se va tachando la siguiente letra pendiente de `corta`.
fn es_subsecuencia(corta: &str, larga: &str) -> bool {
    let mut pendientes = corta.chars().peekable();
    for c in larga.chars() {
        if pendientes.peek() == Some(&c) {
            pendientes.next();
        }
    }
    // Si se tacharon todas, `corta` estaba dentro de `larga` en orden.
    pendientes.peek().is_none()
}

impl Lexer {
    pub fn new(src: &str) -> Self {
        Self {
            chars: src.chars().collect(),
            i: 0,
            line: 1,
            col: 1,
            cadena_sin_cerrar: false,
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
    /// Lo usan la línea de comandos y la interfaz gráfica, que muestran ambos.
    /// `(A, B)` es una tupla: dos valores devueltos juntos.
    ///
    /// Manejo de errores: por cada lexema inválido se emite un token
    /// `ERROR_LEX` en la lista de tokens (con el texto culpable) y se guarda
    /// el mensaje en la lista de errores; después el análisis continúa.
    /// Al final se quitan los errores en cascada (ver `quitar_cascadas`).
    pub fn analizar(&mut self) -> (Vec<Token>, Vec<CompileError>) {
        let (tokens, errors) = self.analizar_crudo();
        let errors = self.quitar_cascadas(errors);
        (tokens, errors)
    }

    /// El recorrido del autómata: todos los tokens y todos los errores, sin
    /// filtrar cascadas (salvo el resto de una cadena partida).
    fn analizar_crudo(&mut self) -> (Vec<Token>, Vec<CompileError>) {
        let mut tokens = Vec::new();
        let mut errors: Vec<CompileError> = Vec::new();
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
                c if es_letra(c) => self.word(inicio, pos),
                '"' => self.string(pos),
                // q20 → q21: `//` inicia un comentario, que se descarta.
                '/' if self.peek() == Some('/') => {
                    self.skip_comment();
                    continue;
                }
                _ => self.symbol(c, pos),
            };
            match resultado {
                Ok(kind) => {
                    let lexema = self.lexema(inicio);
                    // Todo lexema reconocido va a la tabla de símbolos:
                    // identificadores, números, unidades, cadenas, palabras
                    // reservadas, operadores y delimitadores.
                    self.simbolos.insertar(&lexema, kind.nombre(), pos);
                    tokens.push(Token { kind, lexema, pos });
                }
                // Se emite ERROR_LEX con lo que se alcanzó a leer, se guarda
                // el mensaje y se sigue con el siguiente carácter.
                Err(e) => {
                    tokens.push(Token {
                        kind: TokenKind::ErrorLex,
                        lexema: self.lexema(inicio),
                        pos,
                    });
                    errors.push(e);
                    if self.cadena_sin_cerrar {
                        self.cadena_sin_cerrar = false;
                        if let Some(fin) = self.resto_de_cadena() {
                            self.saltar_resto_de_cadena(fin, &mut tokens);
                        }
                    }
                }
            }
        }
        (tokens, errors)
    }

    // ---------- errores en cascada ----------

    /// Quita los errores que son **consecuencia** de otro (cascada).
    ///
    /// Una sola equivocación con comillas o con `//` puede desacomodar toda
    /// una línea: si falta la comilla que abre `"hora: 10:30\n"`, el texto se
    /// lee como código y cada `:` o `\` da su propio error; si a un comentario
    /// le falta una `/`, cada acento del comentario da otro.
    ///
    /// Para cada línea con dos o más errores se prueba **una sola corrección**:
    /// quitar un carácter, poner una comilla, completar un `&&` o un `//`...
    /// (ver `mejor_correccion`). Si alguna
    /// hace desaparecer dos o más errores, todos esos venían de la misma
    /// equivocación: se reporta solo el primero (con una pista) y se descartan
    /// los demás. Los errores que la corrección no explica son independientes
    /// y se reportan todos, aunque estén en la misma línea.
    ///
    /// También se descarta el pedazo de una reservada cortada por un carácter
    /// equivocado (`sist:ma`, ver `es_pedazo_cortado`): el error es el carácter.
    fn quitar_cascadas(&self, errors: Vec<CompileError>) -> Vec<CompileError> {
        let lineas: Vec<&[char]> = self.chars.split(|&c| c == '\n').collect();
        let mut resultado = Vec::new();
        let mut k = 0;
        while k < errors.len() {
            // Errores de la misma línea: errors[k..fin].
            let linea = errors[k].pos.line;
            let mut fin = k;
            while fin < errors.len() && errors[fin].pos.line == linea {
                fin += 1;
            }
            let de_la_linea = &errors[k..fin];
            let texto = lineas.get(linea as usize - 1).copied().unwrap_or(&[]);
            let anterior = (linea >= 2).then(|| lineas[linea as usize - 2]);
            match mejor_correccion(texto, anterior, de_la_linea) {
                Some((pista, explicados)) => {
                    // El primero de los explicados es la causa: se reporta con
                    // la pista. Los demás explicados son cascada.
                    let mut causa_puesta = false;
                    for (e, explicado) in de_la_linea.iter().zip(explicados) {
                        if !explicado {
                            if !es_pedazo_cortado(e, de_la_linea, texto) {
                                resultado.push(e.clone());
                            }
                        } else if !causa_puesta {
                            causa_puesta = true;
                            let mut causa = e.clone();
                            causa.msg = format!("{} ({pista})", causa.msg);
                            resultado.push(causa);
                        }
                    }
                }
                None => {
                    for e in de_la_linea {
                        if !es_pedazo_cortado(e, de_la_linea, texto) {
                            resultado.push(e.clone());
                        }
                    }
                }
            }
            k = fin;
        }
        resultado
    }

    /// Se llama justo después de una cadena sin cerrar, con el cursor en el
    /// fin de su línea. Si alguien partió la cadena con un Enter
    /// (`alerta "hola` / `mundo";`), su resto queda en la línea siguiente,
    /// hasta la primera comilla sin `\` delante: esa comilla **cierra** la
    /// cadena, no abre otra. Devuelve el índice de esa comilla.
    ///
    /// Solo hay resto si la línea siguiente tiene un número **impar** de
    /// comillas (le sobra la que cierra la cadena de arriba). Con un número
    /// par, como en `alerta "b";`, sus comillas forman sus propias cadenas y
    /// la línea se analiza normal: devuelve `None`.
    fn resto_de_cadena(&self) -> Option<usize> {
        let mut j = self.i + 1; // salta el '\n'
        let mut primera = None;
        let mut comillas = 0;
        while let Some(&c) = self.chars.get(j) {
            match c {
                '\n' => break,
                '"' => {
                    primera.get_or_insert(j);
                    comillas += 1;
                    j += 1;
                }
                // Escape: el carácter siguiente no cuenta (salvo el fin de línea).
                '\\' if self.chars.get(j + 1) != Some(&'\n') => j += 2,
                _ => j += 1,
            }
        }
        if comillas % 2 == 1 { primera } else { None }
    }

    /// Consume el resto de una cadena partida (ver `resto_de_cadena`), hasta
    /// su comilla de cierre en `fin`, y lo emite como un `ERROR_LEX` **sin
    /// mensaje propio**: es parte del error "cadena sin cerrar" de la línea
    /// anterior (sería cascada reportarlo otra vez). Después de la comilla el
    /// análisis sigue normal.
    fn saltar_resto_de_cadena(&mut self, fin: usize, tokens: &mut Vec<Token>) {
        self.advance(); // '\n'
        let pos = self.pos();
        let inicio = self.i;
        while self.i <= fin {
            self.advance();
        }
        tokens.push(Token {
            kind: TokenKind::ErrorLex,
            lexema: self.lexema(inicio),
            pos,
        });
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
                    CodigoError::RealFueraDeRango,
                    format!("el número real '{texto}' está fuera de rango"),
                    pos,
                )),
            }
        } else {
            match texto.parse::<i64>() {
                Ok(valor) => Ok(TokenKind::Entero(valor)),
                Err(_) => Err(CompileError::new(
                    CodigoError::EnteroDemasiadoGrande,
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
    ///
    /// Si la palabra no es reservada pero es una reservada mal escrita (`rete`,
    /// `masaa`, `rezorte`), es error léxico (ver `reservada_mal_escrita`).
    fn word(&mut self, inicio: usize, pos: Pos) -> Result<TokenKind, CompileError> {
        while self.peek().is_some_and(|c| es_letra(c) || c.is_ascii_digit()) {
            self.advance();
        }
        let texto = self.lexema(inicio);
        if let Some(reservada) = keyword(&texto) {
            return Ok(reservada);
        }
        if let Some(original) = reservada_mal_escrita(&texto) {
            return Err(CompileError::new(
                CodigoError::ReservadaMalEscrita,
                format!("'{texto}' no es una palabra de Resona; ¿quisiste escribir '{original}'?"),
                pos,
            ));
        }
        // Si es ID, `analizar_crudo` lo inserta en la tabla de símbolos.
        Ok(TokenKind::Id(texto))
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
                    self.cadena_sin_cerrar = true;
                    return Err(CompileError::new(
                        CodigoError::CadenaSinCerrar,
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
                                    CodigoError::EscapeInvalido,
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
                    CodigoError::AmpersandSuelto,
                    "'&' suelto no es un operador; ¿quisiste escribir '&&'?",
                    pos,
                ));
            }
            // q18 '|' no acepta; q19 '||' sí
            '|' if self.sigue('|') => TokenKind::OpLog(String::from("||")),
            '|' => {
                return Err(CompileError::new(
                    CodigoError::BarraSuelta,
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
                    CodigoError::CaracterNoReconocido,
                    format!("carácter no reconocido {otro:?}"),
                    pos,
                ));
            }
        };
        Ok(kind)
    }
}

/// Un cambio de un solo lugar en una línea, para `mejor_correccion`.
enum Cambio {
    /// Insertar este texto en la posición dada.
    Insertar(usize, &'static str),
    /// Quitar el carácter de la posición dada.
    Quitar(usize),
    /// Reemplazar el carácter de la posición dada por otro.
    Reemplazar(usize, char),
}

impl Cambio {
    /// Aplica el cambio a una copia de la línea.
    fn aplicar(&self, texto: &[char]) -> Vec<char> {
        let mut nuevo = texto.to_vec();
        match *self {
            Cambio::Insertar(k, s) => {
                for (n, c) in s.chars().enumerate() {
                    nuevo.insert(k + n, c);
                }
            }
            Cambio::Quitar(k) => {
                nuevo.remove(k);
            }
            Cambio::Reemplazar(k, c) => nuevo[k] = c,
        }
        nuevo
    }

    /// Columna en la línea original de un error que, en la línea corregida,
    /// está en la columna `col`. `None` si cae en el texto insertado (es un
    /// error nuevo, que la línea original no tenía).
    fn columna_original(&self, col: u32) -> Option<u32> {
        match *self {
            Cambio::Insertar(k, s) => {
                let (k, n) = (k as u32, s.chars().count() as u32);
                if col <= k {
                    Some(col)
                } else if col <= k + n {
                    None
                } else {
                    Some(col - n)
                }
            }
            Cambio::Quitar(k) => Some(if col <= k as u32 { col } else { col + 1 }),
            Cambio::Reemplazar(..) => Some(col),
        }
    }
}

/// Busca la mejor **corrección única** para una línea con varios errores
/// (ver `Lexer::quitar_cascadas`). Prueba estos cambios de un solo lugar:
/// - quitar un carácter cualquiera (algo que sobra, como la `e` en `&e&` o
///   una comilla de más, que corta la cadena antes de tiempo);
/// - poner una comilla `"` justo después de `alerta`, el único lugar donde
///   van cadenas (ponerla en otro lado convertiría código en texto y
///   "explicaría" errores que en realidad son independientes);
/// - completar un `&&` o `||` al que le falta o le cambiaron un carácter;
/// - completar un `//` donde hay una `/` sola, o un carácter equivocado junto
///   a una `/`, en lugar de comentario (al inicio de la línea o después de
///   `;`, `{` o `}`);
/// - poner `//` al inicio de la línea si es la continuación del comentario
///   de la línea anterior, partido con un Enter.
///
/// Un cambio sirve si no crea errores nuevos y hace desaparecer al menos dos
/// errores de la línea. Devuelve la pista para el mensaje y, para cada error,
/// si el cambio lo explica; `None` si ningún cambio sirve.
fn mejor_correccion(
    texto: &[char],
    anterior: Option<&[char]>,
    errores: &[CompileError],
) -> Option<(String, Vec<bool>)> {
    if errores.len() < 2 {
        return None;
    }
    let comilla = || String::from("parece que falta o sobra una comilla '\"' en esta línea");
    let comentario = || String::from("¿quisiste escribir un comentario con '//'?");
    let mut cambios: Vec<(Cambio, String)> = Vec::new();
    for k in 0..=texto.len() {
        if let Some(&c) = texto.get(k) {
            let pista = if c == '"' {
                comilla()
            } else {
                format!("parece que sobra '{c}' en esta línea")
            };
            cambios.push((Cambio::Quitar(k), pista));
        }
        if despues_de_alerta(texto, k)
            || (k == primer_no_blanco(texto) && anterior.is_some_and(termina_en_alerta))
        {
            cambios.push((Cambio::Insertar(k, "\""), comilla()));
        }
        if posicion_de_comentario(texto, k) {
            if texto.get(k) == Some(&'/') && texto.get(k + 1) != Some(&'/') {
                cambios.push((Cambio::Insertar(k, "/"), comentario()));
            }
            if texto.get(k + 1) == Some(&'/') && texto.get(k + 2) != Some(&'/') {
                cambios.push((Cambio::Reemplazar(k, '/'), comentario()));
            }
        }
        for doble in ['&', '|'] {
            let antes = k > 0 && texto[k - 1] == doble;
            let despues = texto.get(k + 1) == Some(&doble);
            if k < texto.len() && texto[k] != doble && (antes || despues) {
                cambios.push((
                    Cambio::Reemplazar(k, doble),
                    format!("¿quisiste escribir '{doble}{doble}'?"),
                ));
            }
        }
    }
    // La continuación de un comentario partido se reconoce por su contenido:
    // texto (acentos, `ñ`, `:`), no código. Este cambio solo vale si todos
    // los errores que explica son de esa clase (ver `es_error_de_texto`) o una
    // palabra del texto que se parece a una reservada (`pasa`).
    let mut continuacion = None;
    if anterior.is_some_and(tiene_comentario) && !termina_sentencia(texto) && !empieza_como_codigo(texto) {
        continuacion = Some(cambios.len());
        cambios.push((
            Cambio::Insertar(primer_no_blanco(texto), "//"),
            String::from("parece la continuación del comentario de la línea anterior; ¿le falta '//'?"),
        ));
    }

    let mut mejor: Option<(usize, String, Vec<bool>)> = None;
    for (n, (cambio, pista)) in cambios.into_iter().enumerate() {
        let fuente: String = cambio.aplicar(texto).iter().collect();
        let (_, quedan) = Lexer::new(&fuente).analizar_crudo();
        // Cada error que queda debe ser uno de los originales.
        let mut siguen: Vec<(u32, &str)> = Vec::new();
        let mut nuevos = false;
        for e in &quedan {
            match cambio.columna_original(e.pos.col) {
                Some(c) if errores.iter().any(|o| o.pos.col == c && o.msg == e.msg) => {
                    siguen.push((c, e.msg.as_str()))
                }
                _ => nuevos = true,
            }
        }
        if nuevos {
            continue;
        }
        let explicados: Vec<bool> = errores
            .iter()
            .map(|o| !siguen.contains(&(o.pos.col, o.msg.as_str())))
            .collect();
        let cuantos = explicados.iter().filter(|&&x| x).count();
        let solo_texto = errores
            .iter()
            .zip(&explicados)
            .all(|(e, &x)| !x || es_error_de_texto(e) || e.codigo == CodigoError::ReservadaMalEscrita)
            && errores.iter().any(es_error_de_texto);
        if continuacion == Some(n) && !solo_texto {
            continue;
        }
        // Quitar un espacio junta dos palabras en un ID más largo (`ere selo`
        // → `ereselo`): eso no corrige una reservada mal escrita, solo la
        // esconde. Esas palabras son equivocaciones independientes.
        let quita_espacio = matches!(cambio, Cambio::Quitar(k) if texto[k].is_whitespace());
        let esconde_reservada = errores
            .iter()
            .zip(&explicados)
            .any(|(e, &x)| x && e.codigo == CodigoError::ReservadaMalEscrita);
        if quita_espacio && esconde_reservada {
            continue;
        }
        if cuantos >= 2 && mejor.as_ref().is_none_or(|m| cuantos > m.0) {
            mejor = Some((cuantos, pista, explicados));
        }
    }
    mejor.map(|(_, pista, explicados)| (pista, explicados))
}

/// Índice del primer carácter que no es espacio (o el largo, si no hay).
fn primer_no_blanco(texto: &[char]) -> usize {
    texto
        .iter()
        .position(|c| !c.is_whitespace())
        .unwrap_or(texto.len())
}

/// ¿En `k` puede empezar un comentario? Solo donde una división no tendría
/// sentido: al inicio de la línea o después de `;`, `{` o `}`.
fn posicion_de_comentario(texto: &[char], k: usize) -> bool {
    if k > 0 && texto[k - 1] == '/' {
        return false;
    }
    let antes = texto[..k.min(texto.len())]
        .iter()
        .rev()
        .find(|c| !c.is_whitespace());
    matches!(antes, None | Some(';' | '{' | '}'))
}

/// ¿La posición `k` va justo después de la palabra `alerta` (y sus espacios)?
fn despues_de_alerta(texto: &[char], k: usize) -> bool {
    let mut j = k;
    while j > 0 && texto[j - 1].is_whitespace() {
        j -= 1;
    }
    termina_en_alerta(&texto[..j])
}

/// ¿El texto termina (sin contar espacios) con la palabra `alerta`?
fn termina_en_alerta(texto: &[char]) -> bool {
    let fin = texto.len() - texto.iter().rev().take_while(|c| c.is_whitespace()).count();
    let palabra: Vec<char> = "alerta".chars().collect();
    let n = palabra.len();
    fin >= n
        && texto[fin - n..fin] == palabra[..]
        && (fin == n || !(texto[fin - n - 1].is_alphanumeric() || texto[fin - n - 1] == '_'))
}

/// ¿La línea tiene un comentario `//` (fuera de una cadena)?
fn tiene_comentario(texto: &[char]) -> bool {
    let mut en_cadena = false;
    let mut j = 0;
    while j < texto.len() {
        match texto[j] {
            '"' => en_cadena = !en_cadena,
            '\\' if en_cadena => j += 1,
            '/' if !en_cadena && texto.get(j + 1) == Some(&'/') => return true,
            _ => {}
        }
        j += 1;
    }
    false
}

/// ¿`e` es una reservada mal escrita **pegada** a otro error de la línea? En
/// `sist:ma` o `:asa` hay una sola equivocación, el `:`; el pedazo de palabra
/// que queda junto a él (`sist`, `asa`) es consecuencia.
fn es_pedazo_cortado(e: &CompileError, de_la_linea: &[CompileError], texto: &[char]) -> bool {
    if e.codigo != CodigoError::ReservadaMalEscrita {
        return false;
    }
    let inicio = e.pos.col as usize - 1;
    let letras = texto[inicio..]
        .iter()
        .take_while(|c| c.is_ascii_alphabetic())
        .count();
    de_la_linea.iter().any(|otro| {
        let lugar = otro.pos.col as usize - 1;
        // Justo antes de la palabra o justo después.
        lugar + 1 == inicio || lugar == inicio + letras
    })
}

/// ¿El error es un carácter que aparece en texto escrito, pero no en código
/// por equivocación? Letras con acento o `ñ`, y puntuación como `:`, `,`,
/// `¿`, `?`, `¡`. Sirve para reconocer un comentario partido.
fn es_error_de_texto(e: &CompileError) -> bool {
    let Some(resto) = e.msg.strip_prefix("carácter no reconocido '") else {
        return false;
    };
    match resto.chars().next() {
        Some(c) => (c.is_alphabetic() && !c.is_ascii()) || ":,¿?¡'%".contains(c),
        None => false,
    }
}

/// ¿La línea empieza como una sentencia (con una palabra como `masa` o
/// `sistema`, o con `}`)? Entonces es código, no un pedazo de comentario.
fn empieza_como_codigo(texto: &[char]) -> bool {
    let resto = &texto[primer_no_blanco(texto)..];
    if resto.first() == Some(&'}') {
        return true;
    }
    let palabra: String = resto.iter().take_while(|c| c.is_ascii_alphabetic()).collect();
    matches!(
        palabra.as_str(),
        "sistema" | "masa" | "resorte" | "amortiguador" | "si" | "simular" | "alerta"
    )
}

/// ¿La línea termina (sin contar espacios) en `;`, `{` o `}`, como el código?
/// Un pedazo de comentario partido normalmente no termina así.
fn termina_sentencia(texto: &[char]) -> bool {
    matches!(
        texto.iter().rev().find(|c| !c.is_whitespace()),
        Some(';' | '{' | '}')
    )
}
