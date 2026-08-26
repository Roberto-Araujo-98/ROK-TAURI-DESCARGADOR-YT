import os
import sys
import io
import subprocess
from pathlib import Path

# Forzar codificación UTF-8 para consola y comunicación con Tauri
sys.stdout = io.TextIOWrapper(sys.stdout.buffer, encoding='utf-8')
sys.stderr = io.TextIOWrapper(sys.stderr.buffer, encoding='utf-8')

def mostrar_menu():
    print("=" * 50)
    print(" 🎬 YOUTUBE MEDIA DOWNLOADER & EXTRACTOR - ROK ")
    print("=" * 50)
    print("1. 🎵 Descargar solo AUDIO (Formato MP3 - Máxima Calidad)")
    print("2. 🎥 Descargar VIDEO Completo (Elegir Calidad)")
    print("3. ❌ Salir")
    print("-" * 50)

def elegir_calidad_video(opc_manual=None):
    fmt_1080p = 'bestvideo+bestaudio[ext=m4a]/bestvideo+bestaudio/best'
    fmt_720p  = 'bestvideo[height<=720]+bestaudio[ext=m4a]/bestvideo[height<=720]+bestaudio/best'
    fmt_480p  = (
        'bestvideo[height<=480][vcodec^=avc1]+bestaudio[ext=m4a]/'
        'bestvideo[height<=480][vcodec^=avc]+bestaudio[acodec^=mp4a]/'
        'bestvideo[height<=480]+bestaudio[ext=m4a]/best[height<=480]'
    )
    
    if opc_manual:
        if opc_manual == '2':
            return fmt_720p
        elif opc_manual == '3':
            return fmt_480p
        else:
            return fmt_1080p
    
    while True:
        opc = input("Selecciona una calidad (1-3): 1. mayor calidad: ").strip()
        if opc == '1':
            return fmt_1080p
        elif opc == '2':
            return fmt_720p
        elif opc == '3':
            return fmt_480p
        else:
            print("❌ Opción inválida. Selecciona 1, 2 o 3.")

def obtener_directorio_resources():
    """Localiza la carpeta 'resources' de forma estricta validando ffmpeg.exe y yt-dlp.exe"""
    posibles_rutas = []

    dir_script = os.path.dirname(os.path.abspath(__file__))
    dir_actual = os.getcwd()

    # 1. Rutas relativas cuando se ejecuta en desarrollo (cargo tauri dev)
    posibles_rutas.extend([
        os.path.abspath(os.path.join(dir_actual, 'src-tauri', 'resources')),
        os.path.abspath(os.path.join(dir_script, '..', 'resources')),
        os.path.abspath(os.path.join(dir_script, '..', '..', 'resources')),
        os.path.join(dir_actual, 'resources'),
    ])

    # 2. Rutas relativas cuando la app está compilada (instalador / producción)
    if getattr(sys, 'frozen', False):
        dir_binario = os.path.dirname(os.path.abspath(sys.executable))
        posibles_rutas.extend([
            os.path.join(dir_binario, 'resources'),
            os.path.abspath(os.path.join(dir_binario, '..', 'resources')),
            dir_binario
        ])

    # 3. PATH del sistema
    path_env = os.environ.get('PATH', '')
    for p in path_env.split(os.pathsep):
        if p.strip():
            posibles_rutas.append(p.strip())

    # 4. Retornar la carpeta que contenga ffmpeg.exe y yt-dlp.exe
    for carpeta in posibles_rutas:
        if not carpeta or not os.path.exists(carpeta):
            continue
        
        ffmpeg_exe = os.path.join(carpeta, 'ffmpeg.exe')
        ytdlp_exe = os.path.join(carpeta, 'yt-dlp.exe')
        
        # Validar que al menos esté ffmpeg.exe para unificar videos/audios
        if os.path.exists(ffmpeg_exe):
            print(f"🎯 Recursos encontrados en: {os.path.abspath(carpeta)}")
            return os.path.abspath(carpeta)

    print("⚠️ No se encontró la carpeta 'resources', usando fallback local.")
    return os.path.abspath(os.path.join(dir_script, '..', 'resources'))

def auto_actualizar_binario(carpeta_res):
    """Ejecuta yt-dlp.exe -U para actualizar el ejecutable de recursos si hay parches nuevos"""
    exe_ytdlp = os.path.join(carpeta_res, 'yt-dlp.exe')
    print("🔄 Verificando actualizaciones automáticas de yt-dlp...")
    try:
        proc = subprocess.run(
            [exe_ytdlp, '-U'],
            capture_output=True,
            text=True,
            encoding='utf-8',
            errors='replace',
            timeout=15
        )
        if proc.stdout:
            print(f"💡 [Auto-Update]: {proc.stdout.strip()}")
    except Exception as e:
        print(f"⚠️ Se omitió la auto-actualización (modo sin conexión o tiempo de espera): {e}")

