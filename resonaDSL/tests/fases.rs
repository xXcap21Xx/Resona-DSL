//! Pruebas por fase. Se corren con `cargo test`.
//! Cada función marcada con `#[test]` es una prueba independiente.

use resona::ast::{Accion, Elemento, Nodo, Sistema};
use resona::diccionario::{CodigoError, DICCIONARIO};
use resona::lexer::Lexer;
use resona::parser::Parser;
use resona::token::TokenKind::{self, *};
use resona::token::{Clase, keyword, tabla_de_tokens};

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
    // Dos errores independientes en la misma línea se reportan los dos.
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
            (3, 17),  // '@'
            (4, 20),  // '#'
            (5, 24),  // '&' suelto
            (5, 50),  // cadena sin cerrar (misma línea: es otro error, no cascada)
            (6, 18),  // escape inválido
            (7, 13),  // entero demasiado grande
            (8, 13),  // real fuera de rango
            (9, 3),   // 'rete': a la reservada le faltan letras
            (10, 21), // '|' suelto
            (11, 3),  // 'masaa': a la reservada le sobran letras
        ]
    );
}

/// A una reservada le faltan letras: es error léxico (108), no sintáctico.
#[test]
fn error_reservada_incompleta() {
    let casos = [
        ("rete k1 entre suelo y p1 = 2.5e5 N/m;", "resorte"),
        ("sitema S { }", "sistema"),
        ("mas p1 = 1 kg;", "masa"),
        ("resorte k entr suelo y p = 1 N/m;", "entre"),
        ("resorte k entre selo y p = 1 N/m;", "suelo"),
        ("amortigudor c entre suelo y p = 1 N*s/m;", "amortiguador"),
        ("si (a > 1) { alrta \"x\"; }", "alerta"),
        ("simlar 10 s pso 0.01 s;", "simular"),
    ];
    for (src, reservada) in casos {
        let errs = Lexer::new(src).tokenize().unwrap_err();
        assert_eq!(errs[0].codigo, CodigoError::ReservadaMalEscrita, "en {src}");
        assert!(errs[0].msg.contains(reservada), "en {src}: {}", errs[0].msg);
    }
    // `simlar` y `pso` son dos equivocaciones: se reportan las dos.
    assert_eq!(errores("simlar 10 s pso 0.01 s;"), vec![(1, 1), (1, 13)]);
    // Dos reservadas incompletas seguidas: quitar el espacio las juntaría en
    // un ID (`ereselo`), pero eso no las corrige. Se reportan las dos y sin
    // la pista "(parece que sobra ' ' en esta línea)".
    let errs = Lexer::new("resorte k ere selo y p1 = 2 N/m;")
        .tokenize()
        .unwrap_err();
    let mensajes: Vec<&str> = errs.iter().map(|e| e.msg.as_str()).collect();
    assert_eq!(
        mensajes,
        vec![
            "'ere' no es una palabra de Resona; ¿quisiste escribir 'entre'?",
            "'selo' no es una palabra de Resona; ¿quisiste escribir 'suelo'?",
        ]
    );
}

/// Cualquier reservada mal escrita es error léxico (108): con letras de menos,
/// de más, cambiadas, intercambiadas o en mayúsculas. Se prueban las once.
#[test]
fn error_reservada_mal_escrita() {
    let casos = [
        (
            "sistema",
            "sitema istema sisteema sistemas sizstema cistema sitsema Sistema",
        ),
        (
            "masa",
            "mas maa asa masaa masaaaa mmasa masas maza msaa Masa MASA",
        ),
        (
            "resorte",
            "rete resrte esorte rezortee resortes resortexx rezorte resirte reosrte Resorte",
        ),
        (
            "amortiguador",
            "amortigudor amortiguadores amortiwador amortihuador amoritguador",
        ),
        ("entre", "entr ntre entree entres emtre enter Entre"),
        ("y", "yy"),
        ("suelo", "selo uelo sueloo suelos zuelo seulo Suelo"),
        ("si", "sii sin is Si SI"),
        ("alerta", "alrta lerta alertaa alertas alarta alreta Alerta"),
        (
            "simular",
            "simlar imular simularr simulard zimular simualr Simular",
        ),
        ("paso", "pso aso pasoo pasos pazo paos Paso"),
    ];
    for (reservada, escritas) in casos {
        for palabra in escritas.split(' ') {
            let errs = Lexer::new(palabra).tokenize().expect_err(palabra);
            assert_eq!(errs.len(), 1, "en {palabra}");
            assert_eq!(errs[0].codigo, CodigoError::ReservadaMalEscrita, "en {palabra}");
            let pista = format!("¿quisiste escribir '{reservada}'?");
            assert!(errs[0].msg.contains(&pista), "en {palabra}: {}", errs[0].msg);
        }
    }
    // Un carácter equivocado que corta la palabra es un solo error: el carácter.
    assert_eq!(errores("sist:ma S { }"), vec![(1, 5)]);
    assert_eq!(errores("@asa p = 1 kg;"), vec![(1, 1)]);
    // Varias en la misma línea: se reportan todas.
    assert_eq!(
        errores("rezortee k1 enter selo y p1 = 1 N/m;"),
        vec![(1, 1), (1, 13), (1, 19)]
    );
}

/// Los nombres normales siguen siendo ID: con dígitos o `_`, muy cortos, que
/// no se parecen a una reservada, o que están en `NOMBRES_PERMITIDOS`.
#[test]
fn reservada_mal_escrita_no_afecta_nombres_validos() {
    let nombres = "p1 k1 c1 x Y re ma pa ki masa1 masa_a masaTotal Edificio edificio piso Piso pisos \
                   peso mesa casa base techo torre nivel planta puerta pasillo centro muelle modelo \
                   entrada simulacion soporte sismo norte sur este oeste viga losa columna";
    for nombre in nombres.split_whitespace() {
        assert_eq!(
            kinds(&format!("masa {nombre} = 1 kg;"))[1],
            id(nombre),
            "'{nombre}' debe ser ID"
        );
    }
}

#[test]
fn error_letras_fuera_del_alfabeto() {
    // El alfabeto de Resona es ASCII: la ñ no puede formar identificadores.
    assert_eq!(errores("masa año = 1 kg;"), vec![(1, 7)]);
}

