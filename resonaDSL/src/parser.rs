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

use crate::ast::{Accion, Elemento, Expr, FactorUnidad, Nodo, OpBinario, OpUnario, Si, Sistema};
use crate::error::CompileError;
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
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            i: 0,
            errors: Vec::new(),
            profundidad: 0,
            operadores: 0,
        }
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

    /// Consume un identificador y devuelve su nombre.
    fn expect_id(&mut self, que: &str) -> PResult<String> {
        match self.peek().clone() {
            TokenKind::Id(nombre) => {
                self.advance();
                Ok(nombre)
            }
            _ => Err(self.error_esperaba(que)),
        }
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
            "sintáctico",
            format!(
                "falta ';' al final de la sentencia (después venía {})",
                describir(self.current())
            ),
            pos,
        ))
    }

    /// Consume la `}` que cierra un bloque abierto en `abierto`.
    fn cerrar_bloque(&mut self, que: &str, abierto: Pos) -> PResult<()> {
        if self.check(&TokenKind::LlaveC) {
            self.advance();
            return Ok(());
        }
        Err(self.error(format!(
            "falta '}}' para cerrar {que} abierto en la línea {} (se encontró {})",
            abierto.line,
            describir(self.current())
        )))
    }

    /// Error en la posición del token actual. El token culpable **no** se
    /// consume, para que el `^` del mensaje apunte a él.
    fn error(&self, msg: String) -> CompileError {
        CompileError::new("sintáctico", msg, self.current().pos)
    }

    /// El error más común: "se esperaba X, pero se encontró Y".
    fn error_esperaba(&self, que: &str) -> CompileError {
        self.error(format!(
            "se esperaba {que}, pero se encontró {}",
            describir(self.current())
        ))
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
            return Err(self.error(format!(
                "hay demasiados niveles anidados (el máximo es {MAX_ANIDAMIENTO}: paréntesis, \
                 signos o bloques 'si' uno dentro de otro)"
            )));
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
            return Err(self.error(format!(
                "la sentencia tiene demasiados operadores (el máximo es {MAX_OPERADORES})"
            )));
        }
        Ok(())
    }

    // ---------- recuperación de errores (modo pánico) ----------

    /// Guarda un error en la lista, salvo que caiga en el mismo lugar que el
    /// anterior: entonces es una consecuencia de aquel (error en cascada) y
    /// no se repite. Dos ejemplos:
    /// - `si (x > 1) alerta "a";`: falta la `{`; el parser se recupera justo
    ///   en `alerta` y, sin esta regla, la reportaría otra vez como fuera de lugar.
    /// - un archivo que se corta a media sentencia: el error de la sentencia y
    ///   la `}` que le falta al sistema caerían los dos en el fin del archivo.
    fn reportar(&mut self, error: CompileError) {
        let repetido = self
            .errors
            .last()
            .is_some_and(|anterior| anterior.pos == error.pos);
        if !repetido {
            self.errors.push(error);
        }
    }

    /// Guarda el error y salta hasta un punto seguro para seguir analizando.
    /// `inicio` es el índice donde empezó la sentencia que falló: si no se
    /// consumió nada, se descarta un token para no quedarse en un ciclo infinito.
    fn recuperar(&mut self, error: CompileError, inicio: usize) {
        self.reportar(error);
        if self.i == inicio {
            self.advance();
        }
        self.sincronizar();
    }

    /// Descarta tokens hasta un punto seguro:
    /// - después de un `;` (terminó la sentencia rota);
    /// - antes de una palabra que inicia sentencia (`masa`, `si`, ...);
    /// - antes de una `}` (la cierra el bloque que la espera);
    /// - después de un bloque `{ ... }` completo, que se salta entero para
    ///   no confundir sus llaves con las del bloque de afuera.
    fn sincronizar(&mut self) {
        loop {
            match self.peek() {
                TokenKind::Eof | TokenKind::LlaveC => return,
                k if inicia_sentencia(k) => return,
                TokenKind::PuntoComa => {
                    self.advance();
                    return;
                }
                TokenKind::LlaveA => {
                    self.saltar_bloque();
                    return;
                }
                _ => {
                    self.advance();
                }
            }
        }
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
    pub fn parse(mut self) -> Result<Sistema, Vec<CompileError>> {
        match self.programa() {
            Ok(sistema) if self.errors.is_empty() => Ok(sistema),
            Ok(_) => Err(self.errors),
            Err(e) => {
                self.reportar(e);
                Err(self.errors)
            }
        }
    }

    /// programa = sistema EOF
    fn programa(&mut self) -> PResult<Sistema> {
        let sistema = self.sistema()?;
        if !self.check(&TokenKind::Eof) {
            return Err(self.error_esperaba("el fin del archivo (solo puede haber un sistema por archivo)"));
        }
        Ok(sistema)
    }

    /// sistema = "sistema" ID "{" { elemento } "}"
    fn sistema(&mut self) -> PResult<Sistema> {
        if !self.check(&TokenKind::PrSistema) {
            return Err(self.error(format!(
                "el programa debe empezar con 'sistema', pero se encontró {}",
                describir(self.current())
            )));
        }
        let pos = self.advance().pos;
        let nombre = self.expect_id("el nombre del sistema después de 'sistema'")?;
        let llave = self.expect(TokenKind::LlaveA, "'{' para abrir el sistema")?;

        let mut elementos = Vec::new();
        while !self.check(&TokenKind::LlaveC) && !self.check(&TokenKind::Eof) {
            let inicio = self.i;
            match self.elemento() {
                Ok(e) => elementos.push(e),
                Err(e) => self.recuperar(e, inicio),
            }
        }
        self.cerrar_bloque(&format!("el sistema '{nombre}'"), llave.pos)?;
        Ok(Sistema {
            nombre,
            elementos,
            pos,
        })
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
            TokenKind::PrAlerta => {
                Err(self.error(String::from("'alerta' solo puede ir dentro de un bloque 'si'")))
            }
            _ => Err(self.error_esperaba(
                "un elemento del sistema ('masa', 'resorte', 'amortiguador', 'si' o 'simular')",
            )),
        }
    }

    // ---------- elementos ----------

    /// masa = "masa" ID "=" expr ";"
    fn masa(&mut self) -> PResult<Elemento> {
        let pos = self.advance().pos; // "masa"
        let nombre = self.expect_id("el nombre de la masa después de 'masa'")?;
        self.expect(TokenKind::OpAsig, "'='")?;
        let valor = self.expr()?;
        self.expect_punto_coma()?;
        Ok(Elemento::Masa { nombre, valor, pos })
    }

    /// resorte = "resorte" ID conexion "=" expr ";"
    fn resorte(&mut self) -> PResult<Elemento> {
        let pos = self.advance().pos; // "resorte"
        let nombre = self.expect_id("el nombre del resorte después de 'resorte'")?;
        let (desde, hasta) = self.conexion()?;
        self.expect(TokenKind::OpAsig, "'='")?;
        let valor = self.expr()?;
        self.expect_punto_coma()?;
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
        let nombre = self.expect_id("el nombre del amortiguador después de 'amortiguador'")?;
        let (desde, hasta) = self.conexion()?;
        self.expect(TokenKind::OpAsig, "'='")?;
        let valor = self.expr()?;
        self.expect_punto_coma()?;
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
                Ok(Nodo::Masa(nombre, tok.pos))
            }
            _ => Err(self.error_esperaba("'suelo' o el nombre de una masa")),
        }
    }

    /// si = "si" "(" condicion ")" "{" { accion } "}"
    fn si(&mut self) -> PResult<Si> {
        let pos = self.advance().pos; // "si"
        self.expect(TokenKind::ParA, "'(' después de 'si'")?;
        let condicion = self.condicion()?;
        self.expect(TokenKind::ParC, "')' para cerrar la condición")?;
        let llave = self.expect(TokenKind::LlaveA, "'{' para abrir el bloque del 'si'")?;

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
                Ok(a) => acciones.push(a),
                Err(e) => self.recuperar(e, inicio),
            }
        }
        self.cerrar_bloque("el bloque 'si'", llave.pos)?;
        Ok(Si {
            condicion,
            acciones,
            pos,
        })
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
                self.advance();
                texto
            }
            _ => return Err(self.error_esperaba("una cadena entre comillas después de 'alerta'")),
        };
        self.expect_punto_coma()?;
        Ok(Accion::Alerta { mensaje, pos })
    }

    /// simular = "simular" expr "paso" expr ";"
    fn simular(&mut self) -> PResult<Elemento> {
        let pos = self.advance().pos; // "simular"
        let duracion = self.expr()?;
        self.expect(TokenKind::PrPaso, "'paso'")?;
        let paso = self.expr()?;
        self.expect_punto_coma()?;
        Ok(Elemento::Simular { duracion, paso, pos })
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
            return Err(self.error(String::from(
                "no se pueden encadenar comparaciones; usa '&&' (por ejemplo 'a < b && b < c')",
            )));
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
                self.cantidad(n as f64, tok.pos)
            }
            TokenKind::Real(x) => {
                self.advance();
                self.cantidad(x, tok.pos)
            }
            TokenKind::Id(nombre) => {
                self.advance();
                self.acceso(nombre, tok.pos)
            }
            TokenKind::ParA => {
                self.advance();
                let e = self.anidado(Parser::condicion)?;
                self.expect(TokenKind::ParC, "')'")?;
                Ok(e)
            }
            _ => Err(self.error_esperaba("una expresión (un número, un nombre o '(')")),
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
        let propiedad = self.expect_id("el nombre de una propiedad después de '.'")?;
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
            self.advance(); // "*" o "/"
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
        let simbolo = match self.advance().kind {
            TokenKind::Unidad(s) => s,
            _ => unreachable!("factor_u solo se llama cuando el token es UNIDAD"),
        };
        let mut exponente = 1;
        if self.es_arit('^')
            && let TokenKind::Entero(n) = *self.peek2()
        {
            self.advance(); // "^"
            self.advance(); // ENTERO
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

/// Cómo se nombra un token en los mensajes: su lexema entre comillas.
fn describir(token: &Token) -> String {
    match token.kind {
        TokenKind::Eof => String::from("el fin del archivo"),
        _ => format!("'{}'", token.lexema),
    }
}
