//! Interfaz gráfica de Resona.
//!
//! Este programa NO contiene lógica de compilador: solo llama a los analizadores
//! léxico y sintáctico del paquete `resona` (los mismos que usa la línea de comandos) y
//! dibuja el resultado. Usa la biblioteca `egui`, de "modo inmediato": la
//! función `ui` se ejecuta en cada cuadro y vuelve a dibujar toda la ventana
//! a partir de los datos guardados en `ResonaApp`.
//!
//! Se ejecuta con: `cargo run -p resona-gui`

// En la versión final (release) oculta la consola negra de Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs;

use eframe::egui;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, RichText, Stroke};

use resona::ast::Arbol;
use resona::error::CompileError;
use resona::lexer::Lexer;
use resona::parser::Parser;
use resona::simbolos::Simbolo;
use resona::token::{Pos, Token, TokenKind};

/// Programas de ejemplo. `include_str!` copia el archivo dentro del ejecutable.
const EJEMPLOS: &[(&str, &str)] = &[
    (
        "Edificio de dos pisos",
        include_str!("../../ejemplos/ok_edificio.res"),
    ),
    (
        "Lexemas que se solapan",
        include_str!("../../ejemplos/ok_solapes.res"),
    ),
    (
        "Retrocesos del autómata (solo fase léxica)",
        include_str!("../../ejemplos/lexico_retrocesos.res"),
    ),
    (
        "Programa con errores léxicos",
        include_str!("../../ejemplos/error_lexico.res"),
    ),
    (
        "Programa con errores sintácticos",
        include_str!("../../ejemplos/error_sintactico.res"),
    ),
];

// ---------- datos ----------

/// Resultado de compilar el texto del editor (fases léxica y sintáctica).
struct Analisis {
    tokens: Vec<Token>,
    /// Errores de la fase léxica o, si no hubo, de la sintáctica.
    errores: Vec<CompileError>,
    simbolos: Vec<Simbolo>,
    /// Árbol sintáctico. `None` si alguna de las dos fases tuvo errores.
    arbol: Option<Arbol>,
    /// Copia del código tal como estaba al compilar. Las posiciones de los
    /// errores se refieren a este texto, no al que hay ahora en el editor.
    codigo: String,
}

fn analizar(codigo: &str) -> Analisis {
    // Fase 1: análisis léxico
    let mut lexer = Lexer::new(codigo);
    let (tokens, mut errores) = lexer.analizar();

    // Fase 2: análisis sintáctico, solo si no hubo errores léxicos
    // (igual que en la línea de comandos).
    let mut arbol = None;
    if errores.is_empty() {
        match Parser::new(tokens.clone()).parse() {
            Ok(sistema) => arbol = Some(sistema.arbol()),
            Err(errs) => errores = errs,
        }
    }

    Analisis {
        tokens,
        errores,
        simbolos: lexer.simbolos.lista().to_vec(),
        arbol,
        codigo: String::from(codigo),
    }
}

#[derive(PartialEq)]
enum Pestana {
    Tokens,
    Simbolos,
    Arbol,
    Errores,
}

/// Todo lo que la ventana recuerda entre un cuadro y el siguiente.
struct ResonaApp {
    codigo: String,
    /// Resultado de la última compilación. `None` = todavía no se compila.
    /// `Option` es la forma de Rust de decir "puede haber un valor o no".
    analisis: Option<Analisis>,
    /// `true` si el código cambió después de la última compilación,
    /// es decir, las tablas ya no corresponden a lo que hay en el editor.
    desactualizado: bool,
    pestana: Pestana,
    /// Ruta escrita en la barra superior, para abrir o guardar.
    ruta: String,
    /// Resultado de la última operación de abrir o guardar.
    aviso: String,
}

impl ResonaApp {
    fn new() -> Self {
        Self {
            codigo: String::from(EJEMPLOS[0].1),
            analisis: None,
            desactualizado: false,
            pestana: Pestana::Tokens,
            ruta: String::from("ejemplos/ok_edificio.res"),
            aviso: String::new(),
        }
    }

    /// Cambia el texto del editor y borra el resultado anterior: el nuevo
    /// programa no se analiza hasta que se presione "Compilar".
    fn cargar(&mut self, codigo: &str) {
        // Se quita la marca invisible (BOM) que agregan algunos editores.
        self.codigo = String::from(codigo.strip_prefix('\u{feff}').unwrap_or(codigo));
        self.analisis = None;
        self.desactualizado = false;
    }

