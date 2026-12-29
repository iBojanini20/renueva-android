// Conduce la app real (WebView2) por su puerto de depuración.
import {spawn} from 'child_process';import fs from 'fs';
const [exe,out,puerto]=process.argv.slice(2);fs.mkdirSync(out,{recursive:true});
const app=spawn(exe,{env:{...process.env,WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:`--remote-debugging-port=${puerto}`,WEBVIEW2_USER_DATA_FOLDER:out+'/wv'}});
const dormir=ms=>new Promise(r=>setTimeout(r,ms));let ws,id=0;const pend=new Map(),consola=[];
const cdp=(m,p={})=>new Promise((r,j)=>{const i=++id;pend.set(i,[r,j]);ws.send(JSON.stringify({id:i,method:m,params:p}))});
const ev=async e=>{const r=await cdp('Runtime.evaluate',{expression:e,awaitPromise:true,returnByValue:true});if(r.exceptionDetails)throw new Error(JSON.stringify(r.exceptionDetails).slice(0,400));return r.result.value};
const foto=async n=>fs.writeFileSync(`${out}/${n}.png`,Buffer.from((await cdp('Page.captureScreenshot',{format:'png'})).data,'base64'));
const hasta=async(e,ms=20000)=>{const t=Date.now();while(Date.now()-t<ms){if(await ev(e))return;await dormir(100)}await foto('FALLO');throw new Error('no llegó: '+e+'\n'+await ev('document.querySelector("#paso").innerText'))};
const titulo=t=>hasta(`document.querySelector('h1')?.textContent===${JSON.stringify(t)}`);
const clic=async t=>{await hasta(`[...document.querySelectorAll('main button,nav button')].some(b=>b.textContent===${JSON.stringify(t)}&&!b.disabled&&!b.hidden)`);await ev(`[...document.querySelectorAll('main button,nav button')].find(b=>b.textContent===${JSON.stringify(t)}&&!b.disabled&&!b.hidden).click()`)};
const tocar=async()=>{await hasta(`!document.querySelector('#celular').disabled`);await ev(`document.querySelector('#celular').click()`)};
const escribir=t=>ev(`(()=>{const i=document.querySelector('input[type=text]');i.value='${t}';i.dispatchEvent(new Event('input'))})()`);
const empezar=async s=>{await ev(`(()=>{const x=document.querySelector('select');x.value='${s}'})()`);await clic('Empezar simulación');await titulo('Conecta tu celular');await clic('Buscar celular');await tocar();await clic('Buscarle un sistema nuevo')};
const error=()=>hasta(`!!document.querySelector('.aviso.mal.error')`).then(()=>ev(`document.querySelector('.aviso.mal.error').textContent`));
const revisar=async()=>{await clic('Continuar');await titulo('Antes de empezar');await ev(`document.querySelectorAll('input[type=checkbox]').forEach(c=>c.click())`)};
let mal=0;try{
 for(let i=0;i<360&&!ws;i++){try{const l=await(await fetch(`http://127.0.0.1:${puerto}/json`)).json();const p=l.find(x=>x.type==='page');if(p){ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise((r,j)=>{ws.onopen=r;ws.onerror=j})}}catch{ws=undefined}await dormir(250)}
 if(!ws)throw new Error(`la app no abrió en 90 s (código de salida: ${app.exitCode})`);
 ws.onmessage=m=>{const d=JSON.parse(m.data);if(d.id){const[r,j]=pend.get(d.id);pend.delete(d.id);d.error?j(new Error(d.error.message)):r(d.result)}else if(['Runtime.exceptionThrown','Log.entryAdded'].includes(d.method))consola.push(JSON.stringify(d.params).slice(0,300))};
 await cdp('Runtime.enable');await cdp('Log.enable');await cdp('Page.enable');
 const inicio='Dale un sistema nuevo a tu celular viejo';await titulo(inicio);await foto('01-inicio');
 await empezar('normal');await titulo('Tu celular es compatible');await foto('02-compatible');
 await clic('Continuar');await titulo('Antes de empezar');await foto('03-revision');
 console.log('Continuar apagado sin confirmar:',await ev(`[...document.querySelectorAll('main button')].find(b=>b.textContent==='Continuar').disabled`));
 await clic('Copiar al computador');await hasta(`document.body.innerText.includes('Se copiaron')`);
 await ev(`document.querySelectorAll('input[type=checkbox]').forEach(c=>c.click())`);await clic('Continuar');await titulo('Descargar el sistema');
 await clic('Descargar');await dormir(900);await foto('04-descarga');await clic('Cancelar');console.log('cancelar:',await error());
 await clic('Descargar');await titulo('Desbloquear el celular');await foto('05-desbloqueo');await escribir('BORRAR');await clic('Borrar y desbloquear');
 await titulo('Ahora confírmalo en el celular');await foto('06-confirmar');await tocar();await clic('Ya lo confirmé, comprobar');
 await titulo('Instalar el sistema');await escribir('INSTALAR');await clic('Empezar instalación');await titulo('Sigue en el celular');await dormir(700);await tocar();
 await hasta(`document.querySelector('#pantalla').textContent.includes('APPLY UPDATE')`);await foto('07-recovery');await tocar();await dormir(2200);await foto('08-instalando');
 await titulo('Tu celular tiene sistema nuevo');await foto('09-final');console.log('OK flujo completo');
 await clic('Volver al inicio');await titulo(inicio);
 await empezar('normal');await titulo('Tu celular es compatible');await ev(`document.querySelector('input[value=microg]').click()`);await revisar();await clic('Continuar');await titulo('Descargar el sistema');console.log('microG:',await ev(`document.querySelector('#paso p').innerText`));await clic('Volver al inicio');await titulo(inicio);
 await empezar('normal');await titulo('Tu celular es compatible');await clic('Usar mi archivo');await titulo('Usar mi propio sistema');await clic('Elegir archivo');await hasta(`!!document.querySelector('.suma')`);await foto('17-propio');
 const suma=await ev(`document.querySelector('.suma').value`);await escribir('abc');await clic('Comprobar y usar');console.log('sin suma:',await error());
 await escribir(suma);await clic('Comprobar y usar');await titulo('Antes de empezar');await ev(`document.querySelectorAll('input[type=checkbox]').forEach(c=>c.click())`);await clic('Continuar');await titulo('Descargar el sistema');await clic('Descargar');
 await titulo('Desbloquear el celular');await escribir('BORRAR');await clic('Borrar y desbloquear');await titulo('Ahora confírmalo en el celular');await tocar();await clic('Ya lo confirmé, comprobar');
 await titulo('Instalar el sistema');await escribir('INSTALAR');await clic('Empezar instalación');await titulo('Sigue en el celular');await foto('18-aviso-firma');await dormir(700);await tocar();await hasta(`document.querySelector('#pantalla').textContent.includes('APPLY UPDATE')`);await tocar();
 await titulo('Tu celular tiene sistema nuevo');console.log('OK archivo propio');await clic('Volver al inicio');await titulo(inicio);
 await ev(`(()=>{document.querySelector('select').value='normal'})()`);await clic('Empezar simulación');await titulo('Conecta tu celular');
 await clic('No lo reconoce');await titulo('Si Windows no reconoce tu celular');await foto('22-controladores');await hasta(`!!document.querySelector('#paso .aviso')`);console.log('controladores:',(await ev(`document.querySelector('#paso .aviso').textContent`)).replace(/\n+/g,' ').slice(0,90));
 await clic('Comprobar de nuevo');await titulo('Si Windows no reconoce tu celular');await clic('Volver');await titulo('Conecta tu celular');
 await clic('Buscarlo por su nombre');await titulo('Busca tu celular por su nombre');await escribir('Pixel 3a');await clic('Buscar');await hasta(`document.body.innerText.includes('código sargo')`);await foto('23-buscar');
 await clic('Ver si sirve');await titulo('Sí: Google Pixel 3a sirve');await hasta(`document.body.innerText.includes('Modo fastboot')&&document.body.innerText.includes('Con el celular apagado')`);console.log('botones en español:',(await ev(`[...document.querySelectorAll('#paso dd')].map(d=>d.textContent).find(t=>t.includes('Con el celular'))`)));await clic('Buscar otro');await titulo('Busca tu celular por su nombre');
 await escribir('SM-G960F');await clic('Buscar');await hasta(`document.body.innerText.includes('código starlte')`);await clic('Ver si sirve');await titulo('Renueva no puede instalarlo en Samsung Galaxy S9');console.log('buscar Samsung OK');await clic('Volver al inicio');await titulo(inicio);
 await empezar('samsung');await clic('Aligerar este celular');await titulo('Aligerar tu celular');await foto('15-aligerar');
 await hasta(`document.body.innerText.includes('Apps que no usas')`);console.log('apps sin uso (6 meses):',(await ev(`[...document.querySelectorAll('.lista label')].map(l=>l.innerText).filter(t=>t.includes('sin')).join(' | ')`)).replace(/\n/g,' '));
 await ev(`[...document.querySelectorAll('.lista label')].find(l=>l.innerText.startsWith('Juego')).click()`);
 await ev(`[...document.querySelectorAll('.lista label')].find(l=>l.innerText.startsWith('Bixby')).click()`);await clic('Aligerar');
 await titulo('Tu celular quedó más ligero');await foto('16-aligerado');console.log('aligerar:',(await ev(`document.querySelector('#paso').innerText`)).replace(/\n+/g,' | '));
 await clic('Guardar un respaldo en Documentos');await hasta(`document.body.innerText.includes('Respaldo guardado')`);console.log('respaldo OK');
 await clic('Hacer prueba de velocidad');await titulo('Comprobado: tu celular está optimizado');await foto('19-prueba');console.log('prueba:',(await ev(`document.querySelector('#paso').innerText`)).replace(/\n+/g,' | ').slice(0,170));
 await clic('Volver');await titulo('Aligerar tu celular');await clic('Deshacer los cambios');await titulo('Todo volvió a como estaba');console.log('OK deshacer');await clic('Volver al inicio');await titulo(inicio);
 await ev(`document.querySelector('select').value='samsung'`);await clic('Empezar simulación');await titulo('Conecta tu celular');await clic('Buscar celular');await tocar();await clic('Revisar cómo está');
 await titulo('Hay aplicaciones que debes revisar ya');await foto('24-revisar');console.log('revisar:',(await ev(`document.querySelector('#paso').innerText`)).replace(/\n+/g,' | '));
 await clic('Verla en el celular');await hasta(`document.body.innerText.includes('Mira la pantalla de tu celular')`);await ev(`[...document.querySelectorAll('h2')].find(x=>x.textContent==='Cómo está').scrollIntoView()`);await foto('25-revisar-medidas');
 await cdp('Emulation.setEmulatedMedia',{features:[{name:'prefers-color-scheme',value:'light'}]});await ev(`document.querySelector('main').scrollTop=0`);await foto('26-revisar-claro');await cdp('Emulation.setEmulatedMedia',{features:[]});console.log('OK revisar');await clic('Volver al inicio');await titulo(inicio);
 await ev(`document.querySelector('select').value='samsung'`);await clic('Empezar simulación');await titulo('Conecta tu celular');await clic('Buscar celular');await tocar();await foto('27-opciones');await clic('Llevar Renueva al celular');
 await titulo('Lleva Renueva a tu celular');await foto('28-llevar');await clic('Instalar y encender');await dormir(900);await foto('29-llevando');await titulo('Sigue en tu celular');await foto('30-listo');console.log('OK llevar al celular');await ev(`document.querySelector('#reiniciar').click()`);await titulo(inicio);
 for(const[s,t]of[['samsung','Renueva no puede instalarlo por ti'],['sin_sistema','Tu celular no es compatible']]){await empezar(s);await titulo(t);await foto('10-'+s);console.log('OK',s);await clic('Volver al inicio');await titulo(inicio)}
 for(const s of['bateria_baja','android_equivocado']){await empezar(s);await titulo('Tu celular es compatible');await revisar();await dormir(400);console.log('OK',s,'bloqueado:',await ev(`[...document.querySelectorAll('main button')].find(b=>b.textContent==='Continuar').disabled`));await foto('11-'+s);await clic('Volver al inicio');await titulo(inicio)}
 await empezar('descarga_danada');await titulo('Tu celular es compatible');await revisar();await clic('Continuar');await clic('Descargar');console.log('dañada:',await error());await clic('Volver al inicio');await titulo(inicio);
 await empezar('desbloqueo_rechazado');await titulo('Tu celular es compatible');await revisar();await clic('Continuar');await clic('Descargar');await titulo('Desbloquear el celular');await escribir('BORRAR');await clic('Borrar y desbloquear');console.log('rechazado:',await error());await foto('12-rechazado');
 await cdp('Emulation.setEmulatedMedia',{features:[{name:'prefers-color-scheme',value:'dark'}]});await foto('13-oscuro');
 await cdp('Emulation.setEmulatedMedia',{features:[]});await clic('Volver al inicio');await titulo(inicio);await clic('Preparar mi celular');await hasta(`['Faltan las herramientas de Google','Conecta tu celular'].includes(document.querySelector('h1')?.textContent)`);await foto('14-herramientas');console.log('OK celular real:',await ev(`document.querySelector('h1').textContent`));
}catch(e){mal=1;console.log('ERROR',e.message)}finally{console.log('consola:',consola.length,consola.slice(0,5).join('\n'));app.kill();process.exit(mal)}
