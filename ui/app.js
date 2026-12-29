'use strict';
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const PASOS = ['Conectar', 'Compatibilidad', 'Revisión', 'Descarga', 'Desbloqueo', 'Instalación'];
const APARTE = -1; // pantallas que no son parte de los seis pasos
const ESCENARIOS = [
  ['normal', 'Todo sale bien'],
  ['con_particiones', 'Modelo con pasos extra de arranque'],
  ['bateria_baja', 'Batería baja'],
  ['android_equivocado', 'Versión de Android equivocada'],
  ['descarga_danada', 'La descarga llega dañada'],
  ['desbloqueo_rechazado', 'El celular rechaza el desbloqueo'],
  ['samsung', 'Un Samsung: solo se puede aligerar'],
  ['sin_sistema', 'Modelo sin sistema disponible'],
];

const $ = (id) => document.getElementById(id);
const zona = $('paso');
let simulado = false;
let compat = null;
let sistema = null; // el que se eligió para instalar
let vista = 0; // cambia con cada pantalla: descarta respuestas de pantallas anteriores
let alAvanzar = null;
let alTocar = null;
let term = null; // terminal animado de la pantalla del celular
let progresoActual = null;

/** Crea elementos sin interpretar HTML: los textos pueden venir del celular o de internet. */
function h(tipo, props = {}, ...hijos) {
  const e = document.createElement(tipo);
  for (const [k, v] of Object.entries(props)) {
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'class') e.className = v;
    else if (k in e) e[k] = v;
    else e.setAttribute(k, v);
  }
  e.append(...hijos.flat().filter((x) => x !== null && x !== undefined));
  return e;
}
const boton = (texto, onclick, clase = '') => h('button', { class: clase, onclick }, texto);
const enlace = (texto, cual) => boton(texto, () => invoke('abrir_enlace', { cual }).catch(fallo), 'enlace');
const aviso = (tipo, ...c) => h('div', { class: `aviso ${tipo}`, role: tipo === 'mal' ? 'alert' : 'note' }, ...c);
const pasos = (...t) => h('ol', { class: 'pasos' }, t.map((x) => h('li', {}, x)));
const gb = (b) => (b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : `${Math.round(b / 1e6)} MB`);

function mostrar(paso, ...contenido) {
  vista++;
  alAvanzar = null;
  alTocar = null;
  term?.detener();
  term = null;
  progresoActual = null;
  zona.replaceChildren(...contenido.filter(Boolean));
  zona.parentElement.scrollTop = 0;
  $('riel').replaceChildren(...PASOS.map((n, i) => {
    const li = h('li', { class: i + 1 < paso ? 'hecho' : '' }, h('b', {}, i + 1 < paso ? '✓' : String(i + 1)), n);
    if (i + 1 === paso) li.setAttribute('aria-current', 'step');
    return li;
  }));
  $('riel').hidden = paso === APARTE;
  $('reiniciar').hidden = paso === 0;
  return vista;
}

function fallo(e) {
  term?.detener();
  term = null;
  zona.querySelector('.aviso.mal.error')?.remove();
  const a = aviso('mal error', String(e));
  zona.append(a);
  a.scrollIntoView({ block: 'nearest' });
}

/** Ejecuta una acción con los botones apagados y muestra el error si lo hay. */
async function hacer(accion) {
  const v = vista;
  zona.querySelector('.aviso.mal.error')?.remove();
  const activos = [...zona.querySelectorAll('button, input, select')].filter((b) => !b.disabled && !b.dataset.siempre);
  activos.forEach((b) => { b.disabled = true; });
  $('reiniciar').disabled = true;
  try {
    return await accion();
  } catch (e) {
    if (v === vista) fallo(e);
    return undefined;
  } finally {
    $('reiniciar').disabled = false;
    if (v === vista) activos.forEach((b) => { b.disabled = false; });
  }
}

function barra() {
  const p = h('progress', { max: 100, value: 0, 'aria-label': 'Progreso' });
  const texto = h('span', {}, 'Empezando');
  const cifra = h('span');
  const caja = h('div', { class: 'avance', hidden: true }, h('div', {}, texto, cifra), p);
  return caja;
}

/** Convierte la pantalla del celular en un terminal animado durante las operaciones largas. */
function trabajando(encabezado) {
  const pant = $('pantalla');
  pant.classList.add('terminal');
  $('celular').disabled = true;
  const hx = (n) => Array.from({ length: n }, () => ('0' + ((Math.random() * 256) | 0).toString(16)).slice(-2)).join(' ');
  const quieto = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const hist = quieto ? ['  trabajando…'] : ['  init renueva'];
  const render = () => {
    const p = progresoActual;
    const partes = [h('div', { class: 'term-cab' }, '> ' + (p?.texto || encabezado))];
    hist.forEach((l) => partes.push(h('div', {}, l)));
    if (p && p.total) {
      const n = Math.max(0, Math.min(10, Math.round((p.hecho / p.total) * 10)));
      partes.push(h('div', { class: 'term-barra' }, '█'.repeat(n) + '░'.repeat(10 - n) + ' ' + Math.round((p.hecho / p.total) * 100) + '%'));
    }
    partes.push(h('span', { class: 'term-cursor' }, '█'));
    pant.replaceChildren(...partes);
  };
  const toks = ['sync', 'map', 'calc', 'link', 'pack', 'scan', 'emit', 'seed', 'hash', 'read'];
  const id = quieto ? 0 : setInterval(() => {
    hist.push(`  ${toks[(Math.random() * toks.length) | 0]} ${hx(1)}  ${hx(3)}  ${Math.random() < 0.8 ? 'ok' : '··'}`);
    if (hist.length > 8) hist.shift();
    render();
  }, 150);
  render();
  term = { detener() { if (id) clearInterval(id); pant.classList.remove('terminal'); } };
}

/** Dibuja en el costado lo que la persona debería ver en su celular. */
function celular(lineas, nota = '', tocable = false) {
  $('pantalla').replaceChildren(...lineas.map((l) => (l.startsWith('>') ? h('div', {}, h('mark', {}, l.slice(1))) : h('div', {}, l || ' '))));
  $('celular').disabled = !(simulado && tocable);
  $('celular').setAttribute('aria-label', simulado && tocable ? 'Tocar el celular simulado' : 'Dibujo de la pantalla del celular');
  $('nota').textContent = simulado && tocable ? 'Haz clic en el celular para simular que lo tocas.' : nota;
}
$('celular').addEventListener('click', async () => {
  const t = await invoke('tocar').catch(fallo);
  if (t) { $('nota').textContent = t; $('celular').disabled = true; }
  if (t && alTocar) alTocar();
});
$('reiniciar').addEventListener('click', inicio);
listen('progreso', (e) => { progresoActual = e.payload; alAvanzar?.(e.payload); });

// --- Inicio ---------------------------------------------------------------------------

function inicio() {
  simulado = false;
  compat = null;
  sistema = null;
  $('titulo-celular').textContent = 'Tu celular';
  const sel = h('select', { 'aria-label': 'Situación que se simula' }, ESCENARIOS.map(([v, t]) => h('option', { value: v }, t)));
  mostrar(0,
    h('h1', {}, 'Dale un sistema nuevo a tu celular viejo'),
    h('p', {}, 'Renueva te guía paso a paso para instalar un Android actualizado y sin aplicaciones de relleno, como LineageOS, u otro sistema que elijas.'),
    aviso('ojo', 'El proceso borra todo el celular y, si algo falla, puede dejarlo inservible. Usa uno que puedas arriesgar.'),
    h('div', { class: 'fila' }, boton('Preparar mi celular', () => hacer(async () => {
      if (await invoke('iniciar', { simulacion: null })) conectar(); else herramientas();
    }), 'principal')),
    h('p', { class: 'suave' }, '¿Aún no lo tienes a la mano? Mira si tu celular sirve buscándolo por su nombre o su número de modelo, sin conectarlo.'),
    h('div', { class: 'fila' }, boton('Buscar mi celular por su nombre', () => hacer(async () => {
      await invoke('iniciar', { simulacion: null });
      buscarModelo(inicio);
    }))),
    h('h2', {}, '¿Solo quieres saber cómo está?'),
    h('p', { class: 'suave' }, 'Mira la batería, el espacio, la seguridad y si hay aplicaciones con permisos peligrosos. Sirve para cualquier Android, y no borra ni cambia nada.'),
    h('div', { class: 'fila' }, boton('Revisar mi celular', () => hacer(async () => {
      if (await invoke('iniciar', { simulacion: null })) conectar('Cuando aparezca tu celular, elige «Revisar cómo está».'); else herramientas();
    }))),
    h('h2', {}, '¿Quieres practicar primero?'),
    h('p', { class: 'suave' }, 'La simulación recorre los mismos pasos con un celular de mentira. No hace falta conectar nada.'),
    h('div', { class: 'fila' }, sel, boton('Empezar simulación', () => hacer(async () => {
      await invoke('iniciar', { simulacion: sel.value });
      simulado = true;
      $('titulo-celular').textContent = 'Celular simulado';
      conectar();
    }))));
  celular(['', '', '  Hola.', '', '  Todavía', '  sirvo.'], 'Aquí verás lo que debería aparecer en tu celular.');
}

