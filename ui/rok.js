const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (id) => document.getElementById(id);
const inputUrl = $('input-url');
const tanque = $('tanque');

// De menor a mayor calidad, como las manda Rust
const NOMBRES = { 3: 'Liviano', 2: 'HD', 1: 'Máxima' };
const BYTES_MP3_POR_SEGUNDO = 192000 / 8;

let video = null;         // datos del video encontrado
let ultimoArchivo = null; // ruta del último archivo descargado
let reintentar = null;    // qué repite el botón "Intentar de nuevo"

const estado = (nombre) => {
  document.body.dataset.estado = nombre;
  const ocupado = nombre === 'bajando';
  inputUrl.disabled = ocupado;
  $('btn-pegar').disabled = ocupado;
};

const esEnlaceYoutube = (url) =>
  /^(https?:\/\/)?(www\.|m\.|music\.)?(youtube\.com|youtu\.be)\/.+$/.test(url);

function peso(bytes) {
  if (!bytes) return '';
  const mb = bytes / 1024 ** 2;
  if (mb >= 1024) return `${(mb / 1024).toFixed(1)} GB`;
  return mb >= 10 ? `${Math.round(mb)} MB` : `${mb.toFixed(1)} MB`;
}

const nombreDe = (ruta) => ruta.split('\\').pop();
const unir = (...partes) => partes.filter(Boolean).join(', ');

function mostrarAviso(mensaje) {
  $('aviso')?.remove();
  const aviso = document.createElement('div');
  aviso.id = 'aviso';
  aviso.className = 'aviso';
  aviso.setAttribute('role', 'status');
  aviso.textContent = mensaje;
  document.body.appendChild(aviso);
  setTimeout(() => {
    aviso.classList.add('saliendo');
    setTimeout(() => aviso.remove(), 500);
  }, 4000);
}

function mostrarError(titulo, detalle, accion = null) {
  $('error-titulo').textContent = titulo;
  $('error-detalle').textContent = detalle;
  $('btn-reintentar').hidden = !accion;
  reintentar = accion;
  estado('error');
}

// --- ÚLTIMAS DESCARGAS ---
function cuando(segundos) {
  const dia = (fecha) => new Date(fecha).setHours(0, 0, 0, 0);
  const dias = Math.round((dia(Date.now()) - dia(segundos * 1000)) / 86400000);
  if (dias <= 0) return 'hoy';
  if (dias === 1) return 'ayer';
  return new Date(segundos * 1000).toLocaleDateString('es', { day: 'numeric', month: 'short' });
}

function filaReciente({ id, archivo, formato, calidad, bytes, fecha }) {
  const tipo = formato === 'audio' ? 'Música MP3' : `Video ${{ 3: '480p', 2: '720p' }[calidad] ?? 'en máxima calidad'}`;
  const fila = document.createElement('button');
  fila.type = 'button';
  fila.className = 'reciente';
  fila.title = 'Ver en la carpeta';
  const imagen = document.createElement('img');
  imagen.alt = '';
  imagen.src = `https://i.ytimg.com/vi/${encodeURIComponent(id)}/mqdefault.jpg`;
  imagen.onerror = () => imagen.removeAttribute('src');
  const texto = document.createElement('span');
  const titulo = document.createElement('b');
  titulo.textContent = nombreDe(archivo).replace(/\.[^.]+$/, '');
  const detalle = document.createElement('span');
  detalle.className = 'suave';
  detalle.textContent = unir(tipo, peso(bytes));
  texto.append(titulo, detalle);
  const dia = document.createElement('span');
  dia.className = 'suave';
  dia.textContent = cuando(fecha);
  fila.append(imagen, texto, dia);
  fila.addEventListener('click', () => abrirDescargas(archivo));
  return fila;
}

async function cargarRecientes() {
  const lista = await invoke('ultimas_descargas').catch(() => []);
  $('recientes-titulo').textContent = lista.length ? 'Últimas descargas' : 'Aquí verás lo que vayas descargando';
  $('recientes').replaceChildren(...lista.map(filaReciente));
}

