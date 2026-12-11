'use strict';
const REPO = 'ByBogdy/victory-bogdy';
const HOME = `https://github.com/${REPO}`;
const API = `https://api.github.com/repos/${REPO}`;
const BRANCH = 'experiment/amd-preload';
const BRANCHES = [BRANCH, 'main']; // Notices are published on either.
const FRESH = 20 * 60 * 1000; // GitHub answers 60 anonymous requests an hour, and the launcher shares them: one round is six.
const TEXT = {
  es: {
    skip: 'Ir al contenido', 'nav.live': 'En vivo', 'nav.fps': 'FPS', 'nav.history': 'Historia', 'nav.releases': 'Versiones', 'nav.install': 'Instalar', 'nav.status': 'Estado', 'nav.pc': 'PC de pruebas', 'pc.parts': 'Componentes', 'pc.setup': 'Configuración', 'pc.more': 'Todos los detalles',
    'hero.h': 'VIctory Bogdy para AMD y NVIDIA',
    'hero.p': 'Runtime de código abierto para Windows. V2.1 trae una ruta para AMD Radeon, probada en partida, y una ruta experimental para NVIDIA GeForce.',
    'report.h': 'Informes de rendimiento', 'report.p': 'Indica tu GPU, versión, ajustes y recorrido. Puedes pegar un fragmento depurado o adjuntar un log o una captura. Los informes y adjuntos son públicos.', 'report.cta': 'Enviar informe de rendimiento',
    'file.v20': 'V2.1 para AMD y NVIDIA experimental. La V2.0 sigue disponible como prelanzamiento.', 'file.v18': 'V2.0 (prelanzamiento) · ZIP para Ryzen e Intel desde Haswell',
    'hero.launcher': 'Descargar el launcher', 'hero.need': 'Necesitas tu propia copia autorizada del juego y tus tablas BCPack: el proyecto no incluye archivos del juego.',
    'tile.latest': 'Versión recomendada', 'tile.launcher': 'Launcher', 'tile.count': 'Versiones publicadas', 'tile.downloads': 'Descargas en GitHub', 'tile.stars': 'Estrellas',
    'live.h': 'En vivo desde GitHub', 'live.feed': 'Últimos cambios', 'live.news': 'Último aviso del proyecto', 'live.all': 'Todos los cambios', 'live.at': 'Actualizado a las ', 'live.load': 'Cargando…', 'live.fail': 'GitHub no responde ahora; se reintentará en unos minutos.',
    'live.commit': 'Cambio en el código', 'live.pr': 'Pull request', 'live.merged': 'integrado', 'live.open': 'abierto', 'live.closed': 'cerrado', 'live.release': 'Versión publicada', 'live.issues': 'Incidencias abiertas',
    'vram.h': 'Memoria gráfica (VRAM)', 'vram.p': 'Pico de uso de VRAM en las pruebas del mismo PC de 16 GB: la V2.1 deja margen frente a la V2.0.', 'vram.cap': 'Un solo PC. El porcentaje es el pico medido durante la sesión; con otra tarjeta, otra resolución u otros ajustes cambia.',
    'fps.h': 'FPS reales medidos', 'fps.p': 'Rango de FPS dentro del mundo en cada versión, en un solo PC y sin contar los fotogramas generados. Pasa por una barra para ver las condiciones.',
    'fps.cap': 'Son observaciones de partidas, no un benchmark controlado: las escenas, la carga y el modo de imagen cambian entre versiones. Compara solo dentro del mismo modo, y con cuidado.',
    'fps.table': 'Ver los datos en una tabla', 'fps.goal': 'Objetivo: 30', 'col.v': 'Versión', 'col.f': 'FPS reales', 'col.m': 'Modo de imagen', 'col.n': 'Condiciones',
    'history.h': 'Cómo empezamos y por dónde vamos', 'feat.h': 'Qué incluye el port',
    'rel.h': 'Versiones y descargas', 'rel.p': 'Leídas de GitHub, con el SHA-256 que publica GitHub para cada archivo. El launcher elige el ZIP para tu procesador y comprueba la descarga.',
    'rel.list': 'Historial de versiones', 'rel.all': 'Todas las versiones en GitHub', 'rel.open': 'Notas', 'rel.dl': 'descargas', 'rel.get': 'Descargar',
    'file.exe': 'Launcher para Windows', 'file.znver2': 'ZIP para AMD Zen 2 o posterior', 'file.generic': 'ZIP para Intel y AMD anteriores (sin probar jugando)', 'file.rec': 'Versión recomendada. Incluye Bogdy Menu (F2). Prepara los pipelines antes de jugar.', 'file.rec.x86-64-v3': 'Recomendada · V2.0 · ZIP para Ryzen e Intel desde Haswell (AMD probado, NVIDIA experimental)', 'nav.report': 'Reportar', 'hero.report': 'Reportar un fallo o rendimiento', 'report.bug': 'Reportar un fallo', 'file.prev': 'Beta anterior (22): para Intel y AMD antiguos (ZIP genérico) o para comparar.', 'file.rec.znver2': 'Recomendada · ZIP para AMD Zen 2 o posterior', 'file.rec.generic': 'Recomendada · ZIP para Intel y AMD anteriores', 'file.rec.x86-64-v3': 'Recomendada · ZIP para cualquier Ryzen e Intel desde Haswell', 'file.beta': 'Última beta: lo más nuevo, para quien quiera probarlo.',
    'inst.h': 'Cómo instalarlo', 'inst.need': 'Qué necesitas', 'inst.guide': 'Guía rápida completa', 'inst.trouble': 'Solución de problemas',
    'status.h': 'Estado del proyecto', 'status.p': 'AMD Radeon probado en partida. La ruta NVIDIA sigue en pruebas.', 'pc.h': 'PC de pruebas', 'pc.p': 'Ryzen 5 3600X, Radeon RX 9060 XT de 16 GB, 64 GB de RAM y Windows 11, con pantalla de 2560×1440. En otro equipo los resultados serán distintos.',
    'faq.h': 'Preguntas frecuentes',
    'foot.legal': 'Proyecto comunitario independiente bajo GPL-3.0-or-later. Sin afiliación ni respaldo de ninguna editora de videojuegos. Las marcas son de sus dueños.',
    'foot.credits': 'Créditos y procedencia del código', 'foot.assets': 'Aviso legal', 'foot.privacy': 'Esta página no usa cookies ni analíticas. Tu navegador consulta la API pública de GitHub para mostrar los datos en vivo y guarda en tu equipo el idioma y la última respuesta.',
  },
  en: {
    skip: 'Skip to content', 'nav.live': 'Live', 'nav.fps': 'FPS', 'nav.history': 'History', 'nav.releases': 'Releases', 'nav.install': 'Install', 'nav.status': 'Status', 'nav.pc': 'Test PC', 'pc.parts': 'Components', 'pc.setup': 'Settings', 'pc.more': 'Full details',
    'hero.h': 'VIctory Bogdy for AMD and NVIDIA',
    'hero.p': 'An open-source Windows runtime. V2.1 brings a gameplay-tested AMD Radeon path and an experimental NVIDIA GeForce path.',
    'report.h': 'Performance reports', 'report.p': 'Include your GPU, runtime version, settings and route. Paste a sanitized excerpt or attach a log or screenshot. Reports and attachments are public.', 'report.cta': 'Send a performance report',
    'file.v20': 'V2.1 for AMD and experimental NVIDIA. V2.0 remains available as a pre-release.', 'file.v18': 'V2.0 (pre-release) · ZIP for Ryzen and Intel since Haswell',
    'hero.launcher': 'Download the launcher', 'hero.need': 'You need your own authorized copy of the game and your BCPack tables: the project includes no game files.',
    'tile.latest': 'Recommended version', 'tile.launcher': 'Launcher', 'tile.count': 'Versions released', 'tile.downloads': 'GitHub downloads', 'tile.stars': 'Stars',
    'live.h': 'Live from GitHub', 'live.feed': 'Latest changes', 'live.news': 'Latest project notice', 'live.all': 'All changes', 'live.at': 'Updated at ', 'live.load': 'Loading…', 'live.fail': 'GitHub is not answering now; it will be tried again in a few minutes.',
    'live.commit': 'Code change', 'live.pr': 'Pull request', 'live.merged': 'merged', 'live.open': 'open', 'live.closed': 'closed', 'live.release': 'Version released', 'live.issues': 'Open issues',
    'vram.h': 'Graphics memory (VRAM)', 'vram.p': 'Peak VRAM use in the runs on the same 16 GB PC: V2.1 leaves headroom against V2.0.', 'vram.cap': 'One PC. The percentage is the peak measured during the session; another card, resolution or settings changes it.',
    'fps.h': 'Measured real FPS', 'fps.p': 'The in-world FPS range of each version, on one PC and without generated frames. Point at a bar to see the conditions.',
    'fps.cap': 'These are observations from play sessions, not a controlled benchmark: scenes, load and picture mode change between versions. Compare only within one mode, and with care.',
    'fps.table': 'See the data as a table', 'fps.goal': 'Goal: 30', 'col.v': 'Version', 'col.f': 'Real FPS', 'col.m': 'Picture mode', 'col.n': 'Conditions',
    'history.h': 'How it started and where it is', 'feat.h': 'What the port includes',
    'rel.h': 'Releases and downloads', 'rel.p': 'Read from GitHub, with the SHA-256 GitHub gives for each file. The launcher picks the ZIP for your processor and checks the download.',
    'rel.list': 'Version history', 'rel.all': 'All releases on GitHub', 'rel.open': 'Notes', 'rel.dl': 'downloads', 'rel.get': 'Download',
    'file.exe': 'Launcher for Windows', 'file.znver2': 'ZIP for AMD Zen 2 or newer', 'file.generic': 'ZIP for Intel and older AMD (not played yet)', 'file.rec': 'Recommended version. Includes Bogdy Menu (F2). Prepare the pipelines before playing.', 'file.rec.x86-64-v3': 'Recommended · V2.0 · ZIP for Ryzen and Intel since Haswell (AMD tested, NVIDIA experimental)', 'nav.report': 'Report', 'hero.report': 'Report a bug or performance', 'report.bug': 'Report a bug', 'file.prev': 'Previous beta (22): for Intel and older AMD (generic ZIP) or to compare.', 'file.rec.znver2': 'Recommended · ZIP for AMD Zen 2 or newer', 'file.rec.generic': 'Recommended · ZIP for Intel and older AMD', 'file.rec.x86-64-v3': 'Recommended · ZIP for any Ryzen and Intel since Haswell', 'file.beta': 'Latest beta: the newest, for those who want to try it.',
    'inst.h': 'How to install it', 'inst.need': 'What you need', 'inst.guide': 'Full quick start', 'inst.trouble': 'Troubleshooting',
    'status.h': 'Project status', 'status.p': 'Gameplay tested on AMD Radeon. The NVIDIA path remains experimental.', 'pc.h': 'Test PC', 'pc.p': 'Ryzen 5 3600X, Radeon RX 9060 XT 16 GB, 64 GB of RAM and Windows 11, with a 2560×1440 display. Results on another PC will differ.',
    'faq.h': 'Frequently asked questions',
    'foot.legal': 'Independent community project under GPL-3.0-or-later. Not affiliated with or endorsed by any game publisher. Trademarks belong to their owners.',
    'foot.credits': 'Credits and code provenance', 'foot.assets': 'Legal notice', 'foot.privacy': 'This page uses no cookies or analytics. Your browser asks the public GitHub API for the live data and keeps the language and the last answer on your device.',
  },
};

