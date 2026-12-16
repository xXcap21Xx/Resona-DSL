//! Fase 2: analizador sintáctico. Convierte la lista de tokens en un AST.
//!
//! Es un parser **descendente recursivo**: hay una función por cada regla de
//! `gramatica.ebnf`, con la regla copiada en su comentario. Cómo se traduce
//! cada parte de una regla a código:
//!
//! - una opción `a | b` es un `match` sobre el token actual (`peek`);
//! - una repetición `{ x }` es un ciclo `while`/`loop`;
//! - un opcional `[ x ]` es un `if`;
//! - un token entre comillas se consume con `expect`;
//! - el nombre de otra regla es una llamada a su función.
//!
//! La precedencia de los operadores sale de qué función llama a cuál: la de
//! menor precedencia (`condicion`) llama a la siguiente, y así hasta
//! `primario`. Cuanto más abajo está una regla, más fuerte se liga.
//!
//! Recuperación de errores en **modo pánico**: al encontrar un error se
//! guarda, se descartan tokens hasta un punto seguro (`sincronizar`) y se
//! sigue analizando, para reportar todos los errores de una vez.
//!
//! El parser también corre si hubo errores léxicos (ver
//! `Parser::con_errores_lexicos`), para que un `;` que falta se reporte junto
//! con una reservada mal escrita y no hasta la siguiente compilación.

use crate::ast::{Accion, Elemento, Expr, FactorUnidad, Nodo, OpBinario, OpUnario, Si, Sistema};
use crate::diccionario::CodigoError;
use crate::error::CompileError;
use crate::lexer::reservada_probable;
use crate::simbolos::{Clasificacion, TablaSimbolos};
use crate::token::{Pos, Token, TokenKind};

/// El resultado de analizar una regla: el nodo, o el error que lo impidió.
type PResult<T> = Result<T, CompileError>;

/// Máximo de niveles anidados: paréntesis, signos `-`/`!` seguidos, `^`
/// encadenados y bloques `si` uno dentro de otro.
///
/// Cada nivel es una llamada recursiva más, y cada llamada ocupa espacio en
/// la pila del programa (1 MB en Windows). Sin este límite, un programa con
/// ~120 paréntesis anidados hacía que el compilador se cayera ("stack
/// overflow") en vez de reportar un error. Ningún programa real se acerca a 64.
const MAX_ANIDAMIENTO: usize = 64;

/// Máximo de operadores en una sentencia. Acota la altura del árbol: una
/// suma de 20 000 términos no anida paréntesis, pero produce un árbol tan
/// alto que recorrerlo (para dibujarlo o liberarlo) también llenaba la pila.
const MAX_OPERADORES: usize = 256;

