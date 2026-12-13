//! Árbol de sintaxis abstracta (AST): lo que produce la fase sintáctica.
//!
//! Cada tipo de este archivo corresponde a una regla de `gramatica.ebnf`.
//! Es "abstracto" porque ya no guarda la puntuación (`;`, `{`, `(`...):
//! solo lo que importa para las fases siguientes. Cada nodo guarda su `Pos`
//! para que la fase semántica pueda reportar errores en el lugar correcto.

use std::fmt;

use crate::token::Pos;

// ---------- sistema y sus elementos ----------

/// sistema = "sistema" ID "{" { elemento } "}"
#[derive(Debug, Clone, PartialEq)]
pub struct Sistema {
    pub nombre: String,
    pub elementos: Vec<Elemento>,
    pub pos: Pos,
}

/// elemento = masa | resorte | amortiguador | si | simular
#[derive(Debug, Clone, PartialEq)]
pub enum Elemento {
    Masa {
        nombre: String,
        valor: Expr,
        pos: Pos,
    },
    Resorte {
        nombre: String,
        desde: Nodo,
        hasta: Nodo,
        valor: Expr,
        pos: Pos,
    },
    Amortiguador {
        nombre: String,
        desde: Nodo,
        hasta: Nodo,
        valor: Expr,
        pos: Pos,
    },
    Si(Si),
    Simular {
        duracion: Expr,
        paso: Expr,
        pos: Pos,
    },
}

/// nodo = "suelo" | ID — un extremo de un resorte o amortiguador.
#[derive(Debug, Clone, PartialEq)]
pub enum Nodo {
    Suelo(Pos),
    Masa(String, Pos),
}

/// si = "si" "(" condicion ")" "{" { accion } "}"
///
/// Es un `struct` aparte (y no una variante con campos) porque aparece en
/// dos lugares: como elemento del sistema y como acción dentro de otro `si`.
#[derive(Debug, Clone, PartialEq)]
pub struct Si {
    pub condicion: Expr,
    pub acciones: Vec<Accion>,
    pub pos: Pos,
}

/// accion = alerta | si
#[derive(Debug, Clone, PartialEq)]
pub enum Accion {
    Alerta { mensaje: String, pos: Pos },
    Si(Si),
}

// ---------- expresiones ----------

/// Un factor de una unidad: `s` en `N*s/m`, o `s^2` en `m/s^2`.
#[derive(Debug, Clone, PartialEq)]
pub struct FactorUnidad {
    pub simbolo: String,
    /// 1 si no se escribió `^`.
    pub exponente: i64,
    /// `true` si el factor va dividiendo (`/m`); `false` si multiplica.
    pub divide: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OpUnario {
    /// `-x`
    Negativo,
    /// `!x`
    No,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OpBinario {
    Suma,
    Resta,
    Mult,
    Div,
    Pot,
    Igual,
    Distinto,
    Menor,
    MenorIgual,
    Mayor,
    MayorIgual,
    Y,
    O,
}

impl OpBinario {
    /// El operador tal como se escribe en Resona.
    pub fn simbolo(self) -> &'static str {
        match self {
            OpBinario::Suma => "+",
            OpBinario::Resta => "-",
            OpBinario::Mult => "*",
            OpBinario::Div => "/",
            OpBinario::Pot => "^",
            OpBinario::Igual => "==",
            OpBinario::Distinto => "!=",
            OpBinario::Menor => "<",
            OpBinario::MenorIgual => "<=",
            OpBinario::Mayor => ">",
            OpBinario::MayorIgual => ">=",
            OpBinario::Y => "&&",
            OpBinario::O => "||",
        }
    }

    /// Nivel de precedencia según la escalera de la gramática: entre más
    /// alto, más fuerte se liga. Los niveles 3 (`!`), 7 (`-x`) y 9 (números
    /// y nombres) los usa `Expr::precedencia`.
    fn precedencia(self) -> u8 {
        match self {
            OpBinario::O => 1,
            OpBinario::Y => 2,
            OpBinario::Igual
            | OpBinario::Distinto
            | OpBinario::Menor
            | OpBinario::MenorIgual
            | OpBinario::Mayor
            | OpBinario::MayorIgual => 4,
            OpBinario::Suma | OpBinario::Resta => 5,
            OpBinario::Mult | OpBinario::Div => 6,
            OpBinario::Pot => 8,
        }
    }
}

impl Expr {
    /// Nivel del `-x`, la regla `unario` de la gramática.
    const PRECEDENCIA_UNARIO: u8 = 7;

    /// Nivel de precedencia de la expresión completa (ver `OpBinario::precedencia`).
    fn precedencia(&self) -> u8 {
        match self {
            Expr::Binario { op, .. } => op.precedencia(),
            Expr::Unario { op: OpUnario::No, .. } => 3,
            Expr::Unario {
                op: OpUnario::Negativo,
                ..
            } => Expr::PRECEDENCIA_UNARIO,
            Expr::Numero { .. } | Expr::Var { .. } | Expr::Propiedad { .. } => 9,
        }
    }

