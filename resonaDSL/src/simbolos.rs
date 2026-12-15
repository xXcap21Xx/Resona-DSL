//! Tabla de símbolos.
//!
//! Tiene **una fila por cada lexema** del programa, con su línea y columna:
//! identificadores, números, unidades, cadenas, palabras reservadas
//! (`sistema`, `masa`...), operadores (`=`, `*`, `>`...) y delimitadores
//! (`;`, `{`...). Solo quedan fuera los comentarios y los espacios, que no
//! son lexemas, y los errores léxicos.
//!
//! Al mostrarla se omiten `;`, `{` y `}` (ver `visibles`), pero se guardan
//! porque marcan dónde termina cada sentencia.
//!
//! Se llena en dos pasos:
//! 1. **Fase léxica.** Según la especificación, el analizador léxico inserta
//!    aquí cada lexema que reconoce. Las reservadas, los operadores y los
//!    delimitadores significan siempre lo mismo, así que reciben de una vez
//!    su categoría (`masa` → `Reservada_Declaracion`, ver `categoria_fija`).
//!    De los demás solo se sabe qué token son, y esa es su categoría por
//!    ahora (`ID`, `ENTERO`, `UNIDAD`...).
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
    /// El nombre de su token (`ID`, `PR_MASA`, `OP_ASIG`...). Nunca cambia y no
    /// se muestra en esta tabla (ya está en la de tokens); sirve para reconocer
    /// la fila: `;` siempre es `PUNTOCOMA`.
    pub token: String,
    /// Para qué sirve en el programa: `Masa_Declarada`, `Valor_Resorte`,
    /// `Operador_Relacional`... Los nombres, números, unidades y cadenas
    /// tienen aquí su token hasta que la fase sintáctica descubre su papel.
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

/// Una fila de la tabla de símbolos resumida: un nombre que el programa
/// declara (`masa p1 = 500 kg;`) o una palabra reservada que no declara
/// nombres pero sí tiene contenido (`si`, `alerta`, `simular`, `paso`).
/// `entre`, `y` y `suelo` no llevan fila: solo conectan.
#[derive(Debug, Clone, PartialEq)]
pub struct Declaracion {
    /// La palabra reservada: `masa`, `resorte`, `si`, `paso`, ...
    pub tipo: &'static str,
    /// El nombre declarado. `None` si la palabra no declara uno.
    pub identificador: Option<String>,
    /// Los operadores de la sentencia, sin repetir: `=` en una declaración,
    /// `>` en `si (p1.desp > 0.05 m)`. `None` si no usa ninguno.
    pub operador: Option<String>,
    /// `500`, o el texto completo si no es una sola cantidad (`2 * 500 kg`,
    /// la condición de un `si`). `None` si no tiene valor o quedó con errores.
    pub valor: Option<String>,
    /// `kg`, `N/m`. `None` si no hay unidad o si el valor es una expresión.
    pub unidad: Option<String>,
    pub linea: u32,
}

/// `Default` permite crear la tabla vacía con `TablaSimbolos::default()`.
#[derive(Debug, Default)]
pub struct TablaSimbolos {
    /// Se usa un `Vec` (lista) para conservar el orden de aparición.
    simbolos: Vec<Simbolo>,
}