pub struct Parser {
    /// Los tokens de la fase léxica. El último siempre es `Eof`.
    tokens: Vec<Token>,
    /// Índice del token actual.
    i: usize,
    /// Errores ya reportados (el análisis continúa después de cada uno).
    errors: Vec<CompileError>,
    /// Niveles anidados en este momento (ver `MAX_ANIDAMIENTO`).
    profundidad: usize,
    /// Operadores leídos en la sentencia actual (ver `MAX_OPERADORES`).
    operadores: usize,
    /// Si se está analizando un **pedazo sobrante** de una sentencia rota
    /// (ver `recuperar`), el índice de su primer token. Un error en sus dos
    /// primeros tokens es consecuencia del error anterior y no se reporta.
    pedazo_sobrante: Option<usize>,
    /// `true` si la sentencia del último error era un `si` (ver `recuperar`).
    ultimo_fallo_si: bool,
    /// El papel de cada símbolo que se va reconociendo; al final se pasa a
    /// la tabla de símbolos (ver `analizar`).
    clasificaciones: Vec<Clasificacion>,
    /// Categoría de los números que aparezcan: depende de la sentencia donde
    /// están (`Valor_Masa` dentro de `masa p1 = ...`).
    contexto: &'static str,
    /// Posiciones donde un error sintáctico sería consecuencia de un error
    /// léxico (ver `con_errores_lexicos`): los `ERROR_LEX` que se cambiaron
    /// por otro token y el token que sigue a uno que se quitó.
    posiciones_dudosas: Vec<Pos>,
    /// Líneas con un `ERROR_LEX` que se quitó: no se sabe qué se quiso
    /// escribir, así que sus errores sintácticos no se reportan.
    lineas_dudosas: Vec<u32>,
    /// `{` que faltan (ver `expect_llave`): la posición del token donde se
    /// notó la falta y la posición donde debía ir la llave.
    llaves_faltantes: Vec<(Pos, Pos)>,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            i: 0,
            errors: Vec::new(),
            profundidad: 0,
            operadores: 0,
            pedazo_sobrante: None,
            ultimo_fallo_si: false,
            clasificaciones: Vec::new(),
            contexto: "Valor",
            posiciones_dudosas: Vec::new(),
            lineas_dudosas: Vec::new(),
            llaves_faltantes: Vec::new(),
        }
    }

    /// Como `new`, pero para tokens que pueden traer `ERROR_LEX`. Así la fase
    /// sintáctica revisa el programa aunque tenga errores léxicos y se
    /// reportan **todos** los errores de una vez.
    ///
    /// Cada `ERROR_LEX` se cambia por el token que casi seguro se quiso
    /// escribir, según el error léxico que provocó:
    /// - reservada mal escrita (`resort`) → la reservada (`resorte`);
    /// - `&` o `|` sueltos → `&&` o `||`;
    /// - número fuera de rango → un número;
    /// - cadena con un escape inválido → una cadena.
    ///
    /// Los demás (un carácter que no es del lenguaje, una cadena sin cerrar o
    /// el pedazo de un error en cascada) se quitan, y su línea queda como
    /// **dudosa**: no se sabe qué se quiso escribir ahí, así que un error
    /// sintáctico en esa línea sería consecuencia del léxico y no se reporta.
    /// Tampoco uno en el token que sigue al quitado, aunque esté en la línea
    /// de abajo: una cadena sin cerrar se come la `}` de su bloque
    /// (`alerta "hola; }`) y el error saldría en la sentencia siguiente.
    pub fn con_errores_lexicos(tokens: Vec<Token>, errores_lexicos: &[CompileError]) -> Self {
        let mut posiciones_dudosas = Vec::new();
        let mut lineas_dudosas = Vec::new();
        let mut limpios = Vec::new();
        // ¿El token anterior era un ERROR_LEX que se quitó?
        let mut despues_de_quitado = false;
        for mut t in tokens {
            if t.kind != TokenKind::ErrorLex {
                if despues_de_quitado {
                    posiciones_dudosas.push(t.pos);
                    despues_de_quitado = false;
                }
                limpios.push(t);
                continue;
            }
            // El error léxico que cae dentro de este lexema (el de un escape
            // inválido apunta a la `\`, no al inicio de la cadena).
            let fin = t.pos.col + t.lexema.chars().count() as u32;
            let codigo = errores_lexicos
                .iter()
                .find(|e| e.pos.line == t.pos.line && (t.pos.col..fin).contains(&e.pos.col))
                .map(|e| e.codigo);
            let reparado = match codigo {
                Some(CodigoError::ReservadaMalEscrita) => reservada_probable(&t.lexema),
                Some(CodigoError::AmpersandSuelto) => Some(TokenKind::OpLog(String::from("&&"))),
                Some(CodigoError::BarraSuelta) => Some(TokenKind::OpLog(String::from("||"))),
                Some(CodigoError::EnteroDemasiadoGrande) => Some(TokenKind::Entero(0)),
                Some(CodigoError::RealFueraDeRango) => Some(TokenKind::Real(0.0)),
                Some(CodigoError::EscapeInvalido) => Some(TokenKind::Cadena(String::new())),
                _ => None,
            };
            match reparado {
                Some(kind) => {
                    t.kind = kind;
                    posiciones_dudosas.push(t.pos);
                    limpios.push(t);
                }
                None => {
                    lineas_dudosas.push(t.pos.line);
                    despues_de_quitado = true;
                }
            }
        }
        let mut parser = Parser::new(limpios);
        parser.posiciones_dudosas = posiciones_dudosas;
        parser.lineas_dudosas = lineas_dudosas;
        parser
    }

    /// Quita los errores sintácticos que son consecuencia de un error léxico
    /// (ver `con_errores_lexicos`): los que caen en una línea dudosa o en una
    /// posición dudosa. Ejemplo: en `masa mas = 1 kg;`, `mas` se repara como
    /// `masa` y faltaría el nombre de la masa justo ahí.
    fn quitar_consecuencias_lexicas(&mut self) {
        let posiciones = &self.posiciones_dudosas;
        let lineas = &self.lineas_dudosas;
        self.errors
            .retain(|e| !lineas.contains(&e.pos.line) && !posiciones.contains(&e.pos));
    }

    // ---------- utilidades del cursor ----------

    /// El token actual, sin consumirlo.
    fn current(&self) -> &Token {
        &self.tokens[self.i]
    }

    /// La clase del token actual, sin consumirlo.
    fn peek(&self) -> &TokenKind {
        &self.current().kind
    }

    /// La clase del token que sigue al actual. Solo la usa `unidad`, que es
    /// el único lugar de la gramática que necesita mirar 2 tokens adelante.
    fn peek2(&self) -> &TokenKind {
        // Si no hay siguiente, el actual es `Eof`: se devuelve ese mismo.
        let j = (self.i + 1).min(self.tokens.len() - 1);
        &self.tokens[j].kind
    }

    /// Consume el token actual y lo devuelve. Se devuelve una copia
    /// (`clone`) para no pelear con el borrow checker de Rust; los tokens
    /// son pequeños, así que copiar es barato. En `Eof` no avanza.
    fn advance(&mut self) -> Token {
        let t = self.tokens[self.i].clone();
        if t.kind != TokenKind::Eof {
            self.i += 1;
        }
        t
    }

    /// ¿El token actual es de esta clase? Ignora el atributo: `Id("x")`
    /// coincide con cualquier `Id`. `discriminant` compara solo la variante.
    fn check(&self, kind: &TokenKind) -> bool {
        std::mem::discriminant(self.peek()) == std::mem::discriminant(kind)
    }

    /// ¿El token actual es el operador aritmético `c`?
    fn es_arit(&self, c: char) -> bool {
        matches!(self.peek(), TokenKind::OpArit(x) if *x == c)
    }

    /// ¿El token actual es el operador lógico `op`?
    fn es_log(&self, op: &str) -> bool {
        matches!(self.peek(), TokenKind::OpLog(x) if x == op)
    }

    /// Si el token actual es de la clase `kind` lo consume; si no, es error.
    /// `que` describe lo esperado para el mensaje, por ejemplo `"'='"`.
    fn expect(&mut self, kind: TokenKind, que: &str) -> PResult<Token> {
        if self.check(&kind) {
            Ok(self.advance())
        } else {
            Err(self.error_esperaba(que))
        }
    }

    /// Consume un identificador y devuelve su nombre. `categoria` es su
    /// papel en la tabla de símbolos (`Masa_Declarada`, `Propiedad`, ...).
    fn expect_id(&mut self, que: &str, categoria: &'static str) -> PResult<String> {
        match self.peek().clone() {
            TokenKind::Id(nombre) => {
                let pos = self.advance().pos;
                self.clasificar(pos, categoria);
                Ok(nombre)
            }
            _ => Err(self.error_esperaba(que)),
        }
    }

    // ---------- tabla de símbolos ----------

    /// Anota el papel del símbolo que está en `pos`.
    fn clasificar(&mut self, pos: Pos, categoria: &'static str) {
        self.clasificaciones.push(Clasificacion {
            pos,
            categoria,
            valor: None,
        });
    }

    /// El texto original de los tokens desde el índice `inicio` hasta el
    /// actual (sin incluirlo), tal como se escribió: `2.5e5 N/m` y no
    /// `250000 N/m`. Se arma con el lexema de cada token; entre dos tokens de
    /// la misma línea se ponen tantos espacios como columnas los separan, y
    /// si el siguiente está en otra línea, un solo espacio.
    fn texto_desde(&self, inicio: usize) -> String {
        let mut texto = String::new();
        // Dónde terminó el token anterior (línea y columna siguiente a él).
        let mut fin_anterior: Option<Pos> = None;
        for t in &self.tokens[inicio..self.i] {
            if let Some(fin) = fin_anterior {
                if t.pos.line == fin.line {
                    let espacios = t.pos.col.saturating_sub(fin.col) as usize;
                    texto.push_str(&" ".repeat(espacios));
                } else {
                    texto.push(' ');
                }
            }
            texto.push_str(&t.lexema);
            fin_anterior = Some(Pos {
                line: t.pos.line,
                col: t.pos.col + t.lexema.chars().count() as u32,
            });
        }
        texto
    }

    /// Anota el valor de una declaración completa en la fila de su nombre,
    /// que está en `pos`: `500 kg` para `masa p1 = 500 kg;` (escrito como en
    /// el código, ver `texto_desde`), o el contenido
    /// del sistema (`2 masas, 2 resortes, 1 amortiguador`) para su nombre.
    fn anotar_valor(&mut self, pos: Pos, categoria: &'static str, valor: String) {
        self.clasificaciones.push(Clasificacion {
            pos,
            categoria,
            valor: Some(valor),
        });
    }

    /// Consume el `;` que cierra una sentencia. Si falta, el error se marca
    /// justo después del token anterior (donde debía ir el `;`) y no en el
    /// token siguiente, que muchas veces ya está en otra línea.
    fn expect_punto_coma(&mut self) -> PResult<()> {
        if self.check(&TokenKind::PuntoComa) {
            self.advance();
            return Ok(());
        }
        let pos = match self.i.checked_sub(1) {
            Some(j) => {
                let anterior = &self.tokens[j];
                Pos {
                    line: anterior.pos.line,
                    col: anterior.pos.col + anterior.lexema.chars().count() as u32,
                }
            }
            None => self.current().pos,
        };
        Err(CompileError::new(
            CodigoError::FaltaPuntoYComa,
            format!(
                "falta ';' al final de la sentencia (después venía {})",
                describir(self.current())
            ),
            pos,
        ))
    }

    /// Consume la `{` que abre un bloque (`que`: "el sistema", "el bloque
    /// del 'si'"). Si falta, el error es el 201 de siempre, pero se marca
    /// justo después del token anterior, como el `;` que falta: la `{` siempre
    /// va inmediatamente después del nombre del sistema o del `)` del `si`.
    ///
    /// Solo se mueve si la `{` de verdad no está. Si está más adelante en la
    /// cabecera (`si (a > 1) basura {`), lo que hay es un token que sobra y
    /// el error se queda en él. `linea` es como en `buscar_llave_de_cabecera`.
    ///
    /// El error sale con la posición del token, porque la recuperación de
    /// errores se guía por ella; la posición final se pone al terminar (ver
    /// `reubicar_llaves_faltantes`).
    fn expect_llave(&mut self, que: &str, linea: Option<u32>) -> PResult<Pos> {
        if self.check(&TokenKind::LlaveA) {
            return Ok(self.advance().pos);
        }
        if self.llave_de_cabecera(linea).is_none()
            && let Some(j) = self.i.checked_sub(1)
        {
            let anterior = &self.tokens[j];
            let donde_iba = Pos {
                line: anterior.pos.line,
                col: anterior.pos.col + anterior.lexema.chars().count() as u32,
            };
            self.llaves_faltantes.push((self.current().pos, donde_iba));
        }
        Err(self.error_esperaba(&format!("'{{' para abrir {que}")))
    }

    /// Pasa cada error de una `{` que falta (ver `expect_llave`) al lugar
    /// donde debía ir la llave. Se hace al final del análisis para que la
    /// recuperación de errores y el filtro de cascadas trabajen con la
    /// posición del token, igual que con cualquier otro error.
    fn reubicar_llaves_faltantes(&mut self) {
        for error in &mut self.errors {
            let faltante = self
                .llaves_faltantes
                .iter()
                .find(|(token, _)| error.codigo == CodigoError::SeEsperaba && *token == error.pos);
            if let Some((_, donde_iba)) = faltante {
                error.pos = *donde_iba;
            }
        }
    }

    /// Consume la `}` que cierra un bloque abierto en `abierto`.
    fn cerrar_bloque(&mut self, que: &str, abierto: Pos) -> PResult<()> {
        if self.check(&TokenKind::LlaveC) {
            self.advance();
            return Ok(());
        }
        // Si el bloque se abrió en una línea con un error léxico que se quitó,
        // lo más probable es que ese error se haya comido la `}`
        // (`{ alerta "hola; }`): que falte es consecuencia del léxico.
        if self.lineas_dudosas.contains(&abierto.line) {
            self.posiciones_dudosas.push(self.current().pos);
        }
        Err(self.error(
            CodigoError::FaltaLlave,
            format!(
                "falta '}}' para cerrar {que} abierto en la línea {} (se encontró {})",
                abierto.line,
                describir(self.current())
            ),
        ))
    }

    /// Error en la posición del token actual. El token culpable **no** se
    /// consume, para que el `^` del mensaje apunte a él.
    /// `codigo` es la clave del error en el diccionario (`src/diccionario.rs`).
    fn error(&self, codigo: CodigoError, msg: String) -> CompileError {
        CompileError::new(codigo, msg, self.current().pos)
    }

    /// El error más común: "se esperaba X, pero se encontró Y" (código 201).
    fn error_esperaba(&self, que: &str) -> CompileError {
        self.esperaba(CodigoError::SeEsperaba, que)
    }

    /// "Se esperaba X, pero se encontró Y" con un código más específico que
    /// el 201, por ejemplo cuando falta una expresión (206).
    fn esperaba(&self, codigo: CodigoError, que: &str) -> CompileError {
        self.error(
            codigo,
            format!(
                "se esperaba {que}, pero se encontró {}",
                describir(self.current())
            ),
        )
    }

    // ---------- límites ----------

    /// Analiza la regla `regla` un nivel más adentro. Se usa en cada lugar
    /// donde la gramática se llama a sí misma: `(`, `-`, `!`, `^` y un `si`
    /// dentro de otro. Si ya se llegó a `MAX_ANIDAMIENTO`, reporta un error
    /// en lugar de seguir bajando.
    ///
    /// `regla` es una función del parser, por ejemplo `Parser::unario`.
    /// `<T>` significa que sirve para cualquier regla, devuelva lo que devuelva.
    fn anidado<T>(&mut self, regla: fn(&mut Parser) -> PResult<T>) -> PResult<T> {
        if self.profundidad >= MAX_ANIDAMIENTO {
            return Err(self.error(
                CodigoError::DemasiadoAnidamiento,
                format!(
                    "hay demasiados niveles anidados (el máximo es {MAX_ANIDAMIENTO}: paréntesis, \
                 signos o bloques 'si' uno dentro de otro)"
                ),
            ));
        }
        self.profundidad += 1;
        let resultado = regla(self);
        self.profundidad -= 1;
        resultado
    }

    /// Cuenta un operador de la sentencia actual. Se llama con el operador
    /// como token actual, para que un error apunte a él.
    fn contar_operador(&mut self) -> PResult<()> {
        self.operadores += 1;
        if self.operadores > MAX_OPERADORES {
            return Err(self.error(
                CodigoError::DemasiadosOperadores,
                format!("la sentencia tiene demasiados operadores (el máximo es {MAX_OPERADORES})"),
            ));
        }
        Ok(())
    }

    // ---------- recuperación de errores (modo pánico) ----------

    /// Guarda un error en la lista, salvo que sea **consecuencia** de un error
    /// anterior (error en cascada). Se considera cascada si:
    ///
    /// 1. Cae en el mismo lugar que el error anterior. Ejemplos: en
    ///    `si (x > 1) alerta "a";` falta la `{`, el parser se recupera justo en
    ///    `alerta` y la reportaría otra vez como fuera de lugar; o un archivo
    ///    que se corta a media sentencia, donde ese error y la `}` que le falta
    ///    al sistema caerían los dos en el fin del archivo.
    /// 2. Cae dentro de un **pedazo sobrante** de una sentencia rota
    ///    (`pedazo_sobrante`, ver `recuperar`). Ejemplo: en
    ///    `masa p1 = si 500 kg;` sobra el `si`; el parser se recupera en él
    ///    como si fuera una sentencia nueva y reportaría "falta '('" en el
    ///    `500`. En cuanto empieza otra sentencia de verdad (aunque sea en la
    ///    misma línea), sus errores sí se reportan.
    fn reportar(&mut self, error: CompileError) {
        let mismo_lugar = self
            .errors
            .last()
            .is_some_and(|anterior| anterior.pos == error.pos);
        let en_pedazo = self.pedazo_sobrante.is_some_and(|limite| {
            let limite = self.tokens[limite.min(self.tokens.len() - 1)].pos;
            (error.pos.line, error.pos.col) <= (limite.line, limite.col)
        });
        if !mismo_lugar && !en_pedazo {
            self.errors.push(error);
        }
    }

    /// Anota si lo que empieza en el token actual es un pedazo sobrante.
    /// Si `completo`, lo es todo hasta que termine (o falle) esa sentencia;
    /// si no, solo sus dos primeros tokens (ver `sentencia_completa`).
    fn marcar_pedazo(&mut self, es_pedazo: bool, completo: bool) {
        let limite = if completo { usize::MAX } else { self.i + 1 };
        self.pedazo_sobrante = es_pedazo.then_some(limite);
    }

    /// Guarda el error y salta hasta un punto seguro para seguir analizando.
    /// `inicio` es el índice donde empezó la sentencia que falló: si no se
    /// consumió nada, se descarta un token para no quedarse en un ciclo infinito.
    ///
    /// Al terminar decide si lo que sigue es una sentencia nueva de verdad o
    /// un **pedazo sobrante** de la sentencia rota (`pedazo_sobrante`). Es un
    /// pedazo sobrante si el análisis se reanudó:
    /// - en el mismo token que causó el error (`masa p1 = si 500 kg;`: el `si`
    ///   sobra, no inicia nada), o
    /// - a media línea, justo después del token del error, en algo que no
    ///   inicia sentencia (`masa p = ; 5 kg;`: el `;` sobra y `5 kg;` es el
    ///   resto de la masa), o
    /// - a media línea y sin un `;`, `{` o `}` antes, que es donde empiezan las
    ///   sentencias.
    ///
    /// Si se reanudó al inicio de una línea, o a media línea en una sentencia
    /// que empieza después de un `;` (como `masa b 2 kg;` en
    /// `masa a = ; masa b 2 kg;`), es una sentencia nueva y sus errores sí se
    /// reportan.
    ///
    /// `en_bloque_si` dice si el error ocurrió dentro del cuerpo de un `si`.
    fn recuperar(&mut self, error: CompileError, inicio: usize, en_bloque_si: bool) {
        let pos_error = error.pos;
        self.reportar(error);
        if self.i == inicio {
            // No se consumió nada: hay que descartar algo para avanzar.
            // Una `{` suelta en el nivel del sistema es el cuerpo de un `si`
            // cuya cabecera se rompió (`si (...) ; { alerta ...; }`): se
            // descarta el bloque entero para no dejar su contenido suelto.
            // Dentro de un `si`, en cambio, una `{` siempre sobra
            // (`{ { alerta ...; }`): se descarta sola, porque saltar "su
            // bloque" se comería la `}` del `si`.
            // Al inicio de una línea, en cambio, una `{` no viene después de
            // ninguna cabecera: sobra y se descarta sola.
            if !en_bloque_si && self.check(&TokenKind::LlaveA) && self.abre_bloque() && !self.empieza_linea()
            {
                self.bloque_huerfano();
            } else {
                self.advance();
            }
        }
        // ¿Falló un `si`? También cuenta si esta sentencia era un pedazo
        // sobrante que venía de un `si` roto: en `si (...) masa {` falla el
        // `si`, se reanuda en `masa`, falla la `masa`... y la `{` sigue siendo
        // el cuerpo de aquel `si`.
        let fallo_un_si = self.tokens[inicio].kind == TokenKind::PrSi
            || (self.pedazo_sobrante.is_some() && self.ultimo_fallo_si);
        self.ultimo_fallo_si = fallo_un_si;
        self.sincronizar(fallo_un_si);

        // Índice del token donde ocurrió el error.
        let i_error = self.tokens[..=self.i].iter().rposition(|t| t.pos == pos_error);
        let mismo_token = self.current().pos == pos_error;
        let justo_despues = i_error.is_some_and(|k| self.i == k + 1) && !inicia_sentencia(self.peek());
        let a_media_linea = !self.empieza_linea();
        if mismo_token || (a_media_linea && justo_despues) {
            // Seguro es el resto de la sentencia rota.
            self.marcar_pedazo(true, true);
        } else {
            // A media línea sin `;` antes: puede sobrar una palabra o faltar
            // el `;` entre dos sentencias (`masa p = 5 kg resorte k ...`).
            // Como en `sentencia_completa`, solo cuenta si falla de inmediato.
            self.marcar_pedazo(a_media_linea && !self.despues_de_fin_de_sentencia(), false);
        }
    }

    /// Se llama después de una sentencia que se analizó **sin error**, para
    /// saber si lo que sigue es una sentencia nueva de verdad.
    ///
    /// Si la sentencia terminó justo en el token del último error, lo que
    /// sigue en esa línea es un pedazo sobrante completo: en `si ( } a > 1) {`
    /// la `}` que sobra provoca el error y además cierra el bloque; `a > 1) {`
    /// es el resto de la condición, no una sentencia nueva.
    ///
    /// Si no terminó en `;` o `}` (le faltaba el `;`) y lo que sigue está en
    /// la misma línea, hay dos posibilidades: que sobre una palabra
    /// (`masa p1 = 500 masa kg;`) o que de verdad falte el `;` entre dos
    /// sentencias (`masa p = 5 kg resorte k entre ...`). Un pedazo sobrante
    /// falla de inmediato, así que solo se ignoran los errores de sus dos
    /// primeros tokens; si empieza bien, era una sentencia de verdad.
    fn sentencia_completa(&mut self) {
        let termino_en_el_error = self.i > 0
            && self
                .errors
                .last()
                .is_some_and(|e| e.pos == self.tokens[self.i - 1].pos);
        // ¿Lo que sigue empieza justo en el token del último error? Pasa
        // cuando a un `si` le falta su `}` y aparece un elemento del sistema
        // (ver `cuerpo_si`). Puede ser una sentencia de verdad
        // (`simular 10 s paso 0.01 s`) o una palabra que sobra dentro del
        // bloque (`masa alerta "a";`): como arriba, solo se ignoran los
        // errores de sus dos primeros tokens.
        let empieza_en_el_error = self.errors.last().is_some_and(|e| e.pos == self.current().pos);
        let a_media_linea = !self.empieza_linea();
        if a_media_linea && termino_en_el_error {
            self.marcar_pedazo(true, true);
        } else {
            self.marcar_pedazo(
                (a_media_linea && !self.despues_de_fin_de_sentencia()) || empieza_en_el_error,
                false,
            );
        }
    }

    /// ¿El token anterior al actual es `;`, `{` o `}`? Ahí es donde empiezan
    /// las sentencias.
    fn despues_de_fin_de_sentencia(&self) -> bool {
        self.i > 0
            && matches!(
                self.tokens[self.i - 1].kind,
                TokenKind::PuntoComa | TokenKind::LlaveA | TokenKind::LlaveC
            )
    }

    /// ¿El token anterior al actual es `)`?
    fn despues_de_parentesis(&self) -> bool {
        self.i > 0 && self.tokens[self.i - 1].kind == TokenKind::ParC
    }

    /// ¿El token actual es el primero de su línea?
    fn empieza_linea(&self) -> bool {
        self.i == 0 || self.tokens[self.i - 1].pos.line < self.current().pos.line
    }

    /// Descarta tokens hasta un punto seguro:
    /// - después de un `;` (terminó la sentencia rota);
    /// - antes de una palabra que inicia sentencia (`masa`, `si`, ...);
    /// - antes de una `}` (la cierra el bloque que la espera);
    /// - después del bloque `{ ... }` de un `si` cuya cabecera se rompió
    ///   (`si (> 1) { alerta "a"; }`): se salta entero para no confundir
    ///   sus llaves con las del bloque de afuera.
    ///
    /// Una `{` solo se salta como bloque si tiene forma de bloque (ver
    /// `abre_bloque`) y además es el cuerpo de un `si`: la sentencia que falló
    /// es un `si` (`fallo_un_si`), o la llave va justo después de `)`, como
    /// al final de la cabecera `si (...)`. Si no, es una `{` que sobra
    /// (`alerta "a" { }`) y se descarta sola: saltar "su bloque" se comería la
    /// `}` que cierra el bloque de afuera.
    fn sincronizar(&mut self, fallo_un_si: bool) {
        loop {
            match self.peek() {
                TokenKind::Eof | TokenKind::LlaveC => return,
                k if inicia_sentencia(k) => return,
                TokenKind::PuntoComa => {
                    self.advance();
                    return;
                }
                TokenKind::LlaveA if self.abre_bloque() && (fallo_un_si || self.despues_de_parentesis()) => {
                    self.bloque_huerfano();
                    return;
                }
                _ => {
                    self.advance();
                }
            }
        }
    }

    /// ¿La `{` actual abre de verdad un bloque? En Resona un bloque dentro
    /// del sistema solo es el de un `si`, y después de su `{` solo puede
    /// venir `alerta`, otro `si` o la `}` de un bloque vacío. Una `{` seguida
    /// de cualquier otra cosa (`{ ||`, `{ ;`, `{ "texto"`) es una llave de más.
    fn abre_bloque(&self) -> bool {
        matches!(
            self.peek2(),
            TokenKind::PrAlerta | TokenKind::PrSi | TokenKind::LlaveC
        )
    }

    /// Salta un bloque `{ ... }` completo, contando las llaves anidadas.
    fn saltar_bloque(&mut self) {
        let mut profundidad = 0;
        loop {
            match self.advance().kind {
                TokenKind::LlaveA => profundidad += 1,
                TokenKind::LlaveC => {
                    profundidad -= 1;
                    if profundidad == 0 {
                        return;
                    }
                }
                TokenKind::Eof => return,
                _ => {}
            }
        }
    }

    // ---------- programa y sistema ----------

    /// Analiza el programa completo. Devuelve el AST, o **todos** los errores.
    pub fn parse(self) -> Result<Sistema, Vec<CompileError>> {
        self.analizar(&mut TablaSimbolos::default())
    }

    /// Igual que `parse`, pero además completa la tabla de símbolos de la
    /// fase léxica con el papel de cada símbolo y el valor de cada
    /// declaración. La tabla se completa aunque haya errores: lo que se
    /// alcanzó a analizar queda clasificado.
    pub fn analizar(mut self, tabla: &mut TablaSimbolos) -> Result<Sistema, Vec<CompileError>> {
        let resultado = self.programa();
        tabla.clasificar(&self.clasificaciones);
        if let Err(e) = &resultado {
            self.reportar(e.clone());
        }
        self.quitar_consecuencias_lexicas();
        self.reubicar_llaves_faltantes();
        match resultado {
            Ok(sistema) if self.errors.is_empty() => Ok(sistema),
            // Si todos sus errores venían del léxico, no hay árbol que
            // entregar ni errores propios: la lista queda vacía.
            _ => Err(self.errors),
        }
    }

    /// programa = sistema EOF
    fn programa(&mut self) -> PResult<Sistema> {
        let mut sistema = self.sistema()?;

        // Si ya hubo errores y sobra texto que no es otro `sistema`, lo más
        // probable es que una llave desbalanceada (por ejemplo, un `si` sin
        // su `{`) haya cerrado el sistema antes de tiempo. En vez de reportar
        // "se esperaba el fin del archivo" (un error en cascada), se sigue
        // analizando el resto como parte del sistema, para no perder los
        // errores verdaderos que haya más abajo. Las `}` sueltas se saltan, y
        // también los bloques `{ ... }` huérfanos (el cuerpo de un `si` cuya
        // cabecera se rompió), para no reportar su `alerta` como fuera de lugar.
        if !self.errors.is_empty() && !self.check(&TokenKind::PrSistema) {
            while !self.check(&TokenKind::Eof) {
                if self.check(&TokenKind::LlaveC) {
                    self.advance();
                    continue;
                }
                if self.check(&TokenKind::LlaveA) {
                    self.bloque_huerfano();
                    continue;
                }
                let inicio = self.i;
                match self.elemento() {
                    Ok(e) => {
                        sistema.elementos.push(e);
                        self.sentencia_completa();
                    }
                    Err(e) => self.recuperar(e, inicio, false),
                }
            }
        }

        if !self.check(&TokenKind::Eof) {
            return Err(self.esperaba(
                CodigoError::SobraDespuesDelSistema,
                "el fin del archivo (solo puede haber un sistema por archivo)",
            ));
        }
        Ok(sistema)
    }

    /// sistema = "sistema" ID "{" { elemento } "}"
    fn sistema(&mut self) -> PResult<Sistema> {
        if !self.check(&TokenKind::PrSistema) {
            return Err(self.error(
                CodigoError::FaltaSistema,
                format!(
                    "el programa debe empezar con 'sistema', pero se encontró {}",
                    describir(self.current())
                ),
            ));
        }
        let pos = self.advance().pos;
        let nombre_pos = self.current().pos;
        // Si la cabecera está mal (`sistema {`, `sistema && {`, `sistema S`
        // sin `{`), se reporta y se sigue con los elementos de todas formas:
        // detenerse aquí escondería todos los errores del resto del archivo.
        let (nombre, llave_pos) = match self.cabecera_sistema() {
            Ok(cabecera) => cabecera,
            Err(e) => {
                let pos_error = e.pos;
                self.reportar(e);
                (String::from("?"), self.saltar_a_llave_de_cabecera(pos_error))
            }
        };

        let mut elementos = Vec::new();
        while !self.check(&TokenKind::LlaveC) && !self.check(&TokenKind::Eof) {
            let inicio = self.i;
            match self.elemento() {
                Ok(e) => {
                    elementos.push(e);
                    self.sentencia_completa();
                }
                Err(e) => self.recuperar(e, inicio, false),
            }
        }
        self.cerrar_bloque(&format!("el sistema '{nombre}'"), llave_pos)?;
        // El valor del sistema es lo que contiene. Solo se anota si todo el
        // bloque salió bien: con errores faltarían los elementos rotos.
        if self.errors.is_empty() {
            self.anotar_valor(nombre_pos, "Nombre_Sistema", contenido(&elementos));
        }
        Ok(Sistema {
            nombre,
            elementos,
            pos,
        })
    }

    /// La parte `ID "{"` de la regla `sistema`. Devuelve el nombre y la
    /// posición de la `{`.
    fn cabecera_sistema(&mut self) -> PResult<(String, Pos)> {
        let nombre = self.expect_id("el nombre del sistema después de 'sistema'", "Nombre_Sistema")?;
        let linea = self.current().pos.line;
        let llave = self.expect_llave("el sistema", Some(linea))?;
        Ok((nombre, llave))
    }

    /// Recuperación de una cabecera rota (de `sistema` o de `si`): si en lo
    /// que queda de la cabecera hay una `{`, se descarta lo anterior y se
    /// consume la llave; devuelve su posición. Si no la hay, no se mueve y
    /// devuelve `None`. La búsqueda se detiene en `;`, `}`, en el fin del
    /// archivo y, si se da `linea`, al pasar a una línea posterior.
    ///
    /// Si hay varias `{`, se prefiere la que tiene forma de cuerpo (después
    /// viene `alerta`, `si` o `}`): en `si (p1 { .desp > 1) { alerta "a"; }`
    /// la primera `{` sobra y la del bloque es la segunda. Si ninguna tiene
    /// esa forma, se toma la última.
    fn buscar_llave_de_cabecera(&mut self, linea: Option<u32>) -> Option<Pos> {
        self.i = self.llave_de_cabecera(linea)?;
        Some(self.advance().pos)
    }

    /// El índice de la `{` que busca `buscar_llave_de_cabecera`, sin mover
    /// el cursor; `None` si no la hay.
    fn llave_de_cabecera(&self, linea: Option<u32>) -> Option<usize> {
        let mut j = self.i;
        let mut ultima = None;
        loop {
            let tok = &self.tokens[j];
            match tok.kind {
                TokenKind::LlaveA => {
                    let siguiente = &self.tokens[j + 1].kind;
                    if matches!(
                        siguiente,
                        TokenKind::PrAlerta | TokenKind::PrSi | TokenKind::LlaveC
                    ) {
                        ultima = Some(j);
                        break;
                    }
                    ultima = Some(j);
                    j += 1;
                }
                TokenKind::PuntoComa | TokenKind::LlaveC | TokenKind::Eof => break,
                _ if linea.is_some_and(|l| tok.pos.line > l) => break,
                _ => j += 1,
            }
        }
        ultima
    }

    /// Para la cabecera del sistema: busca su `{` en la misma línea y, si no
    /// está, descarta hasta la primera sentencia. Devuelve la posición de la
    /// llave o, si falta, la del token actual.
    fn saltar_a_llave_de_cabecera(&mut self, pos_error: Pos) -> Pos {
        if let Some(pos) = self.buscar_llave_de_cabecera(Some(pos_error.line)) {
            return pos;
        }
        while !self.check(&TokenKind::Eof) && !inicia_sentencia(self.peek()) {
            self.advance();
        }
        // Una palabra en la misma línea de la cabecera (`sistema S si`) sobra
        // dentro de ella: lo que empieza ahí es un pedazo sobrante.
        self.marcar_pedazo(self.current().pos.line == pos_error.line, true);
        self.current().pos
    }

    /// elemento = masa | resorte | amortiguador | si | simular
    fn elemento(&mut self) -> PResult<Elemento> {
        self.operadores = 0; // empieza una sentencia nueva
        match self.peek() {
            TokenKind::PrMasa => self.masa(),
            TokenKind::PrResorte => self.resorte(),
            TokenKind::PrAmortiguador => self.amortiguador(),
            TokenKind::PrSi => Ok(Elemento::Si(self.si()?)),
            TokenKind::PrSimular => self.simular(),
            TokenKind::PrAlerta => Err(self.error(
                CodigoError::AlertaFueraDeSi,
                String::from("'alerta' solo puede ir dentro de un bloque 'si'"),
            )),
            _ => Err(self.esperaba(
                CodigoError::ElementoInvalido,
                "un elemento del sistema ('masa', 'resorte', 'amortiguador', 'si' o 'simular')",
            )),
        }
    }

    // ---------- elementos ----------

    /// masa = "masa" ID "=" expr ";"
    fn masa(&mut self) -> PResult<Elemento> {
        let pos = self.advance().pos; // "masa"
        let nombre_pos = self.current().pos;
        let nombre = self.expect_id("el nombre de la masa después de 'masa'", "Masa_Declarada")?;
        self.expect(TokenKind::OpAsig, "'='")?;
        self.contexto = "Valor_Masa";
        let inicio_valor = self.i;
        let valor = self.expr()?;
        let texto = self.texto_desde(inicio_valor);
        self.expect_punto_coma()?;
        self.anotar_valor(nombre_pos, "Masa_Declarada", texto);
        Ok(Elemento::Masa { nombre, valor, pos })
    }

    /// resorte = "resorte" ID conexion "=" expr ";"
    fn resorte(&mut self) -> PResult<Elemento> {
        let pos = self.advance().pos; // "resorte"
        let nombre_pos = self.current().pos;
        let nombre = self.expect_id("el nombre del resorte después de 'resorte'", "Resorte_Declarado")?;
        let (desde, hasta) = self.conexion()?;
        self.expect(TokenKind::OpAsig, "'='")?;
        self.contexto = "Valor_Resorte";
        let inicio_valor = self.i;
        let valor = self.expr()?;
        let texto = self.texto_desde(inicio_valor);
        self.expect_punto_coma()?;
        self.anotar_valor(nombre_pos, "Resorte_Declarado", texto);
        Ok(Elemento::Resorte {
            nombre,
            desde,
            hasta,
            valor,
            pos,
        })
    }

    /// amortiguador = "amortiguador" ID conexion "=" expr ";"
    fn amortiguador(&mut self) -> PResult<Elemento> {
        let pos = self.advance().pos; // "amortiguador"
        let nombre_pos = self.current().pos;
        let nombre = self.expect_id(
            "el nombre del amortiguador después de 'amortiguador'",
            "Amortiguador_Declarado",
        )?;
        let (desde, hasta) = self.conexion()?;
        self.expect(TokenKind::OpAsig, "'='")?;
        self.contexto = "Valor_Amortiguador";
        let inicio_valor = self.i;
        let valor = self.expr()?;
        let texto = self.texto_desde(inicio_valor);
        self.expect_punto_coma()?;
        self.anotar_valor(nombre_pos, "Amortiguador_Declarado", texto);
        Ok(Elemento::Amortiguador {
            nombre,
            desde,
            hasta,
            valor,
            pos,
        })
    }

    /// conexion = "entre" nodo "y" nodo
    fn conexion(&mut self) -> PResult<(Nodo, Nodo)> {
        self.expect(TokenKind::PrEntre, "'entre'")?;
        let desde = self.nodo()?;
        self.expect(TokenKind::PrY, "'y'")?;
        let hasta = self.nodo()?;
        Ok((desde, hasta))
    }

    /// nodo = "suelo" | ID
    fn nodo(&mut self) -> PResult<Nodo> {
        let tok = self.current().clone();
        match tok.kind {
            TokenKind::PrSuelo => {
                self.advance();
                Ok(Nodo::Suelo(tok.pos))
            }
            TokenKind::Id(nombre) => {
                self.advance();
                self.clasificar(tok.pos, "Masa_Conectada");
                Ok(Nodo::Masa(nombre, tok.pos))
            }
            _ => Err(self.error_esperaba("'suelo' o el nombre de una masa")),
        }
    }

    /// si = "si" "(" condicion ")" "{" { accion } "}"
    fn si(&mut self) -> PResult<Si> {
        let pos = self.advance().pos; // "si"
        let (condicion, llave_pos) = match self.cabecera_si() {
            Ok(cabecera) => cabecera,
            Err(e) => {
                // La cabecera está mal (`si (a > ) {`, `si (a < b < c) {`).
                // Si más adelante viene la `{` del bloque, se reporta el
                // error y se analiza el cuerpo de todas formas: sus errores
                // son independientes y saltarlo los escondería. Si no viene,
                // el error sube y `recuperar` se encarga.
                let inicio = self.i;
                match self.buscar_llave_de_cabecera(None) {
                    Some(llave) => {
                        self.reportar(e);
                        // La condición no se pudo leer; se pone un valor de
                        // relleno (con errores no se entrega el árbol).
                        let relleno = Expr::Numero {
                            valor: 0.0,
                            unidad: Vec::new(),
                            pos,
                        };
                        (relleno, llave)
                    }
                    _ => {
                        self.i = inicio;
                        return Err(e);
                    }
                }
            }
        };

        let acciones = self.cuerpo_si(llave_pos)?;
        Ok(Si {
            condicion,
            acciones,
            pos,
        })
    }

    /// La parte `{ accion } "}"` de la regla `si` (la `{` ya se consumió en
    /// `llave_pos`).
    fn cuerpo_si(&mut self, llave_pos: Pos) -> PResult<Vec<Accion>> {
        let mut acciones = Vec::new();
        // Un elemento del sistema (`masa`, `resorte`, ...) no puede ir dentro
        // de un `si`: si aparece, lo más probable es que falte la `}` del
        // bloque, así que se termina el bloque ahí y `cerrar_bloque` lo reporta.
        while !self.check(&TokenKind::LlaveC)
            && !self.check(&TokenKind::Eof)
            && !solo_del_sistema(self.peek())
        {
            let inicio = self.i;
            match self.accion() {
                Ok(a) => {
                    acciones.push(a);
                    self.sentencia_completa();
                }
                Err(e) => self.recuperar(e, inicio, true),
            }
        }
        // Si el bloque terminó porque apareció un elemento del sistema, se
        // reporta la `}` que falta y el `si` se da por cerrado ahí. No se
        // pasa por `recuperar`: ese elemento es una sentencia nueva y
        // completa, no un pedazo sobrante, y sus errores sí se reportan
        // (`simular 10 s paso 0.01 s` sin `;` justo después).
        if solo_del_sistema(self.peek()) {
            if let Err(e) = self.cerrar_bloque("el bloque 'si'", llave_pos) {
                self.reportar(e);
            }
            return Ok(acciones);
        }
        self.cerrar_bloque("el bloque 'si'", llave_pos)?;
        Ok(acciones)
    }

    /// Un bloque `{ ... }` **huérfano**: el cuerpo de un `si` cuya cabecera se
    /// rompió tanto que no se pudo enlazar con su `{` (por ejemplo, si falta
    /// la palabra `si`). En vez de saltarlo, se analiza como cuerpo de `si`:
    /// sus errores son independientes y se reportan, y su `alerta` no se marca
    /// como fuera de lugar (eso sería cascada).
    fn bloque_huerfano(&mut self) {
        // Cuenta como un nivel de anidamiento (ver `anidado`). Pasado el
        // límite, el bloque solo se salta, para no agotar la pila.
        if self.profundidad >= MAX_ANIDAMIENTO {
            self.saltar_bloque();
            return;
        }
        let llave = self.advance().pos; // "{"
        self.pedazo_sobrante = None; // dentro empiezan sentencias de verdad
        self.profundidad += 1;
        let resultado = self.cuerpo_si(llave);
        self.profundidad -= 1;
        if let Err(e) = resultado {
            self.reportar(e);
        }
    }

    /// La parte `"(" condicion ")" "{"` de la regla `si`. Devuelve la
    /// condición y la posición de la `{`.
    ///
    /// Si falta el `(` pero sí hay condición (`si a > 1 {`), el error se
    /// reporta y la condición se lee de todas formas, para revisar también el
    /// `)`: si faltan los dos, salen los dos errores.
    fn cabecera_si(&mut self) -> PResult<(Expr, Pos)> {
        let tiene_apertura = self.check(&TokenKind::ParA);
        if tiene_apertura {
            self.advance();
        } else {
            let error = self.error_esperaba("'(' después de 'si'");
            // Sin condición (`si {`) no hay nada más que revisar.
            if self.check(&TokenKind::LlaveA) {
                return Err(error);
            }
            self.reportar(error);
        }
        self.contexto = "Constante_Condicion";
        let condicion = self.condicion()?;
        if !tiene_apertura && !self.check(&TokenKind::ParC) {
            // También falta el `)`: se reporta y se sigue con la `{`.
            let error = self.error_esperaba("')' para cerrar la condición");
            self.reportar(error);
        } else {
            self.expect(TokenKind::ParC, "')' para cerrar la condición")?;
        }
        let llave = self.expect_llave("el bloque del 'si'", None)?;
        Ok((condicion, llave))
    }

    /// accion = alerta | si
    fn accion(&mut self) -> PResult<Accion> {
        self.operadores = 0; // empieza una sentencia nueva
        match self.peek() {
            TokenKind::PrAlerta => self.alerta(),
            // Un `si` dentro de otro: un nivel más de anidamiento.
            TokenKind::PrSi => Ok(Accion::Si(self.anidado(Parser::si)?)),
            _ => Err(self.error_esperaba("'alerta' o 'si' dentro del bloque")),
        }
    }

    /// alerta = "alerta" CADENA ";"
    fn alerta(&mut self) -> PResult<Accion> {
        let pos = self.advance().pos; // "alerta"
        let mensaje = match self.peek().clone() {
            TokenKind::Cadena(texto) => {
                let pos = self.advance().pos;
                self.clasificar(pos, "Mensaje_Alerta");
                texto
            }
            _ => return Err(self.error_esperaba("una cadena entre comillas después de 'alerta'")),
        };
        self.expect_punto_coma()?;
        Ok(Accion::Alerta { mensaje, pos })
    }

    /// simular = "simular" tiempo "paso" tiempo ";"
    fn simular(&mut self) -> PResult<Elemento> {
        let pos = self.advance().pos; // "simular"
        self.contexto = "Duracion_Simulacion";
        let duracion = self.tiempo("la duración")?;
        self.expect(TokenKind::PrPaso, "'paso'")?;
        self.contexto = "Paso_Simulacion";
        let paso = self.tiempo("el paso")?;
        self.expect_punto_coma()?;
        Ok(Elemento::Simular { duracion, paso, pos })
    }

    /// tiempo = ( ENTERO | REAL ) ( "s" | "ms" )
    ///
    /// Un número con su unidad de tiempo **obligatoria**: `10 s`, `1 ms`.
    /// `que` dice qué tiempo es (`"el paso"`), para el mensaje de error.
    fn tiempo(&mut self, que: &str) -> PResult<Expr> {
        let tok = self.current().clone();
        let valor = match tok.kind {
            TokenKind::Entero(n) => n as f64,
            TokenKind::Real(x) => x,
            _ => {
                return Err(self.esperaba(
                    CodigoError::FaltaExpresion,
                    &format!("{que} de la simulación (un número con 's' o 'ms', por ejemplo '0.01 s')"),
                ));
            }
        };
        self.advance();
        self.clasificar(tok.pos, self.contexto);
        // La unidad que falta o que no es de tiempo se reporta, pero la
        // sentencia se sigue analizando: así también sale, por ejemplo, el
        // `;` que falte después (`simular 10 s paso 0.01` en la última línea).
        let unidad = match self.peek() {
            // `matches!` con `if`: es UNIDAD y además su símbolo es `s` o `ms`.
            TokenKind::Unidad(u) if u == "s" || u == "ms" => vec![self.factor_u(false)],
            // Otra unidad (`10 kg`, `10 N*s`): se consume completa.
            TokenKind::Unidad(_) => {
                let error = self.error_esperaba("una unidad de tiempo ('s' o 'ms')");
                self.reportar(error);
                self.unidad()
            }
            // Sin unidad: el error apunta al número al que le falta.
            _ => {
                let error = CompileError::new(
                    CodigoError::SeEsperaba,
                    format!(
                        "se esperaba la unidad de tiempo ('s' o 'ms') después de '{}', pero se encontró {}",
                        tok.lexema,
                        describir(self.current())
                    ),
                    tok.pos,
                );
                self.reportar(error);
                Vec::new()
            }
        };
        Ok(Expr::Numero {
            valor,
            unidad,
            pos: tok.pos,
        })
    }

    // ---------- expresiones: una función por nivel de precedencia ----------

    /// condicion = conjuncion { "||" conjuncion }
    fn condicion(&mut self) -> PResult<Expr> {
        let mut izq = self.conjuncion()?;
        while self.es_log("||") {
            self.contar_operador()?;
            let pos = self.advance().pos;
            let der = self.conjuncion()?;
            izq = binario(OpBinario::O, izq, der, pos);
        }
        Ok(izq)
    }

    /// conjuncion = negacion { "&&" negacion }
    fn conjuncion(&mut self) -> PResult<Expr> {
        let mut izq = self.negacion()?;
        while self.es_log("&&") {
            self.contar_operador()?;
            let pos = self.advance().pos;
            let der = self.negacion()?;
            izq = binario(OpBinario::Y, izq, der, pos);
        }
        Ok(izq)
    }

    /// negacion = "!" negacion | comparacion
    fn negacion(&mut self) -> PResult<Expr> {
        if self.es_log("!") {
            self.contar_operador()?;
            let pos = self.advance().pos;
            let expr = self.anidado(Parser::negacion)?;
            return Ok(Expr::Unario {
                op: OpUnario::No,
                expr: Box::new(expr),
                pos,
            });
        }
        self.comparacion()
    }

    /// comparacion = expr [ OP_REL expr ]
    fn comparacion(&mut self) -> PResult<Expr> {
        let izq = self.expr()?;
        // `let ... else`: si el token no es OP_REL, no hay comparación.
        let TokenKind::OpRel(simbolo) = self.peek().clone() else {
            return Ok(izq);
        };
        let op = match simbolo.as_str() {
            "==" => OpBinario::Igual,
            "!=" => OpBinario::Distinto,
            "<" => OpBinario::Menor,
            "<=" => OpBinario::MenorIgual,
            ">" => OpBinario::Mayor,
            _ => OpBinario::MayorIgual, // ">=": el lexer solo produce estos seis
        };
        self.contar_operador()?;
        let pos = self.advance().pos;
        let der = self.expr()?;
        if self.check(&TokenKind::OpRel(String::new())) {
            return Err(self.error(
                CodigoError::ComparacionEncadenada,
                String::from("no se pueden encadenar comparaciones; usa '&&' (por ejemplo 'a < b && b < c')"),
            ));
        }
        Ok(binario(op, izq, der, pos))
    }

    /// expr = termino { ( "+" | "-" ) termino }
    fn expr(&mut self) -> PResult<Expr> {
        let mut izq = self.termino()?;
        loop {
            let op = if self.es_arit('+') {
                OpBinario::Suma
            } else if self.es_arit('-') {
                OpBinario::Resta
            } else {
                break;
            };
            self.contar_operador()?;
            let pos = self.advance().pos;
            let der = self.termino()?;
            izq = binario(op, izq, der, pos);
        }
        Ok(izq)
    }

    /// termino = unario { ( "*" | "/" ) unario }
    fn termino(&mut self) -> PResult<Expr> {
        let mut izq = self.unario()?;
        loop {
            let op = if self.es_arit('*') {
                OpBinario::Mult
            } else if self.es_arit('/') {
                OpBinario::Div
            } else {
                break;
            };
            self.contar_operador()?;
            let pos = self.advance().pos;
            let der = self.unario()?;
            izq = binario(op, izq, der, pos);
        }
        Ok(izq)
    }

    /// unario = "-" unario | potencia
    fn unario(&mut self) -> PResult<Expr> {
        if self.es_arit('-') {
            self.contar_operador()?;
            let pos = self.advance().pos;
            let expr = self.anidado(Parser::unario)?;
            return Ok(Expr::Unario {
                op: OpUnario::Negativo,
                expr: Box::new(expr),
                pos,
            });
        }
        self.potencia()
    }

    /// potencia = primario [ "^" unario ]
    ///
    /// Asociativa a la derecha: el exponente se analiza con `unario`, que
    /// vuelve a llamar a `potencia`, así `2^3^2` es `2^(3^2)`.
    fn potencia(&mut self) -> PResult<Expr> {
        let base = self.primario()?;
        if self.es_arit('^') {
            self.contar_operador()?;
            let pos = self.advance().pos;
            let exponente = self.anidado(Parser::unario)?;
            return Ok(binario(OpBinario::Pot, base, exponente, pos));
        }
        Ok(base)
    }

    /// primario = cantidad | acceso | "(" condicion ")"
    fn primario(&mut self) -> PResult<Expr> {
        let tok = self.current().clone();
        match tok.kind {
            TokenKind::Entero(n) => {
                self.advance();
                self.clasificar(tok.pos, self.contexto);
                self.cantidad(n as f64, tok.pos)
            }
            TokenKind::Real(x) => {
                self.advance();
                self.clasificar(tok.pos, self.contexto);
                self.cantidad(x, tok.pos)
            }
            TokenKind::Id(nombre) => {
                self.advance();
                self.clasificar(tok.pos, "Variable_Usada");
                self.acceso(nombre, tok.pos)
            }
            TokenKind::ParA => {
                self.advance();
                let e = self.anidado(Parser::condicion)?;
                self.expect(TokenKind::ParC, "')'")?;
                Ok(e)
            }
            _ => Err(self.esperaba(
                CodigoError::FaltaExpresion,
                "una expresión (un número, un nombre o '(')",
            )),
        }
    }

    /// acceso = ID [ "." ID ]
    ///
    /// El ID ya lo consumió `primario`; aquí se ve si sigue `.propiedad`.
    fn acceso(&mut self, objeto: String, pos: Pos) -> PResult<Expr> {
        if !self.check(&TokenKind::Punto) {
            return Ok(Expr::Var { nombre: objeto, pos });
        }
        self.advance(); // "."
        let propiedad = self.expect_id("el nombre de una propiedad después de '.'", "Propiedad")?;
        Ok(Expr::Propiedad {
            objeto,
            propiedad,
            pos,
        })
    }

    /// cantidad = ( ENTERO | REAL ) [ unidad ]
    ///
    /// El número ya lo consumió `primario`; aquí se lee la unidad, si hay.
    fn cantidad(&mut self, valor: f64, pos: Pos) -> PResult<Expr> {
        let unidad = if self.check(&TokenKind::Unidad(String::new())) {
            self.unidad()
        } else {
            Vec::new()
        };
        Ok(Expr::Numero { valor, unidad, pos })
    }

    /// unidad = factor_u { ( "*" | "/" ) factor_u }
    ///
    /// Aquí se mira 2 tokens adelante: un `*` o `/` solo es parte de la
    /// unidad si después viene otra UNIDAD. Así `900 N*s/m` es una sola
    /// cantidad, pero en `500 kg * 2` el `*` es una multiplicación.
    fn unidad(&mut self) -> Vec<FactorUnidad> {
        let mut factores = vec![self.factor_u(false)];
        loop {
            let divide = if self.es_arit('*') {
                false
            } else if self.es_arit('/') {
                true
            } else {
                break;
            };
            if !matches!(self.peek2(), TokenKind::Unidad(_)) {
                break;
            }
            let pos = self.advance().pos; // "*" o "/"
            self.clasificar(pos, "Operador_Unidad");
            factores.push(self.factor_u(divide));
        }
        factores
    }

    /// factor_u = UNIDAD [ "^" ENTERO ]
    ///
    /// Quien llama ya verificó que el token actual es UNIDAD. El `^` solo
    /// es parte de la unidad si le sigue un ENTERO (`m/s^2`).
    /// `if a && let P = x`: la condición se cumple si `a` es verdadero y
    /// además `x` tiene la forma `P` (aquí, si el siguiente token es ENTERO).
    fn factor_u(&mut self, divide: bool) -> FactorUnidad {
        let token = self.advance();
        self.clasificar(token.pos, "Unidad");
        let simbolo = match token.kind {
            TokenKind::Unidad(s) => s,
            _ => unreachable!("factor_u solo se llama cuando el token es UNIDAD"),
        };
        let mut exponente = 1;
        if self.es_arit('^')
            && let TokenKind::Entero(n) = *self.peek2()
        {
            let pos = self.advance().pos; // "^"
            self.clasificar(pos, "Operador_Unidad");
            let pos = self.advance().pos; // ENTERO
            self.clasificar(pos, "Exponente_Unidad");
            exponente = n;
        }
        FactorUnidad {
            simbolo,
            exponente,
            divide,
        }
    }
}

