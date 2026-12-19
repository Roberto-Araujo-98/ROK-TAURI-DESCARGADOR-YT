use std::path::PathBuf;

use serde::Serialize;
use tauri::async_runtime::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_shell::process::CommandEvent;
use tauri_plugin_shell::ShellExt;

const MARCA_PROGRESO: &str = "ROK|";

/// Se bloquea mientras yt-dlp se auto-actualiza, para que ninguna descarga use el .exe a medio reemplazar.
struct ActualizacionYtdlp(Mutex<()>);

#[derive(Clone, Serialize)]
struct Progreso {
    porcentaje: f64,
    fase: &'static str, // "descargando" | "convirtiendo"
}

fn carpeta_recursos(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .resource_dir()
        .map(|dir| dir.join("resources"))
        .map_err(|e| format!("No se encontró la carpeta de recursos: {e}"))
}

/// Program Files no deja escribir sin permisos de administrador, así que `yt-dlp -U`
/// fallaba siempre. Trabajamos con una copia en %LOCALAPPDATA%, que sí se puede actualizar.
fn ruta_ytdlp(app: &AppHandle) -> Result<PathBuf, String> {
    let carpeta = app
        .path()
        .app_local_data_dir()
        .map_err(|e| format!("No se encontró la carpeta de datos de la app: {e}"))?;
    let destino = carpeta.join("yt-dlp.exe");
    if !destino.exists() {
        std::fs::create_dir_all(&carpeta).map_err(|e| e.to_string())?;
        std::fs::copy(carpeta_recursos(app)?.join("yt-dlp.exe"), &destino)
            .map_err(|e| format!("No se pudo preparar yt-dlp: {e}"))?;
    }
    Ok(destino)
}

fn formato_video(calidad: &str) -> &'static str {
    match calidad {
        "2" => "bestvideo[height<=720]+bestaudio[ext=m4a]/bestvideo[height<=720]+bestaudio/best",
        "3" => concat!(
            "bestvideo[height<=480][vcodec^=avc1]+bestaudio[ext=m4a]/",
            "bestvideo[height<=480][vcodec^=avc]+bestaudio[acodec^=mp4a]/",
            "bestvideo[height<=480]+bestaudio[ext=m4a]/best[height<=480]"
        ),
        _ => "bestvideo+bestaudio[ext=m4a]/bestvideo+bestaudio/best",
    }
}

/// Lee una línea de `--progress-template` ("ROK|descargados|total") y devuelve el porcentaje.
fn leer_progreso(linea: &str) -> Option<f64> {
    let mut partes = linea.trim().strip_prefix(MARCA_PROGRESO)?.split('|');
    let descargados: f64 = partes.next()?.parse().ok()?;
    let total: f64 = partes.next()?.parse().ok()?;
    (total > 0.0).then(|| (descargados / total * 100.0).min(100.0))
}

/// Toma las líneas "ERROR: ..." de yt-dlp; si no hay, las últimas líneas de stderr.
fn mensaje_error(stderr: &[String]) -> String {
    let errores: Vec<&str> = stderr
        .iter()
        .filter_map(|l| l.strip_prefix("ERROR: "))
        .collect();
    if !errores.is_empty() {
        return errores.join("\n");
    }
    let inicio = stderr.len().saturating_sub(3);
    let resto = stderr[inicio..].join("\n");
    if resto.is_empty() {
        "yt-dlp terminó con error sin dar detalles".into()
    } else {
        resto
    }
}

/// Título, miniatura, canal y duración del video, sin descargarlo.
#[tauri::command]
async fn obtener_info(
    app: AppHandle,
    actualizacion: State<'_, ActualizacionYtdlp>,
    url: String,
) -> Result<serde_json::Value, String> {
    drop(actualizacion.0.lock().await);

    let salida = app
        .shell()
        .command(ruta_ytdlp(&app)?.to_string_lossy().to_string())
        .env("PYTHONIOENCODING", "utf-8")
        .args([
            "--skip-download",
            "--no-playlist",
            "--no-warnings",
            "--print",
            "%(.{title,thumbnail,duration_string,uploader})j",
            "--",
            &url,
        ])
        .output()
        .await
        .map_err(|e| format!("No se pudo iniciar yt-dlp: {e}"))?;

    if !salida.status.success() {
        let stderr: Vec<String> = String::from_utf8_lossy(&salida.stderr)
            .lines()
            .map(String::from)
            .collect();
        return Err(mensaje_error(&stderr));
    }
    serde_json::from_slice(&salida.stdout).map_err(|e| format!("Respuesta inesperada de yt-dlp: {e}"))
}

