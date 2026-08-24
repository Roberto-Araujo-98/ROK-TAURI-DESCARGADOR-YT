use tauri_plugin_shell::ShellExt;
use tauri::Manager; 

#[tauri::command]
async fn ejecutar_descarga(
    app_handle: tauri::AppHandle, 
    url: String, 
    formato: String, 
    calidad: String 
) -> Result<String, String> {
    
    // 1. Obtener la ruta absoluta de la carpeta de recursos de Tauri
    let resource_path = app_handle
        .path()
        .resource_dir()
        .map_err(|e| format!("No se pudo encontrar la ruta de recursos: {}", e))?;
    
    let resource_str = resource_path.to_string_lossy().to_string();

    // 2. Obtener el PATH actual del sistema operativo
    let current_path = std::env::var("PATH").unwrap_or_default();
    
    let separador = if cfg!(windows) { ";" } else { ":" };
    let nuevo_path = format!("{}{}{}", resource_str, separador, current_path);

    // 3. Invocar el binario Sidecar
    let sidecar_command = app_handle
        .shell()
        .sidecar("descargador-yt")
        .map_err(|e| e.to_string())?;

    // 4. Configurar variables de entorno y argumentos posicionales
    let sidecar_command = sidecar_command
        .env("PYTHONIOENCODING", "utf-8")
        .env("PATH", nuevo_path) 
        .args([url, formato, calidad]); 

    // 5. Ejecutar de forma asíncrona
    let output = sidecar_command
        .output()
        .await 
        .map_err(|e| format!("Error al ejecutar el descargador: {}", e))?;

    // 6. Imprimir logs en consola para diagnóstico 🔍
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    
    println!("\n--- STDOUT DEL SIDECAR ---");
    println!("{}", stdout);
    println!("--- STDERR DEL SIDECAR ---");
    println!("{}", stderr);
    println!("--------------------------\n");

    // 7. Retornar el resultado explícitamente
    if output.status.success() {
        Ok(stdout)
    } else {
        Err(format!("Error en el script de Python: {}", stderr))
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![ejecutar_descarga])
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}