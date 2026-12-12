//! Programa de línea de comandos de Resona.
//!
//! Uso:
//!   resona <archivo.res>            revisa el archivo
//!   resona <archivo.res> --tokens   muestra la tabla de tokens y la de símbolos
//!                                   (los lexemas inválidos salen como ERROR_LEX)
//!   resona <archivo.res> --ast      muestra el árbol sintáctico
//!
//! Solo este archivo imprime en pantalla; las fases devuelven resultados.

use std::{env, fs, process};

use resona::error::CompileError;
use resona::lexer::Lexer;
use resona::parser::Parser;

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
        // El valor de cada símbolo (`masa p1 = 500 kg`) sale del árbol, así
        // que se corre también la fase sintáctica, solo para llenarlo. Si
        // falla, la columna VALOR queda vacía y aquí no se reportan sus errores.
        // `&& let Ok(..)`: se cumple si no hubo errores léxicos Y el parseo salió bien.
        if errores.is_empty()
            && let Ok(sistema) = Parser::new(tokens.clone()).parse()
        {
            lexer.simbolos.registrar_valores(&sistema);
        }

        println!("TABLA DE TOKENS");
        println!("{:<9} {:<14} {:<16} ATRIBUTO", "LIN:COL", "LEXEMA", "TOKEN");
        for t in &tokens {
            let lugar = format!("{}:{}", t.pos.line, t.pos.col);
            println!(
                "{:<9} {:<14} {:<16} {}",
                lugar,
                t.lexema,
                t.kind.nombre(),
                t.kind.atributo()
            );
        }

        println!();
        println!("TABLA DE SÍMBOLOS");
        println!("{:<4} {:<14} {:<9} {:<5} VALOR", "#", "NOMBRE", "LIN:COL", "USOS");
        // `enumerate` entrega cada elemento junto con su número (desde 0).
        for (n, s) in lexer.simbolos.lista().iter().enumerate() {
            let lugar = format!("{}:{}", s.pos.line, s.pos.col);
            let valor = s.valor.as_deref().unwrap_or("-");
            println!(
                "{:<4} {:<14} {:<9} {:<5} {}",
                n + 1,
                s.nombre,
                lugar,
                s.usos,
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