    /// Corre los análisis léxico y sintáctico sobre el texto actual del editor.
    fn compilar(&mut self) {
        let analisis = analizar(&self.codigo);
        if !analisis.errores.is_empty() {
            // Si hubo errores se abre directo la pestaña de errores.
            self.pestana = Pestana::Errores;
        } else if self.pestana == Pestana::Errores {
            // Sin errores, esa pestaña quedaría vacía: se regresa a la de tokens.
            self.pestana = Pestana::Tokens;
        }
        self.analisis = Some(analisis);
        self.desactualizado = false;
    }

    fn abrir(&mut self) {
        match fs::read_to_string(self.ruta.trim()) {
            Ok(texto) => {
                self.cargar(&texto);
                self.aviso = String::from("archivo abierto");
            }
            Err(e) => self.aviso = format!("no se pudo abrir: {e}"),
        }
    }

    fn guardar(&mut self) {
        self.aviso = match fs::write(self.ruta.trim(), &self.codigo) {
            Ok(()) => String::from("archivo guardado"),
            Err(e) => format!("no se pudo guardar: {e}"),
        };
    }
}

// ---------- colores (tema oscuro) ----------

/// Color de cada clase de token.
fn color_token(kind: &TokenKind) -> Color32 {
    let (r, g, b) = match kind {
        // Los lexemas inválidos se pintan de rojo.
        TokenKind::ErrorLex => (244, 108, 117),
        TokenKind::Unidad(_) => (78, 201, 176),
        TokenKind::Id(_) => (TEXTO.0, TEXTO.1, TEXTO.2),
        TokenKind::Entero(_) | TokenKind::Real(_) => (229, 161, 92),
        TokenKind::Cadena(_) => (152, 195, 121),
        TokenKind::OpArit(_) | TokenKind::OpRel(_) | TokenKind::OpLog(_) | TokenKind::OpAsig => {
            (198, 146, 233)
        }
        TokenKind::LlaveA
        | TokenKind::LlaveC
        | TokenKind::ParA
        | TokenKind::ParC
        | TokenKind::PuntoComa
        | TokenKind::Punto
        | TokenKind::Eof => (150, 150, 150),
        // El resto son las palabras reservadas.
        _ => (97, 175, 239),
    };
    Color32::from_rgb(r, g, b)
}

/// Color del texto normal (identificadores y texto sin clasificar).
const TEXTO: (u8, u8, u8) = (220, 220, 220);
const COLOR_TEXTO: Color32 = Color32::from_rgb(TEXTO.0, TEXTO.1, TEXTO.2);
const COLOR_COMENTARIO: Color32 = Color32::from_rgb(125, 135, 125);
const COLOR_ERROR: Color32 = Color32::from_rgb(255, 100, 100);
const COLOR_CORRECTO: Color32 = Color32::from_rgb(120, 200, 120);

// ---------- resaltado del editor ----------

/// Posición en bytes dentro de `codigo` donde empieza cada línea.
fn inicios_de_linea(codigo: &str) -> Vec<usize> {
    let mut inicios = vec![0];
    for (i, c) in codigo.char_indices() {
        if c == '\n' {
            inicios.push(i + 1);
        }
    }
    inicios
}

/// Convierte (línea, columna) del analizador a una posición en bytes.
/// Hace falta porque una letra con acento ocupa más de un byte.
fn byte_de(codigo: &str, inicios: &[usize], pos: Pos) -> usize {
    let inicio = inicios[pos.line as usize - 1];
    match codigo[inicio..].char_indices().nth(pos.col as usize - 1) {
        Some((desplazamiento, _)) => inicio + desplazamiento,
        None => codigo.len(),
    }
}

/// Formato del texto rechazado por el analizador. Solo se marca en rojo y
/// subrayado después de presionar "Compilar"; antes se ve como texto normal.
fn formato_error(fuente: &FontId, mostrar_errores: bool) -> TextFormat {
    if mostrar_errores {
        TextFormat {
            font_id: fuente.clone(),
            color: COLOR_ERROR,
            underline: Stroke::new(1.5, COLOR_ERROR),
            ..Default::default()
        }
    } else {
        TextFormat {
            font_id: fuente.clone(),
            color: COLOR_TEXTO,
            ..Default::default()
        }
    }
}

