<div align="center">

# 🦊 ROK Downloader - YT ⚡

### Versión 2: descarga videos y música de YouTube desde tu escritorio

Desarrollado con la velocidad de **Rust (Tauri v2)**, **yt-dlp** + **FFmpeg** y una interfaz propia: una madriguera de noche con un zorro de neón.

[![Rust](https://img.shields.io/badge/Rust-1.77.2%2B-DEA584?style=for-the-badge&logo=rust&logoColor=black)](https://rustup.rs/)
[![Tauri](https://img.shields.io/badge/Tauri-v2-24C8DB?style=for-the-badge&logo=tauri&logoColor=white)](https://tauri.app/)
[![License](https://img.shields.io/badge/Licencia-Libre-black?style=for-the-badge)](#-licencia-e-intención)

</div>

---

## 📚 Tabla de contenidos

- [Novedades de la versión 2](#-novedades-de-la-versión-2)
- [Seguridad](#-seguridad)
- [Arquitectura y funcionamiento](#-arquitectura-y-funcionamiento)
- [Requisitos del sistema](#️-requisitos-del-sistema)
- [Cómo generar los ejecutables](#-cómo-generar-los-ejecutables-exe)
- [Desarrollo y compilación](#-desarrollo-y-compilación)
- [Ruta de desarrollo futuro](#-ruta-de-desarrollo-futuro-expansión-multiplataforma)
- [Mantenimiento y actualizaciones](#-mantenimiento-y-actualizaciones)
- [Licencia e intención](#-licencia-e-intención)

> El backend en Rust llama directamente a `yt-dlp.exe`, lee su progreso real línea a línea y lo envía a la interfaz. No hay intermediarios: ni Python ni PyInstaller.

---

## ✨ Novedades de la versión 2

- **Todo en una pantalla**: pega el enlace y elige entre música MP3, 480p, 720p o la máxima calidad, con el tamaño aproximado de cada una antes de descargar.
- **Barra de progreso real**: un solo avance de 0 a 100 %, que se llena como un líquido. Al terminar, el zorro sale de su madriguera.
- **Últimas descargas**: el inicio muestra lo que bajaste; un clic abre la carpeta con el archivo seleccionado.
- **Nada se pisa**: si el nombre ya existe, se guarda como `(2)`, `(3)`... Si ya tienes ese video en esa misma calidad, la app te avisa en vez de bajarlo otra vez.
- **Descargas limpia**: los archivos a medio bajar quedan en la carpeta temporal de Windows; en Descargas solo aparece el archivo terminado.
- **Instalador más liviano**: de unos 136 MB a unos 62 MB.

---

## 🔒 Seguridad

- El enlace se valida en Rust: solo se aceptan videos de YouTube, y a `yt-dlp` le llega un enlace nuevo armado con el ID del video, nunca el texto pegado.
- Una política CSP impide que la ventana ejecute código ajeno o se conecte a otros sitios; solo carga las miniaturas de YouTube.
- La interfaz tiene los permisos mínimos de Tauri y no puede lanzar programas por su cuenta.
- `yt-dlp` ignora configuraciones externas al buscar y descargar.

---

## 📐 Arquitectura y funcionamiento

```
┌──────────────────────────────────────┐
│        Frontend (HTML/CSS/JS)        │  ← Muestra las opciones y el avance
└──────────────────┬───────────────────┘
                    │  Tauri IPC / Comandos
┌──────────────────▼───────────────────┐
│        Backend en Rust (Tauri)       │  ← Valida el enlace, arma el comando y lee el progreso
└──────────────────┬───────────────────┘
                    │  Proceso hijo + eventos de progreso
┌──────────────────▼───────────────────┐
│        yt-dlp.exe (Extractor)        │  ← Se auto-actualiza (-U) al abrir la app
│    FFmpeg (.exe) (Muxing)            │  ← Conversión MP3 (192k) y acople de video/audio
│    QuickJS (qjs.exe)                 │  ← Respaldo si la descarga directa falla
└──────────────────────────────────────┘
```

---

## 🛠️ Requisitos del sistema

Antes de compilar o ejecutar el proyecto en modo de desarrollo, asegúrate de tener instalado:

| Herramienta | Versión | Uso |
|---|---|---|
| 🦀 **Rust** | MSRV 1.77.2+ | Instalado vía [rustup](https://rustup.rs/) |
| 🧰 **Build Tools de MS C++** | — | Requerido por Rust para compilar en Windows |

> ℹ️ Este proyecto se compila y ejecuta enteramente con **Cargo**, sin depender de Node.js ni npm.

---

## 🚀 Cómo generar los ejecutables (.exe)

Por motivos de seguridad, optimización de peso y límites de almacenamiento, los binarios (`.exe`) están excluidos del repositorio Git. Debes generarlos o colocarlos manualmente antes de compilar la app.

### Configurar los recursos de yt-dlp, FFmpeg y QuickJS

Necesarios para la extracción de enlaces, unión de flujos de video de alta calidad (1080p, 4K) y post-procesamiento de audio a `.mp3` sin depender de instalaciones globales en el sistema.

1. Descarga el ejecutable de **yt-dlp** desde su [repositorio oficial en GitHub](https://github.com/yt-dlp/yt-dlp) (`yt-dlp.exe`).
2. Descarga la build **essentials** de FFmpeg para Windows desde [Gyan.dev](https://www.gyan.dev/ffmpeg/builds/) y localiza `ffmpeg.exe` dentro de `bin/` (`ffprobe.exe` no hace falta).
3. Descarga `qjs-windows-x86_64.exe` desde [QuickJS-NG](https://github.com/quickjs-ng/quickjs/releases) y renómbralo a `qjs.exe`. yt-dlp lo usa como respaldo cuando la descarga directa de YouTube falla.
4. Copia los tres binarios juntos al directorio de recursos del proyecto:

```text
src-tauri/resources/yt-dlp.exe
src-tauri/resources/ffmpeg.exe
src-tauri/resources/qjs.exe
```

---

## 💻 Desarrollo y compilación

Con todos los binarios en su lugar, ejecuta o empaqueta la app usando **Cargo**:

```bash
# Modo desarrollo con recarga en vivo y captura de logs en consola
cargo tauri dev
```

```bash
# Compilar instalador optimizado (.msi)
cargo tauri build
```

```bash
# Pruebas (dentro de src-tauri)
cargo test --lib
```

---

## 🔮 Ruta de desarrollo futuro (expansión multiplataforma)

<table>
<tr>
<td valign="top" width="50%">

### 🐧 Compatibilidad con Linux

- **Binarios**: usar `yt-dlp` y `ffmpeg` de Linux (sin `.exe`) en `resources/`.
- **Dependencias del sistema**: sustituir FFmpeg estático por verificación local vía `apt`, `pacman` o `dnf`.
- **Empaquetado**: generar `.deb` o `.AppImage`.

</td>
<td valign="top" width="50%">

### 🤖 Adaptación a Android (Tauri v2 Mobile)

- **Cambio arquitectónico**: Android no permite ejecutar `yt-dlp.exe`; habría que usar una extracción nativa en Rust
- **NDK de Android**: compilar para `aarch64-linux-android` y `armv7-linux-androideabi`
- **UI**: adaptar la interfaz a pantallas táctiles y móviles

</td>
</tr>
</table>

---

## 🔄 Mantenimiento y actualizaciones

> YouTube modifica constantemente su plataforma, APIs y algoritmos de firma digital para dificultar las descargas — es normal que las herramientas de extracción fallen de vez en cuando.

**DESCARGADOR-YT-ROK** se mantiene y actualiza de forma continua en este repositorio. Si un video da error o la descarga se interrumpe:

1. 🔎 Revisa la pestaña **Releases** del repositorio
2. ⬇️ Descarga el instalador `.msi` más reciente
3. ✅ Instálalo sin miedo — reemplaza la versión anterior automáticamente

> 🔄 El motor interno (`yt-dlp`) se actualiza solo cada vez que abres la app, en segundo plano. Se guarda en `%LOCALAPPDATA%\com.rok.ytdownloader\`, porque Program Files no permite actualizarlo sin permisos de administrador.

> 💡 **Próximamente:** actualizador automático nativo (*Tauri Updater*). La app se conectará al repositorio al iniciar y avisará cuando haya una actualización lista para instalar con un solo clic.

---

## 📜 Licencia e intención

Desarrollado como una aplicación de escritorio local, rápida y segura, bajo un enfoque de mejora constante, desarrollo activo y libre — disfrutando de la creación pura de software sin límites.

<div align="center">

---

**Creado por Roberto Ricardo Araujo Ari — ROK** 🦊

</div>