    /// Escribe la expresión como se escribiría en Resona: `500 kg`,
    /// `2 * (p1.desp + 1 m)`. Solo pone paréntesis donde hacen falta para que
    /// signifique lo mismo. Lo usa la tabla de símbolos para mostrar valores.
    pub fn infijo(&self) -> String {
        match self {
            Expr::Numero { valor, unidad, .. } => {
                if unidad.is_empty() {
                    format!("{valor}")
                } else {
                    format!("{valor} {}", texto_unidad(unidad))
                }
            }
            Expr::Var { .. } | Expr::Propiedad { .. } => self.to_string(),
            Expr::Unario { op, expr, .. } => {
                let signo = match op {
                    OpUnario::Negativo => "-",
                    OpUnario::No => "!",
                };
                let parentesis = expr.precedencia() < self.precedencia();
                format!("{signo}{}", expr.infijo_hijo(parentesis))
            }
            Expr::Binario { op, izq, der, .. } => {
                let p = op.precedencia();
                // Un hijo que se liga más débil que el operador va entre paréntesis.
                // Con la misma precedencia depende de la asociatividad:
                // `^` agrupa a la derecha, las comparaciones no se encadenan
                // (`a < b < c` es error) y los demás agrupan a la izquierda.
                let comparacion = p == OpBinario::Igual.precedencia();
                let igual_izq = *op == OpBinario::Pot || comparacion;
                let igual_der = *op != OpBinario::Pot;
                let mut par_izq = izq.precedencia() < p || (izq.precedencia() == p && igual_izq);
                let mut par_der = der.precedencia() < p || (der.precedencia() == p && igual_der);
                if *op == OpBinario::Pot {
                    // `(2 kg) ^ 2` necesita paréntesis: sin ellos, `2 kg ^ 2`
                    // se lee como una sola cantidad con unidad `kg^2`.
                    if let Expr::Numero { unidad, .. } = &**izq
                        && !unidad.is_empty()
                    {
                        par_izq = true;
                    }
                    // A la derecha de `^` va un `unario` (`potencia = primario
                    // [ "^" unario ]`), así que `2 ^ -3` no necesita paréntesis.
                    par_der = der.precedencia() < Expr::PRECEDENCIA_UNARIO;
                }
                format!(
                    "{} {} {}",
                    izq.infijo_hijo(par_izq),
                    op.simbolo(),
                    der.infijo_hijo(par_der)
                )
            }
        }
    }

    fn infijo_hijo(&self, parentesis: bool) -> String {
        if parentesis {
            format!("({})", self.infijo())
        } else {
            self.infijo()
        }
    }
}

/// Una expresión. Los hijos van en `Box` porque un `enum` que se contiene a
/// sí mismo necesita un tamaño fijo: `Box` guarda al hijo en otra parte de
/// la memoria (el heap) y aquí solo queda un apuntador.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// cantidad = ( ENTERO | REAL ) [ unidad ]. Sin unidad, `unidad` está vacía.
    Numero {
        valor: f64,
        unidad: Vec<FactorUnidad>,
        pos: Pos,
    },
    /// `p1`
    Var {
        nombre: String,
        pos: Pos,
    },
    /// `p1.desp`
    Propiedad {
        objeto: String,
        propiedad: String,
        pos: Pos,
    },
    Unario {
        op: OpUnario,
        expr: Box<Expr>,
        pos: Pos,
    },
    Binario {
        op: OpBinario,
        izq: Box<Expr>,
        der: Box<Expr>,
        pos: Pos,
    },
}

/// Escribe una unidad como en el código: `N*s/m`, `m/s^2`.
pub fn texto_unidad(unidad: &[FactorUnidad]) -> String {
    let mut texto = String::new();
    for (n, f) in unidad.iter().enumerate() {
        if f.divide {
            texto.push('/');
        } else if n > 0 {
            texto.push('*');
        }
        texto.push_str(&f.simbolo);
        if f.exponente != 1 {
            texto.push_str(&format!("^{}", f.exponente));
        }
    }
    texto
}

/// Imprime la expresión con paréntesis explícitos (notación prefija):
/// `1 + 2 * 3` → `(+ 1 (* 2 3))`. Así se ve qué agrupó el parser.
/// Una cantidad con unidad se escribe con la unidad entre corchetes: `500[kg]`.
impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Expr::Numero { valor, unidad, .. } => {
                if unidad.is_empty() {
                    write!(f, "{valor}")
                } else {
                    write!(f, "{valor}[{}]", texto_unidad(unidad))
                }
            }
            Expr::Var { nombre, .. } => write!(f, "{nombre}"),
            Expr::Propiedad {
                objeto, propiedad, ..
            } => write!(f, "{objeto}.{propiedad}"),
            Expr::Unario { op, expr, .. } => match op {
                OpUnario::Negativo => write!(f, "(neg {expr})"),
                OpUnario::No => write!(f, "(! {expr})"),
            },
            Expr::Binario { op, izq, der, .. } => write!(f, "({} {izq} {der})", op.simbolo()),
        }
    }
}

