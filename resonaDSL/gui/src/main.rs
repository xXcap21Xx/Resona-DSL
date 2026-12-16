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
use std::path::{Path, PathBuf};

use eframe::egui;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, RichText, Stroke};

use resona::ast::Arbol;
use resona::diccionario::DICCIONARIO;
use resona::error::CompileError;
use resona::lexer::Lexer;
use resona::parser::Parser;
use resona::simbolos::{Declaracion, Simbolo};
use resona::token::{Clase, Pos, SIGNIFICADO_PRIORIDAD, TokenKind, tabla_de_tokens};

/// Programa que aparece en el editor al abrir la ventana. `include_str!` copia
/// el archivo dentro del ejecutable. Otros programas se cargan con «Abrir».
const PROGRAMA_INICIAL: &str = include_str!("../../ejemplos/ok_edificio.res");

/// Contenido de un archivo creado con «Nuevo»: el esqueleto mínimo de un
/// programa válido, para empezar a escribir dentro de las llaves.
const PROGRAMA_NUEVO: &str = "// Programa nuevo de Resona\nsistema Nuevo {\n\n}\n";

// ---------- datos ----------

/// Resultado de compilar el texto del editor (fases léxica y sintáctica).
struct Analisis {
    /// Errores de las fases léxica y sintáctica, en orden de posición.
    errores: Vec<CompileError>,
    /// Tabla de símbolos que se muestra: una fila por cada lexema.
    simbolos: Vec<Simbolo>,
    /// Tabla resumida, escondida: una fila por cada nombre declarado.
    declaraciones: Vec<Declaracion>,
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

    // Fase 2: análisis sintáctico. Se corre aunque haya errores léxicos,
    // para reportar todos los errores de una vez (igual que en la línea de
    // comandos). `analizar` además completa la tabla de símbolos con la
    // categoría de cada símbolo y el valor de cada declaración.
    let mut arbol = None;
    match Parser::con_errores_lexicos(tokens, &errores).analizar(&mut lexer.simbolos) {
        // Con errores léxicos no hay árbol, aunque la sintaxis esté bien.
        Ok(sistema) if errores.is_empty() => arbol = Some(sistema.arbol()),
        Ok(_) => {}
        Err(sintacticos) => errores.extend(sintacticos),
    }
    // Todos los errores juntos, en el orden en que aparecen en el código.
    errores.sort_by_key(|e| (e.pos.line, e.pos.col));
    let declaraciones = lexer.simbolos.declaraciones();

    Analisis {
        errores,
        simbolos: lexer.simbolos.visibles(),
        declaraciones,
        arbol,
        codigo: String::from(codigo),
    }
}

#[derive(PartialEq)]
enum Pestana {
    Tokens,
    /// Tabla de símbolos: una fila por cada lexema.
    Simbolos,
    Arbol,
    Errores,
    /// Tabla con una fila por cada nombre declarado. Se abre con el botón
    /// escondido.
    Declaraciones,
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
    /// Archivo abierto en el editor. `None` mientras se muestra el programa
    /// inicial: al guardar se pregunta dónde.
    ruta: Option<PathBuf>,
    /// Resultado de la última operación de abrir o guardar.
    aviso: String,
    /// Texto tal como se abrió o se guardó por última vez. Si el editor
    /// tiene otro texto, hay cambios sin guardar.
    guardado: String,
}

impl ResonaApp {
    fn new() -> Self {
        Self {
            codigo: String::from(PROGRAMA_INICIAL),
            analisis: None,
            desactualizado: false,
            // La tabla de tokens es fija: se ve desde el inicio.
            pestana: Pestana::Tokens,
            ruta: None,
            aviso: String::new(),
            guardado: String::from(PROGRAMA_INICIAL),
        }
    }

    /// ¿El texto del editor cambió desde que se abrió o se guardó?
    fn hay_cambios(&self) -> bool {
        self.codigo != self.guardado
    }