// --- BUSCAR EL VIDEO ---
let consultaActual = 0;
let esperaConsulta;

async function buscarInfo() {
  clearTimeout(esperaConsulta);
  const consulta = ++consultaActual;
  const url = inputUrl.value.trim();
  video = null;
  if (!url) {
    estado('inicio');
    return;
  }
  if (!esEnlaceYoutube(url)) {
    mostrarError('Ese enlace no es de YouTube', 'Copia el enlace completo del video y pégalo arriba.');
    return;
  }
  estado('buscando');
  try {
    const info = await invoke('obtener_info', { url });
    if (consulta !== consultaActual) return; // el enlace cambió mientras buscábamos
    video = { ...info, url };
    mostrarVideo();
  } catch (error) {
    if (consulta !== consultaActual) return;
    mostrarError('No se encontró el video', String(error), buscarInfo);
  }
}

/** Música y las calidades que de verdad existen: si 720p y la máxima son iguales, sale una sola. */
function opcionesDe({ duration, opciones }) {
  const musica = { formato: 'audio', calidad: '', nombre: 'Música', detalle: 'MP3', bytes: duration * BYTES_MP3_POR_SEGUNDO };
  if (!opciones.length) {
    return [musica, ...['3', '2', '1'].map((calidad) => ({ formato: 'video', calidad, nombre: NOMBRES[calidad], detalle: 'MP4' }))];
  }
  const distintas = opciones.filter((o, i) => i === 0 || o.alto !== opciones[i - 1].alto);
  return [musica, ...distintas.map(({ calidad, alto, bytes }) => ({
    formato: 'video',
    calidad,
    nombre: distintas.length === 1 ? 'Video' : NOMBRES[calidad],
    detalle: alto >= 2160 ? '4K' : alto ? `${alto}p` : 'MP4',
    bytes,
  }))];
}

function mostrarVideo() {
  $('video-miniatura').src = video.thumbnail || '';
  $('video-titulo').textContent = video.title || 'Video sin título';
  $('video-meta').textContent = unir(video.uploader, video.duration_string);

  video.lista = opcionesDe(video);
  const hd = video.lista.findIndex((o) => o.calidad === '2');
  const elegida = hd > 0 ? hd : video.lista.length - 1;
  $('opciones').replaceChildren(...video.lista.map((opcion, i) => {
    const etiqueta = document.createElement('label');
    etiqueta.className = 'opcion';
    const radio = document.createElement('input');
    radio.type = 'radio';
    radio.name = 'opcion';
    radio.value = i;
    radio.checked = i === elegida;
    radio.addEventListener('change', () => elegir(opcion));
    const nombre = document.createElement('b');
    nombre.textContent = opcion.nombre;
    const detalle = document.createElement('span');
    detalle.className = 'suave';
    detalle.textContent = unir(opcion.detalle, peso(opcion.bytes));
    etiqueta.append(radio, nombre, detalle);
    return etiqueta;
  }));
  elegir(video.lista[elegida]);
  estado('video');
}

function elegir(opcion) {
  video.opcion = opcion;
  $('btn-bajar').textContent = opcion.formato === 'audio' ? 'Descargar música' : 'Descargar video';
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
    mostrarAviso('No se pudo leer el portapapeles. Pega con Ctrl+V.');
  }
});

// --- DESCARGA ---
function llenar(porcentaje) {
  const p = Math.floor(porcentaje);
  tanque.style.setProperty('--nivel', `${p}%`);
  tanque.classList.toggle('vacio', p === 0);
  tanque.setAttribute('aria-valuenow', p);
  $('bajando-porcentaje').textContent = `${p} %`;
}

function faltan(segundos) {
  if (segundos < 60) return 'falta menos de un minuto';
  const minutos = Math.round(segundos / 60);
  return minutos === 1 ? 'falta cerca de 1 minuto' : `faltan unos ${minutos} minutos`;
}

