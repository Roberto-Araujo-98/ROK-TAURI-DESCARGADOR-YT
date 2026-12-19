<div align="center">

# 🦊 ROK Tauri YouTube Downloader ⚡

### Cliente de escritorio ultra elegante y de alto rendimiento para descargar videos y audio de YouTube

Desarrollado con la velocidad de **Rust (Tauri v2)**, **yt-dlp** + **FFmpeg** y una interfaz web moderna con estética *Cyberpunk*.

[![Rust](https://img.shields.io/badge/Rust-1.75%2B-DEA584?style=for-the-badge&logo=rust&logoColor=black)](https://rustup.rs/)
[![Tauri](https://img.shields.io/badge/Tauri-v2-24C8DB?style=for-the-badge&logo=tauri&logoColor=white)](https://tauri.app/)
[![License](https://img.shields.io/badge/Licencia-Libre-black?style=for-the-badge)](#-licencia-e-intención)

</div>

---

## 📚 Tabla de contenidos

- [Arquitectura y funcionamiento](#-arquitectura-y-funcionamiento)
- [Requisitos del sistema](#️-requisitos-del-sistema)
- [Cómo generar los ejecutables](#-cómo-generar-los-ejecutables-exe)
- [Desarrollo y compilación](#-desarrollo-y-compilación)
- [Ruta de desarrollo futuro](#-ruta-de-desarrollo-futuro-expansión-multiplataforma)
- [Mantenimiento y actualizaciones](#-mantenimiento-y-actualizaciones)
- [Licencia e intención](#-licencia-e-intención)

> El backend en Rust llama directamente a `yt-dlp.exe`, lee su progreso real línea a línea y lo envía a la interfaz. No hay intermediarios: ni Python ni PyInstaller.

---

## 📐 Arquitectura y funcionamiento

```
┌──────────────────────────────────────┐
│        Frontend (HTML/CSS/JS)        │  ← Interfaz Cyberpunk con estilo
└──────────────────┬───────────────────┘
                    │  Tauri IPC / Comandos
┌──────────────────▼───────────────────┐
│        Backend en Rust (Tauri)       │  ← Arma el comando, lee el progreso y reporta errores
└──────────────────┬───────────────────┘
                    │  Proceso hijo + eventos de progreso
┌──────────────────▼───────────────────┐
│        yt-dlp.exe (Extractor)        │  ← Se auto-actualiza (-U) al abrir la app
│    FFmpeg & FFprobe (.exe) (Muxing)  │  ← Conversión MP3 (192k) y acople de video/audio
└──────────────────────────────────────┘
```

---

## 🛠️ Requisitos del sistema

Antes de compilar o ejecutar el proyecto en modo de desarrollo, asegúrate de tener instalado:

| Herramienta | Versión | Uso |
|---|---|---|
| 🦀 **Rust** | MSRV 1.75+ | Instalado vía [rustup](https://rustup.rs/) |
| 🧰 **Build Tools de MS C++** | — | Requerido por Rust para compilar en Windows |

> ℹ️ Este proyecto se compila y ejecuta enteramente con **Cargo**, sin depender de Node.js ni npm.

---

## 🚀 Cómo generar los ejecutables (.exe)

Por motivos de seguridad, optimización de peso y límites de almacenamiento, los binarios (`.exe`) están excluidos del repositorio Git. Debes generarlos o colocarlos manualmente antes de compilar la app.

### Configurar los recursos de yt-dlp, FFmpeg y FFprobe

Necesarios para la extracción de enlaces, unión de flujos de video de alta calidad (1080p, 4K) y post-procesamiento de audio a `.mp3` sin depender de instalaciones globales en el sistema.

1. Descarga el ejecutable de **yt-dlp** desde su [repositorio oficial en GitHub](https://github.com/yt-dlp/yt-dlp) (`yt-dlp.exe`).
2. Descarga la build estática de FFmpeg para Windows desde [Gyan.dev](https://www.gyan.dev/ffmpeg/builds/) y localiza `ffmpeg.exe` y `ffprobe.exe` dentro de `bin/`.
3. Copia los tres binarios juntos al directorio de recursos del proyecto:

```text
src-tauri/resources/yt-dlp.exe
src-tauri/resources/ffmpeg.exe
src-tauri/resources/ffprobe.exe
```

---

## 💻 Desarrollo y compilación

Con todos los binarios en su lugar, ejecuta o empaqueta la app usando **Cargo**:

```bash
# Modo desarrollo con recarga en vivo y captura de logs en consola
cargo tauri dev
```

```bash
# Compilar instalador optimizado (.msi / .exe)
cargo tauri build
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
- **UI**: adaptar el panel Cyberpunk a pantallas táctiles y móviles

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