    /// Si hay cambios sin guardar, pregunta qué hacer con ellos antes de
    /// reemplazar el texto del editor (al crear, abrir o cerrar).
    /// Devuelve `true` si se puede seguir y `false` si el usuario canceló.
    fn confirmar_cambios(&mut self) -> bool {
        if !self.hay_cambios() {
            return true;
        }
        let respuesta = rfd::MessageDialog::new()
            .set_title("Resona")
            .set_description("El programa tiene cambios sin guardar. ¿Quieres guardarlos?")
            .set_level(rfd::MessageLevel::Warning)
            .set_buttons(rfd::MessageButtons::YesNoCancel)
            .show();
        match respuesta {
            // Sí: se sigue solo si de verdad se guardó (pudo cancelar el
            // explorador o fallar la escritura).
            rfd::MessageDialogResult::Yes => self.guardar(),
            // No: se descartan los cambios.
            rfd::MessageDialogResult::No => true,
            // Cancelar o cerrar el aviso: no se hace nada.
            _ => false,
        }
    }

    /// Cambia el texto del editor y borra el resultado anterior: el nuevo
    /// programa no se analiza hasta que se presione "Compilar".
    fn cargar(&mut self, codigo: &str) {
        // Se quita la marca invisible (BOM) que agregan algunos editores.
        self.codigo = String::from(codigo.strip_prefix('\u{feff}').unwrap_or(codigo));
        self.guardado = self.codigo.clone();
        self.analisis = None;
        self.desactualizado = false;
    }

    /// Corre los análisis léxico y sintáctico sobre el texto actual del editor.
    fn compilar(&mut self) {
        let analisis = analizar(&self.codigo);
        if !analisis.errores.is_empty() {
            // Si hubo errores se abre directo el diccionario, donde salen marcados.
            self.pestana = Pestana::Errores;
        }
        self.analisis = Some(analisis);
        self.desactualizado = false;
    }

    /// Abre la ventana de Windows para elegir un archivo y lo carga en el editor.
    /// `rfd` ("Rusty File Dialogs") muestra el explorador nativo del sistema.
    fn elegir_y_abrir(&mut self) {
        if !self.confirmar_cambios() {
            return;
        }
        let dialogo = rfd::FileDialog::new()
            .set_title("Abrir programa de Resona")
            .add_filter("Programas de Resona", &["res"])
            .add_filter("Todos los archivos", &["*"])
            .set_directory(carpeta_inicial(self.ruta.as_deref()));
        // `pick_file` devuelve `None` si el usuario cierra la ventana sin elegir.
        if let Some(ruta) = dialogo.pick_file() {
            self.abrir(ruta);
        }
    }

    fn abrir(&mut self, ruta: PathBuf) {
        match fs::read_to_string(&ruta) {
            Ok(texto) => {
                self.cargar(&texto);
                self.aviso = String::from("archivo abierto");
                self.ruta = Some(ruta);
            }
            Err(e) => self.aviso = format!("no se pudo abrir: {e}"),
        }
    }

    /// Pregunta el nombre y la carpeta de un archivo nuevo, lo crea con el
    /// esqueleto `PROGRAMA_NUEVO` y lo deja abierto en el editor.
    fn nuevo(&mut self) {
        if !self.confirmar_cambios() {
            return;
        }
        let dialogo = rfd::FileDialog::new()
            .set_title("Nuevo programa de Resona")
            .add_filter("Programas de Resona", &["res"])
            .set_file_name("nuevo.res")
            .set_directory(carpeta_inicial(self.ruta.as_deref()));
        // `save_file` devuelve `None` si el usuario cancela.
        let Some(ruta) = dialogo.save_file() else {
            return;
        };
        match fs::write(&ruta, PROGRAMA_NUEVO) {
            Ok(()) => {
                self.cargar(PROGRAMA_NUEVO);
                self.aviso = String::from("archivo creado");
                self.ruta = Some(ruta);
            }
            Err(e) => self.aviso = format!("no se pudo crear: {e}"),
        }
    }