async function descargar() {
  const { url, opcion } = video;
  const esMusica = opcion.formato === 'audio';
  $('bajando-titulo').textContent = 'Preparando la descarga…';
  $('bajando-nombre').textContent = video.title || '';
  $('bajando-detalle').textContent = '';
  llenar(0);
  estado('bajando');

  let inicio = 0;
  const dejarDeEscuchar = await listen('progreso', ({ payload: { fase, porcentaje } }) => {
    // El 100 % se reserva para cuando el archivo ya está en Descargas
    llenar(Math.min(porcentaje, 99));
    if (fase === 'convirtiendo') {
      $('bajando-titulo').textContent = esMusica ? 'Convirtiendo a MP3…' : 'Uniendo imagen y sonido…';
      $('bajando-detalle').textContent = 'Esto puede tardar un momento.';
    } else if (fase === 'reintentando') {
      inicio = 0;
      $('bajando-titulo').textContent = 'Reintentando de otra forma…';
      $('bajando-detalle').textContent = 'El primer intento falló. Esto tarda unos segundos más.';
    } else {
      inicio ||= Date.now();
      $('bajando-titulo').textContent = esMusica ? 'Descargando música' : 'Descargando video';
      const segundos = (Date.now() - inicio) / 1000;
      const total = !esMusica && peso(opcion.bytes);
      $('bajando-detalle').textContent = unir(
        total && `${peso(opcion.bytes * porcentaje / 100) || '0 MB'} de ${total}`,
        segundos > 3 && porcentaje > 2 && faltan(segundos * (100 - porcentaje) / porcentaje),
      );
    }
  });

  try {
    const resultado = await invoke('ejecutar_descarga', { url, formato: opcion.formato, calidad: opcion.calidad });
    ultimoArchivo = resultado.archivo;
    if (!resultado.ya_descargado) {
      $('bajando-titulo').textContent = '¡Listo!';
      $('bajando-detalle').textContent = '';
      llenar(100);
      await new Promise((r) => setTimeout(r, 1000)); // deja ver el tubo lleno antes de que salga el zorro
    }
    await cargarRecientes();
    $('listo-miniatura').src = video.thumbnail || '';
    $('listo-nombre').textContent = nombreDe(resultado.archivo);
    $('listo-detalle').textContent = resultado.ya_descargado
      ? 'Ya lo tenías descargado. Está en tu carpeta Descargas.'
      : 'Está en tu carpeta Descargas.';
    estado('listo');
  } catch (error) {
    mostrarError('No se pudo descargar', String(error), descargar);
  } finally {
    dejarDeEscuchar();
  }
}

$('btn-bajar').addEventListener('click', descargar);
$('btn-reintentar').addEventListener('click', () => reintentar());

$('btn-otro').addEventListener('click', () => {
  inputUrl.value = '';
  buscarInfo();
  inputUrl.focus();
});

// --- CARPETA DE DESCARGAS ---
async function abrirDescargas(archivo) {
  try {
    await invoke('abrir_descargas', { archivo });
  } catch (error) {
    mostrarAviso(String(error));
  }
}

$('btn-descargas').addEventListener('click', () => abrirDescargas(null));
$('btn-ver-archivo').addEventListener('click', () => abrirDescargas(ultimoArchivo));

// Rust no deja cerrar la ventana durante una descarga y avisa aquí
listen('cierre-bloqueado', () => mostrarAviso('Espera a que termine la descarga para cerrar la app.'));

// --- QUE SE SIENTA COMO APP Y NO COMO PÁGINA WEB ---
// Sin menú del navegador, salvo donde se escribe (ahí sirve para pegar)
document.addEventListener('contextmenu', (e) => {
  if (e.target !== inputUrl) e.preventDefault();
});
// Sin recargar, imprimir, guardar ni volver atrás con el teclado
document.addEventListener('keydown', (e) => {
  const tecla = e.key.toLowerCase();
  if (tecla === 'f5' || (e.ctrlKey && ['r', 'p', 's'].includes(tecla)) || (e.altKey && tecla.startsWith('arrow'))) {
    e.preventDefault();
  }
});

cargarRecientes();