function herramientas() {
  const b = barra();
  mostrar(1,
    h('h1', {}, 'Faltan las herramientas de Google'),
    h('p', {}, 'Para hablar con el celular se usan adb y fastboot, los programas oficiales de Android. Se descargan de dl.google.com (unos 8 MB) y quedan dentro de Renueva.'),
    h('p', {}, 'Al descargarlas aceptas la licencia del SDK de Android.'),
    enlace('Leer la licencia', 'licencia'),
    h('div', { class: 'fila' }, boton('Aceptar y descargar', () => hacer(async () => {
      await invoke('instalar_herramientas');
      if (await invoke('iniciar', { simulacion: null })) conectar();
      else fallo('Las herramientas se descargaron, pero no aparecen completas.');
    }), 'principal')), b);
  alAvanzar = alAvanzarDe(b);
}

// --- 1. Conectar ----------------------------------------------------------------------

function conectar(mensaje) {
  const res = h('div');
  mostrar(1,
    h('h1', {}, 'Conecta tu celular'),
    mensaje ? aviso('', mensaje) : null,
    pasos(
      'En el celular abre Ajustes → Acerca del teléfono y toca siete veces «Número de compilación».',
      'Vuelve a Ajustes, entra en Opciones de desarrollador y activa «Depuración USB».',
      'Conéctalo al computador con un cable que transmita datos.'),
    h('div', { class: 'fila' }, boton('Buscar celular', () => hacer(buscar), 'principal'), boton('No lo reconoce', controladores)),
    h('p', { class: 'suave' }, '¿No puedes conectarlo ahora? Búscalo por su nombre para saber si sirve.'),
    h('div', { class: 'fila' }, boton('Buscarlo por su nombre', () => buscarModelo(conectar))),
    res);
  celular(['Opciones de', 'desarrollador', '', 'Depuración USB', '>ACTIVADA'], 'Así debe quedar la opción.');

  async function buscar() {
    const d = await invoke('detectar');
    const texto = {
      ninguno: 'No se encontró ningún celular. Revisa el cable y que la depuración USB esté activada.',
      varios: 'Hay más de un celular conectado. Deja solo el que quieres preparar.',
      no_autorizado: 'El celular está conectado. Mira su pantalla y acepta «¿Permitir depuración USB?».',
      sin_respuesta: 'El celular está conectado pero no responde. Desconéctalo y vuelve a conectarlo.',
      modo_especial: 'El celular está en un modo especial y no se puede saber su modelo. Reinícialo con normalidad.',
    }[d.situacion];
    if (d.situacion === 'no_autorizado') {
      celular(['¿Permitir', 'depuración USB?', '', 'Cancelar', '>PERMITIR'], 'Tócalo en tu celular y vuelve a buscar.', true);
      alTocar = () => hacer(buscar);
    }
    if (texto) { res.replaceChildren(aviso('ojo', texto)); return; }
    if (d.reanudar) { await continuar(); return; }
    const x = d.dispositivo;
    res.replaceChildren(h('div', { class: 'aviso' }, h('dl', {},
      h('dt', {}, 'Celular'), h('dd', {}, `${x.marca} ${x.modelo}`),
      h('dt', {}, 'Código'), h('dd', {}, x.codigo),
      h('dt', {}, 'Android'), h('dd', {}, x.android || 'no lo informa'),
      h('dt', {}, 'Batería'), h('dd', {}, x.bateria === null ? 'no la informa' : `${x.bateria} %`))),
    h('div', { class: 'fila' }, boton('Buscarle un sistema nuevo', compatibilidad, 'principal'), boton('Solo aligerarlo', aligerado), boton('Revisar cómo está', salud), boton('Llevar Renueva al celular', llevar)));
    res.style.display = 'grid';
    res.style.gap = '16px';
    celular(['', '  Conectado', '', `  ${x.modelo}`]);
  }
}

// --- Ayuda con los controladores USB -------------------------------------------------

function controladores() {
  const estado = h('div', {}, aviso('', 'Comprobando la conexión…'));
  mostrar(APARTE,
    h('h1', {}, 'Si Windows no reconoce tu celular'),
    estado,
    h('h2', {}, 'Con el celular encendido (modo normal)'),
    pasos(
      'Usa un cable que transmita datos: muchos cables solo cargan.',
      'En el celular, activa «Depuración USB» en Opciones de desarrollador.',
      'Si aún no aparece, instala los controladores de Google y, en el Administrador de dispositivos, actualiza el controlador del celular apuntando a esa carpeta.'),
    h('div', { class: 'fila' },
      enlace('Descargar los controladores de Google', 'controladores'),
      boton('Abrir el Administrador de dispositivos', () => invoke('abrir_administrador').catch(fallo))),
    h('h2', {}, 'En modo fastboot (desbloqueo e instalación)'),
    h('p', {}, 'En fastboot, Windows necesita el controlador «Android Bootloader Interface». Si el celular no aparece, instálalo tú con Zadig.'),
    aviso('ojo', 'Con Zadig, elige exactamente tu celular en fastboot y su controlador USB; cambiar el de otro dispositivo puede dejarlo sin funcionar.'),
    h('div', { class: 'fila' }, enlace('Abrir Zadig (controlador de fastboot)', 'zadig')),
    h('div', { class: 'fila' }, boton('Comprobar de nuevo', controladores, 'principal'), boton('Volver', () => conectar())));
  celular(['', '  Conecta tu', '  celular por USB.'], '');
  hacer(async () => {
    let d;
    try { d = await invoke('diagnostico_usb'); } catch (e) {
      estado.replaceChildren(aviso('ojo', 'No se pudo comprobar la conexión ahora mismo.'));
      throw e;
    }
    const m = {
      reconocido: ['', '✓ Tu celular está conectado y reconocido. Vuelve y búscalo.'],
      no_autorizado: ['ojo', 'Está conectado, pero falta aceptar «¿Permitir depuración USB?» en la pantalla del celular.'],
      sin_controlador: ['mal', d.en_fastboot
        ? 'Windows ve tu celular en modo fastboot, pero sin el controlador adecuado: instálalo con Zadig (más abajo).'
        : 'Windows ve tu celular, pero sin el controlador adecuado: instala los controladores de Google (arriba).'],
      ninguno: ['ojo', 'No veo ningún celular. Revisa el cable, que esté desbloqueado y la depuración USB activada.'],
    };
    const [clase, texto] = m[d.situacion] || ['ojo', 'No se pudo interpretar el estado.'];
    estado.replaceChildren(aviso(clase, texto));
  });
}

// --- Buscar el celular por su nombre, sin conectarlo --------------------------------