    /// Guarda en el archivo abierto. Si todavía no hay uno (el programa
    /// inicial), pregunta dónde guardarlo. Devuelve `true` si se guardó.
    fn guardar(&mut self) -> bool {
        let ruta = match &self.ruta {
            Some(ruta) => ruta.clone(),
            None => {
                let dialogo = rfd::FileDialog::new()
                    .set_title("Guardar programa de Resona")
                    .add_filter("Programas de Resona", &["res"])
                    .set_file_name("programa.res")
                    .set_directory(carpeta_inicial(None));
                match dialogo.save_file() {
                    Some(ruta) => ruta,
                    None => return false, // el usuario canceló
                }
            }
        };
        match fs::write(&ruta, &self.codigo) {
            Ok(()) => {
                self.aviso = String::from("archivo guardado");
                self.ruta = Some(ruta);
                self.guardado = self.codigo.clone();
                true
            }
            Err(e) => {
                self.aviso = format!("no se pudo guardar: {e}");
                false
            }
        }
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

// Colores de las columnas de la tabla de declaraciones.
const COLOR_TIPO: Color32 = Color32::from_rgb(86, 156, 214);
const COLOR_IDENTIFICADOR: Color32 = Color32::from_rgb(156, 220, 254);
const COLOR_VALOR: Color32 = Color32::from_rgb(181, 206, 168);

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

/// Carpeta donde se abre el explorador: la del archivo abierto o, si no hay,
/// la carpeta `ejemplos` (si existe) o la carpeta actual.
fn carpeta_inicial(abierto: Option<&Path>) -> PathBuf {
    if let Some(carpeta) = abierto.and_then(Path::parent) {
        return carpeta.to_path_buf();
    }
    let actual = std::env::current_dir().unwrap_or_default();
    let ejemplos = actual.join("ejemplos");
    if ejemplos.is_dir() { ejemplos } else { actual }
}

/// Dibuja el diccionario de errores: todos los errores que puede reportar el
/// compilador, haya o no en el programa. Si ya se compiló (`analisis` es
/// `Some`), los errores que aparecieron se pintan de rojo con su línea y columna.
fn diccionario_de_errores(ui: &mut egui::Ui, analisis: Option<&Analisis>) {
    ui.strong("Diccionario de errores");
    match analisis {
        None => {
            ui.weak("Compila (F5) para marcar los errores del programa.");
        }
        Some(a) if a.errores.is_empty() => {
            ui.colored_label(
                COLOR_CORRECTO,
                "Este programa no tiene errores léxicos ni sintácticos.",
            );
        }
        Some(a) => {
            ui.colored_label(
                COLOR_ERROR,
                format!(
                    "Este programa tiene {} error(es); están marcados en rojo.",
                    a.errores.len()
                ),
            );
        }
    }
    ui.add_space(4.0);
    // Sin compilar no hay errores que marcar: la lista queda vacía.
    let errores: &[CompileError] = match analisis {
        Some(a) => &a.errores,
        None => &[],
    };
    egui::Grid::new("diccionario_errores")
        .striped(true)
        .spacing([18.0, 4.0])
        .show(ui, |ui| {
            for titulo in ["CÓDIGO", "FASE", "ERROR", "CAUSA", "EJEMPLO", "EN ESTE PROGRAMA"] {
                ui.strong(titulo);
            }
            ui.end_row();
            for codigo in DICCIONARIO {
                let entrada = codigo.entrada();
                // Posiciones donde apareció este error, por ejemplo "3:17, 5:24".
                let posiciones: Vec<String> = errores
                    .iter()
                    .filter(|e| e.codigo == codigo)
                    .map(|e| format!("{}:{}", e.pos.line, e.pos.col))
                    .collect();
                let color = if posiciones.is_empty() {
                    ui.visuals().text_color()
                } else {
                    COLOR_ERROR
                };
                ui.label(RichText::new(entrada.codigo.to_string()).monospace().color(color));
                ui.label(entrada.fase);
                ui.label(RichText::new(entrada.nombre).color(color));
                ui.label(entrada.causa);
                ui.monospace(entrada.ejemplo);
                if posiciones.is_empty() {
                    ui.weak("—");
                } else {
                    ui.label(
                        RichText::new(posiciones.join(", "))
                            .monospace()
                            .color(COLOR_ERROR),
                    );
                }
                ui.end_row();
            }
        });
}

/// Una celda de ancho fijo: el texto que no cabe sigue en el renglón de abajo.
fn celda(ui: &mut egui::Ui, ancho: f32, texto: RichText) {
    ui.vertical(|ui| {
        ui.set_width(ancho);
        ui.add(egui::Label::new(texto).wrap());
    });
}

/// Dibuja la tabla de tokens: una fila por cada clase de token, de mayor a
/// menor prioridad. Es fija: no depende del programa ni de la compilación.
fn dibujar_tabla_de_tokens(ui: &mut egui::Ui) {
    celda(ui, 580.0, RichText::new(SIGNIFICADO_PRIORIDAD).weak());
    ui.add_space(4.0);
    egui::Grid::new("tabla_tokens")
        .striped(true)
        .min_col_width(20.0)
        .spacing([8.0, 6.0])
        .show(ui, |ui| {
            for titulo in ["Prior.", "Token", "Patrón (ER)", "Acción"] {
                ui.strong(titulo);
            }
            ui.end_row();
            for fila in tabla_de_tokens() {
                // Letra un poco más chica para que quepan las columnas.
                let mono = |texto: &str| RichText::new(texto).monospace().size(11.0);
                // Lo que se descarta (espacios y comentarios) va en gris.
                let color = match &fila.clase {
                    Clase::Token(kind) => color_token(kind),
                    Clase::Espacio | Clase::Comentario => COLOR_COMENTARIO,
                };
                ui.label(mono(&fila.prioridad.to_string()));
                ui.label(mono(fila.nombre()).color(color));
                celda(ui, 120.0, mono(fila.patron()));
                // La acción no se parte: la columna toma el ancho de su texto
                // más largo.
                ui.label(mono(&fila.accion()));
                ui.end_row();
            }
        });
}

/// Botón escondido a la derecha de las pestañas: ocupa su lugar, pero solo se
/// dibuja al pasar el ratón por encima o mientras su tabla está abierta.
/// Abre la tabla de declaraciones; otro clic regresa a «Símbolos».
fn boton_escondido(ui: &mut egui::Ui, pestana: &mut Pestana) {
    let abierta = *pestana == Pestana::Declaraciones;
    let (zona, respuesta) = ui.allocate_exact_size(egui::vec2(120.0, 20.0), egui::Sense::click());
    if respuesta.clicked() {
        *pestana = if abierta {
            Pestana::Simbolos
        } else {
            Pestana::Declaraciones
        };
    }
    if abierta || respuesta.hovered() || respuesta.has_focus() {
        let visuales = &ui.visuals().selection;
        if abierta {
            ui.painter().rect_filled(zona, 3.0, visuales.bg_fill);
        }
        ui.painter().text(
            zona.center(),
            egui::Align2::CENTER_CENTER,
            "Declaraciones",
            egui::TextStyle::Button.resolve(ui.style()),
            if abierta {
                visuales.stroke.color
            } else {
                COLOR_TEXTO
            },
        );
    }
}

/// Dibuja la tabla de declaraciones: una fila por cada nombre declarado.
fn tabla_de_declaraciones(ui: &mut egui::Ui, declaraciones: &[Declaracion]) {
    if declaraciones.is_empty() {
        ui.weak("No hay declaraciones.");
        return;
    }
    egui::Grid::new("tabla_declaraciones")
        .striped(true)
        .min_col_width(20.0) // para que "#" no ocupe de más
        .spacing([18.0, 8.0])
        .show(ui, |ui| {
            for titulo in [
                "#",
                "CATEGORÍA",
                "IDENTIFICADOR",
                "VALOR",
                "UNIDAD",
                "CONECTA",
                "DECLARADO (línea)",
                "USADO EN (líneas)",
            ] {
                ui.strong(titulo);
            }
            ui.end_row();
            for (n, d) in declaraciones.iter().enumerate() {
                ui.monospace(format!("{}", n + 1));
                ui.label(RichText::new(d.categoria).monospace().color(COLOR_TIPO));
                ui.label(
                    RichText::new(d.identificador.as_str())
                        .monospace()
                        .color(COLOR_IDENTIFICADOR),
                );
                match &d.valor {
                    Some(valor) => ui.label(RichText::new(valor.as_str()).monospace().color(COLOR_VALOR)),
                    None => ui.weak("—"),
                };
                match &d.unidad {
                    Some(unidad) => ui.monospace(unidad.as_str()),
                    None => ui.weak("—"),
                };
                match &d.conecta {
                    Some(nodos) => ui.monospace(nodos.as_str()),
                    None => ui.weak("—"),
                };
                ui.monospace(format!("{}", d.linea));
                ui.monospace(d.texto_usos());
                ui.end_row();
            }
        });
}

// ---------- ventana ----------

impl eframe::App for ResonaApp {
    /// egui llama a esta función cada vez que hay que redibujar la ventana.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Al cerrar la ventana con cambios sin guardar se pregunta primero.
        // Si el usuario cancela, se le pide a egui que no cierre.
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) && !self.confirmar_cambios() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        egui::Panel::top("barra").show(ui, |ui| self.barra_superior(ui));
        egui::Panel::bottom("errores")
            .resizable(true)
            .default_size(130.0)
            .show(ui, |ui| self.panel_errores(ui));
        egui::Panel::right("tablas")
            .resizable(true)
            .default_size(840.0)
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

            if ui
                .button("Nuevo")
                .on_hover_text("Crear un archivo .res")
                .clicked()
            {
                self.nuevo();
            }
            if ui
                .button("Abrir")
                .on_hover_text("Buscar un archivo .res")
                .clicked()
            {
                self.elegir_y_abrir();
            }
            if ui.button("Guardar").clicked() {
                self.guardar();
            }
            // Nombre del archivo abierto; la ruta completa aparece al pasar el ratón.
            // Un `*` al final indica que hay cambios sin guardar.
            let marca = if self.hay_cambios() { " *" } else { "" };
            match &self.ruta {
                Some(ruta) => {
                    let nombre = ruta.file_name().unwrap_or_default().to_string_lossy();
                    ui.label(format!("{nombre}{marca}"))
                        .on_hover_text(ruta.display().to_string());
                }
                None => {
                    ui.weak("programa sin guardar");
                }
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
        // Las pestañas se ven siempre. Antes de compilar no hay tokens, símbolos
        // ni árbol, pero el diccionario de errores sí se puede consultar.
        ui.horizontal(|ui| {
            match &self.analisis {
                Some(analisis) => {
                    let n_simbolos = analisis.simbolos.len();
                    ui.selectable_value(&mut self.pestana, Pestana::Tokens, "Tokens");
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
                }
                None => {
                    ui.selectable_value(&mut self.pestana, Pestana::Tokens, "Tokens");
                    ui.selectable_value(&mut self.pestana, Pestana::Simbolos, "Símbolos");
                    ui.selectable_value(&mut self.pestana, Pestana::Arbol, "Árbol");
                    ui.selectable_value(&mut self.pestana, Pestana::Errores, "Errores");
                }
            }
            boton_escondido(ui, &mut self.pestana);
        });
        ui.separator();

        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            // La tabla de tokens y el diccionario de errores no dependen de la
            // compilación: se dibujan siempre.
            match self.pestana {
                Pestana::Tokens => {
                    dibujar_tabla_de_tokens(ui);
                    return;
                }
                Pestana::Errores => {
                    diccionario_de_errores(ui, self.analisis.as_ref());
                    return;
                }
                _ => {}
            }
            // `let ... else`: si todavía no se compila, se muestra un aviso y se sale.
            let Some(analisis) = &self.analisis else {
                ui.weak("Presiona «Compilar» (F5) para ver los símbolos y el árbol.");
                return;
            };
            match self.pestana {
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
                // Ya se atendieron arriba, antes de pedir la compilación.
                Pestana::Tokens | Pestana::Errores => {}
                Pestana::Declaraciones => tabla_de_declaraciones(ui, &analisis.declaraciones),
                Pestana::Simbolos => {
                    egui::Grid::new("tabla_simbolos")
                        .striped(true)
                        .spacing([18.0, 4.0])
                        .show(ui, |ui| {
                            for titulo in ["#", "NOMBRE", "CATEGORÍA", "LÍNEA", "COLUMNA", "VALOR"] {
                                ui.strong(titulo);
                            }
                            ui.end_row();
                            // `enumerate` entrega cada elemento junto con su número (desde 0).
                            for (n, s) in analisis.simbolos.iter().enumerate() {
                                ui.monospace(format!("{}", n + 1));
                                ui.monospace(s.nombre.as_str());
                                ui.monospace(s.categoria.as_str());
                                ui.monospace(format!("{}", s.pos.line));
                                ui.monospace(format!("{}", s.pos.col));
                                // Solo las declaraciones (`masa p1 = 500 kg;`)
                                // tienen valor, en la fila de su nombre.
                                match &s.valor {
                                    Some(valor) => ui.monospace(valor.as_str()),
                                    None => ui.weak("—"),
                                };
                                ui.end_row();
                            }
                        });
                }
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
        // Líneas del programa, para mostrar el texto donde ocurrió cada error.
        // Se usa el código compilado: si el editor cambió, sus líneas ya no coinciden.
        let lineas: Vec<&str> = analisis.codigo.lines().collect();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for e in errores {
                ui.horizontal(|ui| {
                    ui.monospace(format!("línea {}, columna {}", e.pos.line, e.pos.col));
                    // El código lleva a la fila del diccionario de errores.
                    ui.colored_label(COLOR_ERROR, format!("[{}]", e.codigo.entrada().codigo));
                    ui.label(e.msg.as_str());
                    // `get` devuelve `None` si la línea no existe, en vez de fallar.
                    let texto = lineas.get(e.pos.line as usize - 1).copied().unwrap_or("");
                    ui.weak(RichText::new(texto.trim()).monospace());
                });
            }
        });
    }
}

