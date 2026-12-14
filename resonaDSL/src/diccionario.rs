//! Diccionario de errores de Resona.
//!
//! Aquí están **todos** los errores que puede reportar el compilador, cada uno
//! con su código. Es la única lista: el analizador léxico y el sintáctico
//! crean sus errores con un `CodigoError`, y la interfaz gráfica muestra este
//! diccionario completo en la pestaña «Errores».
//!
//! Los códigos se agrupan por fase:
//! - 100 a 199: errores léxicos.
//! - 200 a 299: errores sintácticos.
//!
//! Para agregar un error: una variante nueva en `CodigoError`, su entrada en
//! `CodigoError::entrada`, su lugar en `DICCIONARIO` y su fila en `errores.md`.

/// La clave del diccionario: un error posible del compilador.
///
/// `Copy` permite pasar el código por valor sin moverlo, como si fuera un número.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodigoError {
    // --- Léxicos (100) ---
    CaracterNoReconocido,
    AmpersandSuelto,
    BarraSuelta,
    CadenaSinCerrar,
    EscapeInvalido,
    EnteroDemasiadoGrande,
    RealFueraDeRango,
    ReservadaIncompleta,

    // --- Sintácticos (200) ---
    SeEsperaba,
    FaltaSistema,
    ElementoInvalido,
    AlertaFueraDeSi,
    FaltaPuntoYComa,
    FaltaExpresion,
    ComparacionEncadenada,
    FaltaLlave,
    SobraDespuesDelSistema,
    DemasiadoAnidamiento,
    DemasiadosOperadores,
}

/// El significado de un código: lo que se muestra en el diccionario.
pub struct EntradaError {
    pub codigo: u16,
    /// "léxico" o "sintáctico".
    pub fase: &'static str,
    /// Nombre corto del error.
    pub nombre: &'static str,
    /// Qué lo provoca.
    pub causa: &'static str,
    /// Un trozo de programa que lo produce.
    pub ejemplo: &'static str,
}

/// Todos los códigos, en el orden en que se muestran.
pub const DICCIONARIO: [CodigoError; 19] = [
    CodigoError::CaracterNoReconocido,
    CodigoError::AmpersandSuelto,
    CodigoError::BarraSuelta,
    CodigoError::CadenaSinCerrar,
    CodigoError::EscapeInvalido,
    CodigoError::EnteroDemasiadoGrande,
    CodigoError::RealFueraDeRango,
    CodigoError::ReservadaIncompleta,
    CodigoError::SeEsperaba,
    CodigoError::FaltaSistema,
    CodigoError::ElementoInvalido,
    CodigoError::AlertaFueraDeSi,
    CodigoError::FaltaPuntoYComa,
    CodigoError::FaltaExpresion,
    CodigoError::ComparacionEncadenada,
    CodigoError::FaltaLlave,
    CodigoError::SobraDespuesDelSistema,
    CodigoError::DemasiadoAnidamiento,
    CodigoError::DemasiadosOperadores,
];

const LEXICO: &str = "léxico";
const SINTACTICO: &str = "sintáctico";