/// Pinta el texto que quedó entre dos tokens. Ahí solo puede haber espacios,
/// comentarios (`// ...`) o texto que el analizador rechazó (errores).
fn pintar_hueco(job: &mut LayoutJob, hueco: &str, fuente: &FontId, mostrar_errores: bool) {
    let comentario = TextFormat {
        font_id: fuente.clone(),
        color: COLOR_COMENTARIO,
        italics: true,
        ..Default::default()
    };
    let error = formato_error(fuente, mostrar_errores);
    // Se revisa línea por línea porque un comentario termina en el salto de línea.
    for linea in hueco.split_inclusive('\n') {
        let (antes, resto) = match linea.find("//") {
            Some(p) => linea.split_at(p),
            None => (linea, ""),
        };
        // `antes` = espacios + texto rechazado + espacios; solo se subraya el texto.
        let sin_izq = antes.trim_start();
        let nucleo = sin_izq.trim_end();
        let espacios_izq = &antes[..antes.len() - sin_izq.len()];
        let espacios_der = &sin_izq[nucleo.len()..];
        job.append(espacios_izq, 0.0, comentario.clone());
        job.append(nucleo, 0.0, error.clone());
        job.append(espacios_der, 0.0, comentario.clone());
        job.append(resto, 0.0, comentario.clone());
    }
}

/// Arma el texto coloreado del editor: cada token con el color de su clase.
///
/// Esto solo da color mientras se escribe (como cualquier editor de código);
/// los resultados del análisis —tablas y errores— esperan al botón "Compilar".
/// Por eso los errores solo se marcan si `mostrar_errores` es `true`,
/// es decir, si ya se compiló y el código no ha cambiado desde entonces.
/// Se marcan los `ERROR_LEX` y los tokens donde hubo un error sintáctico
/// (`errores_sint`: sus posiciones).
fn resaltar(codigo: &str, fuente: &FontId, mostrar_errores: bool, errores_sint: &[Pos]) -> LayoutJob {
    let (tokens, _) = Lexer::new(codigo).analizar();
    let inicios = inicios_de_linea(codigo);
    let mut job = LayoutJob::default();
    let mut cursor = 0; // hasta dónde se ha pintado
    for token in &tokens {
        if token.kind == TokenKind::Eof {
            break;
        }
        let inicio = byte_de(codigo, &inicios, token.pos);
        let fin = inicio + token.lexema.len();
        pintar_hueco(&mut job, &codigo[cursor..inicio], fuente, mostrar_errores);
        let formato = if token.kind == TokenKind::ErrorLex || errores_sint.contains(&token.pos) {
            formato_error(fuente, mostrar_errores)
        } else {
            TextFormat {
                font_id: fuente.clone(),
                color: color_token(&token.kind),
                ..Default::default()
            }
        };
        job.append(&codigo[inicio..fin], 0.0, formato);
        cursor = fin;
    }
    pintar_hueco(&mut job, &codigo[cursor..], fuente, mostrar_errores);
    job
}

// ---------- ventana ----------

impl eframe::App for ResonaApp {
    /// egui llama a esta función cada vez que hay que redibujar la ventana.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("barra").show(ui, |ui| self.barra_superior(ui));
        egui::Panel::bottom("errores")
            .resizable(true)
            .default_size(130.0)
            .show(ui, |ui| self.panel_errores(ui));
        egui::Panel::right("tablas")
            .resizable(true)
            .default_size(470.0)
            .show(ui, |ui| self.panel_tablas(ui));
        egui::CentralPanel::default().show(ui, |ui| self.editor(ui));
    }
}