function buscarModelo(volver = inicio) {
  const inp = h('input', {
    type: 'text', autocomplete: 'off', spellcheck: false,
    placeholder: 'Ej.: Pixel 3a, SM-A205U, sargo', 'aria-label': 'Nombre o modelo del celular',
    onkeydown: (e) => { if (e.key === 'Enter') { e.preventDefault(); buscar(); } },
  });
  const res = h('div');
  const buscar = () => hacer(async () => {
    const q = inp.value.trim();
    if (q.length < 2) { res.replaceChildren(aviso('ojo', 'Escribe al menos el nombre o el número de modelo de tu celular.')); return; }
    res.replaceChildren(aviso('', 'Buscando en la lista de LineageOS…'));
    const lista = await invoke('buscar_modelo', { consulta: q });
    if (!lista.length) {
      res.replaceChildren(aviso('ojo', 'No encontré ningún celular así. Prueba con el nombre comercial (por ejemplo «Pixel 3a») o el número de modelo, que suele estar en Ajustes → Acerca del teléfono o detrás de la tapa.'));
      return;
    }
    res.replaceChildren(
      h('p', { class: 'suave' }, lista.length >= 25 ? 'Estos son los primeros resultados. Si no ves el tuyo, escribe algo más preciso.' : `${lista.length} resultado${lista.length > 1 ? 's' : ''}:`),
      h('ul', { class: 'lista' }, lista.map((m) => h('li', {}, h('div', { class: 'otro' },
        h('span', {}, h('strong', {}, `${m.marca} ${m.nombre}`.trim() || m.codigo),
          m.modelos.length ? h('span', { class: 'suave' }, m.modelos.slice(0, 5).join(', ')) : null,
          h('small', {}, 'código ' + m.codigo)),
        boton('Ver si sirve', () => consultaModelo(m)))))));
  });
  mostrar(APARTE,
    h('h1', {}, 'Busca tu celular por su nombre'),
    h('p', {}, 'Escribe el nombre comercial, el número de modelo o el nombre en clave. Te digo si Renueva puede instalarle un sistema nuevo y qué proyectos existen para él, sin necesidad de conectarlo.'),
    h('div', { class: 'fila' }, inp, boton('Buscar', buscar, 'principal')),
    res,
    h('div', { class: 'fila' }, boton('Volver', () => volver())));
  celular(['', '  Buscador', '', '  Escribe el', '  modelo.']);
  inp.focus();
}

function consultaModelo(m) {
  const nombreDe = (x) => `${x.marca} ${x.nombre}`.trim() || x.codigo;
  const v = mostrar(APARTE, h('h1', {}, `Mirando ${nombreDe(m)}`), h('p', { class: 'suave' }, 'Consultando LineageOS y otros proyectos. Puede tardar un minuto.'));
  celular(['', '  Consultando…']);
  hacer(async () => {
    let c;
    try { c = await invoke('consultar_modelo', { codigo: m.codigo }); } catch (e) {
      if (v === vista) zona.append(h('div', { class: 'fila' }, boton('Intentar de nuevo', () => consultaModelo(m), 'principal'), boton('Volver', () => buscarModelo())));
      throw e;
    }
    if (v !== vista) return;
    const nombre = nombreDe(c.modelo);
    const directas = c.sistemas.opciones.filter((o) => o.nivel === 'automatico');
    const otras = c.sistemas.opciones.filter((o) => o.nivel !== 'automatico');
    const tamano = (o) => (o.version ? `descarga de ${gb([o.version.sistema, o.version.recovery, ...o.version.previas].reduce((t, a) => t + a.bytes, o.version.vaciar_super?.bytes ?? 0))}` : null);
    const detalles = (o) => [datosDe(o), tamano(o)].filter(Boolean).join(' · ');
    const listaOtras = [
      otras.length ? h('h2', {}, directas.length ? 'Otros sistemas para este modelo' : 'Sistemas que existen para este modelo') : null,
      otras.length ? h('p', { class: 'suave' }, 'Se instalan con la guía de cada proyecto, fuera de Renueva. Léela completa antes de empezar.') : null,
      otras.length ? h('ul', { class: 'lista' }, otras.map((o) => h('li', {}, h('div', { class: 'otro' },
        h('span', {}, h('strong', {}, o.nombre), h('span', { class: 'suave' }, o.detalle), datosDe(o) ? h('small', {}, datosDe(o)) : null),
        enlace('Ver guía', `sistema-${o.id}`))))) : null,
      c.sistemas.sin_respuesta.length ? h('p', { class: 'suave' }, `No respondieron: ${c.sistemas.sin_respuesta.join(', ')}. Puede que tengan algo para este modelo.`) : null,
    ];
    const volver = h('div', { class: 'fila' }, boton('Buscar otro', () => buscarModelo(), 'principal'), boton('Volver al inicio', inicio));
    const f = c.compat.ficha;
    const botones = f && (f.botones_fastboot || f.botones_recovery)
      ? h('div', { class: 'aviso' }, h('strong', {}, 'Botones de tu modelo'), h('dl', {},
          f.botones_fastboot ? [h('dt', {}, 'Modo fastboot'), h('dd', {}, f.botones_fastboot)] : [],
          f.botones_recovery ? [h('dt', {}, 'Modo recuperación'), h('dd', {}, f.botones_recovery)] : []))
      : null;
    if (directas.length) {
      mostrar(APARTE,
        h('h1', {}, `Sí: ${nombre} sirve`),
        h('p', {}, 'Renueva puede instalarle un sistema nuevo paso a paso. Cuando lo tengas a la mano, vuelve al inicio, pulsa «Preparar mi celular» y conéctalo.'),
        h('ul', { class: 'lista' }, directas.map((o) => h('li', {}, h('div', {},
          h('span', { class: 'marca bien', 'aria-label': 'Disponible' }, '✓'),
          h('span', {}, h('strong', {}, o.nombre), h('span', { class: 'suave' }, o.detalle), detalles(o) ? h('small', {}, detalles(o)) : null))))),
        botones,
        ...listaOtras,
        c.compat.guia ? h('div', { class: 'fila' }, enlace('Ver la ficha oficial', 'guia')) : null,
        volver);
      celular(['', '  ✓ Compatible', '', `  ${nombre}`]);
    } else {
      const titulo = c.compat.nivel === 'guia' || otras.length ? `Renueva no puede instalarlo en ${nombre}` : `${nombre} no es compatible`;
      mostrar(APARTE,
        h('h1', {}, titulo),
        c.compat.motivos.length ? aviso(c.compat.nivel === 'no' ? 'mal' : 'ojo', h('ul', {}, c.compat.motivos.map((x) => h('li', {}, x)))) : null,
        h('p', {}, 'Aun así, cuando lo conectes puedes aligerarlo: quitar del medio aplicaciones de relleno y agilizarlo, sin borrar nada y con opción de deshacer.'),
        ...listaOtras,
        c.compat.guia ? h('div', { class: 'fila' }, enlace('Ver la ficha oficial', 'guia')) : null,
        volver);
      celular(['', `  ${nombre}`, '', '  Sin sistema', '  automático.']);
    }
  });
}

/** Retoma un proceso que ya había descargado los archivos. */
async function continuar() {
  compat = await invoke('compatibilidad');
  sistema = await invoke('elegido');
  const e = await invoke('verificar_desbloqueo');
  if (e === 'abierto') instalacion(); else desbloqueo();
}

// --- 2. Compatibilidad ----------------------------------------------------------------

const FECHA_VIEJA = 365 * 24 * 3600 * 1000;

/** Texto común a todas las opciones: versión, fecha y aviso si lleva tiempo sin novedades. */
function datosDe(o) {
  const vieja = o.fecha && Date.now() - Date.parse(o.fecha) > FECHA_VIEJA;
  return [o.numero && o.numero !== o.fecha?.replaceAll('-', '') + '00' ? `Versión ${o.numero}` : null, o.fecha ? `publicada el ${o.fecha}` : null, vieja ? 'más de un año sin novedades' : null].filter(Boolean).join(' · ');
}

