//! Programa de línea de comandos de Resona.
//!
//! Uso:
//!   resona <archivo.res>            revisa el archivo
//!   resona <archivo.res> --tokens   muestra la tabla de tokens (fija, la misma
//!                                   para cualquier programa) y la de símbolos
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
fn imprimir_fila(prioridad: &str, token: &str, patron: &str, accion: &str) {
    println!("{prioridad:<7} {token:<16} {patron:<51} {accion}");
}

/// Imprime un renglón de la tabla de símbolos.
fn imprimir_simbolo(columnas: [&str; 8]) {
    let [n, categoria, nombre, valor, unidad, conecta, linea, usos] = columnas;
    println!("{n:<4} {categoria:<13} {nombre:<14} {valor:<12} {unidad:<8} {conecta:<16} {linea:<18} {usos}");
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
    let (tokens, mut errores) = lexer.analizar();
    let n_tokens = tokens.len() - 1; // sin contar EOF

    // Fase 2: análisis sintáctico. Se corre aunque haya errores léxicos
    // (ver `Parser::con_errores_lexicos`) para reportar todos los errores de
    // una vez. Además completa la tabla de símbolos con la categoría de cada
    // símbolo (`Masa_Declarada`, `Valor_Masa`, ...) y su valor.
    let resultado = Parser::con_errores_lexicos(tokens, &errores).analizar(&mut lexer.simbolos);
    if let Err(sintacticos) = &resultado {
        errores.extend(sintacticos.iter().cloned());
    }
    // Todos los errores juntos, en el orden en que aparecen en el archivo.
    errores.sort_by_key(|e| (e.pos.line, e.pos.col));

    if mode == Some("--tokens") {
        // La tabla de tokens es fija: describe el lenguaje, no este programa.
        println!("TABLA DE TOKENS");
        println!("{SIGNIFICADO_PRIORIDAD}");
        imprimir_fila("PRIOR.", "TOKEN", "PATRÓN (ER)", "ACCIÓN");
        for fila in tabla_de_tokens() {
            imprimir_fila(
                &fila.prioridad.to_string(),
                fila.nombre(),
                fila.patron(),
                &fila.accion(),
            );
        }

        println!();
        println!("TABLA DE SÍMBOLOS");
        let declaraciones = lexer.simbolos.declaraciones();
        if declaraciones.is_empty() {
            println!("(vacía: no se declaró ningún nombre)");
        } else {
            imprimir_simbolo([
                "#",
                "CATEGORÍA",
                "IDENTIFICADOR",
                "VALOR",
                "UNIDAD",
                "CONECTA",
                "DECLARADO (línea)",
                "USADO EN (líneas)",
            ]);
        }
        // `enumerate` entrega cada elemento junto con su número (desde 0).
        for (n, d) in declaraciones.iter().enumerate() {
            imprimir_simbolo([
                &(n + 1).to_string(),
                d.categoria,
                &d.identificador,
                d.valor.as_deref().unwrap_or("—"),
                d.unidad.as_deref().unwrap_or("—"),
                d.conecta.as_deref().unwrap_or("—"),
                &d.linea.to_string(),
                &d.texto_usos(),
            ]);
        }
        // Las tablas se muestran aunque haya errores; después se explican
        // uno por uno.
        if !errores.is_empty() {
            println!();
            fail(&errores, src, path);
        }
        return;
    }

    // Sin errores en ninguna de las dos fases, el parser entregó el árbol.
    let sistema = match resultado {
        Ok(sistema) if errores.is_empty() => sistema,
        _ => fail(&errores, src, path),
    };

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
