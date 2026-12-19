const { invoke } = window.__TAURI__.core;
const { getCurrentWindow } = window.__TAURI__.window;
const { listen } = window.__TAURI__.event;

const $ = (id) => document.getElementById(id);

// Paneles y controles
const panelMenu = $('panel-menu');
const panelProgreso = $('panel-progreso');
const grupoBotonesIniciales = $('grupo-botones-iniciales');
const contenedorCalidad = $('contenedor-calidad');
const inputUrl = $('input-url');
const selectCalidad = $('select-calidad');
const btnRegresar = $('btn-regresar');
const zorroExito = $('zorro-exito');

// Vista previa del video
const tarjeta = $('tarjeta-video');
const tarjetaMiniatura = $('tarjeta-miniatura');
const tarjetaTitulo = $('tarjeta-titulo');
const tarjetaMeta = $('tarjeta-meta');

// Barra de progreso
const barraTrack = $('barra-track');
const barraFill = $('barra-fill');
const porcentajeTexto = $('progreso-porcentaje');
const tituloProgreso = $('progreso-titulo');
const detallesTexto = $('progreso-detalles');

let estaDescargando = false;
let tituloVideo = '';

const esEnlaceYoutube = (url) =>
  /^(https?:\/\/)?(www\.|m\.|music\.)?(youtube\.com|youtu\.be)\/.+$/.test(url);

// --- AVISOS FLOTANTES ---
function mostrarAviso(mensaje, esError = false) {
  $('aviso')?.remove();
  const aviso = document.createElement('div');
  aviso.id = 'aviso';
  aviso.className = esError ? 'aviso aviso-error' : 'aviso';
  aviso.setAttribute('role', 'status');
  aviso.textContent = mensaje;
  document.querySelector('.container').appendChild(aviso);
  setTimeout(() => {
    aviso.classList.add('saliendo');
    setTimeout(() => aviso.remove(), 500);
  }, 4000);
}

/** Devuelve el enlace si es válido; si no, avisa y devuelve null. */
function enlaceValido() {
  const url = inputUrl.value.trim();
  if (!url) {
    mostrarAviso('Pega primero el enlace de un video.', true);
    return null;
  }
  if (!esEnlaceYoutube(url)) {
    mostrarAviso('Ese enlace no es de YouTube. Revisa que esté completo.', true);
    return null;
  }
  return url;
}

// --- VISTA PREVIA: título, miniatura, canal y duración ---
let consultaActual = 0;
let esperaConsulta;

function mostrarTarjeta(estado, titulo, meta = '', miniatura = '') {
  tarjeta.classList.remove('oculto', 'cargando', 'error');
  if (estado) tarjeta.classList.add(estado);
  tarjetaTitulo.textContent = titulo;
  tarjetaMeta.textContent = meta;
  tarjetaMiniatura.classList.toggle('oculto', !miniatura);
  if (miniatura) tarjetaMiniatura.src = miniatura;
}

async function buscarInfo() {
  const url = inputUrl.value.trim();
  tituloVideo = '';
  if (!esEnlaceYoutube(url)) {
    tarjeta.classList.add('oculto');
    return;
  }
  const consulta = ++consultaActual;
  mostrarTarjeta('cargando', 'Buscando el video…');
  try {
    const info = await invoke('obtener_info', { url });
    if (consulta !== consultaActual) return; // el enlace cambió mientras buscábamos
    tituloVideo = info.title || '';
    const duracion = info.duration_string ? ` (${info.duration_string})` : '';
    mostrarTarjeta(null, tituloVideo || 'Video sin título', `${info.uploader || ''}${duracion}`, info.thumbnail);
  } catch (error) {
    if (consulta !== consultaActual) return;
    mostrarTarjeta('error', 'No se encontró el video', String(error));
  }
}

inputUrl.addEventListener('input', () => {
  clearTimeout(esperaConsulta);
  esperaConsulta = setTimeout(buscarInfo, 500);
});

$('btn-pegar').addEventListener('click', async () => {
  try {
    inputUrl.value = (await navigator.clipboard.readText()).trim();
    buscarInfo();
  } catch {
    inputUrl.focus();
    mostrarAviso('No se pudo leer el portapapeles. Pega con Ctrl+V.', true);
  }
});

