/**
 * Receptor de informes de «Renueva Aligerar». Vive en una hoja de cálculo de Google (Apps Script).
 * Una fila por celular: cada informe trae las cuentas completas y reemplaza al anterior.
 *
 * La dirección va dentro del APK, así que cualquiera puede encontrarla y mandar datos falsos: por eso
 * se comprueba el formato de todo, hay un tope de filas y nunca se devuelve ningún dato guardado.
 */
/** Vacío si el código se abrió desde la propia hoja; si es un proyecto aparte, el id de la hoja. */
const LIBRO = '';
const HOJA = 'Celulares';
const MAX_FILAS = 5000;
const ACCIONES = ['desactivar', 'reactivar', 'animaciones', 'animaciones_normales', 'caches', 'optimizar', 'deshacer'];
const PERMISOS = ['shizuku', 'root', 'no_instalado', 'no_activo', 'sin_permiso'];
const COLUMNAS = ['id', 'primer informe', 'último informe', 'versión', 'marca', 'modelo', 'Android', 'permiso',
  'memoria MB', 'libre MB'].concat(ACCIONES.map(a => a + ' (bien / mal)'), ['desactivadas', 'último error']);
const ID = /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/;

/** Se ejecuta una vez a mano: crea las dos pestañas y pide el permiso de Google. */
function preparar() {
  const libro = abrirLibro();
  hojaCelulares();
  if (libro.getSheetByName('Resumen')) return;
  const r = libro.insertSheet('Resumen', 0);
  const col = nombre => {
    const n = COLUMNAS.indexOf(nombre) + 1;
    const letra = String.fromCharCode(64 + n); // Hay menos de 26 columnas.
    return HOJA + '!$' + letra + ':$' + letra;
  };
  const semana = 'TEXT(TODAY()-7,"yyyy-mm-dd")';
  const id = col('id');
  const permiso = col('permiso');
  const filas = [
    ['Celulares', 'Cantidad', '', ''],
    ['Han enviado algún informe', '=COUNTA(' + id + ')-1', '', ''],
    ['Con informe en los últimos 7 días', '=SUMPRODUCT((' + id + '<>"id")*(' + id + '<>"")*(' + col('último informe') + '>=' + semana + '))', '', ''],
    ['Funcionando con Shizuku', '=COUNTIF(' + permiso + ',"shizuku")', '', ''],
    ['Funcionando con root', '=COUNTIF(' + permiso + ',"root")', '', ''],
    ['No tienen Shizuku instalado', '=COUNTIF(' + permiso + ',"no_instalado")', '', ''],
    ['Shizuku instalado, pero sin activar', '=COUNTIF(' + permiso + ',"no_activo")', '', ''],
    ['Shizuku activo, pero sin dar permiso', '=COUNTIF(' + permiso + ',"sin_permiso")', '', ''],
    ['Con algún error anotado', '=COUNTA(' + col('último error') + ')-1', '', ''],
    ['', '', '', ''],
    ['Acción', 'Celulares que la usaron', 'Con algún fallo', 'Sin fallos'],
  ];
  ACCIONES.forEach(a => {
    const c = col(a + ' (bien / mal)');
    const n = filas.length + 1;
    filas.push([a, '=COUNTIF(' + c + ',"* / *")-1', '=B' + n + '-COUNTIF(' + c + ',"* / 0")', '=IF(B' + n + '=0,"",1-C' + n + '/B' + n + ')']);
  });
  r.getRange(1, 1, filas.length, 4).setValues(filas);
  [1, 11].forEach(n => r.getRange(n, 1, 1, 4).setFontWeight('bold').setBackground('#1F4E5F').setFontColor('white'));
  r.getRange(12, 4, ACCIONES.length, 1).setNumberFormat('0%');
  r.setColumnWidth(1, 280);
  r.setColumnWidths(2, 3, 170);
}

function abrirLibro() {
  return LIBRO ? SpreadsheetApp.openById(LIBRO) : SpreadsheetApp.getActiveSpreadsheet();
}

function hojaCelulares() {
  const libro = abrirLibro();
  let hoja = libro.getSheetByName(HOJA);
  if (!hoja) {
    hoja = libro.insertSheet(HOJA);
    hoja.getRange(1, 1, 1, COLUMNAS.length).setValues([COLUMNAS]).setFontWeight('bold');
    hoja.setFrozenRows(1);
  }
  return hoja;
}

function doPost(e) {
  let ok = false;
  const turno = LockService.getScriptLock();
  try {
    const cuerpo = e.postData.contents;
    if (cuerpo.length <= 8000 && turno.tryLock(20000)) ok = recibir(JSON.parse(cuerpo));
  } catch (error) {
    console.error(error);
  } finally {
    turno.releaseLock();
  }
  return ContentService.createTextOutput(JSON.stringify({ ok })).setMimeType(ContentService.MimeType.JSON);
}

function recibir(d) {
  const hoja = hojaCelulares();
  const id = String(d.borrar || d.id);
  if (!ID.test(id)) return false;
  const ultima = hoja.getLastRow();
  const ids = ultima > 1 ? hoja.getRange(2, 1, ultima - 1, 1).getValues().map(f => f[0]) : [];
  const i = ids.indexOf(id);

  if (d.borrar) {
    if (i >= 0) hoja.deleteRow(i + 2);
    return true;
  }
  if (!PERMISOS.includes(d.permiso)) return false;
  if (i < 0 && ids.length >= MAX_FILAS) return false;

  const ahora = Utilities.formatDate(new Date(), Session.getScriptTimeZone(), 'yyyy-MM-dd HH:mm');
  const primero = i >= 0 ? hoja.getRange(i + 2, 2).getDisplayValue() : ahora;
  const fila = [id, primero, ahora, texto(d.app, 20), texto(d.marca, 40), texto(d.modelo, 60), texto(d.android, 20),
    d.permiso, numero(d.memoriaMb), numero(d.libreMb)]
    .concat(ACCIONES.map(a => {
      const c = (d.acciones || {})[a];
      return c ? (numero(c.bien) || 0) + ' / ' + (numero(c.mal) || 0) : '';
    }), [texto((d.desactivadas || []).join(', '), 2000), texto(d.ultimoError, 200)]);
  // Como texto («@»), para que nada de lo recibido se ejecute como fórmula.
  hoja.getRange(i >= 0 ? i + 2 : ultima + 1, 1, 1, fila.length).setNumberFormat('@').setValues([fila]);
  return true;
}

function texto(v, max) {
  const t = v == null ? '' : String(v).replace(/[\u0000-\u001f]/g, ' ').slice(0, max);
  return /^[=+\-@]/.test(t) ? ' ' + t : t;
}

function numero(v) {
  return Number.isFinite(v) && v >= 0 ? Math.round(v) : '';
}