function compatibilidad() {
  const v = mostrar(2, h('h1', {}, 'Buscando un sistema para tu modelo'), h('p', { class: 'suave' }, 'Consultando LineageOS y otros proyectos conocidos. Puede tardar un minuto.'));
  hacer(async () => {
    let c, s;
    try { c = await invoke('compatibilidad'); s = await invoke('sistemas'); } catch (e) {
      if (v === vista) zona.append(boton('Intentar de nuevo', compatibilidad, 'principal'));
      throw e;
    }
    if (v !== vista) return;
    compat = c;
    const directas = s.opciones.filter((o) => o.nivel === 'automatico');
    const otras = s.opciones.filter((o) => o.nivel !== 'automatico');
    const resto = [
      otras.length ? h('h2', {}, directas.length ? 'Otros sistemas para tu modelo' : 'Sistemas que existen para tu modelo') : null,
      otras.length ? h('p', { class: 'suave' }, 'Se instalan con la guía de cada proyecto, fuera de Renueva. Léela completa antes de empezar.') : null,
      otras.length ? h('ul', { class: 'lista' }, otras.map((o) => h('li', {}, h('div', { class: 'otro' },
        h('span', {}, h('strong', {}, o.nombre), h('span', { class: 'suave' }, o.detalle), datosDe(o) ? h('small', {}, datosDe(o)) : null),
        enlace('Ver guía', `sistema-${o.id}`))))) : null,
      s.sin_respuesta.length ? h('p', { class: 'suave' }, `No respondieron: ${s.sin_respuesta.join(', ')}. Puede que tengan algo para tu modelo.`) : null,
      s.sin_respuesta.length ? h('div', { class: 'fila' }, boton('Volver a buscar', compatibilidad)) : null,
    ];
    if (directas.length) {
      let id = directas[0].id;
      mostrar(2,
        h('h1', {}, 'Tu celular es compatible'),
        h('p', {}, `${c.ficha.marca} ${c.ficha.nombre}. Elige qué sistema quieres; Renueva lo instala paso a paso.`),
        h('ul', { class: 'lista' }, directas.map((o, n) => h('li', {}, h('label', {},
          h('input', { type: 'radio', name: 'sistema', value: o.id, checked: n === 0, onchange: () => { id = o.id; } }),
          h('span', {}, h('strong', {}, o.nombre), h('span', { class: 'suave' }, o.detalle),
            h('small', {}, `${datosDe(o)} · descarga de ${gb([o.version.sistema, o.version.recovery, ...o.version.previas].reduce((t, a) => t + a.bytes, o.version.vaciar_super?.bytes ?? 0))}`)))))),
        aviso('ojo', 'Con cualquiera de ellos, algunas aplicaciones de bancos o de pagos pueden no funcionar.'),
        h('div', { class: 'fila' }, boton('Continuar', () => hacer(async () => { sistema = await invoke('elegir_sistema', { id }); revision(); }), 'principal'), enlace('Ver la ficha oficial', 'guia')),
        h('h2', {}, '¿Tienes tu propio sistema?'),
        h('p', { class: 'suave' }, 'Usa un ZIP que ya descargaste o que creaste tú. Renueva comprueba que sea para este modelo.'),
        h('div', { class: 'fila' }, boton('Usar mi archivo', propio)),
        ...resto);
      celular(['', '  Compatible', '', `  ${directas.length} para`, '  elegir']);
    } else {
      const titulo = c.nivel === 'guia' || otras.length ? 'Renueva no puede instalarlo por ti' : 'Tu celular no es compatible';
      mostrar(2,
        h('h1', {}, titulo),
        aviso(c.nivel === 'no' ? 'mal' : 'ojo', h('ul', {}, c.motivos.map((m) => h('li', {}, m)))),
        otras.length ? null : h('p', {}, 'Instalar un sistema hecho para otro modelo puede dañarlo, así que Renueva se detiene aquí.'),
        h('p', {}, 'Lo que sí puedes hacer es aligerarlo: quitar del medio aplicaciones de relleno y agilizarlo, sin borrar nada y con opción de deshacer.'),
        h('div', { class: 'fila' }, boton('Aligerar este celular', aligerado, 'principal'), boton('Probar con otro celular', () => conectar())),
        ...resto);
      celular(['', '  Sin cambios.']);
    }
  });
}

/** El sistema lo trae la persona en un ZIP. */
function propio() {
  const res = h('div', { class: 'grupo' });
  const b = barra();
  const parar = h('button', { hidden: true, onclick: () => invoke('cancelar') }, 'Cancelar');
  parar.dataset.siempre = '1';
  mostrar(2,
    h('h1', {}, 'Usar mi propio sistema'),
    h('p', {}, `Elige el ZIP del sistema para ${compat.ficha.marca} ${compat.ficha.nombre} (${compat.ficha.codigo}), sin descomprimirlo.`),
    aviso('ojo', 'Renueva comprueba que sea para tu modelo y que no toque partes delicadas, pero no puede saber si es honesto: un sistema malicioso vería todo lo que hagas. Usa solo uno de alguien en quien confíes.'),
    h('div', { class: 'fila' }, boton('Elegir archivo', () => hacer(async () => {
      res.replaceChildren();
      const p = await invoke('elegir_archivo');
      if (p) mostrarArchivo(p);
    }), 'principal'), boton('Volver', compatibilidad)),
    res, h('div', { class: 'fila' }, parar), b);
  alAvanzar = alAvanzarDe(b);
  celular(['', '  Sin cambios.']);

  function mostrarArchivo(p) {
    const suma = h('input', { type: 'text', autocomplete: 'off', spellcheck: false, value: p.suma ?? '', class: 'suma' });
    res.replaceChildren(
      h('dl', {},
        h('dt', {}, 'Archivo'), h('dd', {}, p.nombre),
        h('dt', {}, 'Tamaño'), h('dd', {}, gb(p.bytes)),
        p.examen.android ? [h('dt', {}, 'Android'), h('dd', {}, p.examen.android)] : [],
        p.examen.fecha_parche ? [h('dt', {}, 'Seguridad'), h('dd', {}, `parches hasta ${p.examen.fecha_parche}`)] : []),
      h('label', { class: 'campo' }, 'Suma SHA-256 del archivo', suma),
      h('p', { class: 'suave' }, p.suma ? 'La encontramos junto al ZIP. Compárala con la que publica el autor.' : 'Cópiala de la página donde bajaste el sistema. Son 64 letras y números y sirve para saber si llegó completo.'),
      h('div', { class: 'fila' }, boton('Comprobar y usar', () => {
        parar.hidden = false;
        trabajando('comprobando archivo');
        hacer(async () => { sistema = await invoke('usar_propio', { suma: suma.value }); revision(); }).finally(() => { parar.hidden = true; });
      }, 'principal')));
  }
}

// --- Aligerar sin cambiar el sistema --------------------------------------------------