impl CodigoError {
    /// Busca el código en el diccionario y devuelve su entrada.
    ///
    /// `match` obliga a cubrir todas las variantes: si se agrega un error y se
    /// olvida su entrada, el programa no compila.
    pub fn entrada(self) -> EntradaError {
        let (codigo, fase, nombre, causa, ejemplo) = match self {
            CodigoError::CaracterNoReconocido => (
                101,
                LEXICO,
                "Carácter no reconocido",
                "Un carácter que no inicia ningún patrón del lenguaje (fuera del alfabeto ASCII o sin uso)",
                "500 @ kg",
            ),
            CodigoError::AmpersandSuelto => (
                102,
                LEXICO,
                "'&' suelto",
                "Un '&' sin otro '&' después; el operador es '&&'",
                "a & b",
            ),
            CodigoError::BarraSuelta => (
                103,
                LEXICO,
                "'|' suelto",
                "Un '|' sin otro '|' después; el operador es '||'",
                "a | b",
            ),
            CodigoError::CadenaSinCerrar => (
                104,
                LEXICO,
                "Cadena sin cerrar",
                "La cadena llega al fin de la línea o del archivo sin la comilla de cierre",
                "alerta \"limite;",
            ),
            CodigoError::EscapeInvalido => (
                105,
                LEXICO,
                "Escape inválido",
                "Una '\\' dentro de una cadena seguida de algo que no es n, t, \" o \\",
                "\"ab\\qcd\"",
            ),
            CodigoError::EnteroDemasiadoGrande => (
                106,
                LEXICO,
                "Entero demasiado grande",
                "El entero no cabe en 64 bits (máximo 9223372036854775807)",
                "99999999999999999999",
            ),
            CodigoError::RealFueraDeRango => (
                107,
                LEXICO,
                "Real fuera de rango",
                "El número real es infinito al convertirlo",
                "1e999",
            ),
            CodigoError::ReservadaIncompleta => (
                108,
                LEXICO,
                "Palabra reservada incompleta",
                "Una palabra reservada a la que le faltan letras (no es reservada ni puede ser un nombre)",
                "rete k1 entre suelo y p1",
            ),
            CodigoError::SeEsperaba => (
                201,
                SINTACTICO,
                "Se esperaba otro token",
                "Falta un token que la regla exige en ese lugar",
                "masa p2 400 kg;",
            ),
            CodigoError::FaltaSistema => (
                202,
                SINTACTICO,
                "El programa no empieza con 'sistema'",
                "El archivo no empieza con 'sistema' o está vacío",
                "masa p1 = 1 kg;",
            ),
            CodigoError::ElementoInvalido => (
                203,
                SINTACTICO,
                "Elemento del sistema inválido",
                "Una sentencia del sistema no empieza con masa, resorte, amortiguador, si o simular",
                "= 3;",
            ),
            CodigoError::AlertaFueraDeSi => (
                204,
                SINTACTICO,
                "'alerta' fuera de un 'si'",
                "Una alerta escrita directo en el sistema",
                "alerta \"x\";",
            ),
            CodigoError::FaltaPuntoYComa => (
                205,
                SINTACTICO,
                "Falta ';'",
                "Una sentencia que no termina en ';'",
                "masa p1 = 500 kg",
            ),
            CodigoError::FaltaExpresion => (
                206,
                SINTACTICO,
                "Se esperaba una expresión",
                "Falta un número, un nombre o '(' donde va un valor",
                "= * 900 N*s/m",
            ),
            CodigoError::ComparacionEncadenada => (
                207,
                SINTACTICO,
                "Comparaciones encadenadas",
                "Dos operadores relacionales seguidos; se deben unir con '&&'",
                "0 m < p1.desp < 1 m",
            ),
            CodigoError::FaltaLlave => (
                208,
                SINTACTICO,
                "Falta '}'",
                "Un bloque 'sistema' o 'si' que no se cerró",
                "si (a > 1) { alerta \"a\";",
            ),
            CodigoError::SobraDespuesDelSistema => (
                209,
                SINTACTICO,
                "Texto después del sistema",
                "Hay algo después de la '}' del sistema; solo puede haber un sistema por archivo",
                "sistema A { } sistema B { }",
            ),
            CodigoError::DemasiadoAnidamiento => (
                210,
                SINTACTICO,
                "Demasiados niveles anidados",
                "Más de 64 niveles de '(', '-', '!', '^' o 'si' uno dentro de otro",
                "((((...1...))))",
            ),
            CodigoError::DemasiadosOperadores => (
                211,
                SINTACTICO,
                "Demasiados operadores",
                "Más de 256 operadores en una sola sentencia",
                "1+1+1+... (257 '+')",
            ),
        };
        EntradaError {
            codigo,
            fase,
            nombre,
            causa,
            ejemplo,
        }
    }
}