// ---------- funciones auxiliares ----------

/// Arma un nodo binario. Solo existe para no repetir los `Box::new`.
fn binario(op: OpBinario, izq: Expr, der: Expr, pos: Pos) -> Expr {
    Expr::Binario {
        op,
        izq: Box::new(izq),
        der: Box::new(der),
        pos,
    }
}

/// Palabras que inician un elemento que solo puede ir directo en el
/// sistema, no dentro de un `si`.
fn solo_del_sistema(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::PrMasa | TokenKind::PrResorte | TokenKind::PrAmortiguador | TokenKind::PrSimular
    )
}

/// Palabras con las que empieza cualquier sentencia (elemento o acción).
fn inicia_sentencia(kind: &TokenKind) -> bool {
    solo_del_sistema(kind) || matches!(kind, TokenKind::PrSi | TokenKind::PrAlerta)
}

/// Los elementos físicos de un sistema, contados: `2 masas, 2 resortes,
/// 1 amortiguador`. Los `si` y `simular` no cuentan, porque no son partes
/// de la estructura. Los que no aparecen se omiten.
fn contenido(elementos: &[Elemento]) -> String {
    let mut masas = 0;
    let mut resortes = 0;
    let mut amortiguadores = 0;
    for elemento in elementos {
        match elemento {
            Elemento::Masa { .. } => masas += 1,
            Elemento::Resorte { .. } => resortes += 1,
            Elemento::Amortiguador { .. } => amortiguadores += 1,
            Elemento::Si(_) | Elemento::Simular { .. } => {}
        }
    }
    // (cantidad, singular, plural)
    let conteos = [
        (masas, "masa", "masas"),
        (resortes, "resorte", "resortes"),
        (amortiguadores, "amortiguador", "amortiguadores"),
    ];
    let mut partes = Vec::new();
    for (n, singular, plural) in conteos {
        match n {
            0 => {}
            1 => partes.push(format!("1 {singular}")),
            _ => partes.push(format!("{n} {plural}")),
        }
    }
    if partes.is_empty() {
        String::from("sin elementos")
    } else {
        partes.join(", ")
    }
}

/// Cómo se nombra un token en los mensajes: su lexema entre comillas.
fn describir(token: &Token) -> String {
    match token.kind {
        TokenKind::Eof => String::from("el fin del archivo"),
        _ => format!("'{}'", token.lexema),
    }
}
