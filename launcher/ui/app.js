// SPDX-License-Identifier: GPL-3.0-or-later
// VIctory Bogdy launcher front end. Everything shown from the network is set as text, never as HTML.
const T = window.__TAURI__;
const invoke = T.core.invoke;
const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];

const STRINGS = {
  es: {
    'nav.play': 'Jugar', 'nav.versions': 'Versiones', 'nav.settings': 'Ajustes', 'nav.news': 'Noticias',
    'hero.sub': 'Port experimental para AMD', 'play.version': 'Versión', 'play.picture': 'Imagen', 'play.button': 'JUGAR',
    'pic.1440': '1440p (escena 1080p) · recomendado', 'pic.native': '1440p nativo', 'pic.fsr': 'Series S + AMD FSR',
    'pic.s': 'Series S sin FSR', 'pic.x': 'Series X (por defecto del juego)', 'pic.1080fsr': '1440p (escena 1080p) + AMD FSR (+FG)',
    's.rt': 'Ray tracing (experimental)', 'settings.rtnote': 'Más calidad de luz, sombras y reflejos; cuesta unos 5 FPS. La primera vez prepara sus shaders.',
    'settings.rtwins': 'El ray tracing está activado: el modo de prueba no se usa.', 'settings.rtmissing': 'La versión elegida no tiene ray tracing: arranca sin él.',
    rtPreparing: 'Ray tracing: primero se preparan sus shaders (puede tardar unos minutos), luego arranca el juego.',
    'versions.title': 'Versiones', 'versions.all': 'Todas', 'versions.releases': 'Releases', 'versions.betas': 'Betas',
    'versions.installed': 'Instaladas', 'versions.refresh': 'Actualizar', loading: 'Cargando…',
    'settings.title': 'Ajustes', 'settings.folders': 'Carpetas', 'settings.game': 'Carpeta del juego (con game_scarlett_master.exe)',
    'settings.tables': 'Tablas de texturas BCPack (tuyas, no incluidas)', pick: 'Elegir…', findTables: 'Buscar',
    'tables.copied': 'Tablas BCPack encontradas y colocadas: ', 'tables.ok': 'Tablas BCPack correctas.', 'tables.invalid': 'Ese archivo no es una tabla BCPack válida (tamaño o contenido). Elige tu archivo bcpack-tables.bin.', 'tables.missing': 'No se encontraron tus tablas BCPack. No vienen con el proyecto (no se pueden redistribuir): necesitas tu propio archivo bcpack-tables.bin. Déjalo en Descargas, el Escritorio, Documentos o la carpeta del juego y pulsa «Buscar», o elígelo con «Elegir…».',
    'open.game': 'Abrir juego', 'open.versions': 'Abrir versiones', 'open.logs': 'Abrir registros',
    'settings.picture': 'Imagen y texturas', 'settings.fsrq': 'Calidad AMD FSR', 'q.quality': 'Calidad', 'q.balanced': 'Equilibrado',
    'q.performance': 'Rendimiento', 'settings.fg': 'Generación de fotogramas (Series S + FSR)', off: 'Apagada',
    'settings.aniso': 'Filtrado de texturas', 'aniso.game': 'El del juego', 'aniso.16': '16x anisotrópico',
    'settings.room': 'Espacio para texturas (% de la VRAM)', 'settings.reserve': 'Reserva de VRAM (MiB)',
    'settings.game.h': 'Juego', 's.fps': 'FPS arriba', 's.panel': 'Panel de estadísticas', 's.full': 'Pantalla completa',
    's.mouse': 'Capturar ratón', 's.ime': 'Teclado en inglés', 's.discord': 'Discord Rich Presence',
    's.skip': 'Saltar preparación de shaders', reset: 'Recomendado', 'settings.note': 'Son los mismos ajustes que el menú F1 dentro del juego.',
    'news.title': 'Noticias',
    install: 'Instalar', installed: 'Instalada', remove: 'Quitar', notes: 'Notas de la versión', beta: 'BETA', release: 'RELEASE',
    noZip: 'Sin paquete verificable', downloading: 'Descargando', extracting: 'Comprobando y descomprimiendo',
    'chk.game': 'Carpeta del juego', 'chk.tables': 'Tablas de texturas', 'chk.pwsh': 'PowerShell 7', 'chk.version': 'Versión instalada',
    noVersion: 'Instala una versión en «Versiones»', started: 'Arrancando el juego… se abre su consola.',
    saved: 'Guardado', updateAvail: 'Hay un launcher nuevo: ', openReleases: 'Abrir descargas', removeAsk: '¿Quitar esta versión instalada?',
    netErr: 'No se pudo contactar con GitHub: ', none: 'No hay versiones en esta lista.',
    latest: 'MÁS RECIENTE', newVersion: 'Hay una versión nueva: ', installNew: 'Instalar', 'settings.exp': 'Modo de prueba (avanzado)', 'exp.none': 'Ninguno (recomendado)', 'settings.expnote': 'Activa un conjunto de opciones de la versión elegida para comparar rendimiento. Déjalo en «Ninguno» para jugar normal.',
  },
  en: {
    'nav.play': 'Play', 'nav.versions': 'Versions', 'nav.settings': 'Settings', 'nav.news': 'News',
    'hero.sub': 'Experimental AMD port', 'play.version': 'Version', 'play.picture': 'Picture', 'play.button': 'PLAY',
    'pic.1440': '1440p (1080p scene) · recommended', 'pic.native': 'Native 1440p', 'pic.fsr': 'Series S + AMD FSR',
    'pic.s': 'Series S without FSR', 'pic.x': 'Series X (game default)', 'pic.1080fsr': '1440p (1080p scene) + AMD FSR (+FG)',
    's.rt': 'Ray tracing (experimental)', 'settings.rtnote': 'Better light, shadows and reflections; costs about 5 FPS. The first time it prepares its shaders.',
    'settings.rtwins': 'Ray tracing is on: the test mode is not used.', 'settings.rtmissing': 'The chosen version has no ray tracing: it starts without it.',
    rtPreparing: 'Ray tracing: its shaders are prepared first (this can take a few minutes), then the game starts.',
    'versions.title': 'Versions', 'versions.all': 'All', 'versions.releases': 'Releases', 'versions.betas': 'Betas',
    'versions.installed': 'Installed', 'versions.refresh': 'Refresh', loading: 'Loading…',
    'settings.title': 'Settings', 'settings.folders': 'Folders', 'settings.game': 'Game folder (holding game_scarlett_master.exe)',
    'settings.tables': 'BCPack texture tables (yours, not included)', pick: 'Choose…', findTables: 'Find',
    'tables.copied': 'BCPack tables found and put in place: ', 'tables.ok': 'BCPack tables are fine.', 'tables.invalid': 'That file is not a valid BCPack table file (size or content). Choose your bcpack-tables.bin.', 'tables.missing': 'Your BCPack tables were not found. They do not come with the project (they cannot be redistributed): you need your own bcpack-tables.bin. Leave it in Downloads, Desktop, Documents or the game folder and press Find, or pick it with Choose….',
    'open.game': 'Open game', 'open.versions': 'Open versions', 'open.logs': 'Open logs',
    'settings.picture': 'Picture and textures', 'settings.fsrq': 'AMD FSR quality', 'q.quality': 'Quality', 'q.balanced': 'Balanced',
    'q.performance': 'Performance', 'settings.fg': 'Frame generation (Series S + FSR)', off: 'Off',
    'settings.aniso': 'Texture filtering', 'aniso.game': "The game's own", 'aniso.16': '16x anisotropic',
    'settings.room': 'Room for textures (% of VRAM)', 'settings.reserve': 'VRAM reserve (MiB)',
    'settings.game.h': 'Game', 's.fps': 'FPS at the top', 's.panel': 'Stats panel', 's.full': 'Fullscreen',
    's.mouse': 'Capture the mouse', 's.ime': 'English keyboard', 's.discord': 'Discord Rich Presence',
    's.skip': 'Skip shader preparation', reset: 'Recommended', 'settings.note': 'These are the same settings as the in-game F1 menu.',
    'news.title': 'News',
    install: 'Install', installed: 'Installed', remove: 'Remove', notes: 'Release notes', beta: 'BETA', release: 'RELEASE',
    noZip: 'No verifiable package', downloading: 'Downloading', extracting: 'Checking and extracting',
    'chk.game': 'Game folder', 'chk.tables': 'Texture tables', 'chk.pwsh': 'PowerShell 7', 'chk.version': 'Installed version',
    noVersion: 'Install a version in "Versions"', started: 'Starting the game… its console opens.',
    saved: 'Saved', updateAvail: 'A new launcher is available: ', openReleases: 'Open downloads', removeAsk: 'Remove this installed version?',
    netErr: 'Could not reach GitHub: ', none: 'No versions in this list.',
    latest: 'LATEST', newVersion: 'A newer version is available: ', installNew: 'Install', 'settings.exp': 'Test mode (advanced)', 'exp.none': 'None (recommended)', 'settings.expnote': 'Turns on a set of options of the chosen version to compare performance. Leave it on None to play normally.',
  },
};
let lang = (() => { try { return localStorage.getItem('lang') || 'es'; } catch { return 'es'; } })();
const t = (k) => STRINGS[lang][k] ?? STRINGS.es[k] ?? k;

