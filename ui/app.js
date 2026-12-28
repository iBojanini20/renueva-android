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
let vista = 0; // cambia con cada pantalla: descarta respuestas de pantallas anteriores
let alAvanzar = null;
let alTocar = null;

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
listen('progreso', (e) => alAvanzar?.(e.payload));

// --- Inicio ---------------------------------------------------------------------------

function inicio() {
  simulado = false;
  compat = null;
  $('titulo-celular').textContent = 'Tu celular';
  const sel = h('select', { 'aria-label': 'Situación que se simula' }, ESCENARIOS.map(([v, t]) => h('option', { value: v }, t)));
  mostrar(0,
    h('h1', {}, 'Dale un sistema nuevo a tu celular viejo'),
    h('p', {}, 'Renueva te guía paso a paso para instalar LineageOS, un Android actualizado y sin aplicaciones de relleno.'),
    aviso('ojo', 'El proceso borra todo el celular y, si algo falla, puede dejarlo inservible. Usa uno que puedas arriesgar.'),
    h('div', { class: 'fila' }, boton('Preparar mi celular', () => hacer(async () => {
      if (await invoke('iniciar', { simulacion: null })) conectar(); else herramientas();
    }), 'principal')),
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
    h('div', { class: 'fila' }, boton('Buscar celular', () => hacer(buscar), 'principal'), enlace('No lo reconoce: buscar controladores', 'controladores')),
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
    h('div', { class: 'fila' }, boton('Buscarle un sistema nuevo', compatibilidad, 'principal'), boton('Solo aligerarlo', aligerado)));
    res.style.display = 'grid';
    res.style.gap = '16px';
    celular(['', '  Conectado', '', `  ${x.modelo}`]);
  }
}

/** Retoma un proceso que ya había descargado los archivos. */
async function continuar() {
  compat = await invoke('compatibilidad');
  const e = await invoke('verificar_desbloqueo');
  if (e === 'abierto') instalacion(); else desbloqueo();
}

// --- 2. Compatibilidad ----------------------------------------------------------------

function compatibilidad() {
  const v = mostrar(2, h('h1', {}, 'Buscando un sistema para tu modelo'), h('p', { class: 'suave' }, 'Consultando los datos oficiales de LineageOS.'));
  hacer(async () => {
    let c;
    try { c = await invoke('compatibilidad'); } catch (e) {
      if (v === vista) zona.append(boton('Intentar de nuevo', compatibilidad, 'principal'));
      throw e;
    }
    if (v !== vista) return;
    compat = c;
    const motivos = aviso(c.nivel === 'no' ? 'mal' : 'ojo', h('ul', {}, c.motivos.map((m) => h('li', {}, m))));
    if (c.nivel === 'automatico') {
      mostrar(2,
        h('h1', {}, 'Tu celular es compatible'),
        h('dl', {},
          h('dt', {}, 'Modelo'), h('dd', {}, `${c.ficha.marca} ${c.ficha.nombre}`),
          h('dt', {}, 'Sistema'), h('dd', {}, `LineageOS ${c.version.numero}`),
          h('dt', {}, 'Publicado'), h('dd', {}, c.version.fecha),
          h('dt', {}, 'Descarga'), h('dd', {}, gb([c.version.sistema, c.version.recovery, ...c.version.previas].reduce((s, a) => s + a.bytes, c.version.vaciar_super?.bytes ?? 0)))),
        aviso('ojo', 'Ten en cuenta: no trae Google Play, y algunas aplicaciones de bancos o de pagos pueden no funcionar.'),
        h('div', { class: 'fila' }, boton('Continuar', revision, 'principal'), enlace('Ver la ficha oficial', 'guia')));
      celular(['', '  LineageOS', `  ${c.version.numero}`, '', '  disponible']);
    } else {
      mostrar(2,
        h('h1', {}, c.nivel === 'guia' ? 'Renueva no puede instalarlo por ti' : 'Tu celular no es compatible'),
        motivos,
        h('p', {}, c.nivel === 'guia' ? 'La wiki de LineageOS tiene información sobre este modelo, pero hay que seguirla a mano y con cuidado.' : 'Instalar un sistema hecho para otro modelo puede dañarlo, así que Renueva se detiene aquí.'),
        h('p', {}, 'Lo que sí puedes hacer es aligerarlo: quitar del medio aplicaciones de relleno y agilizarlo, sin borrar nada y con opción de deshacer.'),
        h('div', { class: 'fila' }, boton('Aligerar este celular', aligerado, 'principal'), c.guia ? enlace('Abrir la página oficial', 'guia') : null, boton('Probar con otro celular', () => conectar())));
      celular(['', '  Sin cambios.']);
    }
  });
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
    let animaciones = !a.animaciones_rapidas;
    let caches = true;
    const aplicar = boton('Aligerar', () => hacer(async () => {
      resultado(await invoke('aligerar', { paquetes: [...elegidas], animaciones, caches }), false);
    }), 'principal');
    const actualizar = () => { aplicar.disabled = !elegidas.size && !animaciones && !caches; };
    const opcion = (titulo, detalle, marcada, cambiar) => {
      const c = h('input', { type: 'checkbox', checked: marcada, onchange: () => { cambiar(c.checked); actualizar(); } });
      return h('li', {}, h('label', {}, c, h('span', {}, h('strong', {}, titulo), h('span', { class: 'suave' }, detalle))));
    };
    const grupo = (g) => a.apps.filter((x) => x.grupo === g).map((x) => opcion(x.nombre, x.detalle, elegidas.has(x.paquete), (si) => { if (si) elegidas.add(x.paquete); else elegidas.delete(x.paquete); }));
    const recomendadas = grupo('recomendada');
    const opcionales = grupo('opcional');
    const b = barra();
    mostrar(APARTE,
      h('h1', {}, 'Aligerar tu celular'),
      h('p', {}, 'Conserva tu sistema, tus fotos y tus cuentas. Las aplicaciones se desactivan, no se borran, y puedes devolver todo a como estaba.'),
      h('dl', {},
        a.memoria ? [h('dt', {}, 'Memoria'), h('dd', {}, gb(a.memoria))] : [],
        a.espacio ? [h('dt', {}, 'Espacio libre'), h('dd', {}, `${gb(a.espacio.libre)} de ${gb(a.espacio.total)}`)] : []),
      a.por_deshacer ? h('div', { class: 'aviso fila' }, 'Renueva ya hizo cambios en este celular.', boton('Deshacer los cambios', () => hacer(async () => { resultado(await invoke('deshacer'), true); }))) : null,
      h('h2', {}, 'Ajustes generales'),
      h('ul', { class: 'lista' },
        a.animaciones_rapidas ? null : opcion('Animaciones más rápidas', 'Las pantallas cambian en la mitad del tiempo.', true, (si) => { animaciones = si; }),
        opcion('Vaciar archivos temporales', 'Libera espacio. Las aplicaciones los vuelven a crear cuando los necesitan.', true, (si) => { caches = si; })),
      recomendadas.length ? h('h2', {}, 'Trabajan a escondidas') : null,
      recomendadas.length ? h('p', { class: 'suave' }, 'Instalan publicidad o funcionan sin que las uses. Conviene desactivarlas.') : null,
      recomendadas.length ? h('ul', { class: 'lista' }, recomendadas) : null,
      opcionales.length ? h('h2', {}, 'Tú decides') : null,
      opcionales.length ? h('p', { class: 'suave' }, 'Marca solo las que no uses: desaparecerán del menú.') : null,
      opcionales.length ? h('ul', { class: 'lista' }, opcionales) : null,
      h('div', { class: 'fila' }, aplicar), b);
    alAvanzar = alAvanzarDe(b);
    actualizar();
    celular(['', '  Conectado', '', '  Nada ha', '  cambiado aún.']);
  });
}