#[tauri::command]
async fn ejecutar_descarga(
    app: AppHandle,
    actualizacion: State<'_, ActualizacionYtdlp>,
    url: String,
    formato: String,
    calidad: String,
) -> Result<String, String> {
    drop(actualizacion.0.lock().await); // espera a que termine la auto-actualización, si está en curso

    let recursos = carpeta_recursos(&app)?;
    let descargas = app
        .path()
        .download_dir()
        .map_err(|e| format!("No se encontró tu carpeta de Descargas: {e}"))?;

    let mut args: Vec<String> = vec![
        "--ffmpeg-location".into(),
        recursos.to_string_lossy().into(),
        "-o".into(),
        descargas.join("%(title)s.%(ext)s").to_string_lossy().into(),
        "--no-playlist".into(),
        "--no-warnings".into(),
        "--force-overwrites".into(), // descargar de nuevo reemplaza el archivo anterior
        "--newline".into(),
        "--progress-template".into(),
        format!("download:{MARCA_PROGRESO}%(progress.downloaded_bytes)s|%(progress.total_bytes,progress.total_bytes_estimate)s"),
    ];
    if formato == "audio" {
        args.extend(["-x", "--audio-format", "mp3", "--audio-quality", "192K"].map(String::from));
    } else {
        args.extend([
            "-f".into(),
            formato_video(&calidad).into(),
            "--merge-output-format".into(),
            "mp4".into(),
        ]);
    }
    // "--" evita que una URL que empiece con "-" se lea como opción de yt-dlp
    args.extend(["--".into(), url]);

    let (mut eventos, _proceso) = app
        .shell()
        .command(ruta_ytdlp(&app)?.to_string_lossy().to_string())
        .env("PYTHONIOENCODING", "utf-8")
        .args(args)
        .spawn()
        .map_err(|e| format!("No se pudo iniciar yt-dlp: {e}"))?;

    let mut stderr = Vec::new();
    let mut codigo = None;
    while let Some(evento) = eventos.recv().await {
        match evento {
            CommandEvent::Stdout(bytes) => {
                let linea = String::from_utf8_lossy(&bytes);
                let progreso = if let Some(porcentaje) = leer_progreso(&linea) {
                    Some(Progreso { porcentaje, fase: "descargando" })
                } else if linea.starts_with("[Merger]") || linea.starts_with("[ExtractAudio]") {
                    Some(Progreso { porcentaje: 100.0, fase: "convirtiendo" })
                } else {
                    log::info!("yt-dlp: {}", linea.trim_end());
                    None
                };
                if let Some(p) = progreso {
                    let _ = app.emit("progreso", p);
                }
            }
            CommandEvent::Stderr(bytes) => {
                let linea = String::from_utf8_lossy(&bytes).trim_end().to_string();
                log::warn!("yt-dlp: {linea}");
                stderr.push(linea);
            }
            CommandEvent::Error(e) => stderr.push(e),
            CommandEvent::Terminated(fin) => codigo = fin.code,
            _ => {}
        }
    }

    if codigo == Some(0) {
        Ok(descargas.to_string_lossy().into())
    } else {
        Err(mensaje_error(&stderr))
    }
}

/// Igual que antes con Python: yt-dlp se actualiza solo, pero ahora al abrir la app
/// y en segundo plano, en vez de retrasar cada descarga hasta 15 s.
async fn auto_actualizar_ytdlp(app: AppHandle) {
    let estado = app.state::<ActualizacionYtdlp>();
    let _bloqueo = estado.0.lock().await;
    let resultado = match ruta_ytdlp(&app) {
        Ok(ruta) => app
            .shell()
            .command(ruta.to_string_lossy().to_string())
            .arg("-U")
            .output()
            .await
            .map(|salida| String::from_utf8_lossy(&salida.stdout).trim().to_string())
            .map_err(|e| e.to_string()),
        Err(e) => Err(e),
    };
    match resultado {
        Ok(salida) => log::info!("Auto-update yt-dlp: {salida}"),
        Err(e) => log::warn!("Se omitió la auto-actualización de yt-dlp: {e}"),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(ActualizacionYtdlp(Mutex::new(())))
        .invoke_handler(tauri::generate_handler![obtener_info, ejecutar_descarga])
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            tauri::async_runtime::spawn(auto_actualizar_ytdlp(app.handle().clone()));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progreso_con_total_conocido() {
        assert_eq!(leer_progreso("ROK|32633|65266"), Some(50.0));
        assert_eq!(leer_progreso("ROK|65266|65266\r\n"), Some(100.0));
    }

    #[test]
    fn progreso_con_total_estimado_decimal() {
        assert_eq!(leer_progreso("ROK|500|1000.0"), Some(50.0));
    }

    #[test]
    fn progreso_sin_datos_se_ignora() {
        assert_eq!(leer_progreso("ROK|1024|NA"), None);
        assert_eq!(leer_progreso("ROK|NA|NA"), None);
        assert_eq!(leer_progreso("ROK|10|0"), None);
        assert_eq!(leer_progreso("[download] Destination: x.mp4"), None);
    }

    #[test]
    fn error_prefiere_lineas_error_de_ytdlp() {
        let stderr = vec![
            "WARNING: algo".to_string(),
            "ERROR: [youtube] abc: Video unavailable".to_string(),
        ];
        assert_eq!(mensaje_error(&stderr), "[youtube] abc: Video unavailable");
        assert_eq!(mensaje_error(&[]), "yt-dlp terminó con error sin dar detalles");
    }

    #[test]
    fn calidad_desconocida_usa_la_maxima() {
        assert_eq!(formato_video("1"), formato_video("x"));
        assert!(formato_video("2").contains("720"));
        assert!(formato_video("3").contains("480"));
    }
}