let state = null;
let releases = [];
let filter = 'all';
const busy = new Set();

function applyLang() {
  document.documentElement.lang = lang;
  $$('[data-i18n]').forEach((el) => { el.textContent = t(el.dataset.i18n); });
  $$('.lang button').forEach((b) => b.classList.toggle('active', b.dataset.lang === lang));
  renderChecks(); renderReleases();
}

function toast(msg, kind = '') {
  const el = $('#toast');
  el.textContent = msg; el.className = `toast ${kind}`; el.hidden = false;
  clearTimeout(toast.timer); toast.timer = setTimeout(() => { el.hidden = true; }, 4500);
}

function show(view) {
  $$('.nav[data-view]').forEach((b) => b.classList.toggle('active', b.dataset.view === view));
  $$('.view').forEach((v) => v.classList.toggle('active', v.id === `view-${view}`));
  if (view === 'versions' && !releases.length) loadReleases();
  if (view === 'news') loadNews();
}

function renderChecks() {
  if (!state) return;
  const box = $('#checks'); box.replaceChildren();
  const items = [
    [state.game_ok, 'chk.game', 'settings'], [state.tables_ok, 'chk.tables', 'settings'],
    [state.pwsh_ok, 'chk.pwsh', null], [state.installed.length > 0, 'chk.version', 'versions'],
  ];
  for (const [ok, key, go] of items) {
    const c = document.createElement('div');
    c.className = `chip ${ok ? 'ok' : 'bad'}`;
    c.append(document.createElement('i'), document.createTextNode(t(key)));
    if (!ok && go) c.onclick = () => show(go);
    box.append(c);
  }
  const sel = $('#play-version'); const keep = state.config.selected; sel.replaceChildren();
  const tags = [...state.installed].reverse();
  if (!tags.length) { const o = new Option(t('noVersion'), ''); sel.append(o); }
  for (const tag of tags) sel.append(new Option(tag, tag));
  if (tags.includes(keep)) sel.value = keep;
  $('#btn-play').disabled = !(state.game_ok && state.pwsh_ok && tags.length);
}

