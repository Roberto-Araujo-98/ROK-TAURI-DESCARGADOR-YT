use std::collections::BTreeMap;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::async_runtime::Mutex;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_shell::process::CommandEvent;
use tauri_plugin_shell::ShellExt;

const MARCA_PROGRESO: &str = "ROK|";

/// Se bloquea mientras yt-dlp se auto-actualiza, para que ninguna descarga use el .exe a medio reemplazar.
struct ActualizacionYtdlp(Mutex<()>);

/// Mientras sea true no se puede cerrar la ventana ni empezar otra descarga.
struct Descargando(AtomicBool);

#[derive(Serialize)]
struct Resultado {
    archivo: String,
    ya_descargado: bool,
}

#[derive(Clone, Serialize)]
struct Progreso {
    porcentaje: f64,
    fase: &'static str, // "descargando" | "convirtiendo" | "reintentando"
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

/// YouTube exige resolver retos en JavaScript; yt-dlp lo hace con QuickJS (2 MB, mucho menos que Deno).
/// Tarda unos 12 s, por eso solo se usa como respaldo cuando la descarga directa falla.
fn motor_js(app: &AppHandle) -> Result<String, String> {
    Ok(format!("quickjs:{}", carpeta_recursos(app)?.join("qjs.exe").display()))
}

/// De menor a mayor: 480p, 720p y la mejor disponible.
const CALIDADES: [&str; 3] = ["3", "2", "1"];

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

/// Lee una línea de `--progress-template` ("ROK|descargados|total|vcodec").
/// Devuelve el porcentaje de ese archivo y si es solo sonido.
fn leer_progreso(linea: &str) -> Option<(f64, bool)> {
    let mut partes = linea.trim().strip_prefix(MARCA_PROGRESO)?.split('|');
    let descargados: f64 = partes.next()?.parse().ok()?;
    let total: f64 = partes.next()?.parse().ok()?;
    let solo_sonido = partes.next() == Some("none");
    (total > 0.0).then(|| ((descargados / total * 100.0).min(100.0), solo_sonido))
}

/// YouTube entrega imagen y sonido por separado: en un video, la imagen llena la barra
/// hasta 90 % y el sonido el resto, para que se vea como una sola descarga.
fn avance_total(porcentaje: f64, solo_sonido: bool, es_video: bool) -> f64 {
    match (es_video, solo_sonido) {
        (false, _) => porcentaje,
        (true, false) => porcentaje * 0.9,
        (true, true) => 90.0 + porcentaje * 0.1,
    }
}

/// Saca el ID del video para reconocerlo aunque el enlace venga escrito de otra forma.
fn id_video(url: &str) -> &str {
    ["youtu.be/", "/shorts/", "/live/", "/embed/", "?v=", "&v="]
        .iter()
        .find_map(|marca| url.split_once(marca))
        .and_then(|(_, resto)| resto.split(['?', '&', '#', '/']).next())
        .filter(|id| !id.is_empty())
        .unwrap_or(url)
}

/// A yt-dlp nunca le llega el texto pegado: se comprueba que el sitio sea YouTube, se saca
/// el ID (11 letras, números, "-" o "_") y se arma un enlace nuevo solo con él.
fn enlace_seguro(url: &str) -> Result<String, String> {
    let url = url.trim();
    let sin_esquema = url.strip_prefix("https://").or(url.strip_prefix("http://")).unwrap_or(url);
    let sitio = sin_esquema.split(['/', '?', '#']).next().unwrap_or_default().to_ascii_lowercase();
    let es_youtube = matches!(
        sitio.as_str(),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtu.be" | "www.youtu.be"
    );
    let id = id_video(url);
    let id_valido = id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if es_youtube && id_valido {
        Ok(format!("https://www.youtube.com/watch?v={id}"))
    } else {
        Err("Ese enlace no lleva a un video de YouTube. Abre el video y copia su enlace.".into())
    }
}

fn clave_historial(url: &str, formato: &str, calidad: &str) -> String {
    let id = id_video(url);
    if formato == "audio" {
        format!("{id}|audio")
    } else {
        format!("{id}|video|{calidad}")
    }
}

/// "video.mp4" si está libre; si no, "video (2).mp4", "video (3).mp4"...
fn ruta_libre(carpeta: &Path, nombre: &str) -> PathBuf {
    let directa = carpeta.join(nombre);
    if !directa.exists() {
        return directa;
    }
    let (tallo, extension) = nombre.rsplit_once('.').unwrap_or((nombre, ""));
    (2..)
        .map(|n| carpeta.join(format!("{tallo} ({n}).{extension}")))
        .find(|ruta| !ruta.exists())
        .expect("siempre hay un número libre")
}

fn ruta_historial(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map(|dir| dir.join("historial.json"))
        .map_err(|e| e.to_string())
}

/// Qué archivo salió de cada video, formato y calidad. Si no se puede leer, empieza vacío.
fn leer_historial(ruta: &Path) -> BTreeMap<String, String> {
    std::fs::read(ruta)
        .ok()
        .and_then(|datos| serde_json::from_slice(&datos).ok())
        .unwrap_or_default()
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

/// yt-dlp imprime una línea JSON por cada calidad de CALIDADES. Junta los datos del video
/// con el alto y el peso aproximado de cada una; sin las tres líneas, `opciones` va vacío.
fn interpretar_info(salida: &str) -> Result<serde_json::Value, String> {
    let mut filas = salida
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(serde_json::from_str::<serde_json::Value>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Respuesta inesperada de yt-dlp: {e}"))?;
    if filas.is_empty() {
        return Err("yt-dlp no devolvió datos del video".into());
    }
    let opciones: Vec<_> = if filas.len() == CALIDADES.len() {
        filas
            .iter()
            .zip(CALIDADES)
            .map(|(f, calidad)| {
                let bytes = f["filesize"].as_f64().or(f["filesize_approx"].as_f64());
                serde_json::json!({ "calidad": calidad, "alto": f["height"], "bytes": bytes })
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut info = filas.swap_remove(0);
    info["opciones"] = opciones.into();
    Ok(info)
}

/// Título, miniatura, canal, duración y calidades del video, sin descargarlo.
#[tauri::command]
async fn obtener_info(
    app: AppHandle,
    actualizacion: State<'_, ActualizacionYtdlp>,
    url: String,
) -> Result<serde_json::Value, String> {
    let url = enlace_seguro(&url)?;
    drop(actualizacion.0.lock().await);

    let salida = app
        .shell()
        .command(ruta_ytdlp(&app)?.to_string_lossy().to_string())
        .env("PYTHONIOENCODING", "utf-8")
        .args([
            "--ignore-config", // una configuración ajena de yt-dlp podría ejecutar otros programas
            "--skip-download",
            "--no-playlist",
            "--no-warnings",
            "-f",
            &CALIDADES.map(formato_video).join(","),
            "--print",
            "%(.{title,thumbnail,duration,duration_string,uploader,height,filesize,filesize_approx})j",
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
    interpretar_info(&String::from_utf8_lossy(&salida.stdout))
}

#[tauri::command]
async fn ejecutar_descarga(
    app: AppHandle,
    url: String,
    formato: String,
    calidad: String,
) -> Result<Resultado, String> {
    let url = enlace_seguro(&url)?;
    let descargando = app.state::<Descargando>();
    if descargando.0.swap(true, Ordering::SeqCst) {
        return Err("Ya hay una descarga en curso".into());
    }
    let resultado = descargar(&app, &url, &formato, &calidad).await;
    descargando.0.store(false, Ordering::SeqCst);
    resultado
}

fn carpeta_descargas(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .download_dir()
        .map_err(|e| format!("No se encontró tu carpeta de Descargas: {e}"))
}

async fn descargar(app: &AppHandle, url: &str, formato: &str, calidad: &str) -> Result<Resultado, String> {
    let ruta_historial = ruta_historial(app)?;
    let mut historial = leer_historial(&ruta_historial);
    let clave = clave_historial(url, formato, calidad);
    if let Some(archivo) = historial.get(&clave).filter(|a| Path::new(a).exists()) {
        return Ok(Resultado { archivo: archivo.clone(), ya_descargado: true });
    }

    drop(app.state::<ActualizacionYtdlp>().0.lock().await); // espera a que termine la auto-actualización

    // Se descarga en la carpeta temporal de Windows y al final se mueve con un nombre libre:
    // en Descargas solo aparece el archivo terminado y nunca se pisa uno que ya estaba.
    let descargas = carpeta_descargas(app)?;
    let trabajo = std::env::temp_dir().join(format!("rok-descargando-{}", std::process::id()));
    std::fs::create_dir_all(&trabajo).map_err(|e| format!("No se pudo crear la carpeta temporal: {e}"))?;
    let descargado = descargar_en(app, &trabajo, url, formato, calidad)
        .await
        .and_then(|()| mover_descarga(&trabajo, &descargas));
    let _ = std::fs::remove_dir_all(&trabajo);
    let archivo = descargado?.to_string_lossy().to_string();

    historial.insert(clave, archivo.clone());
    let guardado = serde_json::to_vec_pretty(&historial)
        .map_err(|e| e.to_string())
        .and_then(|datos| std::fs::write(&ruta_historial, datos).map_err(|e| e.to_string()));
    if let Err(e) = guardado {
        log::warn!("No se pudo guardar el historial: {e}");
    }
    Ok(Resultado { archivo, ya_descargado: false })
}

/// Pasa el archivo terminado a la carpeta de Descargas.
fn mover_descarga(trabajo: &Path, descargas: &Path) -> Result<PathBuf, String> {
    let archivo = std::fs::read_dir(trabajo)
        .map_err(|e| e.to_string())?
        .flatten()
        .next()
        .ok_or("yt-dlp terminó sin dejar ningún archivo")?;
    let destino = ruta_libre(descargas, &archivo.file_name().to_string_lossy());
    // Si Descargas está en otro disco no se puede mover: se copia (el original se borra con la carpeta temporal)
    if std::fs::rename(archivo.path(), &destino).is_err() {
        if let Err(e) = std::fs::copy(archivo.path(), &destino) {
            let _ = std::fs::remove_file(&destino);
            return Err(format!("No se pudo guardar el archivo en Descargas: {e}"));
        }
    }
    Ok(destino)
}

async fn descargar_en(app: &AppHandle, carpeta: &Path, url: &str, formato: &str, calidad: &str) -> Result<(), String> {
    let mut args: Vec<String> = vec![
        "--ignore-config".into(),
        "--ffmpeg-location".into(),
        carpeta_recursos(app)?.to_string_lossy().into(),
        "-o".into(),
        carpeta.join("%(title)s.%(ext)s").to_string_lossy().into(),
        "--no-playlist".into(),
        "--no-warnings".into(),
        "--force-overwrites".into(), // el reintento empieza de cero
        "--newline".into(),
        "--progress-template".into(),
        format!("download:{MARCA_PROGRESO}%(progress.downloaded_bytes)s|%(progress.total_bytes,progress.total_bytes_estimate)s|%(info.vcodec)s"),
    ];
    let es_video = formato != "audio";
    if es_video {
        args.extend([
            "-f".into(),
            formato_video(calidad).into(),
            "--merge-output-format".into(),
            "mp4".into(),
        ]);
    } else {
        args.extend(["-x", "--audio-format", "mp3", "--audio-quality", "192K"].map(String::from));
    }
    // "--" evita que una URL que empiece con "-" se lea como opción de yt-dlp
    args.extend(["--".into(), url.into()]);

    if let Err(error) = correr_ytdlp(app, args.clone(), es_video).await {
        log::warn!("Falló la descarga directa, se reintenta con QuickJS: {error}");
        let _ = app.emit("progreso", Progreso { porcentaje: 0.0, fase: "reintentando" });
        args.splice(0..0, ["--js-runtimes".into(), motor_js(app)?]);
        correr_ytdlp(app, args, es_video).await?;
    }
    Ok(())
}

#[derive(Serialize)]
struct Reciente {
    id: String,
    archivo: String,
    formato: String,
    calidad: String,
    bytes: u64,
    fecha: u64, // segundos desde 1970
}

/// Las descargas del historial que siguen en el disco, de la más nueva a la más vieja.
fn recientes(historial: BTreeMap<String, String>) -> Vec<Reciente> {
    let mut lista: Vec<Reciente> = historial
        .into_iter()
        .filter_map(|(clave, archivo)| {
            let datos = std::fs::metadata(&archivo).ok()?;
            let fecha = datos.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
            let mut partes = clave.split('|').map(String::from);
            Some(Reciente {
                id: partes.next()?,
                formato: partes.next()?,
                calidad: partes.next().unwrap_or_default(),
                archivo,
                bytes: datos.len(),
                fecha,
            })
        })
        .collect();
    lista.sort_by_key(|r| std::cmp::Reverse(r.fecha));
    lista
}

#[tauri::command]
fn ultimas_descargas(app: AppHandle) -> Result<Vec<Reciente>, String> {
    let mut lista = recientes(leer_historial(&ruta_historial(&app)?));
    lista.truncate(20);
    Ok(lista)
}

/// Abre la carpeta de Descargas, con el archivo seleccionado si todavía existe.
/// Solo acepta archivos que descargó la app, no cualquier ruta.
#[tauri::command]
fn abrir_descargas(app: AppHandle, archivo: Option<String>) -> Result<(), String> {
    let mut explorador = std::process::Command::new("explorer.exe");
    let historial = leer_historial(&ruta_historial(&app)?);
    match archivo.filter(|a| historial.values().any(|h| h == a) && Path::new(a).exists()) {
        Some(a) => explorador.raw_arg(format!("/select,\"{a}\"")),
        None => explorador.arg(carpeta_descargas(&app)?),
    };
    explorador
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("No se pudo abrir la carpeta: {e}"))
}

/// Ejecuta yt-dlp hasta que termine y va mandando el progreso a la interfaz.
async fn correr_ytdlp(app: &AppHandle, args: Vec<String>, es_video: bool) -> Result<(), String> {
    let (mut eventos, _proceso) = app
        .shell()
        .command(ruta_ytdlp(app)?.to_string_lossy().to_string())
        .env("PYTHONIOENCODING", "utf-8")
        .args(args)
        .spawn()
        .map_err(|e| format!("No se pudo iniciar yt-dlp: {e}"))?;

    let mut stderr = Vec::new();
    let mut codigo = None;
    let mut maximo: f64 = 0.0; // el total es estimado y cambia: la barra nunca retrocede
    while let Some(evento) = eventos.recv().await {
        match evento {
            CommandEvent::Stdout(bytes) => {
                let linea = String::from_utf8_lossy(&bytes);
                let progreso = if let Some((porcentaje, solo_sonido)) = leer_progreso(&linea) {
                    maximo = maximo.max(avance_total(porcentaje, solo_sonido, es_video));
                    Some(Progreso { porcentaje: maximo, fase: "descargando" })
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
        Ok(())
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
        .manage(Descargando(AtomicBool::new(false)))
        .invoke_handler(tauri::generate_handler![obtener_info, ejecutar_descarga, abrir_descargas, ultimas_descargas])
        .on_window_event(|ventana, evento| {
            if let WindowEvent::CloseRequested { api, .. } = evento {
                if ventana.state::<Descargando>().0.load(Ordering::SeqCst) {
                    api.prevent_close();
                    let _ = ventana.emit("cierre-bloqueado", ());
                }
            }
        })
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
        assert_eq!(leer_progreso("ROK|32633|65266|avc1"), Some((50.0, false)));
        assert_eq!(leer_progreso("ROK|65266|65266|none\r\n"), Some((100.0, true)));
    }

    #[test]
    fn progreso_con_total_estimado_decimal() {
        assert_eq!(leer_progreso("ROK|500|1000.0|vp9"), Some((50.0, false)));
    }

    #[test]
    fn progreso_sin_datos_se_ignora() {
        assert_eq!(leer_progreso("ROK|1024|NA|avc1"), None);
        assert_eq!(leer_progreso("ROK|NA|NA|none"), None);
        assert_eq!(leer_progreso("ROK|10|0|none"), None);
        assert_eq!(leer_progreso("[download] Destination: x.mp4"), None);
    }

    #[test]
    fn imagen_y_sonido_forman_una_sola_barra() {
        assert_eq!(avance_total(50.0, true, false), 50.0);
        assert_eq!(avance_total(100.0, false, true), 90.0);
        assert_eq!(avance_total(0.0, true, true), 90.0);
        assert_eq!(avance_total(100.0, true, true), 100.0);
    }

    #[test]
    fn enlace_seguro_solo_deja_pasar_videos_de_youtube() {
        let limpio = "https://www.youtube.com/watch?v=jNQXAC9IVRw";
        for bueno in [
            limpio,
            " https://youtu.be/jNQXAC9IVRw?si=abc ",
            "youtube.com/shorts/jNQXAC9IVRw",
            "https://M.YouTube.com/watch?app=desktop&v=jNQXAC9IVRw&list=PL1",
            "https://music.youtube.com/watch?v=jNQXAC9IVRw",
        ] {
            assert_eq!(enlace_seguro(bueno).as_deref(), Ok(limpio), "{bueno}");
        }
        for malo in [
            "",
            "--exec=calc.exe",
            "file:///C:/Windows/win.ini?v=jNQXAC9IVRw",
            "https://malo.com/watch?v=jNQXAC9IVRw",
            "https://youtube.com.malo.com/watch?v=jNQXAC9IVRw",
            "https://youtube.com@malo.com/watch?v=jNQXAC9IVRw",
            "https://malo.com/?x=youtube.com/watch?v=jNQXAC9IVRw",
            "https://www.youtube.com/watch?v=a\" & calc.exe",
            "https://www.youtube.com/watch?v=../../../abc",
            "https://www.youtube.com/playlist?list=PL123",
        ] {
            assert!(enlace_seguro(malo).is_err(), "{malo}");
        }
    }

    #[test]
    fn mismo_video_con_enlaces_distintos() {
        for url in [
            "https://www.youtube.com/watch?v=jNQXAC9IVRw",
            "https://www.youtube.com/watch?list=PL1&v=jNQXAC9IVRw&t=5s",
            "https://youtu.be/jNQXAC9IVRw?si=abc",
            "https://youtube.com/shorts/jNQXAC9IVRw",
        ] {
            assert_eq!(id_video(url), "jNQXAC9IVRw", "{url}");
        }
        assert_eq!(id_video("https://youtube.com/otra-cosa"), "https://youtube.com/otra-cosa");
    }

    #[test]
    fn historial_separa_formato_y_calidad() {
        let u = "https://youtu.be/abc";
        assert_eq!(clave_historial(u, "audio", "1"), clave_historial(u, "audio", "3"));
        assert_ne!(clave_historial(u, "video", "1"), clave_historial(u, "video", "3"));
        assert_ne!(clave_historial(u, "video", "1"), clave_historial(u, "audio", "1"));
    }

    #[test]
    fn info_junta_las_tres_calidades() {
        let salida = concat!(
            r#"{"title":"T","height":480,"filesize_approx":10}"#, "\r\n\n", // el plugin shell añade una línea en blanco
            r#"{"title":"T","height":720,"filesize":25,"filesize_approx":20}"#, "\n",
            r#"{"title":"T","height":2160}"#, "\n",
        );
        let info = interpretar_info(salida).unwrap();
        assert_eq!(info["title"], "T");
        assert_eq!(info["opciones"][0]["bytes"], 10.0);
        assert_eq!(info["opciones"][1]["bytes"], 25.0);
        assert_eq!(info["opciones"][2]["calidad"], "1");
        assert!(info["opciones"][2]["bytes"].is_null());
        let una = interpretar_info(r#"{"title":"T","height":480}"#).unwrap();
        assert_eq!(una["opciones"].as_array().unwrap().len(), 0);
        assert!(interpretar_info("").is_err());
        assert!(interpretar_info("no es json").is_err());
    }

    #[test]
    fn recientes_omite_los_archivos_borrados() {
        let archivo = std::env::temp_dir().join(format!("rok-reciente-{}.mp4", std::process::id()));
        std::fs::write(&archivo, "12345").unwrap();
        let ruta = archivo.to_string_lossy().to_string();
        let lista = recientes(BTreeMap::from([
            ("abc|video|2".to_string(), ruta.clone()),
            ("xyz|audio".to_string(), format!("{ruta}.no-existe")),
        ]));
        std::fs::remove_file(&archivo).unwrap();
        assert_eq!(lista.len(), 1);
        assert_eq!((lista[0].id.as_str(), lista[0].calidad.as_str(), lista[0].bytes), ("abc", "2", 5));
    }

    #[test]
    fn descarga_repetida_no_pisa_la_anterior() {
        let base = std::env::temp_dir().join(format!("rok-prueba-{}", std::process::id()));
        let trabajo = base.join("trabajo");
        std::fs::create_dir_all(&trabajo).unwrap();
        let bajar = |nombre: &str, texto: &str| {
            std::fs::write(trabajo.join(nombre), texto).unwrap();
            let ruta = mover_descarga(&trabajo, &base).unwrap();
            assert_eq!(std::fs::read_to_string(&ruta).unwrap(), texto);
            ruta.file_name().unwrap().to_string_lossy().to_string()
        };
        assert_eq!(bajar("Dr. X.mp4", "a"), "Dr. X.mp4");
        assert_eq!(bajar("Dr. X.mp4", "b"), "Dr. X (2).mp4");
        assert_eq!(bajar("Dr. X.mp4", "c"), "Dr. X (3).mp4");
        assert_eq!(bajar("Dr. X.mp3", "d"), "Dr. X.mp3");
        assert_eq!(std::fs::read_to_string(base.join("Dr. X.mp4")).unwrap(), "a");
        assert!(mover_descarga(&trabajo, &base).is_err());
        std::fs::remove_dir_all(&base).unwrap();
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
