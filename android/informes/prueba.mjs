// Prueba del receptor sin Google: node android/informes/prueba.mjs
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const filas = [];
const rango = (f, c, n = 1, m = 1) => ({
  getValues: () => filas.slice(f - 1, f - 1 + n).map(x => x.slice(c - 1, c - 1 + m)),
  getDisplayValue: () => filas[f - 1][c - 1],
  setValues(v) { v.forEach((x, i) => { filas[f - 1 + i] = [...x]; }); return this; },
  setNumberFormat() { return this; },
  setFontWeight() { return this; },
});
const hoja = { getRange: rango, getLastRow: () => filas.length, deleteRow: f => filas.splice(f - 1, 1), setFrozenRows() {} };
let creada = false;
const ctx = vm.createContext({
  console: { error() {} },
  LockService: { getScriptLock: () => ({ tryLock: () => true, releaseLock() {} }) },
  ContentService: { MimeType: {}, createTextOutput: t => ({ setMimeType: () => t }) },
  SpreadsheetApp: { getActiveSpreadsheet: () => ({ getSheetByName: () => (creada ? hoja : null), insertSheet: () => { creada = true; return hoja; } }) },
  Utilities: { formatDate: () => '2026-12-29 10:00' },
  Session: { getScriptTimeZone: () => 'UTC' },
});
vm.runInContext(readFileSync(new URL('./receptor.gs', import.meta.url), 'utf8'), ctx);
const enviar = c => JSON.parse(ctx.doPost({ postData: { contents: typeof c === 'string' ? c : JSON.stringify(c) } })).ok;

const id = '123e4567-e89b-42d3-a456-426614174000';
const base = { id, app: '0.2', marca: 'samsung', modelo: 'SM-A205U', android: '10', permiso: 'shizuku', memoriaMb: 2800,
  acciones: { optimizar: { bien: 1, mal: 0 } }, desactivadas: ['com.facebook.system'], ultimoError: '=IMPORTXML("x")' };
assert.equal(enviar(base), true);
assert.equal(enviar({ ...base, acciones: { optimizar: { bien: 2, mal: 1 } } }), true);
assert.equal(filas.length, 2, 'un celular ocupa una sola fila');
assert.equal(filas[1][filas[0].indexOf('optimizar (bien / mal)')], '2 / 1');
assert.ok(!filas[1].at(-1).startsWith('='), 'nada se guarda como fórmula');
assert.equal(enviar('no es json'), false);
assert.equal(enviar({ ...base, id: 'x' }), false);
assert.equal(enviar({ ...base, permiso: 'otro' }), false);
assert.equal(enviar('x'.repeat(9000)), false);
assert.equal(enviar({ borrar: id }), true);
assert.equal(filas.length, 1, 'borrar quita la fila');
console.log('receptor: bien');