function renderSettings() {
  const s = state.settings;
  $('#play-picture').value = s.VICTORY_MENU_PICTURE || '1080p-to-1440p';
  $$('select[data-key]').forEach((el) => { el.value = s[el.dataset.key] ?? el.options[0].value; });
  $$('input[type=checkbox][data-key]').forEach((el) => {
    const v = s[el.dataset.key];
    el.checked = v === undefined ? (el.dataset.key === 'VICTORY_FPS_LINE' || el.dataset.key === 'VICTORY_DISCORD_PRESENCE') : v === el.dataset.on;
  });
  $('#game-dir').value = state.config.game_dir; $('#tables-path').value = state.config.tables_path;
  $('#skip-prep').checked = state.config.skip_preparation;
  $('#ray-tracing').checked = state.config.ray_tracing;
  renderRtNotes();
  $('#texture-room').value = state.config.texture_room; $('#texture-room-v').textContent = `${state.config.texture_room} %`;
  $('#texture-reserve').value = state.config.texture_reserve_mb; $('#texture-reserve-v').textContent = `${state.config.texture_reserve_mb} MiB`;
  $('#launcher-version').textContent = `Launcher v${state.launcher_version}`;
}

// The chosen version's comparison sets (its PLAY_AMD.ps1); ray tracing needs its 'rt-lite'.
let versionSets = null;

