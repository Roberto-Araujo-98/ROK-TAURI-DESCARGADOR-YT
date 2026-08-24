<div align="center">

# 🦊 ROK Tauri YouTube Downloader ⚡

### Cliente de escritorio ultra elegante y de alto rendimiento para descargar videos y audio de YouTube

Desarrollado con la velocidad de **Rust (Tauri v2)**, un **sidecar de Python** a medida y una interfaz web moderna con estética *Cyberpunk*.

[![Rust](https://img.shields.io/badge/Rust-1.75%2B-DEA584?style=for-the-badge&logo=rust&logoColor=black)](https://rustup.rs/)
[![Tauri](https://img.shields.io/badge/Tauri-v2-24C8DB?style=for-the-badge&logo=tauri&logoColor=white)](https://tauri.app/)
[![Python](https://img.shields.io/badge/Python-3.10%2B-3776AB?style=for-the-badge&logo=python&logoColor=white)](https://www.python.org/)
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

> Este proyecto usa el patrón seguro **Sidecar** de Tauri para delegar las tareas pesadas de extracción y procesamiento de video a un backend local de Python compilado (`descargador-yt`), manteniendo la aplicación principal sumamente ligera y rápida.

---

## 📐 Arquitectura y funcionamiento

```
┌──────────────────────────────────────┐
│        Frontend (HTML/CSS/JS)        │  ← Interfaz Cyberpunk con estilo
└──────────────────┬───────────────────┘
                    │  Tauri IPC / Comandos
┌──────────────────▼───────────────────┐
│        Backend en Rust (Tauri)       │  ← Orquestador nativo y captura de logs (stdout/stderr)
└──────────────────┬───────────────────┘
                    │  Ejecución del sidecar (std::process)
┌──────────────────▼───────────────────┐
│  Binario descargador-yt (Python .exe)│  ← Orquestador de descargas y resolución de rutas
└──────────────────┬───────────────────┘
                    │  Subprocesos e inyección de PATH (resources/)
┌──────────────────▼───────────────────┐
│        yt-dlp.exe (Extractor)        │  ← Extracción de flujos y auto-actualización (-U)
│    FFmpeg & FFprobe (.exe) (Muxing)  │  ← Conversión MP3 (192k) y acople de video/audio
└──────────────────────────────────────┘
```

---

## 🛠️ Requisitos del sistema

Antes de compilar o ejecutar el proyecto en modo de desarrollo, asegúrate de tener instalado:

| Herramienta | Versión | Uso |
|---|---|---|
| 🦀 **Rust** | MSRV 1.75+ | Instalado vía [rustup](https://rustup.rs/) |
| 🐍 **Python** | 3.10+ | Solo necesario para compilar el script sidecar |
| 🧰 **Build Tools de MS C++** | — | Requerido por Rust para compilar en Windows |

> ℹ️ Este proyecto se compila y ejecuta enteramente con **Cargo**, sin depender de Node.js ni npm.

---

## 🚀 Cómo generar los ejecutables (.exe)

Por motivos de seguridad, optimización de peso y límites de almacenamiento, los binarios (`.exe`) están excluidos del repositorio Git. Debes generarlos o colocarlos manualmente antes de compilar la app.

### 1️⃣ Compilar el sidecar de Python (`descargador-yt.py`)

El script `descargador-yt.py` actúa como **orquestador principal de descargas**: se encarga de localizar dinámicamente los binarios locales, gestionar la auto-actualización de extractores y enviar las llamadas a subprocesos.

Tauri exige que los binarios externos (sidecars) sigan una convención de nomenclatura estricta que incluya la "triple diana" del sistema objetivo — por ejemplo, `x86_64-pc-windows-msvc` para Windows de 64 bits.

```bash
# 1. Instala PyInstaller
pip install pyinstaller

# 2. Ve a la carpeta de binarios y compila
cd src-tauri/binaries
pyinstaller --onefile --console --name descargador-yt-x86_64-pc-windows-msvc descargador-yt.py
```

Una vez finalizada la compilación:

- 📂 Ve a la carpeta temporal `src-tauri/binaries/dist/`
- 📦 Mueve `descargador-yt-x86_64-pc-windows-msvc.exe` a `src-tauri/binaries/`
- 🧹 Borra con total seguridad `build/`, `dist/` y el archivo `.spec`

### 2️⃣ Configurar los recursos de yt-dlp, FFmpeg y FFprobe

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

- **Sidecars**: compilar el sidecar de Python en entorno Linux apuntando a `x86_64-unknown-linux-gnu`:
  ```bash
  pyinstaller --onefile \
    --name descargador-yt-x86_64-unknown-linux-gnu \
    descargador-yt.py
  ```
- **Dependencias del sistema**: sustituir FFmpeg estático por verificación local vía `apt`, `pacman` o `dnf`.
- **Empaquetado**: generar `.deb` o `.AppImage`.

</td>
<td valign="top" width="50%">

### 🤖 Adaptación a Android (Tauri v2 Mobile)

- **Cambio arquitectónico**: migrar la lógica de Python hacia:
  - Un módulo embebido en **Rust** con `pyo3`, o
  - Una reescritura nativa en Rust (`tokio` + HTTP a medida)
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
3. ✅ Instálalo sin miedo — reemplaza la versión anterior automáticamente, actualizando el motor interno (`yt-dlp`) sin configuración extra

> 💡 **Próximamente:** actualizador automático nativo (*Tauri Updater*). La app se conectará al repositorio al iniciar y avisará cuando haya una actualización lista para instalar con un solo clic.

---

## 📜 Licencia e intención

Desarrollado como una aplicación de escritorio local, rápida y segura, bajo un enfoque de mejora constante, desarrollo activo y libre — disfrutando de la creación pura de software sin límites.

<div align="center">

---

**Creado por Roberto Ricardo Araujo Ari — ROK** 🦊

</div>