function resultado(r, deshecho) {
  mostrar(APARTE,
    h('h1', {}, deshecho ? (r.fallidas.length ? 'Quedaron cambios por deshacer' : 'Todo volvió a como estaba') : (r.hechas.length ? 'Tu celular quedó más ligero' : 'No se hizo ningún cambio')),
    r.liberado ? h('p', {}, `Se liberaron ${gb(r.liberado)}.`) : null,
    r.hechas.length ? aviso('', deshecho ? 'Se restauró:' : 'Listo:', h('ul', {}, r.hechas.map((x) => h('li', {}, x)))) : null,
    r.fallidas.length ? aviso('ojo', 'El celular no lo permitió:', h('ul', {}, r.fallidas.map((x) => h('li', {}, x)))) : null,
    deshecho ? null : h('p', {}, 'Reinícialo una vez para que se note. Si echas algo de menos, vuelve aquí y deshaz los cambios; hazlo desde este mismo computador.'),
    h('div', { class: 'fila' }, boton('Volver a la lista', aligerado, 'principal')));
  celular(deshecho ? ['', '  Como antes.'] : ['', '  Más ligero.', '', '  Reiníciame', '  una vez.']);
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
      h('p', { class: 'suave' }, 'Guarda en tu computador las fotos, videos, música, documentos y descargas. No incluye contactos, mensajes, chats ni datos de aplicaciones.'),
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
    h('p', {}, `Se descarga LineageOS ${compat.version.numero} desde su servidor oficial y se comprueba que cada archivo esté íntegro.`),
    h('p', { class: 'suave' }, 'Se hace antes de borrar el celular: si algo falla aquí, sigue como estaba. Puedes interrumpirla y continuar después.'),
    h('div', { class: 'fila' }, boton('Descargar', () => {
      parar.hidden = false;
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
    celular(['Installing update', '', '…', '', 'No lo toques.']);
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
    h('p', { class: 'suave' }, 'Si querías las aplicaciones de Google, deben instalarse antes de ese primer arranque. La página oficial de tu modelo explica cómo.'),
    h('p', { class: 'suave' }, 'Es normal que muestre un aviso de desbloqueo cada vez que enciende.'),
    h('div', { class: 'fila' }, enlace('Ver la página oficial', 'guia'), boton('Preparar otro celular', inicio)));
  celular(['LineageOS Recovery', '', '>REBOOT SYSTEM NOW', 'Apply update', 'Factory reset'], 'Elige Reboot system now.', true);
  alTocar = () => celular(['', '', '  LineageOS', '', '  ¡Hola de nuevo!'], 'Listo.');
}

inicio();