async function loadExperiments() {
  const sel = $('#experiment'); if (!sel || !state) return;
  const tag = $('#play-version').value;
  const names = tag ? await invoke('experiments', { tag }).catch(() => []) : [];
  versionSets = names;
  sel.replaceChildren(new Option(t('exp.none'), ''));
  for (const n of names) sel.append(new Option(n, n));
  sel.value = names.includes(state.config.experiment) ? state.config.experiment : '';
  renderRtNotes();
}

// Ray tracing over the test mode, said where both are chosen; and a version without it.
function renderRtNotes() {
  if (!state) return;
  const rt = state.config.ray_tracing;
  const has = !!versionSets && versionSets.includes('rt-lite');
  $('#rt-missing').hidden = !(rt && versionSets && $('#play-version').value && !has);
  $('#rt-wins').hidden = !(rt && has && state.config.experiment);
}

function showNewVersion() {
  const box = $('#new-version'); if (!box || !state || !releases.length) return;
  const newest = releases.find((r) => r.installable);
  if (!newest || state.installed.includes(newest.tag)) { box.hidden = true; return; }
  box.hidden = false; box.replaceChildren(document.createTextNode(`${t('newVersion')}${newest.name} `));
  const b = document.createElement('button'); b.className = 'ghost'; b.textContent = t('installNew');
  b.onclick = () => { show('versions'); install(newest.tag); }; box.append(b);
}

function collectSettings() {
  const out = { VICTORY_MENU_PICTURE: $('#play-picture').value };
  $$('select[data-key]').forEach((el) => { out[el.dataset.key] = el.value; });
  $$('input[type=checkbox][data-key]').forEach((el) => { out[el.dataset.key] = el.checked ? el.dataset.on : el.dataset.off; });
  return out;
}

async function saveSettings() {
  try { state = await invoke('save_settings', { settings: collectSettings() }); renderChecks(); }
  catch (e) { toast(String(e), 'err'); }
}

async function saveConfig(patch) {
  try { state = await invoke('save_config', { config: { ...state.config, ...patch } }); renderSettings(); renderChecks(); }
  catch (e) { toast(String(e), 'err'); }
}

