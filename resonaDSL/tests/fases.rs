//! Pruebas por fase. Se corren con `cargo test`.
//! Cada función marcada con `#[test]` es una prueba independiente.

use resona::ast::{Accion, Elemento, Nodo, Sistema};
use resona::lexer::Lexer;
use resona::parser::Parser;
use resona::token::TokenKind::{self, *};

// ---------- ayudantes ----------

/// Tokens de `src` sin el EOF final. Falla si hay errores léxicos.
fn kinds(src: &str) -> Vec<TokenKind> {
    let mut kinds: Vec<TokenKind> = Lexer::new(src)
        .tokenize()
        .unwrap()
        .into_iter()
        .map(|t| t.kind)
        .collect();
    assert_eq!(kinds.pop(), Some(Eof), "el último token debe ser EOF");
    kinds
}

/// Posiciones (línea, columna) de los errores léxicos de `src`.
fn errores(src: &str) -> Vec<(u32, u32)> {
    match Lexer::new(src).tokenize() {
        Ok(_) => Vec::new(),
        Err(errs) => errs.iter().map(|e| (e.pos.line, e.pos.col)).collect(),
    }
}

fn id(nombre: &str) -> TokenKind {
    Id(nombre.into())
}

fn unidad(simbolo: &str) -> TokenKind {
    Unidad(simbolo.into())
}

fn rel(op: &str) -> TokenKind {
    OpRel(op.into())
}

fn log(op: &str) -> TokenKind {
    OpLog(op.into())
}

// ---------- fase léxica: casos válidos ----------

/// La línea que la especificación desglosa en la sección 2.
#[test]
fn lexico_linea_de_la_especificacion() {
    assert_eq!(
        kinds("resorte k1 entre suelo y p1 = 2.5e5 N/m;"),
        vec![
            PrResorte,
            id("k1"),
            PrEntre,
            PrSuelo,
            PrY,
            id("p1"),
            OpAsig,
            Real(250000.0),
            unidad("N"),
            OpArit('/'),
            unidad("m"),
            PuntoComa,
        ]
    );
}

#[test]
fn lexico_programa_de_prueba_completo() {
    let src = include_str!("../ejemplos/ok_edificio.res");
    let tokens = Lexer::new(src).tokenize().unwrap();
    assert_eq!(tokens.len(), 75 + 1); // 75 tokens + EOF
    assert_eq!(tokens[0].kind, PrSistema);
    // El comentario de la línea 1 se descarta: el primer token está en la línea 2.
    assert_eq!((tokens[0].pos.line, tokens[0].pos.col), (2, 1));
}

#[test]
fn lexico_todas_las_reservadas_y_unidades() {
    assert_eq!(
        kinds("sistema masa resorte amortiguador entre y suelo si alerta simular paso"),
        vec![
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
            PrPaso
        ]
    );
    assert_eq!(
        kinds("kg g m cm mm s ms N kN Hz"),
        vec![
            unidad("kg"),
            unidad("g"),
            unidad("m"),
            unidad("cm"),
            unidad("mm"),
            unidad("s"),
            unidad("ms"),
            unidad("N"),
            unidad("kN"),
            unidad("Hz")
        ]
    );
}

#[test]
fn lexico_numeros() {
    assert_eq!(kinds("10 500"), vec![Entero(10), Entero(500)]);
    assert_eq!(
        kinds("0.05 2.5e5 1e-3 2E+2"),
        vec![Real(0.05), Real(250000.0), Real(0.001), Real(200.0)]
    );
}

#[test]
fn lexico_operadores_y_delimitadores() {
    assert_eq!(
        kinds("+ - * / ^"),
        vec![OpArit('+'), OpArit('-'), OpArit('*'), OpArit('/'), OpArit('^')]
    );
    assert_eq!(
        kinds("== != < <= > >="),
        vec![rel("=="), rel("!="), rel("<"), rel("<="), rel(">"), rel(">=")]
    );
    assert_eq!(kinds("&& || ! ="), vec![log("&&"), log("||"), log("!"), OpAsig]);
    assert_eq!(
        kinds("{ } ( ) ; ."),
        vec![LlaveA, LlaveC, ParA, ParC, PuntoComa, Punto]
    );
}

