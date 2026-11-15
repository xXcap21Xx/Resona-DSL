//! Interfaz gráfica de Resona.
//!
//! Este programa NO contiene lógica de compilador: solo llama al analizador
//! léxico del paquete `resona` (el mismo que usa la línea de comandos) y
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

use resona::error::CompileError;
use resona::lexer::Lexer;
use resona::simbolos::Simbolo;
use resona::token::{Pos, Token, TokenKind};

/// Programas de ejemplo. `include_str!` copia el archivo dentro del ejecutable.
const EJEMPLOS: &[(&str, &str)] = &[
    ("Edificio de dos pisos", include_str!("../../ejemplos/ok_edificio.res")),
    ("Lexemas que se solapan", include_str!("../../ejemplos/ok_solapes.res")),
    ("Programa con errores", include_str!("../../ejemplos/error_lexico.res")),
];

// ---------- datos ----------

/// Resultado de la fase léxica para el texto actual del editor.
struct Analisis {
    tokens: Vec<Token>,
    errores: Vec<CompileError>,
    simbolos: Vec<Simbolo>,
}

fn analizar(codigo: &str) -> Analisis {
    let mut lexer = Lexer::new(codigo);
    let (tokens, errores) = lexer.analizar();
    Analisis { tokens, errores, simbolos: lexer.simbolos.lista().to_vec() }
}

#[derive(PartialEq)]
enum Pestana {
    Tokens,
    Simbolos,
    Errores,
}

/// Todo lo que la ventana recuerda entre un cuadro y el siguiente.
struct ResonaApp {
    codigo: String,
    analisis: Analisis,
    pestana: Pestana,
    /// Ruta escrita en la barra superior, para abrir o guardar.
    ruta: String,
    /// Resultado de la última operación de abrir o guardar.
    aviso: String,
}

impl ResonaApp {
    fn new() -> Self {
        let codigo = String::from(EJEMPLOS[0].1);
        let analisis = analizar(&codigo);
        Self {
            codigo,
            analisis,
            pestana: Pestana::Tokens,
            ruta: String::from("ejemplos/ok_edificio.res"),
            aviso: String::new(),
        }
    }