function aligerado() {
  const v = mostrar(APARTE, h('h1', {}, 'Mirando qué se puede aligerar'), h('p', { class: 'suave' }, 'Solo se leen datos del celular.'));
  celular(['', '  Revisando…']);
  hacer(async () => {
    let a;
    try { a = await invoke('analizar'); } catch (e) {
      if (v === vista) zona.append(h('div', { class: 'fila' }, boton('Intentar de nuevo', aligerado, 'principal')));
      throw e;
    }
    if (v !== vista) return;
    const elegidas = new Set(a.apps.filter((x) => x.grupo === 'recomendada').map((x) => x.paquete));
    const sinUso = new Set(); // apps tuyas sin usar: desmarcadas por defecto, tú eliges
    let meses = 6;
    let animaciones = !a.animaciones_rapidas;
    let caches = true;
    let optimizar = true;
    const aplicar = boton('Aligerar', () => { trabajando('aligerando'); hacer(async () => {
      resultado(await invoke('aligerar', { paquetes: [...elegidas], sinUso: [...sinUso], animaciones, caches, optimizar }), false);
    }); }, 'principal');
    const actualizar = () => { aplicar.disabled = !elegidas.size && !sinUso.size && !animaciones && !caches && !optimizar; };
    const opcion = (titulo, detalle, marcada, cambiar) => {
      const c = h('input', { type: 'checkbox', checked: marcada, onchange: () => { cambiar(c.checked); actualizar(); } });
      return h('li', {}, h('label', {}, c, h('span', {}, h('strong', {}, titulo), h('span', { class: 'suave' }, detalle))));
    };
    const grupo = (g) => a.apps.filter((x) => x.grupo === g).map((x) => opcion(x.nombre, x.detalle, elegidas.has(x.paquete), (si) => { if (si) elegidas.add(x.paquete); else elegidas.delete(x.paquete); }));
    const recomendadas = grupo('recomendada');
    const opcionales = grupo('opcional');
    // «Apps que no usas»: tuyas (de terceros) sin abrir en 3 o 6 meses. Desmarcadas por defecto.
    const umbral = () => (meses === 3 ? 90 : 180);
    const cabe = (x) => x.dias >= umbral();
    const tiempo = (x) => { const t = x.dias >= 365 ? 'más de un año' : `${Math.max(3, Math.floor(x.dias / 30))} meses`; return x.con_registro ? `sin abrir hace ${t}` : `sin registro de uso; instalada hace ${t}`; };
    const listaSU = h('ul', { class: 'lista' });
    const pintaSU = () => listaSU.replaceChildren(...a.sin_uso.filter(cabe).map((x) => {
      const c = h('input', { type: 'checkbox', checked: sinUso.has(x.paquete), onchange: () => { if (c.checked) sinUso.add(x.paquete); else sinUso.delete(x.paquete); actualizar(); } });
      return h('li', {}, h('label', {}, c, h('span', {}, h('strong', {}, x.nombre), h('span', { class: 'suave' }, x.paquete), h('small', {}, tiempo(x)))));
    }));
    const selMeses = h('select', { 'aria-label': 'Cuánto tiempo sin usar', onchange: () => { meses = +selMeses.value; for (const x of a.sin_uso) if (!cabe(x)) sinUso.delete(x.paquete); pintaSU(); actualizar(); } },
      h('option', { value: '6', selected: true }, 'Sin usar en 6 meses'), h('option', { value: '3' }, 'Sin usar en 3 meses'));
    if (a.sin_uso.length) pintaSU();
    const b = barra();
    mostrar(APARTE,
      h('h1', {}, 'Aligerar tu celular'),
      h('p', {}, 'Conserva tu sistema, tus fotos y tus cuentas. Las aplicaciones se desactivan, no se borran, y puedes devolver todo a como estaba.'),
      h('dl', {},
        a.memoria ? [h('dt', {}, 'Memoria'), h('dd', {}, gb(a.memoria))] : [],
        a.espacio ? [h('dt', {}, 'Espacio libre'), h('dd', {}, `${gb(a.espacio.libre)} de ${gb(a.espacio.total)}`)] : []),
      a.por_deshacer ? h('div', { class: 'aviso fila' }, 'Renueva ya hizo cambios en este celular.', boton('Deshacer los cambios', () => { trabajando('restaurando'); hacer(async () => { resultado(await invoke('deshacer'), true); }); })) : null,
      h('h2', {}, 'Ajustes generales'),
      h('ul', { class: 'lista' },
        a.animaciones_rapidas ? null : opcion('Animaciones más rápidas', 'Las pantallas cambian en la mitad del tiempo.', true, (si) => { animaciones = si; }),
        opcion('Vaciar archivos temporales', 'Libera espacio. Las aplicaciones los vuelven a crear cuando los necesitan.', true, (si) => { caches = si; }),
        opcion('Optimizar el sistema', 'Acelera el arranque y las apps principales (pantalla, teléfono, ajustes…). Tarda unos minutos y se hace una sola vez.', true, (si) => { optimizar = si; })),
      recomendadas.length ? h('h2', {}, 'Trabajan a escondidas') : null,
      recomendadas.length ? h('p', { class: 'suave' }, 'Instalan publicidad o funcionan sin que las uses. Conviene desactivarlas.') : null,
      recomendadas.length ? h('ul', { class: 'lista' }, recomendadas) : null,
      opcionales.length ? h('h2', {}, 'Tú decides') : null,
      opcionales.length ? h('p', { class: 'suave' }, 'Marca solo las que no uses: desaparecerán del menú.') : null,
      opcionales.length ? h('ul', { class: 'lista' }, opcionales) : null,
      a.sin_uso.length ? h('h2', {}, 'Apps que no usas') : null,
      a.sin_uso.length ? h('p', { class: 'suave' }, 'Apps que instalaste tú y llevas tiempo sin abrir. Se desactivan (no se borran) y puedes reactivarlas cuando quieras. No salen las que trabajan sin abrirlas: teclado, relojes, VPN, accesibilidad, widgets… Aun así, revisa cada una.') : null,
      a.sin_uso.length ? h('div', { class: 'fila' }, selMeses) : null,
      a.sin_uso.length ? listaSU : null,
      h('div', { class: 'fila' }, aplicar), b);
    alAvanzar = alAvanzarDe(b);
    actualizar();
    celular(['', '  Conectado', '', '  Nada ha', '  cambiado aún.']);
  });
}

function resultado(r, deshecho) {
  const guardado = h('div');
  mostrar(APARTE,
    h('h1', {}, deshecho ? (r.fallidas.length ? 'Quedaron cambios por deshacer' : 'Todo volvió a como estaba') : (r.hechas.length ? 'Tu celular quedó más ligero' : 'No se hizo ningún cambio')),
    r.liberado ? h('p', {}, `Se liberaron ${gb(r.liberado)}.`) : null,
    r.hechas.length ? aviso('', deshecho ? 'Se restauró:' : 'Listo:', h('ul', {}, r.hechas.map((x) => h('li', {}, x)))) : null,
    r.fallidas.length ? aviso('ojo', 'El celular no lo permitió:', h('ul', {}, r.fallidas.map((x) => h('li', {}, x)))) : null,
    deshecho ? null : h('p', {}, 'Reinícialo una vez para que se note. Si echas algo de menos, vuelve aquí y deshaz los cambios; hazlo desde este mismo computador.'),
    deshecho ? null : h('p', { class: 'suave' }, 'Renueva guardó una hoja de recuperación con cómo volver todo atrás, por si cierras la app. Puedes guardar una copia a la mano:'),
    deshecho ? null : h('div', { class: 'fila' }, boton('Guardar un respaldo en Documentos', () => hacer(async () => {
      guardado.replaceChildren(aviso('', 'Respaldo guardado en ' + await invoke('exportar_respaldo')));
    }))),
    guardado,
    h('div', { class: 'fila' }, boton('Volver a la lista', aligerado, 'principal'), deshecho ? null : boton('Hacer prueba de velocidad', prueba)));
  celular(deshecho ? ['', '  Como antes.'] : ['', '  Más ligero.', '', '  Reiníciame', '  una vez.']);
}

/** Prueba que confirma que el celular quedó optimizado. */
function prueba() {
  const v = mostrar(APARTE, h('h1', {}, 'Probando el celular'), h('p', { class: 'suave' }, 'Abro tus apps principales para medir qué tan rápido arrancan.'));
  trabajando('probando');
  hacer(async () => {
    const r = await invoke('probar_optimizacion');
    if (v !== vista) return;
    const opt = r.filter((x) => x.optimizada).length;
    const todo = r.length > 0 && opt === r.length;
    mostrar(APARTE,
      h('h1', {}, todo ? 'Comprobado: tu celular está optimizado' : 'Comprobación de la optimización'),
      h('p', {}, `${opt} de ${r.length} apps principales están en modo rápido.`),
      h('ul', { class: 'lista' }, r.map((x) => h('li', {}, h('div', {},
        h('span', { class: `marca ${x.optimizada ? 'bien' : 'confirmar'}`, 'aria-label': x.optimizada ? 'Optimizada' : 'Sin optimizar' }, x.optimizada ? '✓' : '·'),
        h('span', {}, h('strong', {}, x.nombre), h('span', { class: 'suave' }, x.ms != null ? `abre en ${x.ms} ms` : 'no se pudo medir')))))),
      h('p', { class: 'suave' }, 'Menos milisegundos = abre más rápido.'),
      h('div', { class: 'fila' }, boton('Volver', aligerado, 'principal')));
    celular(['', '  Prueba', '  terminada.']);
  });
}

// --- Revisar cómo está: semáforo y permisos peligrosos --------------------------------