function renderReleases() {
  const list = $('#release-list'); if (!list) return; list.replaceChildren();
  const shown = releases.filter((r) => filter === 'all' || (filter === 'beta' && r.prerelease)
    || (filter === 'release' && !r.prerelease) || (filter === 'installed' && state?.installed.includes(r.tag)));
  if (!shown.length) { const d = document.createElement('div'); d.className = 'muted'; d.textContent = releases.length ? t('none') : t('loading'); list.append(d); return; }
  for (const r of shown) {
    const card = document.createElement('div'); card.className = 'panel release';
    const left = document.createElement('div');
    const h = document.createElement('h4'); h.textContent = r.name;
    const meta = document.createElement('div'); meta.className = 'meta';
    const b = document.createElement('span'); b.className = `badge ${r.prerelease ? 'beta' : 'rel'}`; b.textContent = r.prerelease ? t('beta') : t('release');
    const inst = state.installed.includes(r.tag);
    const facts = [r.tag, r.published ? new Date(r.published).toLocaleDateString(lang) : '', r.zip_size ? `${(r.zip_size / 1048576).toFixed(1)} MB` : ''];
    meta.append(b, document.createTextNode(` ${facts.filter(Boolean).join(' · ')} `));
    if (releases[0] && r.tag === releases[0].tag) { const n = document.createElement('span'); n.className = 'badge rel'; n.textContent = t('latest'); meta.append(n); }
    if (inst) { const i = document.createElement('span'); i.className = 'badge inst'; i.textContent = t('installed'); meta.append(i); }
    left.append(h, meta);
    const actions = document.createElement('div'); actions.className = 'actions';
    if (inst) {
      const rm = document.createElement('button'); rm.className = 'ghost'; rm.textContent = t('remove');
      rm.onclick = async () => { if (!confirm(t('removeAsk'))) return; try { state = await invoke('uninstall_release', { tag: r.tag }); renderChecks(); renderReleases(); } catch (e) { toast(String(e), 'err'); } };
      const pl = document.createElement('button'); pl.className = 'ghost'; pl.textContent = t('play.button');
      pl.onclick = () => { $('#play-version').value = r.tag; saveConfig({ selected: r.tag }); show('play'); };
      actions.append(rm, pl);
    } else {
      const ins = document.createElement('button'); ins.className = 'ghost'; ins.disabled = !r.installable || busy.has(r.tag);
      ins.textContent = r.installable ? t('install') : t('noZip');
      ins.onclick = () => install(r.tag, card);
      actions.append(ins);
    }
    const bar = document.createElement('div'); bar.className = 'bar'; bar.id = `bar-${r.tag.replaceAll('.', '_')}`; bar.hidden = !busy.has(r.tag); bar.append(document.createElement('div'));
    const det = document.createElement('details'); const sum = document.createElement('summary'); sum.textContent = t('notes');
    const pre = document.createElement('pre'); pre.textContent = r.notes; det.append(sum, pre);
    card.append(left, actions, bar, det);
    list.append(card);
  }
}

async function loadReleases() {
  try { releases = await invoke('list_releases'); renderReleases(); showNewVersion(); }
  catch (e) { toast(t('netErr') + e, 'err'); }
}

async function install(tag) {
  busy.add(tag); renderReleases();
  try { state = await invoke('install_release', { tag }); await saveConfig({ selected: tag }); toast(`${tag} ✓`, 'ok'); }
  catch (e) { toast(String(e), 'err'); }
  finally { busy.delete(tag); renderReleases(); renderChecks(); showNewVersion(); loadExperiments(); }
}

T.event.listen('install-progress', ({ payload }) => {
  const bar = document.getElementById(`bar-${payload.tag.replaceAll('.', '_')}`); if (!bar) return;
  bar.hidden = false;
  const pct = payload.total ? Math.min(100, (payload.done / payload.total) * 100) : 0;
  bar.firstChild.style.width = `${payload.stage === 'download' ? pct : 100}%`;
  bar.title = payload.stage === 'download' ? `${t('downloading')} ${pct.toFixed(0)} %` : t('extracting');
});

async function loadNews() {
  const box = $('#news'); box.textContent = t('loading');
  try {
    const text = await invoke('latest_news', { lang });
    const [title, ...rest] = text.trim().split('\n');
    const h = document.createElement('h1'); h.textContent = title;
    const p = document.createElement('div'); p.textContent = rest.join('\n').trim();
    box.replaceChildren(h, p);
  } catch (e) { box.textContent = t('netErr') + e; }
}

async function checkUpdate() {
  try {
    const v = await invoke('launcher_update');
    if (!v) return;
    const el = $('#launcher-update'); el.hidden = false; el.replaceChildren(document.createTextNode(t('updateAvail') + v + ' '));
    const b = document.createElement('button'); b.className = 'ghost'; b.textContent = t('openReleases');
    b.onclick = () => invoke('open_link', { which: 'releases' }); el.append(b);
  } catch { /* offline: nothing to say */ }
}