#[test]
fn lexico_cadena_resuelve_escapes() {
    // r#"..."# es un texto "crudo": las barras invertidas no se interpretan.
    assert_eq!(kinds(r#""limite""#), vec![Cadena("limite".into())]);
    assert_eq!(kinds(r#""a\n\t\"b\"\\""#), vec![Cadena("a\n\t\"b\"\\".into())]);
    assert_eq!(kinds(r#""""#), vec![Cadena(String::new())]);
}

#[test]
fn lexico_comentarios_y_espacios_se_descartan() {
    assert_eq!(kinds("// solo un comentario"), vec![]);
    assert_eq!(kinds("a // comentario\n\t b\r\n"), vec![id("a"), id("b")]);
}

// ---------- fase léxica: sección 6.1, lexemas que se solapan ----------

#[test]
fn solape_real_con_exponente() {
    assert_eq!(kinds("2.5e5"), vec![Real(250000.0)]);
}

#[test]
fn solape_exponente_incompleto_retrocede_a_q3() {
    assert_eq!(kinds("2.5e+x"), vec![Real(2.5), id("e"), OpArit('+'), id("x")]);
    // Tras retroceder, las columnas deben seguir siendo correctas.
    let tokens = Lexer::new("2.5e+x").tokenize().unwrap();
    let columnas: Vec<u32> = tokens.iter().map(|t| t.pos.col).collect();
    assert_eq!(columnas, vec![1, 4, 5, 6, 7]);
}

#[test]
fn solape_punto_sin_decimales_retrocede_a_q1() {
    assert_eq!(kinds("3.x"), vec![Entero(3), Punto, id("x")]);
    assert_eq!(kinds("7e"), vec![Entero(7), id("e")]);
}

#[test]
fn solape_digito_dentro_de_identificador() {
    assert_eq!(kinds("p1.desp"), vec![id("p1"), Punto, id("desp")]);
}

#[test]
fn solape_operadores_de_uno_y_dos_caracteres() {
    assert_eq!(kinds(">= >"), vec![rel(">="), rel(">")]);
    assert_eq!(kinds("a / b // c"), vec![id("a"), OpArit('/'), id("b")]);
}

#[test]
fn solape_reservadas_contra_identificadores() {
    assert_eq!(kinds("entre entrada"), vec![PrEntre, id("entrada")]);
    assert_eq!(
        kinds("si simular sistema simulacion"),
        vec![PrSi, PrSimular, PrSistema, id("simulacion")]
    );
}

#[test]
fn solape_unidades_contra_identificadores() {
    assert_eq!(
        kinds("m ms m1 mss"),
        vec![unidad("m"), unidad("ms"), id("m1"), id("mss")]
    );
    assert_eq!(kinds("0.05m"), vec![Real(0.05), unidad("m")]);
}

// ---------- fase léxica: errores ----------

#[test]
fn error_reporta_todos_los_caracteres_invalidos_con_posicion() {
    assert_eq!(errores("masa p1 = 500 @ kg; #"), vec![(1, 15), (1, 21)]);
    assert_eq!(errores("a\n\n  @"), vec![(3, 3)]);
}

#[test]
fn error_ampersand_y_barra_sueltos() {
    assert_eq!(errores("a & b"), vec![(1, 3)]);
    assert_eq!(errores("a | b"), vec![(1, 3)]);
}

#[test]
fn error_cadena_sin_cerrar() {
    // Un solo error, en la comilla de apertura; la línea siguiente se analiza normal.
    assert_eq!(errores("alerta \"limite;\nmasa p1 = 1 kg;"), vec![(1, 8)]);
    assert_eq!(errores("\"hasta el fin"), vec![(1, 1)]);
}

#[test]
fn error_escape_invalido() {
    // Un solo error, en la barra invertida; el resto de la cadena no genera más.
    assert_eq!(errores(r#"alerta "ab\qcd" ;"#), vec![(1, 11)]);
}

#[test]
fn error_numero_fuera_de_rango() {
    assert_eq!(errores("99999999999999999999"), vec![(1, 1)]);
    assert_eq!(errores("1e999"), vec![(1, 1)]);
    assert_eq!(errores("1.5e400"), vec![(1, 1)]);
}

/// El ejemplo de la demo debe producir los 8 errores que documenta `errores.md`.
/// Si se cambia el ejemplo, hay que actualizar esta prueba y el catálogo.
#[test]
fn error_ejemplo_lexico_coincide_con_el_catalogo() {
    let src = include_str!("../ejemplos/error_lexico.res");
    assert_eq!(
        errores(src),
        vec![
            (3, 17), // '@'
            (4, 20), // '#'
            (5, 24), // '&' suelto
            (5, 50), // cadena sin cerrar
            (6, 18), // escape inválido
            (7, 13), // entero demasiado grande
            (8, 13), // real fuera de rango
            (9, 21), // '|' suelto
        ]
    );
}

#[test]
fn error_letras_fuera_del_alfabeto() {
    // El alfabeto de Resona es ASCII: la ñ no puede formar identificadores.
    assert_eq!(errores("masa año = 1 kg;"), vec![(1, 7)]);
}

/// Tokens (clase, lexema) que entrega `analizar`, sin el EOF, y cuántos errores hubo.
fn con_errores(src: &str) -> (Vec<(TokenKind, String)>, usize) {
    let (mut tokens, errs) = Lexer::new(src).analizar();
    assert_eq!(
        tokens.pop().map(|t| t.kind),
        Some(Eof),
        "el último token debe ser EOF"
    );
    (
        tokens.into_iter().map(|t| (t.kind, t.lexema)).collect(),
        errs.len(),
    )
}

#[test]
fn error_emite_token_error_lex_y_continua() {
    let (tokens, errores) = con_errores("500 @ kg");
    assert_eq!(
        tokens,
        vec![
            (Entero(500), "500".into()),
            (ErrorLex, "@".into()),
            (unidad("kg"), "kg".into())
        ]
    );
    assert_eq!(errores, 1);
}

#[test]
fn error_lex_conserva_el_lexema_completo() {
    // Cadena sin cerrar: el lexema llega hasta el fin de la línea.
    let (tokens, errores) = con_errores("alerta \"limite;\nmasa");
    assert_eq!(
        tokens,
        vec![
            (PrAlerta, "alerta".into()),
            (ErrorLex, "\"limite;".into()),
            (PrMasa, "masa".into())
        ]
    );
    assert_eq!(errores, 1);
    // Escape inválido y número fuera de rango: un solo ERROR_LEX por lexema.
    assert_eq!(
        con_errores(r#""ab\qcd""#),
        (vec![(ErrorLex, r#""ab\qcd""#.into())], 1)
    );
    assert_eq!(
        con_errores("1e999 & x").0[..2],
        [(ErrorLex, "1e999".into()), (ErrorLex, "&".into())]
    );
}

#[test]
fn error_lex_no_aparece_en_programas_validos() {
    let src = include_str!("../ejemplos/ok_edificio.res");
    let (tokens, errores) = Lexer::new(src).analizar();
    assert!(errores.is_empty());
    assert!(tokens.iter().all(|t| t.kind != ErrorLex));
}

// ---------- tabla de símbolos ----------

#[test]
fn simbolos_guarda_cada_identificador_una_vez() {
    let mut lexer = Lexer::new("masa p1 = 1 kg;\nmasa p2 = 2 kg;\nresorte k entre p1 y p2 = 3 N/m;");
    lexer.tokenize().unwrap();
    let tabla: Vec<(&str, u32, u32, u32)> = lexer
        .simbolos
        .lista()
        .iter()
        .map(|s| (s.nombre.as_str(), s.pos.line, s.pos.col, s.usos))
        .collect();
    // (nombre, línea, columna, usos); las reservadas y unidades no entran.
    assert_eq!(tabla, vec![("p1", 1, 6, 2), ("p2", 2, 6, 2), ("k", 3, 9, 1)]);
}

// ---------- fase sintáctica: ayudantes ----------

/// Analiza `src` (léxico + sintáctico). Falla si hay cualquier error.
fn sistema(src: &str) -> Sistema {
    let tokens = Lexer::new(src).tokenize().unwrap();
    Parser::new(tokens).parse().unwrap()
}

/// Posiciones (línea, columna) de los errores sintácticos de `src`.
/// Falla si hay errores léxicos: esas pruebas son de la fase 2.
fn errores_sint(src: &str) -> Vec<(u32, u32)> {
    let tokens = Lexer::new(src).tokenize().unwrap();
    match Parser::new(tokens).parse() {
        Ok(_) => Vec::new(),
        Err(errs) => errs.iter().map(|e| (e.pos.line, e.pos.col)).collect(),
    }
}

/// Analiza una expresión suelta (como valor de una masa) y la devuelve con
/// paréntesis explícitos, para ver cómo la agrupó el parser.
fn expr(src: &str) -> String {
    let s = sistema(&format!("sistema S {{ masa x = {src}; }}"));
    match &s.elementos[0] {
        Elemento::Masa { valor, .. } => valor.to_string(),
        otro => panic!("se esperaba una masa, salió {otro:?}"),
    }
}

/// Igual que `expr`, pero como condición de un `si` (admite `&&`, `||`, `!`...).
fn cond(src: &str) -> String {
    let s = sistema(&format!("sistema S {{ si ({src}) {{ }} }}"));
    match &s.elementos[0] {
        Elemento::Si(si) => si.condicion.to_string(),
        otro => panic!("se esperaba un si, salió {otro:?}"),
    }
}

// ---------- fase sintáctica: casos válidos ----------

#[test]
fn sintactico_ejemplo_del_edificio() {
    let s = sistema(include_str!("../ejemplos/ok_edificio.res"));
    assert_eq!(s.nombre, "Edificio");
    assert_eq!(s.elementos.len(), 7);
    match &s.elementos[2] {
        Elemento::Resorte {
            nombre,
            desde,
            hasta,
            valor,
            ..
        } => {
            assert_eq!(nombre, "k1");
            assert!(matches!(desde, Nodo::Suelo(_)));
            assert!(matches!(hasta, Nodo::Masa(m, _) if m == "p1"));
            assert_eq!(valor.to_string(), "250000[N/m]");
        }
        otro => panic!("se esperaba un resorte, salió {otro:?}"),
    }
}

#[test]
fn sintactico_sistema_vacio() {
    assert!(sistema("sistema Vacio { }").elementos.is_empty());
}

/// Los casos de solape de la sección 6.1 forman un programa válido.
#[test]
fn sintactico_ejemplo_de_solapes() {
    let s = sistema(include_str!("../ejemplos/ok_solapes.res"));
    assert_eq!(s.nombre, "simulacion");
    assert_eq!(s.elementos.len(), 6);
}

/// Los retrocesos no tienen errores léxicos, pero no son un programa.
#[test]
fn retrocesos_solo_pasan_la_fase_lexica() {
    let src = include_str!("../ejemplos/lexico_retrocesos.res");
    assert_eq!(
        kinds(src),
        vec![
            Real(2.5),
            id("e"),
            OpArit('+'),
            id("x"),
            Entero(3),
            Punto,
            id("x")
        ]
    );
    assert_eq!(errores_sint(src), vec![(8, 1)]); // "el programa debe empezar con 'sistema'"
}

#[test]
fn precedencia() {
    assert_eq!(expr("1 + 2 * 3"), "(+ 1 (* 2 3))");
    assert_eq!(expr("(1 + 2) * 3"), "(* (+ 1 2) 3)");
}

#[test]
fn asociatividad_izquierda() {
    assert_eq!(expr("10 - 4 - 3"), "(- (- 10 4) 3)");
    assert_eq!(expr("8 / 4 / 2"), "(/ (/ 8 4) 2)");
}

#[test]
fn potencia_derecha_y_negativo() {
    assert_eq!(expr("-2 ^ 3 ^ 2"), "(neg (^ 2 (^ 3 2)))");
}

#[test]
fn unidades_compuestas() {
    assert_eq!(expr("900 N*s/m"), "900[N*s/m]");
    assert_eq!(expr("9.81 m/s^2"), "9.81[m/s^2]");
    assert_eq!(expr("2 m^2"), "2[m^2]");
}

/// Un `*`, `/` o `^` después de una unidad solo es parte de ella si le
/// sigue otra unidad (o un entero, para `^`).
#[test]
fn unidad_contra_operador() {
    assert_eq!(expr("500 kg * 2"), "(* 500[kg] 2)");
    assert_eq!(expr("2 * 200 kg"), "(* 2 200[kg])");
    assert_eq!(expr("10 m / 2 s"), "(/ 10[m] 2[s])");
    assert_eq!(expr("2 ^ 3"), "(^ 2 3)");
}

#[test]
fn condiciones_logicas() {
    assert_eq!(cond("p1.desp > 0.05 m"), "(> p1.desp 0.05[m])");
    // && se liga más fuerte que ||, y ! más fuerte que &&.
    assert_eq!(
        cond("a > 1 || !b < 2 && c == 3"),
        "(|| (> a 1) (&& (! (< b 2)) (== c 3)))"
    );
    assert_eq!(
        cond("(a > 1 || b > 2) && c != 0"),
        "(&& (|| (> a 1) (> b 2)) (!= c 0))"
    );
}

#[test]
fn si_anidado() {
    let s = sistema("sistema S { si (a > 1) { alerta \"x\"; si (a > 2) { alerta \"y\"; } } }");
    let Elemento::Si(si) = &s.elementos[0] else {
        panic!("se esperaba un si");
    };
    assert_eq!(si.acciones.len(), 2);
    assert!(matches!(&si.acciones[0], Accion::Alerta { mensaje, .. } if mensaje == "x"));
    assert!(matches!(&si.acciones[1], Accion::Si(interno) if interno.acciones.len() == 1));
}

#[test]
fn arbol_dibujado() {
    let s = sistema("sistema S { masa p = 2 * 3 kg; }");
    assert_eq!(
        s.arbol().dibujar(),
        "sistema S\n└── masa p\n    └── *\n        ├── 2\n        └── 3 kg\n"
    );
}

// ---------- fase sintáctica: errores ----------

/// El ejemplo de la demo debe producir los 11 errores que documenta `errores.md`,
/// uno por línea incorrecta y sin errores en cascada.
#[test]
fn error_ejemplo_sintactico_coincide_con_el_catalogo() {
    assert_eq!(
        errores_sint(include_str!("../ejemplos/error_sintactico.res")),
        vec![
            (4, 19),  // falta ';'
            (5, 11),  // se esperaba '='
            (6, 26),  // se esperaba 'y'
            (7, 38),  // se esperaba una expresión
            (8, 3),   // 'alerta' fuera de un 'si'
            (9, 21),  // comparaciones encadenadas
            (12, 3),  // falta '}' del 'si'
            (13, 16), // se esperaba 'paso'
            (14, 24), // se esperaba 'alerta' o 'si'
            (15, 3),  // se esperaba un elemento
            (17, 1),  // dos sistemas
        ]
    );
}

#[test]
fn error_programa_sin_sistema() {
    assert_eq!(errores_sint("masa p1 = 1 kg;"), vec![(1, 1)]);
    assert_eq!(errores_sint(""), vec![(1, 1)]);
}

#[test]
fn error_falta_llave_del_sistema() {
    // El error se marca en el fin del archivo (columna 27).
    assert_eq!(errores_sint("sistema S { masa p = 1 kg;"), vec![(1, 27)]);
}

#[test]
fn error_falta_punto_y_coma_se_marca_en_la_linea_anterior() {
    assert_eq!(errores_sint("sistema S {\n  masa p = 1 kg\n}"), vec![(2, 16)]);
}

#[test]
fn error_propiedad_incompleta() {
    assert_eq!(errores_sint("sistema S { si (p1. > 1) { } }"), vec![(1, 21)]);
}

/// Sin cascada: al faltar la `{`, el parser se recupera en `alerta`; esa
/// `alerta` no debe reportarse otra vez como "fuera de un 'si'".
#[test]
fn error_no_se_repite_en_el_mismo_token() {
    let src = "sistema S {\n  si (p1.desp > 0.05 m) alerta \"limite\";\n  masa p = 1 kg\n}";
    assert_eq!(errores_sint(src), vec![(2, 25), (3, 16)]);
    // Lo mismo cuando la sentencia rota termina justo antes de `alerta`.
    assert_eq!(
        errores_sint("sistema S { masa p = alerta \"x\"; }"),
        vec![(1, 22)]
    );
}

/// 64 paréntesis anidados se aceptan; con 65 hay error (y no un "stack overflow").
#[test]
fn error_limite_de_anidamiento() {
    let anidar = |n: usize| format!("sistema S {{ masa x = {}1{}; }}", "(".repeat(n), ")".repeat(n));
    assert_eq!(errores_sint(&anidar(64)), vec![]);
    // "sistema S { masa x = " ocupa 21 columnas: el '1' tras 65 '(' está en la 87.
    assert_eq!(errores_sint(&anidar(65)), vec![(1, 87)]);
    // Casos extremos: no deben tumbar el compilador.
    assert_eq!(errores_sint(&anidar(100_000)).len(), 1);
    let menos = format!("sistema S {{ masa x = {}1; }}", "- ".repeat(100_000));
    assert_eq!(errores_sint(&menos).len(), 1);
}

/// 256 operadores en una sentencia se aceptan; el 257 es error.
#[test]
fn error_limite_de_operadores() {
    let suma = |n: usize| format!("sistema S {{ masa x = {}1; }}", "1+".repeat(n));
    assert_eq!(errores_sint(&suma(256)), vec![]);
    // El '+' número 257 está en la columna 23 + 2 * 256 = 535.
    assert_eq!(errores_sint(&suma(257)), vec![(1, 535)]);
    assert_eq!(errores_sint(&suma(100_000)).len(), 1);
}

#[test]
fn error_recuperacion_sigue_despues_del_bloque_roto() {
    // La condición rota descarta todo el bloque del `si`, y el error de la
    // masa de abajo también se reporta.
    let src = "sistema S {\n  si (> 1) { alerta \"a\"; }\n  masa = 1 kg;\n}";
    assert_eq!(errores_sint(src), vec![(2, 7), (3, 8)]);
}