const LUCES = {
  rojo: ['mal', '!', 'Urgente'], amarillo: ['confirmar', '!', 'Atención'], verde: ['bien', '✓', 'Bien'], sin_datos: ['nada', '–', 'Sin datos'],
};
const PODERES = {
  accesibilidad: 'Puede leer toda la pantalla y tocar botones por ti.',
  administrador: 'Administra el celular: puede bloquearlo y dificultar que la quites.',
  avisos: 'Puede leer tus notificaciones, incluidos los códigos del banco.',
  mensajes: 'Lee y envía tus mensajes de texto.',
  superpuesta: 'Puede mostrarse encima de otras aplicaciones.',
  instalar: 'Puede instalar otras aplicaciones.',
};

function salud() {
  const v = mostrar(APARTE, h('h1', {}, 'Revisando tu celular'), h('p', { class: 'suave' }, 'Solo se leen datos. No se borra ni se cambia nada, y nada sale de este computador.'));
  trabajando('revisando');
  hacer(async () => {
    let r;
    try { r = await invoke('revisar_salud'); } catch (e) {
      if (v === vista) zona.append(h('div', { class: 'fila' }, boton('Volver a revisar', salud, 'principal')));
      throw e;
    }
    if (v !== vista) return;
    const luz = (l) => { const [clase, signo, texto] = LUCES[l]; return h('span', { class: `marca ${clase}`, role: 'img', 'aria-label': texto }, signo); };
    const dicho = h('div', { role: 'status' });
    const abrir = (texto, pantalla, paquete = null) => boton(texto, () => hacer(async () => {
      await invoke('abrir_ajuste', { pantalla, paquete });
      dicho.replaceChildren(aviso('', 'Mira la pantalla de tu celular: desbloquéalo si hace falta. Cuando termines, vuelve a revisar.'));
      dicho.scrollIntoView({ block: 'nearest' });
    }));
    const deMedida = { play_protect: ['Abrir Play Protect en el celular', 'play_protect'], parches: ['Buscar actualizaciones en el celular', 'actualizar'] };
    const filaMedida = (m) => h('li', {}, h('div', {}, luz(m.luz), h('div', {},
      h('strong', {}, m.titulo), h('span', {}, m.valor), m.consejo ? h('small', {}, m.consejo) : null,
      deMedida[m.id] && m.luz !== 'verde' ? h('div', { class: 'fila acciones' }, abrir(...deMedida[m.id])) : null)));
    const filaApp = (a) => h('li', {}, h('div', {}, luz(a.luz), h('div', {},
      h('strong', {}, a.nombre), h('small', {}, a.paquete),
      h('ul', { class: 'puntos' },
        h('li', {}, a.tienda ? `Vino de ${a.tienda}.` : 'No vino de una tienda conocida.'),
        a.sin_icono ? h('li', {}, 'No aparece en el menú de aplicaciones.') : null,
        a.poderes.map((p) => h('li', {}, PODERES[p]))),
      h('div', { class: 'fila acciones' },
        abrir('Verla en el celular', 'app', a.paquete),
        a.poderes.includes('accesibilidad') ? abrir('Abrir su permiso de pantalla', 'accesibilidad') : null,
        a.poderes.includes('avisos') ? abrir('Abrir su permiso de notificaciones', 'avisos') : null))));
    const dudosas = r.apps.filter((a) => a.luz === 'rojo' || a.luz === 'amarillo');
    const otras = r.apps.filter((a) => a.luz === 'verde');
    const orden = ['rojo', 'amarillo', 'sin_datos', 'verde'];
    const medidas = [...r.medidas].sort((a, b) => orden.indexOf(a.luz) - orden.indexOf(b.luz));
    mostrar(APARTE,
      h('h1', {}, r.titulo),
      h('div', { class: `semaforo ${r.luz}`, role: 'img', 'aria-label': `Semáforo: ${LUCES[r.luz][2]}` }, h('i'), h('i'), h('i')),
      dudosas.length ? h('h2', {}, 'Aplicaciones para revisar') : null,
      dudosas.length ? h('p', {}, 'Renueva no puede saber si una aplicación es mala: te muestra lo que puede hacer. Si la reconoces y la usas para eso, está bien. Si no sabes de dónde salió, quítala.') : null,
      dudosas.length ? h('ul', { class: 'lista' }, dudosas.map(filaApp)) : null,
      dudosas.length ? aviso('ojo', h('strong', {}, '¿Crees que alguien te vigila? '), 'Quitar la aplicación puede avisarle a esa persona. Si temes por tu seguridad, busca ayuda primero y hazlo desde otro teléfono.') : null,
      dudosas.length ? h('p', { class: 'suave' }, 'Si una aplicación manejaba la pantalla y no la reconoces, cambia la clave del banco desde otro equipo y llama al banco.') : null,
      r.sin_comprobar.length ? aviso('ojo', 'Este celular no dejó comprobar:', h('ul', {}, r.sin_comprobar.map((x) => h('li', {}, x)))) : null,
      dicho,
      h('h2', {}, 'Cómo está'),
      h('ul', { class: 'lista' }, medidas.map(filaMedida)),
      dudosas.length ? null : h('p', {}, 'No se encontraron aplicaciones con permisos sospechosos. Eso no garantiza que no haya ninguna mala.'),
      otras.length ? h('details', {}, h('summary', {}, `Otras aplicaciones con algún permiso o instaladas por fuera (${otras.length})`), h('ul', { class: 'lista' }, otras.map(filaApp))) : null,
      h('div', { class: 'fila' }, boton('Volver a revisar', salud, 'principal'), boton('Aligerar este celular', aligerado)));
    celular(['', '  Revisado', '', '  Nada ha', '  cambiado.']);
  });
}

// --- Llevar Renueva al celular: instala la app y enciende Shizuku ------------------------

function llevar() {
  const v = mostrar(APARTE, h('h1', {}, 'Mirando tu celular'), h('p', { class: 'suave' }, 'Solo se leen datos.'));
  celular(['', '  Revisando…']);
  hacer(async () => {
    let p;
    try { p = await invoke('puente'); } catch (e) {
      if (v === vista) zona.append(h('div', { class: 'fila' }, boton('Intentar de nuevo', llevar, 'principal')));
      throw e;
    }
    if (v !== vista) return;
    if (!p.sirve) {
      mostrar(APARTE, h('h1', {}, 'Este celular es muy viejo para la app'),
        h('p', {}, 'Renueva Aligerar necesita Android 8 o más nuevo. Puedes aligerarlo desde este computador.'),
        h('div', { class: 'fila' }, boton('Aligerar este celular', aligerado, 'principal')));
      return;
    }
    const faltan = p.apps.filter((a) => a.situacion !== 'al_dia');
    if (!faltan.length && p.activo) { listo(); return; }
    const b = barra();
    const que = { falta: 'Se instalará', vieja: 'Se actualizará', al_dia: 'Ya está instalada' };
    const para = { Shizuku: 'Da el permiso para hacer los cambios. Es la versión oficial.', 'Renueva Aligerar': 'Desactiva el relleno desde el propio celular, y también lo deshace.' };
    mostrar(APARTE,
      h('h1', {}, faltan.length ? 'Lleva Renueva a tu celular' : 'Enciende Shizuku otra vez'),
      h('p', {}, faltan.length
        ? 'Después podrás aligerarlo desde el mismo celular, sin este computador.'
        : 'Todo está instalado. Shizuku se apaga cuando reinicias el celular: solo falta encenderlo.'),
      h('ul', { class: 'lista' }, p.apps.map((a) => h('li', {}, h('div', {},
        h('span', { class: `marca ${a.situacion === 'al_dia' ? 'bien' : 'nada'}`, 'aria-hidden': 'true' }, a.situacion === 'al_dia' ? '✓' : '+'),
        h('div', {}, h('strong', {}, `${a.nombre} ${a.version}`), h('span', {}, a.situacion === 'al_dia' ? que.al_dia : `${que[a.situacion]} (${gb(a.bytes)})`), h('small', {}, para[a.nombre])))))),
      faltan.length ? aviso('', 'Deja la pantalla del celular desbloqueada. Si pregunta si permites instalar, acepta. En Xiaomi activa antes «Instalar vía USB» en Opciones de desarrollador.') : null,
      h('div', { class: 'fila' }, boton(faltan.length ? 'Instalar y encender' : 'Encender Shizuku', () => { trabajando('preparando'); hacer(async () => {
        await invoke('llevar_al_celular');
        listo();
      }); }, 'principal')), b);
    alAvanzar = alAvanzarDe(b);
    celular(['', '  Aligerar', '', '  sin', '  computador']);
  });
}