// --- DESCARGA ---
async function descargar(tipoFormato) {
  const url = enlaceValido();
  if (!url) return;

  estaDescargando = true;
  panelMenu.classList.add('oculto');
  panelProgreso.classList.remove('oculto');
  btnRegresar.classList.add('oculto');

  const queDescarga = tipoFormato === 'audio' ? 'audio' : 'video';
  barraTrack.classList.remove('error-state');
  barraFill.classList.remove('error-state', 'exito');
  zorroExito.classList.add('oculto');
  barraFill.style.width = '0%';
  porcentajeTexto.textContent = '0%';
  porcentajeTexto.style.color = 'var(--cyber-blue)';
  tituloProgreso.textContent = 'Preparando descarga…';
  detallesTexto.textContent = tituloVideo || 'No cierres la app mientras descarga.';

  // Progreso real que manda Rust. Un video baja en 2 partes (imagen y sonido):
  // cuando el porcentaje vuelve a empezar, contamos una parte nueva.
  let parte = 1;
  let ultimoPorcentaje = 0;
  const dejarDeEscuchar = await listen('progreso', ({ payload }) => {
    if (payload.fase === 'convirtiendo') {
      barraFill.style.width = '100%';
      porcentajeTexto.textContent = '100%';
      tituloProgreso.textContent = tipoFormato === 'audio' ? 'Convirtiendo a MP3…' : 'Uniendo imagen y sonido…';
      detallesTexto.textContent = 'Esto puede tardar un momento.';
      return;
    }
    if (payload.porcentaje < ultimoPorcentaje - 5) parte++;
    ultimoPorcentaje = payload.porcentaje;

    const p = Math.floor(payload.porcentaje);
    barraFill.style.width = `${p}%`;
    porcentajeTexto.textContent = `${p}%`;
    tituloProgreso.textContent = parte > 1 ? `Descargando ${queDescarga} (parte ${parte})` : `Descargando ${queDescarga}`;
  });

  try {
    const carpeta = await invoke('ejecutar_descarga', {
      url,
      formato: tipoFormato,
      calidad: selectCalidad.value,
    });

    barraFill.style.width = '100%';
    barraFill.classList.add('exito');
    zorroExito.classList.remove('oculto');
    porcentajeTexto.textContent = '100%';
    porcentajeTexto.style.color = 'var(--neon-green)';
    tituloProgreso.textContent = '¡Listo!';
    detallesTexto.textContent = `Guardado en ${carpeta}`;
    mostrarAviso('Descarga lista.');
  } catch (error) {
    barraTrack.classList.add('error-state');
    barraFill.classList.add('error-state');
    porcentajeTexto.textContent = 'Error';
    porcentajeTexto.style.color = 'var(--neon-red)';
    tituloProgreso.textContent = 'No se pudo descargar';
    detallesTexto.textContent = String(error);
    mostrarAviso('La descarga falló.', true);
  } finally {
    dejarDeEscuchar();
    estaDescargando = false;
    btnRegresar.classList.remove('oculto');
  }
}

// --- BOTONES ---
$('btn-audio').addEventListener('click', () => descargar('audio'));

$('btn-video').addEventListener('click', () => {
  if (!enlaceValido()) return;
  grupoBotonesIniciales.classList.add('oculto');
  contenedorCalidad.classList.remove('oculto');
});

$('btn-confirmar-video').addEventListener('click', () => descargar('video'));

$('btn-cancelar-calidad').addEventListener('click', () => {
  contenedorCalidad.classList.add('oculto');
  grupoBotonesIniciales.classList.remove('oculto');
});

btnRegresar.addEventListener('click', () => {
  inputUrl.value = '';
  tituloVideo = '';
  tarjeta.classList.add('oculto');
  panelProgreso.classList.add('oculto');
  zorroExito.classList.add('oculto');
  contenedorCalidad.classList.add('oculto');
  grupoBotonesIniciales.classList.remove('oculto');
  panelMenu.classList.remove('oculto');
  inputUrl.focus();
});

$('btn-salir').addEventListener('click', async () => {
  if (estaDescargando) {
    mostrarAviso('Espera a que termine la descarga para cerrar la app.', true);
    return;
  }
  await getCurrentWindow().close();
});