impl ResonaApp {
    fn barra_superior(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.heading("Resona");
            ui.separator();

            // Botón para compilar a mano. También funciona con la tecla F5.
            let boton = egui::Button::new(RichText::new("Compilar").strong());
            let f5 = ui.input(|i| i.key_pressed(egui::Key::F5));
            if ui.add(boton).on_hover_text("Analizar el programa (F5)").clicked() || f5 {
                self.compilar();
            }
            if self.analisis.is_none() {
                ui.weak("sin compilar");
            } else if self.desactualizado {
                ui.weak("el código cambió: vuelve a compilar");
            }
            ui.separator();

            egui::ComboBox::from_id_salt("ejemplos")
                .selected_text("Ejemplos")
                .show_ui(ui, |ui| {
                    for (nombre, codigo) in EJEMPLOS {
                        if ui.selectable_label(false, *nombre).clicked() {
                            self.cargar(codigo);
                            self.aviso.clear();
                        }
                    }
                });
            ui.separator();

            ui.label("Archivo:");
            ui.add(egui::TextEdit::singleline(&mut self.ruta).desired_width(260.0));
            if ui.button("Abrir").clicked() {
                self.abrir();
            }
            if ui.button("Guardar").clicked() {
                self.guardar();
            }
            ui.weak(self.aviso.as_str());
        });
        ui.add_space(4.0);
    }

    fn editor(&mut self, ui: &mut egui::Ui) {
        let fuente = FontId::monospace(15.0);

        // Números de línea: "1\n2\n3\n..." en una columna a la izquierda.
        let lineas = self.codigo.split('\n').count();
        let numeros: Vec<String> = (1..=lineas).map(|n| format!("{n:>3}")).collect();

        // El "layouter" le dice al editor cómo colorear el texto que contiene.
        let fuente_editor = fuente.clone();
        // Los errores se marcan solo si ya se compiló y el código no ha cambiado.
        let mostrar_errores = self.analisis.is_some() && !self.desactualizado;
        // Posiciones de los errores sintácticos de la última compilación.
        let errores_sint: Vec<Pos> = match &self.analisis {
            Some(a) => a
                .errores
                .iter()
                .filter(|e| e.phase == "sintáctico")
                .map(|e| e.pos)
                .collect(),
            None => Vec::new(),
        };
        let mut layouter = |ui: &egui::Ui, texto: &dyn egui::TextBuffer, _ancho: f32| {
            let job = resaltar(texto.as_str(), &fuente_editor, mostrar_errores, &errores_sint);
            ui.fonts_mut(|f| f.layout_job(job))
        };

        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.label(
                    RichText::new(numeros.join("\n"))
                        .font(fuente.clone())
                        .color(COLOR_COMENTARIO),
                );
                let respuesta = ui.add(
                    egui::TextEdit::multiline(&mut self.codigo)
                        .font(fuente.clone())
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY)
                        .desired_rows(lineas.max(20))
                        .lock_focus(true)
                        .layouter(&mut layouter),
                );
                // Si el usuario escribió algo, NO se vuelve a analizar: solo se
                // marca que el resultado mostrado ya no corresponde al código.
                if respuesta.changed() && self.analisis.is_some() {
                    self.desactualizado = true;
                }
            });
        });
    }

    fn panel_tablas(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        // `let ... else`: si todavía no se compila, se muestra un aviso y se sale.
        let Some(analisis) = &self.analisis else {
            ui.weak("Presiona «Compilar» (F5) para ver los tokens, los símbolos, el árbol y los errores.");
            return;
        };
        ui.horizontal(|ui| {
            let n_tokens = analisis.tokens.len().saturating_sub(1); // sin EOF
            let n_simbolos = analisis.simbolos.len();
            ui.selectable_value(&mut self.pestana, Pestana::Tokens, format!("Tokens ({n_tokens})"));
            ui.selectable_value(
                &mut self.pestana,
                Pestana::Simbolos,
                format!("Símbolos ({n_simbolos})"),
            );
            ui.selectable_value(&mut self.pestana, Pestana::Arbol, "Árbol");
            // El título de la pestaña se pinta de rojo cuando hay errores.
            let n_errores = analisis.errores.len();
            let mut titulo = RichText::new(format!("Errores ({n_errores})"));
            if n_errores > 0 {
                titulo = titulo.color(COLOR_ERROR);
            }
            ui.selectable_value(&mut self.pestana, Pestana::Errores, titulo);
        });
        ui.separator();

        egui::ScrollArea::both()
            .auto_shrink(false)
            .show(ui, |ui| match self.pestana {
                Pestana::Tokens => {
                    egui::Grid::new("tabla_tokens")
                        .striped(true)
                        .spacing([18.0, 4.0])
                        .show(ui, |ui| {
                            for titulo in ["LÍN:COL", "LEXEMA", "TOKEN", "ATRIBUTO"] {
                                ui.strong(titulo);
                            }
                            ui.end_row();
                            for t in &analisis.tokens {
                                ui.monospace(format!("{}:{}", t.pos.line, t.pos.col));
                                ui.monospace(t.lexema.as_str());
                                ui.label(
                                    RichText::new(t.kind.nombre())
                                        .monospace()
                                        .color(color_token(&t.kind)),
                                );
                                ui.monospace(t.kind.atributo());
                                ui.end_row();
                            }
                        });
                }
                Pestana::Arbol => match &analisis.arbol {
                    // El mismo dibujo que muestra `resona <archivo> --ast`.
                    Some(arbol) => {
                        ui.monospace(arbol.dibujar());
                    }
                    None => {
                        ui.colored_label(
                            COLOR_ERROR,
                            "No hay árbol: corrige los errores y vuelve a compilar.",
                        );
                    }
                },
                Pestana::Errores => {
                    if analisis.errores.is_empty() {
                        ui.colored_label(COLOR_CORRECTO, "Sin errores léxicos ni sintácticos");
                        return;
                    }
                    // Líneas del programa, para mostrar el texto donde ocurrió cada error.
                    // Se usa el código compilado: si el editor cambió, sus líneas ya no coinciden.
                    let lineas: Vec<&str> = analisis.codigo.lines().collect();
                    egui::Grid::new("tabla_errores")
                        .striped(true)
                        .spacing([18.0, 4.0])
                        .show(ui, |ui| {
                            for titulo in ["#", "LÍN:COL", "FASE", "DESCRIPCIÓN", "LÍNEA DEL PROGRAMA"] {
                                ui.strong(titulo);
                            }
                            ui.end_row();
                            for (n, e) in analisis.errores.iter().enumerate() {
                                ui.monospace(format!("{}", n + 1));
                                ui.monospace(format!("{}:{}", e.pos.line, e.pos.col));
                                ui.colored_label(COLOR_ERROR, e.phase);
                                ui.label(e.msg.as_str());
                                // `get` devuelve `None` si la línea no existe, en vez de fallar.
                                let texto = lineas.get(e.pos.line as usize - 1).copied().unwrap_or("");
                                ui.monospace(texto.trim());
                                ui.end_row();
                            }
                        });
                }
                Pestana::Simbolos => {
                    egui::Grid::new("tabla_simbolos")
                        .striped(true)
                        .spacing([18.0, 4.0])
                        .show(ui, |ui| {
                            for titulo in ["#", "NOMBRE", "LÍN:COL", "USOS"] {
                                ui.strong(titulo);
                            }
                            ui.end_row();
                            // `enumerate` entrega cada elemento junto con su número (desde 0).
                            for (n, s) in analisis.simbolos.iter().enumerate() {
                                ui.monospace(format!("{}", n + 1));
                                ui.monospace(s.nombre.as_str());
                                ui.monospace(format!("{}:{}", s.pos.line, s.pos.col));
                                ui.monospace(format!("{}", s.usos));
                                ui.end_row();
                            }
                        });
                }
            });
    }

    fn panel_errores(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        let Some(analisis) = &self.analisis else {
            ui.weak("Sin compilar");
            return;
        };
        let errores = &analisis.errores;
        if errores.is_empty() {
            ui.colored_label(COLOR_CORRECTO, "Sin errores léxicos ni sintácticos");
        } else {
            // Todos los errores son de la misma fase: si hubo léxicos, el
            // análisis sintáctico no se ejecutó.
            let fase = errores[0].phase;
            ui.colored_label(COLOR_ERROR, format!("{} error(es) {fase}s", errores.len()));
        }
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for e in errores {
                ui.horizontal(|ui| {
                    ui.monospace(format!("línea {}, columna {}", e.pos.line, e.pos.col));
                    ui.label(e.msg.as_str());
                });
            }
        });
    }
}

fn main() -> eframe::Result {
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Resona")
            .with_inner_size([1200.0, 720.0])
            .with_min_inner_size([760.0, 420.0]),
        ..Default::default()
    };
    let mut app = ResonaApp::new();
    // Si se pasó un archivo en la línea de comandos, se abre al iniciar:
    //   cargo run -p resona-gui -- ejemplos/error_lexico.res
    if let Some(ruta) = std::env::args().nth(1) {
        app.ruta = ruta;
        app.abrir();
    }
    // El último argumento es una función que crea la aplicación al abrir la ventana.
    eframe::run_native(
        "Resona",
        opciones,
        Box::new(|cc| {
            // La interfaz siempre usa el tema oscuro, sin importar el del sistema.
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            Ok(Box::new(app))
        }),
    )
}