function listo() {
  mostrar(APARTE,
    h('h1', {}, 'Sigue en tu celular'),
    pasos('Abre «Renueva Aligerar» si no se abrió sola.', 'Pulsa «Pedir permiso a Shizuku» y acepta la ventana que aparece.', 'Ya puedes desconectar el cable.'),
    aviso('ojo', 'Si reinicias el celular, Shizuku se apaga. Conéctalo aquí y vuelve a esta opción para encenderlo. Lo que ya aligeraste no se pierde.'),
    h('p', { class: 'suave' }, 'Cada programa deshace solo sus propios cambios: los del celular, en el celular; los de este computador, aquí. Antes de desinstalar la app, pulsa en ella «Deshacer los cambios».'),
    h('div', { class: 'fila' }, boton('Volver al inicio', inicio)));
  celular(['¿Permitir a', 'Renueva Aligerar', 'usar Shizuku?', '', '>PERMITIR'], 'Acéptalo en tu celular.');
}

// --- 3. Revisión ----------------------------------------------------------------------

function revision() {
  const v = mostrar(3, h('h1', {}, 'Revisando el celular'));
  celular(['', '  Conectado', '', '  No lo', '  desconectes.']);
  hacer(async () => {
    let lista;
    try { lista = await invoke('revisar'); } catch (e) {
      if (v === vista) zona.append(boton('Volver a revisar', revision, 'principal'));
      throw e;
    }
    if (v !== vista) return;
    const seguir = boton('Continuar', descarga, 'principal');
    const pendientes = new Set(lista.filter((r) => r.resultado !== 'bien').map((r) => r.id));
    const actualizar = () => { seguir.disabled = pendientes.size > 0; };
    const manuales = ['respaldo', 'cuentas', 'cable'];
    const filas = lista.map((r) => {
      const texto = h('span', {}, h('strong', {}, r.titulo), h('span', { class: 'suave' }, r.detalle));
      if (manuales.includes(r.id)) {
        const c = h('input', { type: 'checkbox', checked: r.resultado === 'bien', onchange: async () => {
          const valor = c.checked;
          try {
            await invoke('confirmar', { id: r.id, valor });
            if (valor) pendientes.delete(r.id); else pendientes.add(r.id);
          } catch (e) { c.checked = !valor; fallo(e); }
          actualizar();
        } });
        return h('li', {}, h('label', {}, c, texto));
      }
      if (r.id === 'modelo' && r.resultado === 'confirmar') {
        const s = h('select', { 'aria-label': 'Número de modelo', onchange: () => hacer(async () => { await invoke('elegir_modelo', { modelo: s.value }); revision(); }) },
          h('option', { value: '', disabled: true, selected: true }, 'Elige tu modelo'), compat.ficha.modelos.map((m) => h('option', { value: m }, m)));
        texto.append(h('br'), s);
      }
      return h('li', {}, h('div', {}, h('span', { class: `marca ${r.resultado}`, 'aria-label': { bien: 'Correcto', mal: 'Hay que resolverlo', confirmar: 'Falta confirmar' }[r.resultado] }, { bien: '✓', mal: '!', confirmar: '?' }[r.resultado]), texto));
    });
    const b = barra();
    const hecho = h('div');
    mostrar(3,
      h('h1', {}, 'Antes de empezar'),
      h('p', {}, 'Todo debe estar resuelto para continuar. Hasta aquí no se borra nada.'),
      h('ul', { class: 'lista' }, filas),
      h('h2', {}, 'Copiar mis archivos'),
      h('p', { class: 'suave' }, 'Guarda en tu computador las fotos, videos, música, documentos, descargas y los archivos de WhatsApp. No incluye contactos, mensajes de texto ni datos de aplicaciones. Para recuperar tus chats, haz además la copia de seguridad desde los ajustes de WhatsApp.'),
      h('div', { class: 'fila' }, boton('Copiar al computador', () => hacer(async () => {
        const r = await invoke('respaldar');
        hecho.replaceChildren(aviso('', r.copiadas.length ? `Se copiaron ${r.copiadas.join(', ')} en ${r.carpeta}. Ábrela y comprueba que esté lo que necesitas.` : 'No se encontraron archivos para copiar.'));
      }))), b, hecho,
      h('div', { class: 'fila' }, seguir, boton('Volver a revisar', revision)));
    alAvanzar = alAvanzarDe(b);
    actualizar();
  });
}

/** Conecta el progreso a una barra. Va después de `mostrar`, que limpia el receptor anterior. */
function alAvanzarDe(caja) {
  const [texto, cifra] = caja.querySelectorAll('span');
  const p = caja.querySelector('progress');
  return ({ texto: t, hecho, total }) => {
    caja.hidden = false;
    const n = total ? Math.floor((hecho / total) * 100) : 0;
    p.value = n;
    texto.textContent = t;
    cifra.textContent = total > 1e5 ? `${gb(hecho)} de ${gb(total)}` : `${n} %`;
  };
}

// --- 4. Descarga ----------------------------------------------------------------------

function descarga() {
  const b = barra();
  const parar = h('button', { hidden: true, onclick: () => invoke('cancelar') }, 'Cancelar');
  parar.dataset.siempre = '1';
  mostrar(4,
    h('h1', {}, 'Descargar el sistema'),
    h('p', {}, sistema.id === 'propio' ? `Tu archivo (${sistema.nombre}) ya está comprobado. Falta descargar el modo de recuperación oficial de LineageOS, que se usa para instalarlo.` : `Se descarga ${sistema.nombre} ${sistema.version.numero} desde su servidor oficial y se comprueba que cada archivo esté íntegro.`),
    h('p', { class: 'suave' }, 'Se hace antes de borrar el celular: si algo falla aquí, sigue como estaba. Puedes interrumpirla y continuar después.'),
    h('div', { class: 'fila' }, boton('Descargar', () => {
      parar.hidden = false;
      trabajando('descargando sistema');
      hacer(async () => { await invoke('descargar'); desbloqueo(); }).finally(() => { parar.hidden = true; });
    }, 'principal'), parar), b);
  alAvanzar = alAvanzarDe(b);
  celular(['', '  En espera', '', '  Puedes dejarlo', '  cargando.']);
}

// --- 5. Desbloqueo --------------------------------------------------------------------

function frase(palabra, etiqueta, texto, clase, accion) {
  const b = boton(texto, () => accion(i.value), clase);
  b.disabled = true;
  const i = h('input', { type: 'text', autocomplete: 'off', spellcheck: false, oninput: () => { b.disabled = i.value !== palabra; } });
  return [h('label', { class: 'campo' }, etiqueta, i), h('div', { class: 'fila' }, b)];
}