fn main() -> eframe::Result {
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Resona")
            .with_inner_size([1340.0, 720.0])
            .with_min_inner_size([760.0, 420.0]),
        ..Default::default()
    };
    let mut app = ResonaApp::new();
    // Si se pasó un archivo en la línea de comandos, se abre al iniciar:
    //   cargo run -p resona-gui -- ejemplos/error_lexico.res
    if let Some(ruta) = std::env::args().nth(1) {
        app.abrir(PathBuf::from(ruta));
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

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Dibuja un cuadro sin abrir ventana y devuelve los textos que se
    /// pintaron, cada uno con la coordenada x donde termina.
    fn cuadro(
        ctx: &egui::Context,
        eventos: Vec<egui::Event>,
        dibujar: impl FnMut(&mut egui::Ui),
    ) -> Vec<(String, f32)> {
        let entrada = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(840.0, 3000.0), // alta: lo que no cabe no se pinta
            )),
            events: eventos,
            ..Default::default()
        };
        let mut textos = Vec::new();
        let mut salida = ctx.run_ui(entrada, dibujar);
        // Sin ventana no hay a quién entregarle las texturas: se descartan.
        salida.textures_delta.clear();
        for s in salida.shapes {
            if let egui::Shape::Text(t) = s.shape {
                textos.push((t.galley.text().to_string(), t.pos.x + t.galley.size().x));
            }
        }
        textos
    }

    /// Invisible sin el ratón encima; un clic abre la tabla y otro la cierra.
    #[test]
    fn boton_escondido_aparece_abre_y_cierra() {
        let ctx = egui::Context::default();
        let mut pestana = Pestana::Errores;
        let dentro = egui::pos2(60.0, 10.0);
        let fuera = egui::pos2(500.0, 500.0);
        let clic = |pressed| egui::Event::PointerButton {
            pos: dentro,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        // Cada paso: los eventos del ratón y si el botón debe verse al final.
        // Se dibujan dos cuadros porque egui detecta el ratón con el anterior.
        let paso = |pestana: &mut Pestana, eventos: Vec<egui::Event>| {
            cuadro(&ctx, eventos, |ui| boton_escondido(ui, pestana));
            !cuadro(&ctx, vec![], |ui| boton_escondido(ui, pestana)).is_empty()
        };
        assert!(!paso(&mut pestana, vec![egui::Event::PointerMoved(fuera)]));
        assert!(paso(&mut pestana, vec![egui::Event::PointerMoved(dentro)]));

        paso(&mut pestana, vec![clic(true)]);
        paso(&mut pestana, vec![clic(false)]);
        assert!(pestana == Pestana::Declaraciones);
        // Con la tabla abierta se ve aunque el ratón esté en otra parte.
        assert!(paso(&mut pestana, vec![egui::Event::PointerMoved(fuera)]));

        paso(&mut pestana, vec![egui::Event::PointerMoved(dentro)]);
        paso(&mut pestana, vec![clic(true)]);
        paso(&mut pestana, vec![clic(false)]);
        assert!(pestana == Pestana::Simbolos);
        assert!(!paso(&mut pestana, vec![egui::Event::PointerMoved(fuera)]));
    }

    /// La tabla de tokens es fija: se ve sin compilar y compilar no la cambia.
    #[test]
    fn la_tabla_de_tokens_no_depende_de_compilar() {
        let ctx = egui::Context::default();
        let mut app = ResonaApp::new();
        cuadro(&ctx, vec![], |ui| app.panel_tablas(ui));
        let antes = cuadro(&ctx, vec![], |ui| app.panel_tablas(ui));
        assert!(app.analisis.is_none());
        assert!(!antes.iter().any(|(t, _)| t.starts_with("Presiona «Compilar»")));
        assert!(antes.iter().any(|(t, _)| t == "PR_SISTEMA"));

        app.analisis = Some(analizar(PROGRAMA_INICIAL));
        cuadro(&ctx, vec![], |ui| app.panel_tablas(ui));
        let despues = cuadro(&ctx, vec![], |ui| app.panel_tablas(ui));
        // Solo cambian las etiquetas de las pestañas («Errores (0)», ...);
        // las celdas de la tabla son las mismas, en el mismo orden.
        let celdas = |v: &[(String, f32)]| -> Vec<String> {
            let inicio = v.iter().position(|(t, _)| t == SIGNIFICADO_PRIORIDAD).unwrap();
            v[inicio..].iter().map(|(t, _)| t.clone()).collect()
        };
        assert_eq!(celdas(&antes), celdas(&despues));
    }

    /// «Símbolos» muestra la tabla por lexema, con las llaves; la de
    /// declaraciones y su botón no se ven.
    #[test]
    fn la_pestana_simbolos_muestra_la_tabla_por_lexema() {
        let ctx = egui::Context::default();
        let mut app = ResonaApp::new();
        app.analisis = Some(analizar(PROGRAMA_INICIAL));
        app.pestana = Pestana::Simbolos;
        cuadro(&ctx, vec![], |ui| app.panel_tablas(ui));
        let textos = cuadro(&ctx, vec![], |ui| app.panel_tablas(ui));
        let se_ve = |texto: &str| textos.iter().any(|(t, _)| t == texto);
        assert!(se_ve("COLUMNA"));
        assert!(se_ve("Reservada_Declaracion"));
        // Las llaves salen como delimitadores; el `;` no.
        assert!(se_ve("{") && se_ve("}") && se_ve("Delimitador"));
        assert!(!se_ve(";"));
        assert!(!se_ve("CONECTA"));
        assert!(!se_ve("Declaraciones"));
        let n = app.analisis.as_ref().map_or(0, |a| a.simbolos.len());
        assert!(se_ve(&format!("Símbolos ({n})")));
    }

    /// Las columnas de la tabla de tokens caben en el ancho normal del panel
    /// (840 puntos menos los márgenes) sin partir la acción.
    #[test]
    fn tabla_de_tokens_cabe_en_el_panel() {
        let ctx = egui::Context::default();
        cuadro(&ctx, vec![], dibujar_tabla_de_tokens);
        let textos = cuadro(&ctx, vec![], dibujar_tabla_de_tokens);
        // Se revisa hasta la última fila.
        assert!(textos.iter().any(|(t, _)| t == SIGNIFICADO_PRIORIDAD));
        assert!(textos.iter().any(|(t, _)| t == "ERROR_LEX"));
        assert!(textos.iter().any(|(t, _)| t == "Acción"));
        assert!(!textos.iter().any(|(t, _)| t == "Ejemplos"));
        for (texto, fin) in textos {
            assert!(fin < 820.0, "'{texto}' termina en {fin}");
        }
    }

    /// La tabla del programa inicial cabe en el ancho normal del panel
    /// (840 puntos menos los márgenes), incluida la última columna.
    #[test]
    fn tabla_de_declaraciones_cabe_en_el_panel() {
        let ctx = egui::Context::default();
        let declaraciones = analizar(PROGRAMA_INICIAL).declaraciones;
        // El primer cuadro mide las columnas; el segundo ya las alinea.
        cuadro(&ctx, vec![], |ui| tabla_de_declaraciones(ui, &declaraciones));
        let textos = cuadro(&ctx, vec![], |ui| tabla_de_declaraciones(ui, &declaraciones));
        assert!(textos.iter().any(|(t, _)| t == "suelo ↔ p1"));
        assert!(textos.iter().any(|(t, _)| t == "USADO EN (líneas)"));
        // La letra de la interfaz sí tiene la flecha de CONECTA.
        assert!(ctx.fonts_mut(|f| f.has_glyph(&FontId::monospace(13.0), '↔')));
        for (texto, fin) in textos {
            assert!(fin < 820.0, "'{texto}' termina en {fin}");
        }
    }
}