function wire() {
  const win = T.window.getCurrentWindow();
  $('#btn-min').onclick = () => win.minimize();
  $('#btn-max').onclick = () => win.toggleMaximize();
  $('#btn-close').onclick = () => win.close();
  $$('.nav[data-view]').forEach((b) => { b.onclick = () => show(b.dataset.view); });
  $('#btn-discord').onclick = () => invoke('open_link', { which: 'discord' });
  $('#btn-github').onclick = () => invoke('open_link', { which: 'github' });
  $$('.lang button').forEach((b) => { b.onclick = () => { lang = b.dataset.lang; try { localStorage.setItem('lang', lang); } catch {} applyLang(); }; });
  $$('.tab').forEach((b) => { b.onclick = () => { filter = b.dataset.filter; $$('.tab').forEach((x) => x.classList.toggle('active', x === b)); renderReleases(); }; });
  $('#btn-refresh').onclick = loadReleases;
  $('#play-picture').onchange = saveSettings;
  $$('select[data-key], input[type=checkbox][data-key]').forEach((el) => { el.onchange = saveSettings; });
  $('#play-version').onchange = async (e) => { await saveConfig({ selected: e.target.value }); loadExperiments(); };
  $('#experiment').onchange = (e) => saveConfig({ experiment: e.target.value });
  $('#skip-prep').onchange = (e) => saveConfig({ skip_preparation: e.target.checked });
  $('#ray-tracing').onchange = (e) => saveConfig({ ray_tracing: e.target.checked });
  $('#texture-room').oninput = (e) => { $('#texture-room-v').textContent = `${e.target.value} %`; };
  $('#texture-room').onchange = (e) => saveConfig({ texture_room: Number(e.target.value) });
  $('#texture-reserve').oninput = (e) => { $('#texture-reserve-v').textContent = `${e.target.value} MiB`; };
  $('#texture-reserve').onchange = (e) => saveConfig({ texture_reserve_mb: Number(e.target.value) });
  $('#pick-game').onclick = async () => {
    const dir = await T.dialog.open({ directory: true, title: t('settings.game') });
    if (dir) { await saveConfig({ game_dir: dir }); if (!state.game_ok) toast('game_scarlett_master.exe ✗', 'err'); else toast(t('saved'), 'ok'); }
  };
  $('#pick-tables').onclick = async () => {
    const f = await T.dialog.open({ title: t('settings.tables'), filters: [{ name: 'BCPack', extensions: ['bin'] }] });
    if (f) { await saveConfig({ tables_path: f }); await findTables(true); }
  };
  $('#find-tables').onclick = () => findTables(true);
  $$('[data-folder]').forEach((b) => { b.onclick = () => invoke('open_folder', { which: b.dataset.folder }).catch((e) => toast(String(e), 'err')); });
  $('#btn-reset').onclick = async () => {
    try {
      state = await invoke('save_settings', { settings: { VICTORY_MENU_PICTURE: '1080p-to-1440p', VICTORY_FPS_LINE: '1', VICTORY_PANEL: '0', VICTORY_ANISOTROPY: '', VICTORY_DISCORD_PRESENCE: '' } });
      await saveConfig({ texture_room: 80, texture_reserve_mb: 3072, skip_preparation: false, ray_tracing: false });
      renderSettings(); toast(t('saved'), 'ok');
    } catch (e) { toast(String(e), 'err'); }
  };
  $('#btn-play').onclick = async () => {
    const tag = $('#play-version').value; if (!tag) return;
    const btn = $('#btn-play'); btn.disabled = true;
    try { await saveSettings(); const preparing = await invoke('play', { tag }); toast(preparing ? t('rtPreparing') : t('started'), 'ok'); }
    catch (e) { toast(String(e), 'err'); }
    finally { setTimeout(() => { btn.disabled = false; }, 4000); }
  };
}

// Puts the player's own BCPack tables in place if they are anywhere usual; `loud`: say so even when all is fine.
async function findTables(loud) {
  try {
    const r = await invoke('detect_tables');
    state = r.state; renderSettings(); renderChecks();
    if (r.status === 'copied') toast(t('tables.copied') + r.path, 'ok');
    else if (r.status === 'invalid') toast(t('tables.invalid'), 'err');
    else if (r.status === 'missing') toast(t('tables.missing'), 'err');
    else if (loud) toast(t('tables.ok'), 'ok');
  } catch (e) { toast(String(e), 'err'); }
}

(async () => {
  wire();
  state = await invoke('get_state');
  if (!state.tables_ok) await findTables(false);
  renderSettings(); applyLang();
  checkUpdate();
  loadExperiments();
  loadReleases();
})();
