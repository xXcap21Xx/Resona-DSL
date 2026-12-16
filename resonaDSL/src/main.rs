//! Programa de línea de comandos de Resona.
//!
//! Uso:
//!   resona <archivo.res>            revisa el archivo
//!   resona <archivo.res> --tokens   muestra la tabla de tokens y la de símbolos
//!                                   (los lexemas inválidos salen en ERROR_LEX)
//!   resona <archivo.res> --ast      muestra el árbol sintáctico
//!
//! Solo este archivo imprime en pantalla; las fases devuelven resultados.

use std::{env, fs, process};

use resona::error::CompileError;
use resona::lexer::Lexer;
use resona::parser::Parser;
use resona::token::{SIGNIFICADO_PRIORIDAD, tabla_de_tokens};

/// Imprime todos los errores con su línea de código y termina con código 1.
/// El tipo de retorno `!` significa que esta función nunca regresa.
fn fail(errors: &[CompileError], src: &str, path: &str) -> ! {
    for e in errors {
        eprintln!("{}\n", e.render(src, path));
    }
    eprintln!("{} error(es) encontrados", errors.len());
    process::exit(1);
}

fn uso(programa: &str) -> ! {
    eprintln!("uso: {programa} <archivo> [--tokens | --ast]");
    process::exit(2);
}

/// Imprime un renglón de la tabla de tokens.
fn imprimir_fila(prioridad: &str, token: &str, patron: &str, accion: &str, lexema: &str) {
    println!("{prioridad:<7} {token:<16} {patron:<51} {accion:<38} {lexema}");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        uso(&args[0]);
    }
    let path = &args[1];
    let mode = args.get(2).map(String::as_str);
    if mode.is_some() && mode != Some("--tokens") && mode != Some("--ast") {
        uso(&args[0]);
    }

    let texto = fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("no se pudo leer {path}: {e}");
        process::exit(2)
    });
    // Algunos editores de Windows guardan una marca invisible (BOM) al inicio.
    let src = texto.strip_prefix('\u{feff}').unwrap_or(&texto);

    // Fase 1: análisis léxico
    let mut lexer = Lexer::new(src);
    // `analizar` entrega los tokens (con un ERROR_LEX por cada lexema
    // inválido) y aparte la lista de errores con sus mensajes.
    let (tokens, errores) = lexer.analizar();

    if mode == Some("--tokens") {
        // La categoría de cada símbolo (`Masa_Declarada`, `Valor_Masa`, ...)
        // y su valor los conoce la fase sintáctica, así que también se corre,
        // solo para completar la tabla. Sus errores aquí no se reportan; lo
        // que no alcance a analizar se queda con la categoría léxica (`ID`, ...).
        if errores.is_empty() {
            // `let _ =`: el resultado (árbol o errores) no se usa aquí.
            let _ = Parser::new(tokens.clone()).analizar(&mut lexer.simbolos);
        }

        println!("TABLA DE TOKENS");
        println!("{SIGNIFICADO_PRIORIDAD}");
        imprimir_fila("PRIOR.", "TOKEN", "PATRÓN (ER)", "ACCIÓN", "LEXEMAS EN TU CÓDIGO");
        for fila in tabla_de_tokens(&tokens) {
            // El primer lexema va en el renglón de la clase (o `—` si no hay
            // ninguno); los demás, abajo, con las otras columnas vacías.
            let primero = fila.lexemas.first().map_or("—", String::as_str);
            imprimir_fila(
                &fila.prioridad.to_string(),
                fila.kind.nombre(),
                fila.kind.patron(),
                &fila.kind.accion(),
                primero,
            );
            for lexema in fila.lexemas.iter().skip(1) {
                imprimir_fila("", "", "", "", lexema);
            }
        }

        println!();
        println!("TABLA DE SÍMBOLOS");
        println!(
            "{:<4} {:<14} {:<24} {:<6} {:<8} VALOR",
            "#", "NOMBRE", "CATEGORÍA", "LÍNEA", "COLUMNA"
        );
        // `enumerate` entrega cada elemento junto con su número (desde 0).
        for (n, s) in lexer.simbolos.visibles().iter().enumerate() {
            let valor = s.valor.as_deref().unwrap_or("-");
            println!(
                "{:<4} {:<14} {:<24} {:<6} {:<8} {}",
                n + 1,
                s.nombre,
                s.categoria,
                s.pos.line,
                s.pos.col,
                valor
            );
        }
        // La tabla se muestra aunque haya errores, para ver los ERROR_LEX;
        // después se explican uno por uno.
        if !errores.is_empty() {
            println!();
            fail(&errores, src, path);
        }
        return;
    }

    // Si hubo errores léxicos, la fase sintáctica no se ejecuta.
    if !errores.is_empty() {
        fail(&errores, src, path);
    }
    let n_tokens = tokens.len() - 1; // sin contar EOF

    // Fase 2: análisis sintáctico
    let sistema = Parser::new(tokens)
        .parse()
        .unwrap_or_else(|e| fail(&e, src, path));

    if mode == Some("--ast") {
        println!("ÁRBOL SINTÁCTICO");
        print!("{}", sistema.arbol().dibujar());
        return;
    }

    println!("Análisis léxico correcto: {n_tokens} tokens.");
    println!(
        "Análisis sintáctico correcto: sistema '{}' con {} elementos.",
        sistema.nombre,
        sistema.elementos.len()
    );
}