/// Sin cascada léxica: si una sola corrección (una comilla después de
/// `alerta`, quitar una comilla o completar un `//`) explica varios errores de
/// una línea, se reporta solo el primero. Los demás errores sí se reportan.
#[test]
fn error_lexico_sin_cascada() {
    // Falta la comilla que abre la cadena: ':' y '\' se leen como código y
    // la comilla de cierre abre otra cadena sin cerrar. Una sola comilla
    // después de `alerta` lo arregla todo: un solo error, con una pista.
    let src = r#"alerta hora: 10:30 a\\b";
masa p @ 1;"#;
    let errs = Lexer::new(src).tokenize().unwrap_err();
    assert_eq!(errores(src), vec![(1, 12), (2, 8)]);
    assert!(errs[0].msg.contains("comilla"), "{}", errs[0].msg);
    // Los demás lexemas inválidos siguen en la lista de tokens.
    let (tokens, reportados) = con_errores(src);
    assert!(tokens.iter().filter(|(k, _)| *k == ErrorLex).count() > reportados);
    // Si a un comentario le falta una `/`, cada acento sería otro error.
    let errs = Lexer::new("masa p = 1 kg; / número de pisos: él\n")
        .tokenize()
        .unwrap_err();
    assert_eq!(errs.len(), 1);
    assert!(errs[0].msg.contains("'//'"), "{}", errs[0].msg);
    // Una comilla que sobra en medio de la cadena la corta en dos.
    assert_eq!(errores(r#"alerta "tab: " barra: c:\\d";"#).len(), 1);
    // Una cadena partida con un Enter: su resto, en la línea siguiente hasta
    // la comilla, no da errores propios; lo que sigue después sí se analiza.
    assert_eq!(errores("alerta \"a:\nb:\\c\"; @"), vec![(1, 8), (2, 8)]);
    assert_eq!(errores("alerta \"a:\nb:\\c\"; \"x\\q\""), vec![(1, 8), (2, 10)]);
    // Errores que no vienen de la misma equivocación se reportan todos,
    // aunque estén en la misma línea.
    assert_eq!(errores("masa p = 5 @ kg & 1e999;").len(), 3);
    assert_eq!(errores("si (a & b) { alerta \"x; }").len(), 2);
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

/// La columna ACCIÓN de la tabla de tokens usa el nombre de cada token.
#[test]
fn accion_de_cada_token_lo_devuelve_con_su_lexema() {
    assert_eq!(PrMasa.accion(), "return Token(PR_MASA, lexema)");
    assert_eq!(id("p1").accion(), "return Token(ID, lexema)");
    // EOF no tiene lexema, y ERROR_LEX además reporta el error.
    assert_eq!(Eof.accion(), "return Token(EOF, \"\")");
    assert_eq!(
        ErrorLex.accion(),
        "reportar error; return Token(ERROR_LEX, lexema)"
    );
}

// ---------- tabla de tokens ----------

/// La tabla es fija: tiene todas las clases, en orden de prioridad, y no
/// recibe el programa (es la misma antes y después de compilar).
#[test]
fn tabla_tokens_estatica_y_completa() {
    let filas = tabla_de_tokens();
    assert_eq!(filas.len(), 30);
    assert_eq!(filas[0].nombre(), "PR_SISTEMA");
    assert_eq!(filas[filas.len() - 1].nombre(), "ERROR_LEX");
    assert!(filas.windows(2).all(|par| par[0].prioridad <= par[1].prioridad));
}

/// Las clases que nunca coinciden entre sí comparten prioridad.
#[test]
fn tabla_tokens_niveles_de_prioridad() {
    let filas = tabla_de_tokens();
    let nivel = |n: usize| -> Vec<&str> {
        filas
            .iter()
            .filter(|f| f.prioridad == n)
            .map(|f| f.nombre())
            .collect()
    };
    assert_eq!(nivel(1).len(), 11);
    assert!(nivel(1).iter().all(|n| n.starts_with("PR_")));
    assert_eq!(nivel(2), ["UNIDAD"]);
    assert_eq!(nivel(3), ["ID"]);
    assert_eq!(nivel(4), ["REAL", "ENTERO", "CADENA"]);
    assert_eq!(
        nivel(5),
        [
            "OP_REL",
            "OP_LOG",
            "OP_ASIG",
            "OP_ARIT",
            "LLAVE_A",
            "LLAVE_C",
            "PAR_A",
            "PAR_C",
            "PUNTOCOMA",
            "PUNTO"
        ]
    );
    assert_eq!(nivel(6), ["ESPACIO", "COMENTARIO"]);
    assert_eq!(nivel(7), ["EOF"]);
    assert_eq!(nivel(8), ["ERROR_LEX"]);
}

/// ESPACIO y COMENTARIO son informativas: se descartan sin generar token.
#[test]
fn tabla_tokens_descartados() {
    let filas = tabla_de_tokens();
    let fila = |nombre: &str| filas.iter().find(|f| f.nombre() == nombre).unwrap();
    let espacio = fila("ESPACIO");
    assert_eq!(espacio.clase, Clase::Espacio);
    assert_eq!(espacio.accion(), "descartar (ignorar)");
    let comentario = fila("COMENTARIO");
    assert_eq!(comentario.clase, Clase::Comentario);
    assert_eq!(comentario.patron(), "//[^\\n]*");
    assert_eq!(comentario.accion(), "descartar (ignorar)");
    // Un comentario se descarta completo: solo queda el EOF.
    assert_eq!(kinds("// Edificio de dos pisos"), []);
}

/// El patrón de cada reservada es ella misma, y todas las unidades del
/// patrón de UNIDAD lo son de verdad.
#[test]
fn tabla_tokens_patrones_coinciden_con_el_lexer() {
    for fila in tabla_de_tokens() {
        let nombre = fila.nombre();
        if nombre.starts_with("PR_") || nombre == "UNIDAD" {
            for palabra in fila.patron().split('|') {
                let kind = keyword(palabra).expect("debe ser reservada o unidad");
                assert_eq!(kind.nombre(), nombre);
            }
        }
    }
}

// ---------- tabla de símbolos ----------

#[test]
fn simbolos_lexico_registra_cada_aparicion() {
    let mut lexer = Lexer::new("masa p1 = 1 kg;\nresorte k entre p1 y suelo = 3 N/m;");
    lexer.tokenize().unwrap();
    let tabla: Vec<(&str, &str, u32, u32)> = lexer
        .simbolos
        .lista()
        .iter()
        .map(|s| (s.nombre.as_str(), s.categoria.as_str(), s.pos.line, s.pos.col))
        .collect();
    // Una fila por cada lexema (p1 sale dos veces), incluidas las reservadas,
    // el `=` y la puntuación, que ya tienen su categoría. La de los nombres,
    // números y unidades es el token, porque falta la fase sintáctica; por eso
    // la `/` de `N/m` todavía no es `Operador_Unidad`.
    let esperado = vec![
        ("masa", "Reservada_Declaracion", 1, 1),
        ("p1", "ID", 1, 6),
        ("=", "Operador_Asignacion", 1, 9),
        ("1", "ENTERO", 1, 11),
        ("kg", "UNIDAD", 1, 13),
        (";", "Delimitador", 1, 15),
        ("resorte", "Reservada_Declaracion", 2, 1),
        ("k", "ID", 2, 9),
        ("entre", "Reservada_Conexion", 2, 11),
        ("p1", "ID", 2, 17),
        ("y", "Reservada_Conexion", 2, 20),
        ("suelo", "Nodo_Fijo", 2, 22),
        ("=", "Operador_Asignacion", 2, 28),
        ("3", "ENTERO", 2, 30),
        ("N", "UNIDAD", 2, 32),
        ("/", "Operador_Aritmetico", 2, 33),
        ("m", "UNIDAD", 2, 34),
        (";", "Delimitador", 2, 35),
    ];
    assert_eq!(tabla, esperado);
}

/// (nombre, categoría, valor) de cada símbolo después de las dos fases.
fn simbolos(src: &str) -> Vec<(String, String, Option<String>)> {
    let mut lexer = Lexer::new(src);
    let tokens = lexer.tokenize().unwrap();
    let _ = Parser::new(tokens).analizar(&mut lexer.simbolos);
    lexer
        .simbolos
        .lista()
        .iter()
        .map(|s| (s.nombre.clone(), s.categoria.clone(), s.valor.clone()))
        .collect()
}

/// Convierte filas escritas con `&str` para compararlas con `simbolos`.
fn filas(esperado: &[(&str, &str, Option<&str>)]) -> Vec<(String, String, Option<String>)> {
    esperado
        .iter()
        .map(|(n, c, v)| (n.to_string(), c.to_string(), v.map(String::from)))
        .collect()
}

#[test]
fn simbolos_completos_del_edificio() {
    let tabla = simbolos(include_str!("../ejemplos/ok_edificio.res"));
    // Todos los lexemas del programa, en orden: las reservadas, operadores y
    // delimitadores tienen una categoría fija.
    let esperado = filas(&[
        // línea 2: sistema Edificio {
        ("sistema", "Reservada_Declaracion", None),
        (
            "Edificio",
            "Nombre_Sistema",
            Some("2 masas, 2 resortes, 1 amortiguador"), // sin el si ni el simular
        ),
        ("{", "Delimitador", None),
        // línea 3: masa p1 = 500 kg;
        ("masa", "Reservada_Declaracion", None),
        ("p1", "Masa_Declarada", Some("500 kg")),
        ("=", "Operador_Asignacion", None),
        ("500", "Valor_Masa", None),
        ("kg", "Unidad", None),
        (";", "Delimitador", None),
        // línea 4: masa p2 = 400 kg;
        ("masa", "Reservada_Declaracion", None),
        ("p2", "Masa_Declarada", Some("400 kg")),
        ("=", "Operador_Asignacion", None),
        ("400", "Valor_Masa", None),
        ("kg", "Unidad", None),
        (";", "Delimitador", None),
        // línea 5: resorte k1 entre suelo y p1 = 2.5e5 N/m;
        ("resorte", "Reservada_Declaracion", None),
        ("k1", "Resorte_Declarado", Some("2.5e5 N/m")), // como se escribió
        ("entre", "Reservada_Conexion", None),
        ("suelo", "Nodo_Fijo", None),
        ("y", "Reservada_Conexion", None),
        ("p1", "Masa_Conectada", None),
        ("=", "Operador_Asignacion", None),
        ("2.5e5", "Valor_Resorte", None),
        ("N", "Unidad", None),
        ("/", "Operador_Unidad", None),
        ("m", "Unidad", None),
        (";", "Delimitador", None),
        // línea 6: resorte k2 entre p1 y p2 = 1.8e5 N/m;
        ("resorte", "Reservada_Declaracion", None),
        ("k2", "Resorte_Declarado", Some("1.8e5 N/m")),
        ("entre", "Reservada_Conexion", None),
        ("p1", "Masa_Conectada", None),
        ("y", "Reservada_Conexion", None),
        ("p2", "Masa_Conectada", None),
        ("=", "Operador_Asignacion", None),
        ("1.8e5", "Valor_Resorte", None),
        ("N", "Unidad", None),
        ("/", "Operador_Unidad", None),
        ("m", "Unidad", None),
        (";", "Delimitador", None),
        // línea 7: amortiguador c1 entre suelo y p1 = 900 N*s/m;
        ("amortiguador", "Reservada_Declaracion", None),
        ("c1", "Amortiguador_Declarado", Some("900 N*s/m")),
        ("entre", "Reservada_Conexion", None),
        ("suelo", "Nodo_Fijo", None),
        ("y", "Reservada_Conexion", None),
        ("p1", "Masa_Conectada", None),
        ("=", "Operador_Asignacion", None),
        ("900", "Valor_Amortiguador", None),
        ("N", "Unidad", None),
        ("*", "Operador_Unidad", None),
        ("s", "Unidad", None),
        ("/", "Operador_Unidad", None),
        ("m", "Unidad", None),
        (";", "Delimitador", None),
        // línea 8: si (p1.desp > 0.05 m) { alerta "limite"; }
        ("si", "Reservada_Control", None),
        ("(", "Agrupacion", None),
        ("p1", "Variable_Usada", None),
        (".", "Acceso_Propiedad", None),
        ("desp", "Propiedad", None),
        (">", "Operador_Relacional", None),
        ("0.05", "Constante_Condicion", None),
        ("m", "Unidad", None),
        (")", "Agrupacion", None),
        ("{", "Delimitador", None),
        ("alerta", "Reservada_Accion", None),
        ("\"limite\"", "Mensaje_Alerta", None),
        (";", "Delimitador", None),
        ("}", "Delimitador", None),
        // línea 9: simular 10 s paso 0.01 s;
        ("simular", "Reservada_Accion", None),
        ("10", "Duracion_Simulacion", None),
        ("s", "Unidad", None),
        ("paso", "Reservada_Accion", None),
        ("0.01", "Paso_Simulacion", None),
        ("s", "Unidad", None),
        (";", "Delimitador", None),
        // línea 10: }
        ("}", "Delimitador", None),
    ]);
    assert_eq!(tabla, esperado);
}

/// Busca la fila del lexema `nombre` (la primera, si aparece varias veces).
fn fila<'a>(
    tabla: &'a [(String, String, Option<String>)],
    nombre: &str,
) -> &'a (String, String, Option<String>) {
    tabla
        .iter()
        .find(|s| s.0 == nombre)
        .unwrap_or_else(|| panic!("falta la fila de {nombre}"))
}

#[test]
fn simbolos_exponente_de_unidad() {
    let tabla = simbolos("sistema S { masa x = 9.81 m/s^2; }");
    assert_eq!(fila(&tabla, "2").1, "Exponente_Unidad");
    assert_eq!(fila(&tabla, "^").1, "Operador_Unidad");
}

#[test]
fn simbolos_con_errores_se_clasifica_lo_que_se_alcanzo() {
    // Falta el ';' después de 500 kg: la declaración no se completó, así que
    // no hay valor, pero lo ya analizado sí tiene su categoría.
    let tabla = simbolos("sistema S { masa p1 = 500 kg }");
    let esperado = filas(&[
        ("sistema", "Reservada_Declaracion", None),
        ("S", "Nombre_Sistema", None),
        ("{", "Delimitador", None),
        ("masa", "Reservada_Declaracion", None),
        ("p1", "Masa_Declarada", None),
        ("=", "Operador_Asignacion", None),
        ("500", "Valor_Masa", None),
        ("kg", "Unidad", None),
        ("}", "Delimitador", None),
    ]);
    assert_eq!(tabla, esperado);
}

#[test]
fn simbolos_cada_declaracion_guarda_su_valor() {
    let tabla = simbolos("sistema S { masa p1 = 1 kg; masa p1 = 2 kg; }");
    // Las dos filas de `p1` como Masa_Declarada, cada una con su valor.
    let valores: Vec<Option<&str>> = tabla
        .iter()
        .filter(|s| s.0 == "p1")
        .map(|s| s.2.as_deref())
        .collect();
    assert_eq!(valores, vec![Some("1 kg"), Some("2 kg")]);
}

/// El valor se guarda como se escribió: sin reescribir los números ni
/// cambiar los espacios, aunque la expresión ocupe varias líneas.
#[test]
fn simbolos_valor_conserva_el_texto_original() {
    let tabla = simbolos(
        "sistema S {\nresorte k entre suelo y p = 2.5e5 N/m;\namortiguador c entre suelo y p = 9e2   N*s/m;\nmasa q = 2 *\n  (1 kg + 3 kg);\n}",
    );
    let valor_de = |nombre: &str| tabla.iter().find(|s| s.0 == nombre).and_then(|s| s.2.clone());
    assert_eq!(valor_de("k").as_deref(), Some("2.5e5 N/m"));
    assert_eq!(valor_de("c").as_deref(), Some("9e2   N*s/m"));
    assert_eq!(valor_de("q").as_deref(), Some("2 * (1 kg + 3 kg)"));
}

/// El valor del sistema cuenta sus elementos: singular con 1, y los que no
/// aparecen se omiten.
#[test]
fn simbolos_valor_del_sistema_es_su_contenido() {
    // La fila 0 es la palabra `sistema`; la 1 es el nombre del sistema.
    let valor_del_sistema = |src: &str| simbolos(src)[1].2.clone();
    assert_eq!(
        valor_del_sistema("sistema S { masa p = 1 kg; resorte k entre suelo y p = 2 N/m; }").as_deref(),
        Some("1 masa, 1 resorte")
    );
    assert_eq!(
        valor_del_sistema("sistema S { simular 1 s paso 0.1 s; }").as_deref(),
        Some("sin elementos")
    );
    // Con errores (falta un ';') el conteo estaría incompleto: no se anota.
    assert_eq!(
        valor_del_sistema("sistema S { masa p = 1 kg masa q = 2 kg; }"),
        None
    );
}

/// En un programa sin errores ninguna categoría es el nombre de un token, y
/// el mismo signo se distingue según su papel: `/` de unidad o de división.
#[test]
fn simbolos_ninguna_categoria_es_un_token() {
    let src = "sistema S {\nmasa a = -(6 kg / 2) ^ 1 + 3 kg - 1 kg;\nresorte k entre suelo y a = 5 N/m;\nsi (!(a.desp >= 1 m) && a.vel == 2 m/s || 1 < 2) { alerta \"x\"; }\nsimular 1 s paso 0.1 s;\n}";
    let mut lexer = Lexer::new(src);
    let tokens = lexer.tokenize().unwrap();
    Parser::new(tokens).analizar(&mut lexer.simbolos).unwrap();
    for s in lexer.simbolos.lista() {
        assert_ne!(s.categoria, s.token, "'{}' no tiene categoría", s.nombre);
    }
    let barras: Vec<(u32, &str)> = lexer
        .simbolos
        .lista()
        .iter()
        .filter(|s| s.nombre == "/")
        .map(|s| (s.pos.line, s.categoria.as_str()))
        .collect();
    assert_eq!(
        barras,
        [
            (2, "Operador_Aritmetico"),
            (3, "Operador_Unidad"),
            (4, "Operador_Unidad")
        ]
    );
}

/// La tabla tiene todos los delimitadores: llaves, paréntesis, punto y `;`.
#[test]
fn simbolos_con_todos_los_delimitadores() {
    let mut lexer = Lexer::new("sistema S { si (p.d > 1) { alerta \"{;}\"; } }");
    let tokens = lexer.tokenize().unwrap();
    Parser::new(tokens).analizar(&mut lexer.simbolos).unwrap();
    let nombres: Vec<&str> = lexer.simbolos.lista().iter().map(|s| s.nombre.as_str()).collect();
    assert_eq!(
        nombres,
        [
            "sistema", "S", "{", "si", "(", "p", ".", "d", ">", "1", ")", "{", "alerta", "\"{;}\"", ";", "}",
            "}"
        ]
    );
    let punto_y_coma = lexer.simbolos.lista().iter().find(|s| s.nombre == ";").unwrap();
    assert_eq!(punto_y_coma.categoria, "Delimitador");
}

/// Filas de la tabla de símbolos que se muestra, una por renglón:
/// `categoría | identificador | valor | unidad | conecta | línea | usos`,
/// con `—` en lo que no tiene.
fn declaraciones(src: &str) -> Vec<String> {
    let mut lexer = Lexer::new(src);
    let (tokens, _) = lexer.analizar();
    let _ = Parser::new(tokens).analizar(&mut lexer.simbolos);
    let o_raya = |x: &Option<String>| x.clone().unwrap_or(String::from("—"));
    lexer
        .simbolos
        .declaraciones()
        .iter()
        .map(|d| {
            format!(
                "{} | {} | {} | {} | {} | {} | {}",
                d.categoria,
                d.identificador,
                o_raya(&d.valor),
                o_raya(&d.unidad),
                o_raya(&d.conecta),
                d.linea,
                d.texto_usos()
            )
        })
        .collect()
}

/// Una fila por cada nombre declarado. No tienen fila `si`, `alerta`,
/// `simular` ni `desp`, que no declaran nombres.
#[test]
fn declaraciones_del_edificio() {
    assert_eq!(
        declaraciones(include_str!("../ejemplos/ok_edificio.res")),
        [
            "sistema | Edificio | — | — | — | 2 | —",
            "masa | p1 | 500 | kg | — | 3 | 5, 6, 7, 8",
            "masa | p2 | 400 | kg | — | 4 | 6",
            "resorte | k1 | 2.5e5 | N/m | suelo ↔ p1 | 5 | —",
            "resorte | k2 | 1.8e5 | N/m | p1 ↔ p2 | 6 | —",
            "amortiguador | c1 | 900 | N*s/m | suelo ↔ p1 | 7 | —",
        ]
    );
}

#[test]
fn declaraciones_separan_numero_y_unidad() {
    let src =
        "sistema S {\nmasa a = 5;\nmasa b = -3 m/s^2;\nmasa c = 500 kg * 2;\nmasa d = a;\nmasa e = 2 ^ 3;\n}";
    assert_eq!(
        declaraciones(src)[1..],
        [
            "masa | a | 5 | — | — | 2 | 5",
            "masa | b | -3 | m/s^2 | — | 3 | —",
            // Una expresión no tiene una unidad única: va completa en el valor.
            "masa | c | 500 kg * 2 | — | — | 4 | —",
            "masa | d | a | — | — | 5 | —",
            "masa | e | 2 ^ 3 | — | — | 6 | —",
        ]
    );
}

/// Un uso cuenta aunque esté antes de la declaración; dos en la misma línea
/// salen una vez, y la propiedad `.a` no es un uso de la masa `a`.
#[test]
fn declaraciones_lineas_de_uso() {
    let src = "sistema S {\nresorte k entre a y b = 1 N/m;\nmasa a = 1 kg;\nmasa b = 1 kg;\nsi (a.d > 1 m && a.v > 2) { }\nsi (b.a > 1) { }\n}";
    assert_eq!(
        declaraciones(src)[1..],
        [
            "resorte | k | 1 | N/m | a ↔ b | 2 | —",
            "masa | a | 1 | kg | — | 3 | 2, 5",
            "masa | b | 1 | kg | — | 4 | 2, 6",
        ]
    );
}

/// Los errores de significado son de la fase semántica: el nombre repetido
/// tiene dos filas y el que no se declaró (`z`) no tiene ninguna.
#[test]
fn declaraciones_repetidas_y_sin_declarar() {
    assert_eq!(
        declaraciones("sistema S {\nmasa a = 1 kg;\nmasa a = 2 kg;\nresorte k entre a y z = 1 N/m;\n}")[1..],
        [
            "masa | a | 1 | kg | — | 2 | 4",
            "masa | a | 2 | kg | — | 3 | 4",
            "resorte | k | 1 | N/m | a ↔ z | 4 | —",
        ]
    );
}

/// Una declaración con error conserva su fila con lo que sí se pudo leer.
#[test]
fn declaraciones_con_error_quedan_sin_valor() {
    assert_eq!(
        declaraciones(
            "sistema S {\nmasa a = ;\nmasa b = 2 kg;\nresorte k entre a y = 1 N/m;\nresorte r entre a y b = ;\n}"
        ),
        [
            "sistema | S | — | — | — | 1 | —",
            "masa | a | — | — | — | 2 | 4, 5",
            "masa | b | 2 | kg | — | 3 | 5",
            "resorte | k | — | — | — | 4 | —",
            "resorte | r | — | — | a ↔ b | 5 | —",
        ]
    );
}

/// El valor se escribe como en el código, con paréntesis solo donde hacen
/// falta: al volver a analizarlo debe salir el mismo árbol.
#[test]
fn infijo_reproduce_la_expresion() {
    let casos = [
        "500 kg",
        "2 * 500 kg + 3 kg",
        "2 * (500 kg + 3 kg)",
        "10 - 4 - 3",
        "10 - (4 - 3)",
        "2 ^ 3 ^ 2",
        "(2 ^ 3) ^ 2",
        "-2 ^ 2",
        "(-2) ^ 2",
        "(2 kg) ^ 2", // sin paréntesis sería la unidad kg^2
        "2 kg^2",
        "2 ^ -3",
        "2 ^ -3 ^ 2",
        "2 ^ (a < b)",
        "p1.desp / 9.81 m/s^2",
    ];
    for caso in casos {
        let s = sistema(&format!("sistema S {{ masa x = {caso}; }}"));
        let Elemento::Masa { valor, .. } = &s.elementos[0] else {
            panic!("se esperaba una masa");
        };
        assert_eq!(valor.infijo(), caso);
    }
}

#[test]
fn infijo_de_condiciones() {
    let casos = ["a < b && !(c || d)", "!a < b", "(a < b) == c", "-(a + b) > 0"];
    for caso in casos {
        let s = sistema(&format!("sistema S {{ si ({caso}) {{ }} }}"));
        let Elemento::Si(si) = &s.elementos[0] else {
            panic!("se esperaba un si");
        };
        assert_eq!(si.condicion.infijo(), caso);
    }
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

/// La otra cara de "sin cascada": evitarla no debe esconder errores reales.
/// Cada programa tiene DOS equivocaciones independientes (varias en la misma
/// línea) y deben reportarse las dos.
#[test]
fn error_varios_errores_reales_se_reportan_todos() {
    let casos = [
        // dos sentencias en una línea, cada una con su error
        (
            "sistema S {\n  masa a = ; masa b 2 kg;\n}\n",
            vec![(2, 12), (2, 21)],
        ),
        // falta el `;` entre dos sentencias y la segunda tiene otro error
        (
            "sistema S {\n  masa p = 5 kg resorte k entre p y = 1 N/m;\n}\n",
            vec![(2, 16), (2, 37)],
        ),
        // cabecera del `si` rota y error dentro de su bloque
        (
            "sistema S {\n  si (a.desp > ) { alerta 5; }\n}\n",
            vec![(2, 16), (2, 27)],
        ),
        // falta la palabra `si`; su bloque se revisa igual
        (
            "sistema S {\n  (a.desp > 1) { alerta \"x\" alerta \"y\"; }\n}\n",
            vec![(2, 3), (2, 28)],
        ),
        // cabecera del sistema rota: el resto del archivo se revisa igual
        ("sistema && {\n  masa p = ;\n}\n", vec![(1, 9), (2, 12)]),
    ];
    for (src, esperado) in casos {
        assert_eq!(errores_sint(src), esperado, "en:\n{src}");
    }
}

/// Sin errores en cascada: a un programa válido se le mete UNA equivocación
/// y debe salir exactamente UN error. Cada caso es una cascada que el parser
/// reportaba antes (ver la regla "sin cascada" en `errores.md`).
#[test]
fn error_una_equivocacion_da_un_solo_error() {
    let base = "sistema S {\n  masa p1 = 500 kg;\n  si (p1.desp > 1 m) {\n    alerta \"a\";\n  }\n  simular 10 s paso 0.01 s;\n}\n";
    assert_eq!(errores_sint(base), vec![], "el programa base debe ser válido");
    let casos = [
        // palabra o signo de más a media sentencia
        ("= 500 kg", "= si 500 kg"),
        ("= 500 kg", "= simular 500 kg"),
        ("= 500 kg", "= ; 500 kg"),
        ("= 500 kg", "= } 500 kg"),
        ("= 500 kg", "= 500 kg {"),
        // cabecera del `si` rota
        ("(p1.desp", "(p1 masa .desp"),
        ("1 m) {", "1 m) masa {"),
        ("1 m) {", "1 m) ; {"),
        ("1 m) {", "1 m)"),
        ("1 m) {", "1 m } {"),
        // cuerpo del `si` roto
        ("m) {\n", "m) { {\n"),
        ("\"a\";", "\"a\" {"),
        ("    alerta", "    masa alerta"),
        // el archivo se corta a media sentencia
        ("paso 0.01 s;\n}\n", "paso"),
    ];
    for (viejo, nuevo) in casos {
        let src = base.replacen(viejo, nuevo, 1);
        assert_ne!(src, base, "el caso '{nuevo}' no cambió el programa");
        assert_eq!(errores_sint(&src).len(), 1, "cascada con '{nuevo}':\n{src}");
    }
}

/// La `{` que falta se marca justo después del token anterior, como el `;`:
/// después del `)` del `si` o del nombre del sistema, aunque lo siguiente
/// esté en otra línea.
#[test]
fn error_falta_llave_de_apertura_se_marca_despues_del_token_anterior() {
    // `si` sin `{`, con la acción en la misma línea y en la de abajo
    assert_eq!(
        errores_sint("sistema S {\n  si (a > 1) alerta \"x\"; }\n}"),
        vec![(2, 13)]
    );
    assert_eq!(
        errores_sint("sistema S {\n  si (a > 1)\n    alerta \"x\"; }\n}"),
        vec![(2, 13)]
    );
    // `sistema` sin `{`, con los elementos abajo y con el archivo cortado
    assert_eq!(errores_sint("sistema S\n  masa p = 1 kg;\n}"), vec![(1, 10)]);
    assert_eq!(errores_sint("sistema S"), vec![(1, 10)]);
}

/// Si a un `si` le falta su `}` y sigue un elemento del sistema, ese
/// elemento es una sentencia nueva: sus errores también se reportan.
#[test]
fn error_despues_de_si_sin_cerrar_tambien_se_reporta() {
    // falta la `}` del `si` y además el `;` de `simular`
    let src = "sistema S {\n  si (a > 1) {\n    alerta \"x\";\n  simular 10 s paso 0.01 s\n}\n";
    assert_eq!(errores_sint(src), vec![(4, 3), (4, 27)]);
    // solo falta la `}`: un único error
    let src = "sistema S {\n  si (a > 1) {\n    alerta \"x\";\n  simular 10 s paso 0.01 s;\n}\n";
    assert_eq!(errores_sint(src), vec![(4, 3)]);
}

/// Si la `{` sí está pero algo sobra antes, el error queda en lo que sobra.
#[test]
fn error_token_sobrante_antes_de_la_llave_se_marca_en_el() {
    assert_eq!(
        errores_sint("sistema S {\n  si (a > 1) basura { alerta \"x\"; }\n}"),
        vec![(2, 14)]
    );
    assert_eq!(errores_sint("sistema S basura {\n}"), vec![(1, 11)]);
}

/// Sin cascada: al faltar la `{`, el parser se recupera en `alerta`; esa
/// `alerta` no debe reportarse otra vez como "fuera de un 'si'".
#[test]
fn error_no_se_repite_en_el_mismo_token() {
    let src = "sistema S {\n  si (p1.desp > 0.05 m) alerta \"limite\";\n  masa p = 1 kg\n}";
    // La `{` que falta se marca justo después del `)` (2:24), no en `alerta`.
    assert_eq!(errores_sint(src), vec![(2, 24), (3, 16)]);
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

// ---------- diccionario de errores ----------

/// Códigos de los errores de un programa: léxicos si los hay, si no sintácticos.
fn codigos(src: &str) -> Vec<u16> {
    let errs = match Lexer::new(src).tokenize() {
        Err(errs) => errs,
        Ok(tokens) => match Parser::new(tokens).parse() {
            Ok(_) => Vec::new(),
            Err(errs) => errs,
        },
    };
    errs.iter().map(|e| e.codigo.entrada().codigo).collect()
}

#[test]
fn diccionario_codigos_de_los_ejemplos() {
    assert_eq!(
        codigos(include_str!("../ejemplos/error_lexico.res")),
        vec![101, 101, 102, 104, 105, 106, 107, 108, 103, 108]
    );
    assert_eq!(
        codigos(include_str!("../ejemplos/error_sintactico.res")),
        vec![205, 201, 201, 206, 204, 207, 208, 201, 201, 203, 209]
    );
}

/// Todos los errores del diccionario se pueden producir, y cada error que
/// produce el compilador está en el diccionario.
#[test]
fn diccionario_cada_codigo_se_puede_producir() {
    let anidado = format!("sistema S {{ masa x = {}1{}; }}", "(".repeat(65), ")".repeat(65));
    let operadores = format!("sistema S {{ masa x = 1{}; }}", "+1".repeat(257));
    let mut producidos: Vec<u16> = [
        include_str!("../ejemplos/error_lexico.res"),
        include_str!("../ejemplos/error_sintactico.res"),
        "masa p1 = 1 kg;",
        anidado.as_str(),
        operadores.as_str(),
    ]
    .iter()
    .flat_map(|src| codigos(src))
    .collect();
    producidos.sort();
    producidos.dedup();
    let todos: Vec<u16> = DICCIONARIO.iter().map(|c| c.entrada().codigo).collect();
    assert_eq!(producidos, todos);
}

/// Los códigos no se repiten y `errores.md` documenta cada uno.
#[test]
fn diccionario_coincide_con_errores_md() {
    let catalogo = include_str!("../errores.md");
    let mut vistos = Vec::new();
    for codigo in DICCIONARIO {
        let n = codigo.entrada().codigo;
        assert!(!vistos.contains(&n), "código repetido: {n}");
        vistos.push(n);
        assert!(
            catalogo.contains(&format!("| {n} |")),
            "falta el código {n} en errores.md"
        );
    }
}

// ---------- errores léxicos y sintácticos juntos ----------

/// Todos los errores de `src` (léxicos y sintácticos), como los muestran la
/// línea de comandos y la interfaz: (línea, columna, código), en orden.
fn todos_los_errores(src: &str) -> Vec<(u32, u32, u16)> {
    let (tokens, mut errores) = Lexer::new(src).analizar();
    if let Err(sintacticos) = Parser::con_errores_lexicos(tokens, &errores).parse() {
        errores.extend(sintacticos);
    }
    errores.sort_by_key(|e| (e.pos.line, e.pos.col));
    errores
        .iter()
        .map(|e| (e.pos.line, e.pos.col, e.codigo.entrada().codigo))
        .collect()
}

/// Un programa con una línea en medio, para probar errores en ella.
fn con_linea(linea: &str) -> String {
    format!("sistema S {{\n  masa p1 = 500 kg;\n  {linea}\n  masa p2 = 400 kg;\n}}\n")
}

/// Con reservadas mal escritas, el `;` que falta más abajo también se reporta.
#[test]
fn errores_lexicos_no_esconden_los_sintacticos() {
    let src = "// Edificio de dos pisos
sistema Edificio {
  masa p1 = 500 kg;
  masa p2 = 400 kg;
  resort k1 entre suelo y p1 = 2.5e5 N/m;
  resorte k2 entre p1 y p2 = 1.8e5 N/m;
  amortigudor c1 entre suelo y p1 = 900 N*s/m;
  si (p1.desp > 0.05 m) { alerta \"limite\"; }
  simular 10 s paso 0.01 
}";
    assert_eq!(
        todos_los_errores(src),
        [(5, 3, 108), (7, 3, 108), (9, 21, 201), (9, 25, 205)]
    );
}

/// Un ERROR_LEX que se repara (reservada, `&`, número, escape) deja revisar
/// el resto de su sentencia: sus errores sintácticos reales sí salen.
#[test]
fn error_lexico_reparado_deja_revisar_la_sentencia() {
    assert_eq!(
        todos_los_errores(&con_linea("resort k1 entre suelo p1 = 3 N/m;")),
        [(3, 3, 108), (3, 25, 201)]
    );
    assert_eq!(
        todos_los_errores(&con_linea(
            "masa p3 = 1 kg\n  resort k1 entre suelo y p1 = 3 N/m;"
        )),
        [(3, 17, 205), (4, 3, 108)]
    );
}

/// Un error léxico no provoca errores sintácticos en cascada: solo se
/// reporta el léxico.
#[test]
fn error_lexico_sin_cascada_sintactica() {
    let casos = [
        ("masa año = 1 kg;", (3, 9, 101)),
        ("masa p @ 1;", (3, 10, 101)),
        (
            "si (p1.desp > 1 m & p1.desp < 2 m) { alerta \"a\"; }",
            (3, 21, 102),
        ),
        ("masa p = 99999999999999999999 kg;", (3, 12, 106)),
        ("si (p1.desp > 1 m) { alerta \"a\\qb\"; }", (3, 33, 105)),
        ("masa mas = 1 kg;", (3, 8, 108)),
        ("Masa p3 = 2 kg;", (3, 3, 108)),
        // La cadena sin cerrar se come la `}` del `si`.
        ("si (p1.desp > 1 m) { alerta \"hola; }", (3, 31, 104)),
        (
            "si (p1.desp > 1 m) { alerta hora: 10:30 a\\\\b\"; }",
            (3, 35, 101),
        ),
        ("alerta \"hola\n  mundo\";", (3, 10, 104)),
        // ... aunque la sentencia siguiente esté bien: la `}` que falta no se
        // reporta, porque su bloque se abrió en la línea de la cadena.
        (
            "si (p1.desp > 1 m) { alerta \"hola; }\n  alerta \"b\";",
            (3, 31, 104),
        ),
    ];
    for (linea, esperado) in casos {
        assert_eq!(todos_los_errores(&con_linea(linea)), [esperado], "{linea}");
    }
}

/// Los ejemplos de error dan los mismos errores que antes: el léxico solo
/// léxicos y el sintáctico solo sintácticos.
#[test]
fn ejemplos_de_error_sin_errores_de_la_otra_fase() {
    let lexico = todos_los_errores(include_str!("../ejemplos/error_lexico.res"));
    assert!(lexico.iter().all(|e| e.2 < 200), "{lexico:?}");
    assert_eq!(lexico.len(), 10);
    let sintactico = todos_los_errores(include_str!("../ejemplos/error_sintactico.res"));
    assert!(sintactico.iter().all(|e| e.2 >= 200), "{sintactico:?}");
}

// ---------- simular: tiempos con unidad obligatoria ----------

/// La duración y el paso llevan siempre su unidad de tiempo (`s` o `ms`).
#[test]
fn simular_exige_unidad_de_tiempo() {
    let con = |linea: &str| format!("sistema S {{\n  {linea}\n}}");
    // Válidos.
    assert_eq!(errores_sint(&con("simular 10 s paso 0.01 s;")), []);
    assert_eq!(errores_sint(&con("simular 2.5e1 s paso 1 ms;")), []);
    // Sin unidad en el paso: el error apunta al número al que le falta.
    assert_eq!(errores_sint(&con("simular 10 s paso 0.01 ;")), [(2, 21)]);
    assert_eq!(errores_sint(&con("simular 10 s paso 0.01;")), [(2, 21)]);
    // Sin unidad en la duración, o con una que no es de tiempo (apunta a ella).
    assert_eq!(errores_sint(&con("simular 10 paso 0.01 s;")), [(2, 11)]);
    assert_eq!(errores_sint(&con("simular 10 kg paso 0.01 s;")), [(2, 14)]);
    assert_eq!(errores_sint(&con("simular 10 N*s paso 0.01 s;")), [(2, 14)]);
    // Los dos tiempos sin unidad: dos errores.
    assert_eq!(errores_sint(&con("simular 10 paso 0.01;")), [(2, 11), (2, 19)]);
    // Sin unidad y sin `;` al final: salen los dos errores.
    assert_eq!(
        errores_sint("sistema S {\n  simular 10 s paso 0.01\n}"),
        [(2, 21), (2, 25)]
    );
    // Sin número.
    assert_eq!(errores_sint(&con("simular paso 0.01 s;")), [(2, 11)]);
}

/// El mensaje dice qué faltó y es del código 201.
#[test]
fn simular_sin_unidad_mensaje() {
    let src = "sistema S {\n  simular 10 s paso 0.01 ;\n}";
    let tokens = Lexer::new(src).tokenize().unwrap();
    let errs = Parser::new(tokens).parse().unwrap_err();
    assert_eq!(errs.len(), 1);
    assert_eq!(errs[0].codigo, CodigoError::SeEsperaba);
    assert_eq!(
        errs[0].msg,
        "se esperaba la unidad de tiempo ('s' o 'ms') después de '0.01', pero se encontró ';'"
    );
}

// ---------- si: paréntesis de la condición ----------

/// Si a la condición le faltan los dos paréntesis, se reportan los dos; si
/// falta solo uno, solo ese.
#[test]
fn si_reporta_cada_parentesis_que_falta() {
    let con = |linea: &str| format!("sistema S {{\n  {linea}\n}}");
    // Faltan los dos: el `(` en la condición y el `)` en la `{`.
    assert_eq!(
        errores_sint(&con("si p1.desp > 0.05 m { alerta \"a\"; }")),
        [(2, 6), (2, 23)]
    );
    // Solo uno.
    assert_eq!(
        errores_sint(&con("si p1.desp > 0.05 m) { alerta \"a\"; }")),
        [(2, 6)]
    );
    assert_eq!(
        errores_sint(&con("si (p1.desp > 0.05 m { alerta \"a\"; }")),
        [(2, 24)]
    );
    // Sin condición: un solo error.
    assert_eq!(errores_sint(&con("si { alerta \"a\"; }")), [(2, 6)]);
    // Dentro de otro `si` también.
    assert_eq!(
        errores_sint(&con("si (a > 1) { si a > 2 { alerta \"a\"; } }")),
        [(2, 19), (2, 25)]
    );
}

/// El mensaje del `)` que falta dice qué se encontró en su lugar.
#[test]
fn si_sin_parentesis_mensajes() {
    let src = "sistema S {\n  si p1.desp > 0.05 m { alerta \"a\"; }\n}";
    let tokens = Lexer::new(src).tokenize().unwrap();
    let errs = Parser::new(tokens).parse().unwrap_err();
    let mensajes: Vec<&str> = errs.iter().map(|e| e.msg.as_str()).collect();
    assert_eq!(
        mensajes,
        [
            "se esperaba '(' después de 'si', pero se encontró 'p1'",
            "se esperaba ')' para cerrar la condición, pero se encontró '{'",
        ]
    );
}

/// El resumen cuenta los errores por fase: las dos fases corren siempre,
/// así que un programa puede tener errores léxicos y sintácticos a la vez.
#[test]
fn resumen_de_errores_por_fase() {
    use resona::error::CompileError;
    let resumen = |src: &str| {
        let mut lexer = resona::lexer::Lexer::new(src);
        let (tokens, mut errores) = lexer.analizar();
        if let Err(sint) = resona::parser::Parser::con_errores_lexicos(tokens, &errores).parse() {
            errores.extend(sint);
        }
        CompileError::resumen(&errores)
    };
    assert_eq!(resumen("sistema S { masa p = 1 kg; @ }"), "1 error léxico");
    assert_eq!(
        resumen("sistema S { masa = 1 kg; resorte = 2; }"),
        "2 errores sintácticos"
    );
    assert_eq!(
        resumen(
            "sistema S {\n  amoriguador c entre suelo y p = 1 N;\n  si (a > 1) { aerta \"x\";\n  simular 1 s paso 1 s\n}\n"
        ),
        "4 errores: 2 léxicos y 2 sintácticos"
    );
}