impl TablaSimbolos {
    /// Agrega una aparición. `token` es el nombre del token (`ID`, `PR_MASA`...).
    pub fn insertar(&mut self, nombre: &str, token: &str, pos: Pos) {
        self.simbolos.push(Simbolo {
            nombre: String::from(nombre),
            token: String::from(token),
            // Si no tiene categoría fija, es su token hasta que el parser la cambie.
            categoria: String::from(categoria_fija(token).unwrap_or(token)),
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

    /// Los símbolos que se muestran al usuario: todos menos `;`, `{` y `}`,
    /// que solo separan sentencias y bloques.
    pub fn visibles(&self) -> Vec<Simbolo> {
        self.simbolos
            .iter()
            .filter(|s| !matches!(s.token.as_str(), "PUNTOCOMA" | "LLAVE_A" | "LLAVE_C"))
            .cloned()
            .collect()
    }

    /// Todos los símbolos en orden de aparición.
    pub fn lista(&self) -> &[Simbolo] {
        &self.simbolos
    }

    /// La tabla de símbolos resumida: una fila por cada nombre **declarado** y
    /// por cada `si`, `alerta`, `simular` y `paso`, en orden de aparición.
    /// Se arma con las categorías que puso la fase sintáctica, así que hay que
    /// llamarla después de `clasificar`.
    pub fn declaraciones(&self) -> Vec<Declaracion> {
        let mut filas = Vec::new();
        for (i, s) in self.simbolos.iter().enumerate() {
            // Cada caso dice el tipo y qué lexemas forman el valor.
            let (tipo, valor) = match (s.token.as_str(), s.categoria.as_str()) {
                // El "valor" del sistema sería todo su contenido: no se pone.
                (_, "Nombre_Sistema") => ("sistema", None),
                (_, "Masa_Declarada") => ("masa", self.valor_declarado(i)),
                (_, "Resorte_Declarado") => ("resorte", self.valor_declarado(i)),
                (_, "Amortiguador_Declarado") => ("amortiguador", self.valor_declarado(i)),
                // `simular 10 s paso 0.01 s;`
                ("PR_SIMULAR", _) => ("simular", self.tramo(i + 1, "PR_PASO")),
                ("PR_PASO", _) => ("paso", self.tramo(i + 1, "PUNTOCOMA")),
                // `alerta "limite";`
                ("PR_ALERTA", _) => ("alerta", self.tramo(i + 1, "PUNTOCOMA")),
                // `si (condicion) {`
                ("PR_SI", _) => ("si", self.tramo(i + 1, "LLAVE_A").and_then(sin_parentesis)),
                _ => continue, // no lleva fila en esta tabla
            };
            // Las demás filas son la palabra reservada misma, no un nombre.
            let es_nombre = s.token == "ID";
            let mut operadores = Vec::new();
            if let Some(lexemas) = valor {
                if es_nombre {
                    operadores.push("="); // toda declaración asigna su valor
                }
                agregar_operadores(&mut operadores, lexemas);
            }
            let (valor, unidad) = match valor {
                Some(lexemas) => match cantidad(lexemas) {
                    Some((numero, unidad)) => (Some(numero), unidad),
                    None => (Some(texto(lexemas)), None),
                },
                None => (None, None),
            };
            filas.push(Declaracion {
                tipo,
                identificador: es_nombre.then(|| s.nombre.clone()),
                operador: (!operadores.is_empty()).then(|| operadores.join(", ")),
                valor,
                unidad,
                linea: s.pos.line,
            });
        }
        filas
    }

    /// Los lexemas del valor del nombre declarado en la fila `i`: los que
    /// están entre el `=` y el `;`. `None` si la declaración tuvo errores.
    fn valor_declarado(&self, i: usize) -> Option<&[Simbolo]> {
        // El parser solo anota el valor si la declaración salió bien.
        self.simbolos[i].valor.as_ref()?;
        let asignacion = self.simbolos[i..].iter().position(|s| s.token == "OP_ASIG")?;
        self.tramo(i + asignacion + 1, "PUNTOCOMA")
    }

    /// Los lexemas desde la fila `inicio` hasta antes de la primera con
    /// token `fin`. `None` si no hay ninguno o si la sentencia termina
    /// antes de encontrar `fin` (le falta una parte).
    fn tramo(&self, inicio: usize, fin: &str) -> Option<&[Simbolo]> {
        let resto = &self.simbolos[inicio..];
        let n = resto.iter().position(|s| {
            s.token == fin || matches!(s.token.as_str(), "PUNTOCOMA" | "LLAVE_A" | "LLAVE_C")
        })?;
        if n == 0 || resto[n].token != fin {
            return None;
        }
        Some(&resto[..n])
    }
}

/// La categoría de los tokens que significan siempre lo mismo. `None` para
/// los que dependen de dónde aparecen (`ID`, números, unidades y cadenas):
/// esos los clasifica el parser. El parser también cambia la de `*`, `/` y
/// `^` a `Operador_Unidad` cuando son parte de una unidad (`N*s/m`).
fn categoria_fija(token: &str) -> Option<&'static str> {
    match token {
        "PR_SISTEMA" | "PR_MASA" | "PR_RESORTE" | "PR_AMORTIGUADOR" => Some("Reservada_Declaracion"),
        "PR_ENTRE" | "PR_Y" => Some("Reservada_Conexion"),
        "PR_SUELO" => Some("Nodo_Fijo"),
        "PR_SI" => Some("Reservada_Control"),
        "PR_ALERTA" | "PR_SIMULAR" | "PR_PASO" => Some("Reservada_Accion"),
        "OP_ASIG" => Some("Operador_Asignacion"),
        "OP_ARIT" => Some("Operador_Aritmetico"),
        "OP_REL" => Some("Operador_Relacional"),
        "OP_LOG" => Some("Operador_Logico"),
        "PAR_A" | "PAR_C" => Some("Agrupacion"),
        "PUNTO" => Some("Acceso_Propiedad"),
        "PUNTOCOMA" | "LLAVE_A" | "LLAVE_C" => Some("Delimitador"),
        _ => None,
    }
}

/// Quita los paréntesis que rodean la condición de un `si`. `None` si falta
/// alguno o si no hay nada adentro.
fn sin_parentesis(lexemas: &[Simbolo]) -> Option<&[Simbolo]> {
    match lexemas {
        // `adentro @ ..` son todos los que quedan entre el primero y el último.
        [abre, adentro @ .., cierra]
            if abre.token == "PAR_A" && cierra.token == "PAR_C" && !adentro.is_empty() =>
        {
            Some(adentro)
        }
        _ => None,
    }
}

/// Une los lexemas como se escribieron en el código: con los mismos espacios
/// si están en la misma línea, o con uno solo si hay un salto de línea.
fn texto(lexemas: &[Simbolo]) -> String {
    let mut texto = String::new();
    let mut anterior: Option<&Simbolo> = None;
    for s in lexemas {
        if let Some(a) = anterior {
            let fin = a.pos.col + a.nombre.chars().count() as u32;
            let espacios = if s.pos.line == a.pos.line {
                s.pos.col.saturating_sub(fin)
            } else {
                1
            };
            texto.push_str(&" ".repeat(espacios as usize));
        }
        texto.push_str(&s.nombre);
        anterior = Some(s);
    }
    texto
}

/// Agrega a `operadores` los que aparecen en un valor, sin repetirlos. No
/// cuentan los que son parte de una cantidad: el signo de `-3 kg` ni los de
/// la unidad `N*s/m^2`.
fn agregar_operadores<'a>(operadores: &mut Vec<&'a str>, lexemas: &'a [Simbolo]) {
    if cantidad(lexemas).is_some() {
        return;
    }
    for s in lexemas {
        let es_operador = s.categoria.starts_with("Operador_") && s.categoria != "Operador_Unidad";
        if es_operador && !operadores.contains(&s.nombre.as_str()) {
            operadores.push(&s.nombre);
        }
    }
}

/// Separa el número y la unidad de un valor: `500 kg` → (`500`, `kg`).
/// Devuelve `None` si no es una sola cantidad (`2 * 500 kg`), porque ahí no
/// hay una unidad única.
fn cantidad(lexemas: &[Simbolo]) -> Option<(String, Option<String>)> {
    let mut lexemas = lexemas.iter();
    let mut numero = String::new();
    let mut primero = lexemas.next()?;
    if primero.nombre == "-" {
        numero.push('-');
        primero = lexemas.next()?;
    }
    // Categorías que el parser les pone a los números.
    if !matches!(
        primero.categoria.as_str(),
        "Valor_Masa" | "Valor_Resorte" | "Valor_Amortiguador" | "Duracion_Simulacion" | "Paso_Simulacion"
    ) {
        return None;
    }
    numero.push_str(&primero.nombre);

    // Todo lo que sigue debe ser parte de la unidad: `N`, `*`, `s`, `/`, `m`.
    let mut unidad = String::new();
    for s in lexemas {
        if !matches!(
            s.categoria.as_str(),
            "Unidad" | "Exponente_Unidad" | "Operador_Unidad"
        ) {
            return None;
        }
        unidad.push_str(&s.nombre);
    }
    let unidad = if unidad.is_empty() { None } else { Some(unidad) };
    Some((numero, unidad))
}