impl fmt::Display for Nodo {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Nodo::Suelo(_) => write!(f, "suelo"),
            Nodo::Masa(nombre, _) => write!(f, "{nombre}"),
        }
    }
}

// ---------- dibujo del árbol ----------

/// Un nodo del dibujo: un texto y sus hijos. Sirve para mostrar el AST en
/// la línea de comandos (`--ast`) y en la interfaz gráfica.
#[derive(Debug, Clone, PartialEq)]
pub struct Arbol {
    pub etiqueta: String,
    pub hijos: Vec<Arbol>,
}

impl Arbol {
    fn hoja(etiqueta: impl Into<String>) -> Self {
        Self {
            etiqueta: etiqueta.into(),
            hijos: Vec::new(),
        }
    }

    fn nodo(etiqueta: impl Into<String>, hijos: Vec<Arbol>) -> Self {
        Self {
            etiqueta: etiqueta.into(),
            hijos,
        }
    }

    /// Dibuja el árbol con líneas, como el comando `tree`:
    ///
    /// ```text
    /// sistema Edificio
    /// ├── masa p1
    /// │   └── 500 kg
    /// └── ...
    /// ```
    pub fn dibujar(&self) -> String {
        let mut salida = format!("{}\n", self.etiqueta);
        let n = self.hijos.len();
        for (i, hijo) in self.hijos.iter().enumerate() {
            hijo.dibujar_hijo(&mut salida, "", i + 1 == n);
        }
        salida
    }

    /// `prefijo` son las líneas verticales de los niveles de arriba;
    /// `ultimo` indica si este nodo es el último hijo de su padre.
    fn dibujar_hijo(&self, salida: &mut String, prefijo: &str, ultimo: bool) {
        let rama = if ultimo { "└── " } else { "├── " };
        salida.push_str(&format!("{prefijo}{rama}{}\n", self.etiqueta));
        let prefijo_hijos = format!("{prefijo}{}", if ultimo { "    " } else { "│   " });
        let n = self.hijos.len();
        for (i, hijo) in self.hijos.iter().enumerate() {
            hijo.dibujar_hijo(salida, &prefijo_hijos, i + 1 == n);
        }
    }
}

impl Sistema {
    pub fn arbol(&self) -> Arbol {
        let hijos = self.elementos.iter().map(Elemento::arbol).collect();
        Arbol::nodo(format!("sistema {}", self.nombre), hijos)
    }
}

impl Elemento {
    pub fn arbol(&self) -> Arbol {
        match self {
            Elemento::Masa { nombre, valor, .. } => {
                Arbol::nodo(format!("masa {nombre}"), vec![valor.arbol()])
            }
            Elemento::Resorte {
                nombre,
                desde,
                hasta,
                valor,
                ..
            } => Arbol::nodo(
                format!("resorte {nombre} entre {desde} y {hasta}"),
                vec![valor.arbol()],
            ),
            Elemento::Amortiguador {
                nombre,
                desde,
                hasta,
                valor,
                ..
            } => Arbol::nodo(
                format!("amortiguador {nombre} entre {desde} y {hasta}"),
                vec![valor.arbol()],
            ),
            Elemento::Si(si) => si.arbol(),
            Elemento::Simular { duracion, paso, .. } => Arbol::nodo(
                "simular",
                vec![
                    Arbol::nodo("duración", vec![duracion.arbol()]),
                    Arbol::nodo("paso", vec![paso.arbol()]),
                ],
            ),
        }
    }
}

impl Si {
    pub fn arbol(&self) -> Arbol {
        let mut hijos = vec![Arbol::nodo("condición", vec![self.condicion.arbol()])];
        for accion in &self.acciones {
            hijos.push(match accion {
                Accion::Alerta { mensaje, .. } => Arbol::hoja(format!("alerta {mensaje:?}")),
                Accion::Si(si) => si.arbol(),
            });
        }
        Arbol::nodo("si", hijos)
    }
}

impl Expr {
    pub fn arbol(&self) -> Arbol {
        match self {
            Expr::Numero { valor, unidad, .. } => {
                if unidad.is_empty() {
                    Arbol::hoja(format!("{valor}"))
                } else {
                    Arbol::hoja(format!("{valor} {}", texto_unidad(unidad)))
                }
            }
            Expr::Var { .. } | Expr::Propiedad { .. } => Arbol::hoja(self.to_string()),
            Expr::Unario { op, expr, .. } => {
                let etiqueta = match op {
                    OpUnario::Negativo => "neg",
                    OpUnario::No => "!",
                };
                Arbol::nodo(etiqueta, vec![expr.arbol()])
            }
            Expr::Binario { op, izq, der, .. } => Arbol::nodo(op.simbolo(), vec![izq.arbol(), der.arbol()]),
        }
    }
}