    /// Cambia el texto del editor y repite el análisis léxico.
    fn cargar(&mut self, codigo: &str) {
        // Se quita la marca invisible (BOM) que agregan algunos editores.
        self.codigo = String::from(codigo.strip_prefix('\u{feff}').unwrap_or(codigo));
        self.analisis = analizar(&self.codigo);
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

// ---------- colores ----------

/// Color de cada clase de token. Hay una paleta para tema oscuro y otra para claro.
fn color_token(kind: &TokenKind, oscuro: bool) -> Color32 {
    // (color en tema oscuro, color en tema claro)
    let (en_oscuro, en_claro) = match kind {
        // Los lexemas inválidos se pintan de rojo.
        TokenKind::ErrorLex => ((244, 108, 117), (200, 30, 40)),
        TokenKind::Unidad(_) => ((78, 201, 176), (0, 128, 128)),
        TokenKind::Id(_) => ((220, 220, 220), (30, 30, 30)),
        TokenKind::Entero(_) | TokenKind::Real(_) => ((229, 161, 92), (176, 88, 0)),
        TokenKind::Cadena(_) => ((152, 195, 121), (34, 134, 58)),
        TokenKind::OpArit(_) | TokenKind::OpRel(_) | TokenKind::OpLog(_) | TokenKind::OpAsig => {
            ((198, 146, 233), (136, 57, 187))
        }
        TokenKind::LlaveA
        | TokenKind::LlaveC
        | TokenKind::ParA
        | TokenKind::ParC
        | TokenKind::PuntoComa
        | TokenKind::Punto
        | TokenKind::Eof => ((150, 150, 150), (110, 110, 110)),
        // El resto son las palabras reservadas.
        _ => ((97, 175, 239), (0, 92, 197)),
    };
    let (r, g, b) = if oscuro { en_oscuro } else { en_claro };
    Color32::from_rgb(r, g, b)
}

fn color_comentario(oscuro: bool) -> Color32 {
    if oscuro { Color32::from_rgb(125, 135, 125) } else { Color32::from_rgb(105, 115, 105) }
}

fn color_error(oscuro: bool) -> Color32 {
    if oscuro { Color32::from_rgb(255, 100, 100) } else { Color32::from_rgb(200, 30, 30) }
}

fn color_correcto(oscuro: bool) -> Color32 {
    if oscuro { Color32::from_rgb(120, 200, 120) } else { Color32::from_rgb(30, 130, 60) }
}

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

/// Pinta el texto que quedó entre dos tokens. Ahí solo puede haber espacios,
/// comentarios (`// ...`) o texto que el analizador rechazó (errores).
fn pintar_hueco(job: &mut LayoutJob, hueco: &str, fuente: &FontId, oscuro: bool) {
    let comentario = TextFormat {
        font_id: fuente.clone(),
        color: color_comentario(oscuro),
        italics: true,
        ..Default::default()
    };
    let error = TextFormat {
        font_id: fuente.clone(),
        color: color_error(oscuro),
        underline: Stroke::new(1.5, color_error(oscuro)),
        ..Default::default()
    };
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
fn resaltar(codigo: &str, fuente: &FontId, oscuro: bool) -> LayoutJob {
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
        pintar_hueco(&mut job, &codigo[cursor..inicio], fuente, oscuro);
        let formato = TextFormat {
            font_id: fuente.clone(),
            color: color_token(&token.kind, oscuro),
            ..Default::default()
        };
        job.append(&codigo[inicio..fin], 0.0, formato);
        cursor = fin;
    }
    pintar_hueco(&mut job, &codigo[cursor..], fuente, oscuro);
    job
}

// ---------- ventana ----------

impl eframe::App for ResonaApp {
    /// egui llama a esta función cada vez que hay que redibujar la ventana.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let oscuro = ui.visuals().dark_mode;

        egui::Panel::top("barra").show(ui, |ui| self.barra_superior(ui));
        egui::Panel::bottom("errores")
            .resizable(true)
            .default_size(130.0)
            .show(ui, |ui| self.panel_errores(ui, oscuro));
        egui::Panel::right("tablas")
            .resizable(true)
            .default_size(470.0)
            .show(ui, |ui| self.panel_tablas(ui, oscuro));
        egui::CentralPanel::default().show(ui, |ui| self.editor(ui, oscuro));
    }
}

impl ResonaApp {
    fn barra_superior(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.heading("Resona");
            ui.weak("fase 1: análisis léxico");
            ui.separator();

            egui::ComboBox::from_id_salt("ejemplos").selected_text("Ejemplos").show_ui(ui, |ui| {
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

            // Botones de tema claro/oscuro, alineados a la derecha.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::widgets::global_theme_preference_buttons(ui);
            });
        });
        ui.add_space(4.0);
    }

    fn editor(&mut self, ui: &mut egui::Ui, oscuro: bool) {
        let fuente = FontId::monospace(15.0);

        // Números de línea: "1\n2\n3\n..." en una columna a la izquierda.
        let lineas = self.codigo.split('\n').count();
        let numeros: Vec<String> = (1..=lineas).map(|n| format!("{n:>3}")).collect();

        // El "layouter" le dice al editor cómo colorear el texto que contiene.
        let fuente_editor = fuente.clone();
        let mut layouter = |ui: &egui::Ui, texto: &dyn egui::TextBuffer, _ancho: f32| {
            let job = resaltar(texto.as_str(), &fuente_editor, oscuro);
            ui.fonts_mut(|f| f.layout_job(job))
        };

        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.label(
                    RichText::new(numeros.join("\n")).font(fuente.clone()).color(color_comentario(oscuro)),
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
                // Si el usuario escribió algo, se repite el análisis léxico.
                if respuesta.changed() {
                    self.analisis = analizar(&self.codigo);
                }
            });
        });
    }

    fn panel_tablas(&mut self, ui: &mut egui::Ui, oscuro: bool) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let n_tokens = self.analisis.tokens.len().saturating_sub(1); // sin EOF
            let n_simbolos = self.analisis.simbolos.len();
            ui.selectable_value(&mut self.pestana, Pestana::Tokens, format!("Tokens ({n_tokens})"));
            ui.selectable_value(&mut self.pestana, Pestana::Simbolos, format!("Símbolos ({n_simbolos})"));
            // El título de la pestaña se pinta de rojo cuando hay errores.
            let n_errores = self.analisis.errores.len();
            let mut titulo = RichText::new(format!("Errores ({n_errores})"));
            if n_errores > 0 {
                titulo = titulo.color(color_error(oscuro));
            }
            ui.selectable_value(&mut self.pestana, Pestana::Errores, titulo);
        });
        ui.separator();

        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| match self.pestana {
            Pestana::Tokens => {
                egui::Grid::new("tabla_tokens").striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
                    for titulo in ["LÍN:COL", "LEXEMA", "TOKEN", "ATRIBUTO"] {
                        ui.strong(titulo);
                    }
                    ui.end_row();
                    for t in &self.analisis.tokens {
                        ui.monospace(format!("{}:{}", t.pos.line, t.pos.col));
                        ui.monospace(t.lexema.as_str());
                        ui.label(
                            RichText::new(t.kind.nombre()).monospace().color(color_token(&t.kind, oscuro)),
                        );
                        ui.monospace(t.kind.atributo());
                        ui.end_row();
                    }
                });
            }
            Pestana::Errores => {
                if self.analisis.errores.is_empty() {
                    ui.colored_label(color_correcto(oscuro), "Sin errores léxicos");
                    return;
                }
                // Líneas del programa, para mostrar el texto donde ocurrió cada error.
                let lineas: Vec<&str> = self.codigo.lines().collect();
                egui::Grid::new("tabla_errores").striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
                    for titulo in ["#", "LÍN:COL", "FASE", "DESCRIPCIÓN", "LÍNEA DEL PROGRAMA"] {
                        ui.strong(titulo);
                    }
                    ui.end_row();
                    for (n, e) in self.analisis.errores.iter().enumerate() {
                        ui.monospace(format!("{}", n + 1));
                        ui.monospace(format!("{}:{}", e.pos.line, e.pos.col));
                        ui.colored_label(color_error(oscuro), e.phase);
                        ui.label(e.msg.as_str());
                        // `get` devuelve `None` si la línea no existe, en vez de fallar.
                        let texto = lineas.get(e.pos.line as usize - 1).copied().unwrap_or("");
                        ui.monospace(texto.trim());
                        ui.end_row();
                    }
                });
            }
            Pestana::Simbolos => {
                egui::Grid::new("tabla_simbolos").striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
                    for titulo in ["#", "NOMBRE", "LÍN:COL", "USOS"] {
                        ui.strong(titulo);
                    }
                    ui.end_row();
                    // `enumerate` entrega cada elemento junto con su número (desde 0).
                    for (n, s) in self.analisis.simbolos.iter().enumerate() {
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

    fn panel_errores(&mut self, ui: &mut egui::Ui, oscuro: bool) {
        ui.add_space(4.0);
        let errores = &self.analisis.errores;
        if errores.is_empty() {
            ui.colored_label(color_correcto(oscuro), "Sin errores léxicos");
        } else {
            ui.colored_label(color_error(oscuro), format!("{} error(es) léxicos", errores.len()));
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
    eframe::run_native("Resona", opciones, Box::new(|_cc| Ok(Box::new(app))))
}