def descargar_media(url, opcion, calidad_predefinida=None):
    carpeta_res = obtener_directorio_resources()

    if not carpeta_res:
        print("❌ Error crítico: No se encontró la carpeta 'resources' con yt-dlp.exe y ffmpeg.exe.")
        return

    os.environ["PATH"] += os.pathsep + carpeta_res

    exe_ytdlp = os.path.join(carpeta_res, 'yt-dlp.exe')
    exe_ffmpeg = os.path.join(carpeta_res, 'ffmpeg.exe')

    # 1. Intentar auto-actualización silenciosa (si falla, no interrumpe la descarga)
    try:
        auto_actualizar_binario(carpeta_res)
    except Exception as e:
        print(f"⚠️ Se omitió la auto-actualización: {e}")

    # 2. Ruta exacta e inconfundible a la carpeta Downloads
    try:
        carpeta_descargas = str(Path.home() / "Downloads")
    except Exception:
        carpeta_descargas = os.path.join(os.path.expanduser("~"), "Downloads")

    plantilla_salida = os.path.join(carpeta_descargas, '%(title)s.%(ext)s')

    print(f"📁 Ruta destino: {carpeta_descargas}")

    # 3. Construcción del comando apuntando explícitamente a ffmpeg.exe
    comando = [
        exe_ytdlp,
        '--ffmpeg-location', carpeta_res,
        '-o', plantilla_salida,
        '--no-playlist',
        '--playlist-items', '1',
        '--no-warnings'
    ]

    if opcion in ['1', 'audio']:
        print(f"🎧 Extrayendo MP3 usando binarios en: {carpeta_res}")
        comando.extend([
            '-x',
            '--audio-format', 'mp3',
            '--audio-quality', '192K'
        ])
    elif opcion in ['2', 'video']:
        fmt = elegir_calidad_video(calidad_predefinida)
        print(f"📺 Descargando MP4 usando binarios en: {carpeta_res}")
        comando.extend([
            '-f', fmt,
            '--merge-output-format', 'mp4'
        ])

    comando.append(url)

    # 4. Iniciar proceso
    try:
        print("🚀 Iniciando descarga con yt-dlp.exe...")
        
        # Modo de ejecución según la vía (Terminal interactiva vs Sidecar Tauri)
        if len(sys.argv) >= 3:
            # Vía Sidecar (Tauri): Captura salidas y reporta errores exactos
            proc = subprocess.run(
                comando,
                check=True,
                capture_output=True,
                text=True,
                encoding='utf-8',
                errors='replace'
            )
            if proc.stdout:
                print(proc.stdout)
        else:
            # Vía Terminal manual: Transmite directamente la barra de progreso
            subprocess.run(comando, check=True)

        print(f"\n✅ ¡Descarga completada con éxito!")
        print(f"📍 Ubicación: {carpeta_descargas}\n")

    except subprocess.CalledProcessError as e:
        print(f"\n❌ Error durante la ejecución de yt-dlp (Código {e.returncode}):")
        if getattr(e, 'stderr', None):
            print(f"Detalle stderr: {e.stderr}")
        if getattr(e, 'stdout', None):
            print(f"Detalle stdout: {e.stdout}")
    except Exception as e:
        print(f"\n❌ Ocurrió un error crítico: {e}")

if __name__ == "__main__":
    if len(sys.argv) >= 3:
        url_argumento = sys.argv[1].strip()
        formato_argumento = sys.argv[2].strip()
        calidad_argumento = sys.argv[3].strip() if len(sys.argv) >= 4 else None
        
        descargar_media(url_argumento, formato_argumento, calidad_argumento)
    else:
        while True:
            mostrar_menu()
            opcion = input("Selecciona una opción (1-3): ").strip()

            if opcion == '3':
                print("👋 Saliendo del descargador. ¡Hasta luego!")
                break

            if opcion in ['1', '2']:
                url = input("🔗 Pega el enlace del video de YouTube: ").strip()
                if not url:
                    print("❌ El enlace no puede estar vacío. Intenta de nuevo.\n")
                    continue
                
                descargar_media(url, opcion)
            else:
                print("❌ Opción no reconocida. Por favor, digita 1, 2 o 3.\n")