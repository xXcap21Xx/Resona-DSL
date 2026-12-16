//! Tabla de símbolos.
//!
//! Tiene **una fila por cada lexema** del programa, con su línea y columna:
//! identificadores, números, unidades, cadenas, palabras reservadas
//! (`sistema`, `masa`...), operadores (`=`, `*`, `>`...) y delimitadores
//! (`;`, `{`...). Solo quedan fuera los comentarios y los espacios, que no
//! son lexemas, y los errores léxicos.
//!
//! De ella sale también la tabla resumida, con una fila por cada nombre
//! declarado (ver `Declaracion` y `declaraciones`).
//!
//! Al mostrarla completa se omite el `;` (ver `visibles`), pero se guarda
//! porque marca dónde termina cada sentencia. Las llaves `{` y `}` sí se
//! muestran: son los delimitadores que abren y cierran cada bloque.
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

/// Una fila de la tabla resumida: un nombre que el programa
/// **declara** (el sistema, una masa, un resorte o un amortiguador), con lo
/// que se sabe de él y dónde se usa.
#[derive(Debug, Clone, PartialEq)]
pub struct Declaracion {
    /// `sistema`, `masa`, `resorte` o `amortiguador`.
    pub categoria: &'static str,
    /// El nombre declarado.
    pub identificador: String,
    /// `500`, o el texto completo si no es una sola cantidad (`2 * 500 kg`).
    /// `None` en el sistema y en las declaraciones con errores.
    pub valor: Option<String>,
    /// `kg`, `N/m`. `None` si no hay unidad o si el valor es una expresión.
    pub unidad: Option<String>,
    /// Los dos nodos que une, como se escribieron: `suelo ↔ p1`. `None` si no
    /// es un resorte o amortiguador, o si la conexión está incompleta.
    pub conecta: Option<String>,
    /// Línea donde se declara.
    pub linea: u32,
    /// Líneas donde se usa el nombre, en orden y sin repetir.
    pub usos: Vec<u32>,
}

impl Declaracion {
    /// Las líneas de uso como texto: `5, 6, 8`, o `—` si no se usa.
    pub fn texto_usos(&self) -> String {
        if self.usos.is_empty() {
            return String::from("—");
        }
        let lineas: Vec<String> = self.usos.iter().map(u32::to_string).collect();
        lineas.join(", ")
    }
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

    /// Los símbolos que se muestran al usuario: todos menos el `;`, que solo
    /// separa sentencias. Las llaves `{` y `}` sí se muestran.
    pub fn visibles(&self) -> Vec<Simbolo> {
        self.simbolos
            .iter()
            .filter(|s| s.token != "PUNTOCOMA")
            .cloned()
            .collect()
    }

    /// Todos los símbolos en orden de aparición.
    pub fn lista(&self) -> &[Simbolo] {
        &self.simbolos
    }

    /// La tabla resumida: una fila por cada nombre
    /// **declarado**, en orden de aparición. Se arma con las categorías que
    /// puso la fase sintáctica, así que hay que llamarla después de
    /// `clasificar`.
    ///
    /// No revisa el significado: un nombre declarado dos veces tiene dos filas
    /// (con los mismos usos) y uno que se usa sin declarar no tiene ninguna.
    /// Reportar esos casos le toca a la fase semántica.
    pub fn declaraciones(&self) -> Vec<Declaracion> {
        let mut filas = Vec::new();
        for (i, s) in self.simbolos.iter().enumerate() {
            let categoria = match s.categoria.as_str() {
                "Nombre_Sistema" => "sistema",
                "Masa_Declarada" => "masa",
                "Resorte_Declarado" => "resorte",
                "Amortiguador_Declarado" => "amortiguador",
                _ => continue, // no declara un nombre
            };
            // El "valor" del sistema sería todo su contenido: no se pone.
            let lexemas = if categoria == "sistema" {
                None
            } else {
                self.valor_declarado(i)
            };
            let (valor, unidad) = match lexemas {
                Some(lexemas) => match cantidad(lexemas) {
                    Some((numero, unidad)) => (Some(numero), unidad),
                    None => (Some(texto(lexemas)), None),
                },
                None => (None, None),
            };
            filas.push(Declaracion {
                categoria,
                identificador: s.nombre.clone(),
                valor,
                unidad,
                conecta: self.conexion(i),
                linea: s.pos.line,
                usos: self.usos(&s.nombre),
            });
        }
        filas
    }

    /// Los nodos que une el resorte o amortiguador de la fila `i`: lo que está
    /// entre su nombre y el `=` debe ser `entre` nodo `y` nodo.
    fn conexion(&self, i: usize) -> Option<String> {
        let es_nodo = |s: &Simbolo| s.token == "PR_SUELO" || s.token == "ID";
        match self.tramo(i + 1, "OP_ASIG")? {
            [entre, desde, y, hasta]
                if entre.token == "PR_ENTRE" && es_nodo(desde) && y.token == "PR_Y" && es_nodo(hasta) =>
            {
                Some(format!("{} ↔ {}", desde.nombre, hasta.nombre))
            }
            _ => None,
        }
    }

    /// Las líneas donde se usa `nombre`: en una conexión (`entre p1 y p2`) o
    /// en una expresión (`p1.desp > 0.05 m`). Una propiedad que se llame igual
    /// (`x.p1`) no cuenta, porque su categoría es otra.
    fn usos(&self, nombre: &str) -> Vec<u32> {
        let mut lineas: Vec<u32> = self
            .simbolos
            .iter()
            .filter(|s| s.nombre == nombre)
            .filter(|s| matches!(s.categoria.as_str(), "Masa_Conectada" | "Variable_Usada"))
            .map(|s| s.pos.line)
            .collect();
        // Las filas ya están en orden: las líneas repetidas quedan juntas.
        lineas.dedup();
        lineas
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
        "Valor_Masa" | "Valor_Resorte" | "Valor_Amortiguador"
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
