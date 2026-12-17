# Resona-DSL
Resona es un lenguaje en español para describir y simular cómo vibra un edificio de varios pisos durante un sismo, con el modelo de masas concentradas: cada piso es una masa, y los elementos entre pisos son resortes y amortiguadores.

El proyecto está escrito en Rust y tiene dos programas: una interfaz gráfica (GUI) y una herramienta de línea de comandos. Por ahora ambos hacen el análisis léxico y el sintáctico.

## Instalación

### 1. Instalar Rust

Se necesita **Rust 1.95 o superior** (lo exige `eframe`, la biblioteca de la GUI).

**Windows**

1. Descarga y ejecuta `rustup-init.exe` desde <https://rustup.rs>, o instálalo desde PowerShell:

   ```powershell
   winget install Rustlang.Rustup
   ```

2. Rust necesita las herramientas de C++ de Microsoft para enlazar los programas. Si el instalador avisa que faltan, acepta instalarlas. También puedes instalar [Visual Studio Build Tools](https://visualstudio.microsoft.com/es/visual-cpp-build-tools/) y marcar **Desarrollo para el escritorio con C++**.

**Linux y macOS**

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

En macOS instala también las herramientas de Apple con `xcode-select --install`.

**Comprobar la instalación**

Cierra la terminal, abre una nueva y ejecuta:

```
rustc --version
cargo --version
```

Si ya tenías Rust y tu versión es anterior a la 1.95, actualízalo con `rustup update stable`.

### 2. Descargar el proyecto

Con [Git](https://git-scm.com) instalado:

```
git clone https://github.com/xXcap21Xx/Resona-DSL.git
cd Resona-DSL/resonaDSL
```

Todos los comandos siguientes se ejecutan dentro de la carpeta `resonaDSL`, donde está el `Cargo.toml` principal.

### 3. Instalar las dependencias

Las bibliotecas de Rust no se instalan a mano: Cargo las descarga y compila solo. Este comando lo hace por adelantado y requiere internet la primera vez:

```
cargo build --workspace
```

| Biblioteca | Para qué se usa |
|---|---|
| `eframe` / `egui` | Ventana y controles de la GUI |
| `rfd` | Diálogos para abrir y guardar archivos |

El compilador de Resona no usa bibliotecas externas.

En Linux la GUI puede necesitar además paquetes del sistema. En Debian o Ubuntu:

```bash
sudo apt install build-essential pkg-config libxkbcommon-dev libwayland-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev
```

> El proyecto se ha probado en Windows 11; en Linux y macOS todavía no.

## Ejecutar la interfaz gráfica

```
cargo run -p resona-gui
```
