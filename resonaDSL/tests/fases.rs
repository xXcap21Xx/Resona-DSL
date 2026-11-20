//! Pruebas por fase. Se corren con `cargo test`.
//! Cada función marcada con `#[test]` es una prueba independiente.

use resona::lexer::Lexer;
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