const $ = (s) => document.querySelector(s);
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e; };
const link = (href, text, cls) => { const a = el('a', cls, text); a.href = href.startsWith(`${HOME}/`) ? href : HOME; return a; };
const svg = (tag, attrs, text) => { const e = document.createElementNS('http://www.w3.org/2000/svg', tag); for (const k in attrs) e.setAttribute(k, attrs[k]); if (text !== undefined) e.textContent = text; return e; };
const saved = (k) => { try { return localStorage.getItem(k); } catch { return null; } };
const save = (k, v) => { try { localStorage.setItem(k, v); } catch { /* private window or full */ } };

let lang = saved('lang') === 'es' ? 'es' : 'en'; // English unless the visitor chose Spanish.
// What GitHub answered: { at, repo, releases, commits, items, notices }; `failed` after a round without an answer.
let live = null;
let failed = false;
try { live = JSON.parse(saved('live')); } catch { /* none */ }
if (!live || !Array.isArray(live.releases)) live = null;
// A copy saved before the recommended version was out would show the previous one: ask GitHub again.
if (live && !live.releases.some((r) => r.tag === RECOMMENDED)) live = null;

const t = (k) => TEXT[lang][k] ?? k;
const pick = (pair) => pair[lang === 'es' ? 0 : 1];
const locale = () => (lang === 'es' ? 'es-ES' : 'en-GB');
const num = (n) => n.toLocaleString(locale(), { maximumFractionDigits: 2 });
const day = (iso) => new Date(iso.length === 10 ? `${iso}T12:00:00Z` : iso).toLocaleDateString(locale(), { day: 'numeric', month: 'long', year: 'numeric' });
const moment = (iso) => new Date(iso).toLocaleString(locale(), { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
const range = (f) => (f.lo === f.hi ? num(f.lo) : `${num(f.lo)}–${num(f.hi)}`);

function tip(event, text) {
  const box = $('#tip');
  if (!text) { box.hidden = true; return; }
  box.textContent = text; box.hidden = false;
  const r = event.currentTarget.getBoundingClientRect();
  box.style.left = `${Math.min(Math.max(8, r.left + r.width / 2 - box.offsetWidth / 2), window.innerWidth - box.offsetWidth - 8)}px`;
  box.style.top = `${Math.max(8, r.top - box.offsetHeight + 24)}px`;
}

function drawVram() {
  const W = 1000, rowH = 56, T = 16, L = 90, R = 24, H = T + rowH * VRAM.length + 36;
  const x = (v) => L + (W - L - R) * (v / 100);
  const s = svg('svg', { viewBox: `0 0 ${W} ${H}`, role: 'group', 'aria-label': t('vram.h') });
  for (const v of [0, 25, 50, 75, 100]) {
    s.append(svg('line', { x1: x(v), x2: x(v), y1: T - 6, y2: H - 28, class: v === 100 ? 'goal' : 'grid' }), svg('text', { x: x(v), y: H - 10, 'text-anchor': 'middle' }, `${v}%`));
  }
  VRAM.forEach((r, i) => {
    const y = T + i * rowH, text = `${r.v}: ${r.lo === r.hi ? r.lo : `${r.lo}-${r.hi}`}%\n${r[lang]}`;
    const g = svg('g', { class: 'hit', tabindex: 0, role: 'img', 'aria-label': text });
    g.append(svg('text', { x: L - 12, y: y + 28, 'text-anchor': 'end', class: 'val' }, r.v),
      svg('rect', { class: 'bar', x: L, y: y + 8, width: x(r.hi) - L, height: 30, rx: 5 }),
      svg('text', { x: x(r.hi) - 10, y: y + 28, 'text-anchor': 'end', class: 'val' }, `${r.lo === r.hi ? r.lo : `${r.lo}-${r.hi}`}%`));
    g.addEventListener('pointerenter', (e) => tip(e, text)); g.addEventListener('pointerleave', (e) => tip(e));
    g.addEventListener('focus', (e) => tip(e, text)); g.addEventListener('blur', (e) => tip(e));
    s.append(g);
  });
  $('#vram-chart').replaceChildren(s);
}

function drawChart() {
  const W = 1000, H = 330, L = 34, R = 8, T = 34, B = 48, top = 36;
  const y = (v) => T + (H - T - B) * (1 - v / top);
  const step = (W - L - R) / FPS.length;
  const s = svg('svg', { viewBox: `0 0 ${W} ${H}`, role: 'group', 'aria-label': t('fps.h') });
  for (const v of [0, 10, 20, 30]) {
    s.append(svg('line', { x1: L, x2: W - R, y1: y(v), y2: y(v), class: v === 30 ? 'goal' : 'grid' }), svg('text', { x: L - 8, y: y(v) + 4, 'text-anchor': 'end' }, v));
  }
  s.append(svg('text', { x: W - R, y: y(30) - 7, 'text-anchor': 'end' }, t('fps.goal')));
  MODES.forEach((m, i) => {
    const first = FPS.findIndex((f) => f.m === i), count = FPS.filter((f) => f.m === i).length, x = L + first * step;
    if (first > 0) s.append(svg('line', { x1: x, x2: x, y1: T, y2: H - 8, class: 'grid' }));
    s.append(svg('text', { x: x + (count * step) / 2, y: H - 8, 'text-anchor': 'middle' }, m[lang]));
  });
  FPS.forEach((f, i) => {
    const x = L + i * step, c = x + step / 2, hi = y(f.hi), h = Math.max(6, y(f.lo) - hi);
    const text = `${/^\d/.test(f.v) ? 'Beta ' : ''}${f.v}: ${range(f)} FPS\n${f[lang]}`;
    const g = svg('g', { class: 'hit', tabindex: 0, role: 'img', 'aria-label': text });
    g.append(svg('rect', { class: 'area', x: x + 1, y: T, width: step - 2, height: H - T - 26, rx: 6 }),
      svg('rect', { class: 'bar', x: c - 9, y: hi, width: 18, height: h, rx: Math.min(4, h / 2) }),
      svg('text', { x: c, y: H - 30, 'text-anchor': 'middle', class: 'val' }, f.v));
    g.addEventListener('pointerenter', (e) => tip(e, text)); g.addEventListener('pointerleave', (e) => tip(e));
    g.addEventListener('focus', (e) => tip(e, text)); g.addEventListener('blur', (e) => tip(e));
    s.append(g);
  });
  $('#chart').replaceChildren(s);
  const head = el('tr'); for (const k of ['col.v', 'col.f', 'col.m', 'col.n']) head.append(el('th', '', t(k)));
  $('#fps-table').replaceChildren(head, ...FPS.map((f) => { const tr = el('tr'); tr.append(el('td', 'n', /^\d/.test(f.v) ? `beta.${f.v}` : f.v), el('td', 'n', range(f)), el('td', '', MODES[f.m][lang]), el('td', '', f[lang])); return tr; }));
}

const total = (r) => r.assets.reduce((n, a) => n + a.n, 0);
const key = (tag) => (tag.match(/\d+/g) || []).map(Number);
const newestFirst = (a, b) => { const x = key(a.tag), z = key(b.tag); for (let i = 0; i < 6; i++) if ((x[i] ?? 0) !== (z[i] ?? 0)) return (z[i] ?? 0) - (x[i] ?? 0); return 0; };
const releaseUrl = (tag) => `${HOME}/releases/tag/${encodeURIComponent(tag)}`;

function fileRow(release, asset, what) {
  const row = el('div', 'file'), name = el('div', '', t(what));
  name.append(el('small', '', `${release.tag} · ${asset.name} · ${num(Math.round(asset.size / 1048576 * 10) / 10)} MB · ${num(asset.n)} ${t('rel.dl')}`));
  row.append(name, link(asset.url, t('rel.get'), 'btn'));
  if (asset.sha) row.append(el('code', '', asset.sha));
  return row;
}

function drawReleases() {
  if (!live) { $('#rel-list').replaceChildren(el('p', 'sub', t(failed ? 'live.fail' : 'live.load'))); $('#files').replaceChildren(); return; }
  const sorted = [...live.releases].sort(newestFirst);
  const betas = sorted.filter((r) => /^v[\d.]+-beta\./.test(r.tag)), launchers = sorted.filter((r) => r.tag.startsWith('launcher-v'));
  const files = [];
  if (launchers[0]) {
    $('#t-launcher').textContent = launchers[0].tag.slice('launcher-v'.length);
    $('[data-launcher]').href = releaseUrl(launchers[0].tag);
    const exe = launchers[0].assets.find((a) => a.name.endsWith('.exe'));
    if (exe) files.push(fileRow(launchers[0], exe, 'file.exe'));
  }
  // The recommended version (data.js RECOMMENDED): the one that runs best, shown before the newest beta.
  const previous = sorted.find((r) => r.tag === 'v2.0.0');
  const rec = sorted.find((r) => r.tag === RECOMMENDED) || previous;
  if (rec && rec !== betas[0]) {
    if (rec.tag === RECOMMENDED) files.push(el('p', 'sub', t('file.v20')));
    for (const kind of ['x86-64-v3', 'znver2', 'generic']) {
      const zip = rec.assets.find((a) => a.name.endsWith(`-${kind}.zip`));
      if (zip) files.push(fileRow(rec, zip, `file.rec.${kind}`));
    }
    const previousZip = previous !== rec && previous?.assets.find((a) => a.name.endsWith('-x86-64-v3.zip'));
    if (previousZip) files.push(fileRow(previous, previousZip, 'file.v18'));
    if (betas[0]) files.push(el('p', 'sub', t('file.beta')));
  }
  if (betas[0]) {
    $('#t-latest').textContent = rec && !/-beta\./.test(rec.tag) ? rec.tag.slice(1) : betas[0].tag.replace(/^v[\d.]+-/, '');
    // When the newest beta is also the recommended one, say so on its rows.
    const newestIsRec = rec && rec === betas[0];
    if (newestIsRec) files.push(el('p', 'sub', t('file.rec')));
    for (const kind of ['znver2', 'generic']) {
      const zip = betas[0].assets.find((a) => a.name.endsWith(`-${kind}.zip`));
      if (zip) files.push(fileRow(betas[0], zip, newestIsRec ? `file.rec.${kind}` : `file.${kind}`));
    }
  }
  $('#files').replaceChildren(...files);
  $('#t-count').textContent = num(sorted.length);
  $('#t-downloads').textContent = num(sorted.reduce((n, r) => n + total(r), 0));
  const most = Math.max(1, ...sorted.map(total));
  $('#rel-list').replaceChildren(...[...sorted].sort((a, b) => b.at.localeCompare(a.at)).map((r) => {
    const row = el('div', 'rel'), bar = svg('svg', { viewBox: '0 0 100 8', preserveAspectRatio: 'none', 'aria-hidden': 'true' });
    bar.append(svg('rect', { x: 0, y: 0, height: 8, width: Math.max(1, (total(r) / most) * 100) }));
    const n = el('span', 'num', num(total(r))); n.title = t('rel.dl');
    row.append(el('b', '', r.tag), el('span', '', day(r.at)), bar, n, link(releaseUrl(r.tag), t('rel.open')));
    return row;
  }));
}

function drawLive() {
  $('#live-at').textContent = live ? t('live.at') + new Date(live.at).toLocaleTimeString(locale(), { hour: '2-digit', minute: '2-digit' }) + (failed ? ` · ${t('live.fail')}` : '') : t(failed ? 'live.fail' : 'live.load');
  $('#issues-link').textContent = live ? `${t('live.issues')}: ${num(live.issues)}` : t('live.issues');
  if (!live) return;
  $('#t-stars').textContent = num(live.stars);
  const feed = [
    ...live.commits.map((c) => ({ at: c.at, text: c.text, url: c.url, what: `${t('live.commit')} ${c.sha}` })),
    ...live.pulls.map((p) => ({ at: p.at, text: p.text, url: p.url, what: `${t('live.pr')} #${p.n}, ${t(`live.${p.state}`)}` })),
    ...live.releases.map((r) => ({ at: r.at, text: r.tag, url: releaseUrl(r.tag), what: t('live.release') })),
  ].sort((a, b) => b.at.localeCompare(a.at)).slice(0, 9);
  $('#feed').replaceChildren(...feed.map((f) => { const li = el('li'); li.append(link(f.url, f.text), el('small', '', `${f.what} · ${moment(f.at)}`)); return li; }));
  // The notice is Discord's markdown: its marks go, headings and lists stay.
  const notice = (live.notice[lang] || '').split('\n').map((l) => l.trim()).filter(Boolean);
  $('#news').replaceChildren(...notice.map((l, i) => el('p', /^[-•*] /.test(l) ? 'li' : i === 0 || l.startsWith('#') ? 't' : '',
    l.replace(/^#+\s*/, '').replace(/^[-*] /, '• ').replace(/\[([^\]]+)\]\(<?([^)>]+)>?\)/g, '$1').replace(/\*\*|__|`/g, '').replace(/<(https?:[^>]+)>/g, '$1'))));
}

function render() {
  document.documentElement.lang = lang;
  document.querySelectorAll('[data-t]').forEach((e) => { e.textContent = t(e.dataset.t); });
  document.querySelectorAll('a[data-es]').forEach((a) => { a.href = a.dataset[lang]; });
  document.querySelectorAll('[data-lang]').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.lang === lang)));
  $('#timeline').replaceChildren(...TIMELINE.map((i) => { const li = el('li'), time = el('time', '', day(i.d)), div = el('div'); time.dateTime = i.d; div.append(el('b', '', i[lang][0]), el('p', '', i[lang][1])); li.append(time, div); return li; }));
  $('#feats').replaceChildren(...FEATURES.map((f) => { const div = el('div'); div.append(el('dt', '', pick(f)[0]), el('dd', '', pick(f)[1])); return div; }));
  $('#steps').replaceChildren(...STEPS.map((s) => el('li', '', pick(s))));
  $('#needs').replaceChildren(...NEEDS.map((s) => el('li', '', pick(s))));
  $('#states').replaceChildren(...STATES.map(([kind, es, en, textEs, textEn]) => { const li = el('li'); li.append(el('i', kind, `${{ ok: '✓', wip: '◐', no: '○' }[kind]} ${pick([es, en])}`), el('span', '', pick([textEs, textEn]))); return li; }));
  const specs = (rows) => rows.map(([k, v]) => { const div = el('div'); div.append(el('dt', '', pick(k)), el('dd', '', pick(v))); return div; });
  $('#pc-parts').replaceChildren(...specs(PC_PARTS));
  $('#pc-setup').replaceChildren(...specs(PC_SETUP));
  $('#faqs').replaceChildren(...FAQ.map((f) => { const d = el('details'); d.append(el('summary', '', pick(f)[0]), el('p', '', pick(f)[1])); return d; }));
  drawChart(); drawVram(); drawReleases(); drawLive();
}

async function ask(path) {
  const r = await fetch(`${API}${path}`, { headers: { Accept: 'application/vnd.github+json' } });
  if (!r.ok) throw new Error(String(r.status));
  return r.json();
}

async function notice(lists, which) {
  const wanted = new RegExp(`^\\d{4}\\.${which}\\.md$`);
  const newest = lists.flatMap((list, i) => list.filter((f) => wanted.test(f.name)).map((f) => `${f.name} ${BRANCHES[i]}`)).sort().pop();
  if (!newest) return '';
  const [file, branch] = newest.split(' ');
  const r = await fetch(`https://raw.githubusercontent.com/${REPO}/${branch}/docs/updates/${file}`);
  return r.ok ? (await r.text()).slice(0, 4000) : '';
}

async function refresh() {
  if (live && Date.now() - live.at < FRESH) return;
  try {
    const [repo, releases, commits, items, ...updates] = await Promise.all([ask(''), ask('/releases?per_page=100'), ask(`/commits?sha=${BRANCH}&per_page=12`), ask('/issues?state=all&per_page=60'), ...BRANCHES.map((b) => ask(`/contents/docs/updates?ref=${b}`))]);
    const [es, en] = await Promise.all([notice(updates, 'es'), notice(updates, 'en')]);
    const owner = REPO.split('/')[0];
    // Pull requests of the project's owner only, and other people's issues only as a count: what
    // anyone can write on GitHub is not repeated here.
    live = {
      at: Date.now(), stars: repo.stargazers_count, notice: { es, en },
      issues: items.filter((i) => !i.pull_request && i.state === 'open').length,
      releases: releases.filter((r) => !r.draft).map((r) => ({ tag: r.tag_name, at: r.published_at, assets: r.assets.map((a) => ({ name: a.name, size: a.size, n: a.download_count, url: a.browser_download_url, sha: a.digest || '' })) })),
      commits: commits.filter((c) => c.parents.length === 1).map((c) => ({ sha: c.sha.slice(0, 7), at: c.commit.committer.date, text: c.commit.message.split('\n')[0], url: c.html_url })),
      pulls: items.filter((i) => i.pull_request && i.user.login === owner).map((i) => ({ n: i.number, at: i.pull_request.merged_at || i.closed_at || i.created_at, text: i.title, url: i.html_url, state: i.pull_request.merged_at ? 'merged' : i.state })),
    };
    failed = false; save('live', JSON.stringify(live));
  } catch { failed = true; }
  drawReleases(); drawLive();
}

document.querySelectorAll('[data-lang]').forEach((b) => b.addEventListener('click', () => { lang = b.dataset.lang; save('lang', lang); render(); }));
render();
refresh();
setInterval(() => { if (!document.hidden) refresh(); }, 60 * 1000 * 5);
document.addEventListener('visibilitychange', () => { if (!document.hidden) refresh(); });
