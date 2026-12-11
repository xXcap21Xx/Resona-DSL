//! Resona: compilador de un DSL en español para vibraciones estructurales.
//!
//! Cada fase del compilador vive en su propio módulo (un archivo por módulo).
//! `pub mod x;` le dice a Rust: "existe el archivo `x.rs` y es público".

pub mod ast;
pub mod diccionario;
pub mod error;
pub mod lexer;
pub mod parser;
pub mod simbolos;
pub mod token;