function desbloqueo() {
  const f = compat.ficha;
  const res = h('div');
  const verificar = () => hacer(async () => {
    const e = await invoke('verificar_desbloqueo');
    if (e === 'abierto') { instalacion(); return; }
    res.replaceChildren(aviso('ojo', {
      cerrado: 'El celular todavía está bloqueado. Confirma el cambio en su pantalla y vuelve a comprobar.',
      desconocido: 'El celular está conectado, pero no informa si está desbloqueado. Si se reinició, activa otra vez la depuración USB o ponlo en modo fastboot.',
      no_conectado: 'No se ve el celular. Si se reinició, espera a que encienda, activa otra vez la depuración USB y acepta el permiso.',
    }[e]));
    celular(['Tras el borrado:', '', '1 Terminar inicio', '2 Activar opciones', '  de desarrollador', '3 Depuración USB', '', '>o MODO FASTBOOT'], f.botones_fastboot ?? '', true);
  });
  const peligro = aviso('mal', 'Desbloquear borra todo lo que hay en el celular: fotos, mensajes y aplicaciones. No se puede deshacer.');
  const comprobar = boton('Comprobar desbloqueo', verificar);

  if (f.desbloqueo === 'comando') {
    mostrar(5,
      h('h1', {}, 'Desbloquear el celular'), peligro,
      h('p', {}, 'El fabricante permite cambiar el sistema solo después de desbloquearlo. Se hace una sola vez.'),
      ...frase('BORRAR', 'Escribe BORRAR para confirmar', 'Borrar y desbloquear', 'peligro', (t) => hacer(async () => {
        const e = await invoke('desbloquear', { frase: t });
        if (e === 'abierto') { instalacion(); return; }
        mostrar(5,
          h('h1', {}, 'Ahora confírmalo en el celular'),
          pasos('Con los botones de volumen elige «Unlock the bootloader».', 'Acepta con el botón de encendido.', 'Cuando termine, vuelve aquí y comprueba.'),
          h('div', { class: 'fila' }, boton('Ya lo confirmé, comprobar', verificar, 'principal')), res);
        celular(['Unlock bootloader?', '', 'Do not unlock', '>UNLOCK THE', '>BOOTLOADER'], 'Volumen para moverte, encendido para aceptar.', true);
      })),
      h('div', { class: 'fila' }, h('span', { class: 'suave' }, '¿Ya estaba desbloqueado?'), comprobar), res);
  } else {
    const guia = {
      motorola: ['Motorola te da un código en su página, con una cuenta suya.', pasos(
        'Abre la página oficial y sigue sus instrucciones para obtener el código y usarlo.',
        'El celular se borrará y se reiniciará.',
        'Activa otra vez la depuración USB, conéctalo y comprueba aquí.'), enlace('Abrir la página de Motorola', 'motorola')],
      xiaomi: ['Xiaomi exige su propio programa y puede hacerte esperar hasta 30 días.', pasos(
        'En el celular, con una SIM puesta, vincula tu cuenta Mi en Opciones de desarrollador → Estado de Mi Unlock.',
        'Descarga Mi Unlock de la página oficial, inicia sesión con esa cuenta y conecta el celular.',
        'Sigue las instrucciones. Si pide esperar unos días, vuelve después: Renueva recordará dónde ibas.',
        'Cuando termine, activa otra vez la depuración USB, conéctalo y comprueba aquí.'), enlace('Abrir la página de Xiaomi', 'xiaomi')],
      ya_abierto: ['Este modelo suele venir desbloqueado de fábrica.', null, null],
    }[f.desbloqueo];
    comprobar.className = 'principal';
    mostrar(5, h('h1', {}, 'Desbloquear el celular'), f.desbloqueo === 'ya_abierto' ? null : peligro,
      h('p', {}, guia[0]), guia[1], guia[2], h('div', { class: 'fila' }, comprobar), res);
  }
  celular(['', '  Bloqueado'], '');
}

// --- 6. Instalación -------------------------------------------------------------------

function instalacion() {
  const b = barra();
  mostrar(6,
    h('h1', {}, 'Instalar el sistema'),
    h('p', {}, 'El celular está desbloqueado y los archivos están comprobados. Primero se escribe el modo de recuperación, desde donde se instala el sistema.'),
    aviso('ojo', 'No desconectes el cable ni apagues el computador hasta que termine.'),
    ...frase('INSTALAR', 'Escribe INSTALAR para confirmar', 'Empezar instalación', 'principal', (t) => hacer(async () => {
      entrarRecovery(await invoke('preparar_recovery', { frase: t }));
    })), b);
  alAvanzar = alAvanzarDe(b);
  celular(['FASTBOOT', '', 'Device state:', '>UNLOCKED'], compat.ficha.botones_fastboot ? `Si no entra solo: ${compat.ficha.botones_fastboot}` : '');
}

function entrarRecovery(entrada) {
  const f = compat.ficha;
  const b = barra();
  const estado = h('div', {}, aviso('', 'Esperando al celular.'));
  const v = mostrar(6,
    h('h1', {}, 'Sigue en el celular'),
    pasos(
      entrada === 'manual' ? `Entra al modo de recuperación: en el menú elige «Recovery» con los botones de volumen y acepta con encendido.${f.botones_recovery ? ` (Con botones: ${f.botones_recovery})` : ''}` : 'Espera a que aparezca el logotipo de LineageOS.',
      'Elige «Factory reset» y luego «Format data / factory reset». Confirma.',
      'Vuelve atrás, elige «Apply update» y luego «Apply from ADB».'),
    sistema.id === 'propio' ? aviso('', 'Como el sistema no es de LineageOS, el celular puede avisar «Signature verification failed» y preguntar si instala de todos modos. Con tu propio archivo es normal: elige «Yes» solo si confías en él.') : null,
    entrada === 'manual' ? aviso('ojo', 'No dejes que arranque el sistema anterior: borraría el modo de recuperación.') : null,
    estado, b);
  alAvanzar = alAvanzarDe(b);
  let anterior;
  const dibujar = (m) => {
    if (m === anterior) return;
    anterior = m;
    if (m === 'fastboot') celular(['FASTBOOT', '', 'Start', '>RECOVERY MODE', 'Power off'], 'Elige Recovery.', true);
    else if (m === 'recovery') celular(['LineageOS Recovery', '', 'Reboot system', '>APPLY UPDATE', '>FACTORY RESET'], 'Primero Factory reset, luego Apply update.', true);
    else if (m === 'sideload') celular(['Now send the', 'package you want', 'to apply…']);
    else celular(['', '  Reiniciando…'], '');
  };
  (async () => {
    while (v === vista) {
      let m;
      try { m = await invoke('modo_actual'); } catch (e) { if (v === vista) fallo(e); }
      if (v !== vista) return;
      dibujar(m);
      if (m === 'sideload') { enviar(); return; }
      await new Promise((r) => setTimeout(r, simulado ? 500 : 2000));
    }
  })();

  async function enviar() {
    estado.replaceChildren(aviso('', 'Celular listo. Enviando el sistema: puede tardar varios minutos.'));
    trabajando('instalando sistema');
    const fin = await hacer(() => invoke('instalar_sistema'));
    if (v !== vista) return;
    if (fin === 'completa') final();
    else if (fin === 'mirar_celular') preguntar();
    else estado.replaceChildren(h('div', { class: 'fila' }, boton('Reintentar', () => entrarRecovery(entrada), 'principal')));
  }
  function preguntar() {
    mostrar(6,
      h('h1', {}, '¿Qué dice el celular?'),
      h('p', {}, 'El computador terminó de enviar el sistema, pero no recibió la confirmación. A veces es normal. Mira las últimas líneas en la pantalla del celular.'),
      h('div', { class: 'fila' },
        boton('Terminó sin errores', () => hacer(async () => { await invoke('terminar'); final(); }), 'principal'),
        boton('Muestra un error', () => entrarRecovery(entrada))));
    celular(['Install completed', 'with status 0.', '', '>ASÍ ESTÁ BIEN'], 'Cualquier otro número, o «error», indica un fallo.');
  }
}

function final() {
  mostrar(7,
    h('h1', {}, 'Tu celular tiene sistema nuevo'),
    pasos('En el celular vuelve al menú principal y elige «Reboot system now».', 'Espera: el primer arranque puede tardar hasta 15 minutos.', 'Configúralo como un celular nuevo.'),
    h('p', { class: 'suave' }, 'Si querías las aplicaciones de Google y tu sistema no las trae, deben instalarse antes de ese primer arranque. La página oficial de tu modelo explica cómo.'),
    h('p', { class: 'suave' }, 'Es normal que muestre un aviso de desbloqueo cada vez que enciende.'),
    h('div', { class: 'fila' }, enlace('Ver la página oficial', 'guia'), boton('Preparar otro celular', inicio)));
  celular(['LineageOS Recovery', '', '>REBOOT SYSTEM NOW', 'Apply update', 'Factory reset'], 'Elige Reboot system now.', true);
  alTocar = () => celular(['', '', '  Sistema nuevo', '', '  ¡Hola de nuevo!'], 'Listo.');
}

inicio();
