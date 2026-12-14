// State, helper, router, dan kerangka tampilan
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const ICONS = {
  home: 'M2.5 7.5 8 3l5.5 4.5V13a.5.5 0 0 1-.5.5H10V10H6v3.5H3a.5.5 0 0 1-.5-.5V7.5z',
  list: 'M5.5 4h8M5.5 8h8M5.5 12h8M2.5 4h.01M2.5 8h.01M2.5 12h.01',
  check: 'M3 8.5 6.5 12 13 4.5',
  checksq: 'M2.5 3.5h11v9h-11zM5.5 8.2l1.7 1.6 3.3-3.5',
  spark: 'M8 2.5l1.3 3.2 3.2 1.3-3.2 1.3L8 11.5 6.7 8.3 3.5 7l3.2-1.3z',
  text: 'M3 4h10M3 8h7M3 12h9',
  mic: 'M8 2.5a2 2 0 0 1 2 2V8a2 2 0 0 1-4 0V4.5a2 2 0 0 1 2-2zM4 7.5a4 4 0 0 0 8 0M8 11.5V14',
  micoff: 'M8 2.5a2 2 0 0 1 2 2V8a2 2 0 0 1-4 0V4.5a2 2 0 0 1 2-2zM4 7.5a4 4 0 0 0 8 0M8 11.5V14M2.5 2.5l11 11',
  shield: 'M8 2.5l4.5 1.5v3.5c0 2.8-1.9 4.7-4.5 6-2.6-1.3-4.5-3.2-4.5-6V4z',
  sun: 'M8 5.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5zM8 1.8v1.4M8 12.8v1.4M1.8 8h1.4M12.8 8h1.4M3.6 3.6l1 1M11.4 11.4l1 1M3.6 12.4l1-1M11.4 4.6l1-1',
  play: 'M5.5 3.5v9l7-4.5z',
  pause: 'M5.5 3.5v9M10.5 3.5v9',
  stop: 'M4.5 4.5h7v7h-7z',
  copy: 'M5.5 5.5h7v7h-7zM3.5 10.5v-7h7',
  more: 'M3.5 8h.01M8 8h.01M12.5 8h.01',
  plus: 'M8 3.5v9M3.5 8h9',
  upload: 'M8 11V3.5M5 6.5l3-3 3 3M3 12.5h10',
  download: 'M8 3.5V11M5 8l3 3 3-3M3 12.5h10',
  trash: 'M3.5 4.5h9M6.5 4.5V3h3v1.5M5 4.5l.5 8h5l.5-8',
  refresh: 'M12.5 8a4.5 4.5 0 1 1-1.3-3.2M12.5 3v2.5H10',
  menu: 'M2.5 4.5h11M2.5 8h11M2.5 11.5h11',
  x: 'M4 4l8 8M12 4l-8 8',
  gear: 'M8 5.8a2.2 2.2 0 1 0 0 4.4 2.2 2.2 0 0 0 0-4.4zM6.9 2.5h2.2l.4 1.6 1.2.7 1.6-.5 1.1 1.9-1.2 1.1v1.4l1.2 1.1-1.1 1.9-1.6-.5-1.2.7-.4 1.6H6.9l-.4-1.6-1.2-.7-1.6.5-1.1-1.9 1.2-1.1V7.3L2.6 6.2l1.1-1.9 1.6.5 1.2-.7z',
  key: 'M10 2.5a3.5 3.5 0 1 1-2.6 5.8L3 12.7v1h2v-1.5h1.5v-1.5H8l.7-.7A3.5 3.5 0 0 1 10 2.5zM11 5h.01',
  doc: 'M4 2.5h5l3 3v8H4zM9 2.5v3h3M6 8.5h4M6 11h4',
  back: 'M10 3.5 5.5 8 10 12.5',
  chev: 'M6 3.5 10.5 8 6 12.5',
  folder: 'M2.5 4.5h4l1.5 1.5h5.5v6.5h-11z',
  speaker: 'M3.5 6.5h2.5l3-2.5v8l-3-2.5H3.5zM11.5 6a3 3 0 0 1 0 4',
  bookmark: 'M4.5 2.5h7v11L8 10.5l-3.5 3z',
  lock: 'M4 7.5h8v6H4zM5.5 7.5V5.5a2.5 2.5 0 0 1 5 0v2',
  cloud: 'M5 12h6a3 3 0 0 0 .4-6A3.5 3.5 0 0 0 4.6 7 2.5 2.5 0 0 0 5 12z',
};
const ico = (n, cls = '') => `<svg class="icon ${cls}" aria-hidden="true"><use href="#i-${n}"/></svg>`;
const SPRITE = `<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs>${Object.entries(ICONS).map(([k, d]) => `<symbol id="i-${k}" viewBox="0 0 16 16"><path d="${d}"${k === 'play' ? ' fill="currentColor"' : ''}/></symbol>`).join('')}</defs></svg>`;
const MARK = `<svg viewBox="0 0 24 24" aria-hidden="true"><defs><mask id="mkv" maskUnits="userSpaceOnUse" x="0" y="0" width="256" height="256"><rect width="256" height="256" fill="#fff"/><rect x="68" y="116" width="120" height="58" rx="29" fill="#000"/></mask></defs><g transform="translate(-1.8 -1.7) scale(.108)"><rect x="124" y="46" width="8" height="30" fill="currentColor"/><circle cx="128" cy="40" r="15" fill="var(--hue)"/><circle cx="128" cy="144" r="84" fill="currentColor" mask="url(#mkv)"/><rect x="89" y="138" width="10" height="14" rx="5" fill="currentColor"/><rect x="106" y="131" width="10" height="28" rx="5" fill="currentColor"/><rect x="123" y="126" width="10" height="38" rx="5" fill="var(--hue)"/><rect x="140" y="133" width="10" height="24" rx="5" fill="currentColor"/><rect x="157" y="139" width="10" height="12" rx="5" fill="currentColor"/></g></svg>`;

// aplikasi desktop atau prototipe di browser
const REAL = !!(window.__TAURI__ && window.__TAURI__.core);

const KEY = 'wemeet.proto.v3';
const DEFAULTS = {
  chain: [
    { id: 'k1', prov: 'groq', name: 'Akun kerja', last4: 'f3a9', model: 'llama-3.3-70b-versatile', tested: true, status: 'ok', cool: 0 },
    { id: 'k2', prov: 'claude', name: 'Cadangan Claude', last4: 'c71d', model: 'claude-haiku-5-5', tested: true, status: 'ok', cool: 0 },
    { id: 'k3', prov: 'ollama', name: 'Lokal di komputer', last4: null, model: 'qwen2.5:7b', tested: true, status: 'ok', cool: 0 },
  ],
  failover: true, mode: 'online',
  ollamaUrl: 'http://localhost:11434/v1', compatUrl: 'https://api.openai.com/v1',
  lang: 'Indonesia', sections: { ringkasan: true, keputusan: true, tindak: true, pertanyaan: true },
  stt: { engine: 'local', model: 'medium', langs: ['id', 'en'], detectEvery: 1, threads: 0, vulkan: false, vad: true, installed: ['medium'] },
  audio: { roomMic: 'Mikrofon laptop (Realtek)', mic: 'Headset Mic (Logitech G435)', sys: 'Speaker (Realtek), bawaan Windows', keepAudio: true, autoStop: true, follow: true },
  retention: '30', theme: 'light', tsize: '14', done: {},
};
let ST = (() => { try { const j = JSON.parse(localStorage.getItem(KEY) || 'null'); return Object.assign(structuredClone(DEFAULTS), j || {}); } catch { return structuredClone(DEFAULTS); } })();
const persist = () => { try { localStorage.setItem(KEY, JSON.stringify(ST)); } catch {} };
for (const a of actions) if (a.id in ST.done) a.done = ST.done[a.id];

// Angka di layar dihitung dari data rapat
const isWeek = (m) => m.date >= WEEK_START;
const openMine = () => actions.filter((a) => a.owner === 'Saya' && !a.done);
const byDue = (a, b) => (!a.due ? (b.due ? 1 : 0) : !b.due ? -1 : a.due < b.due ? -1 : a.due > b.due ? 1 : 0);
const mById = (id) => meetings.find((m) => m.id === id);
const sortedMeetings = () => [...meetings].sort((a, b) => (b.date + b.start).localeCompare(a.date + a.start));
const dueLabel = (a) => {
  if (!a.due) return { t: 'Tanpa tenggat', cls: 'muted' };
  const d = dayDiff(a.due, TODAY);
  if (a.done) return { t: fmtDateShort(a.due), cls: '' };
  if (d < 0) return { t: `Lewat ${-d} hari`, cls: 'neg' };
  if (d === 0) return { t: 'Hari ini', cls: '' };
  if (d === 1) return { t: 'Besok', cls: '' };
  return { t: fmtDateShort(a.due), cls: '' };
};
const actionCount = (m) => { const l = actions.filter((a) => a.mid === m.id); return { total: l.length, done: l.filter((a) => a.done).length }; };

const S = { demoFail: false, edit: null, live: null, proc: null, player: null, q: '', mtab: 'all', atab: 'mine', dtab: {}, qa: {}, dialog: null, toastT: null, dl: null };
const NAV = [
  { href: '#beranda', icon: 'home', label: 'Beranda', key: 'home' },
  { href: '#rapat', icon: 'list', label: 'Rapat', key: 'rapat' },
  { href: '#tindak-lanjut', icon: 'checksq', label: 'Tindak lanjut', key: 'tindak', count: () => openMine().length },
];
const NAV2 = [
  { href: '#pengaturan-ai', icon: 'key', label: 'Penyedia AI', key: 'ai' },
  { href: '#pengaturan-hasil', icon: 'spark', label: 'Ringkasan dan dokumen', key: 'hasil' },
  { href: '#pengaturan-transkripsi', icon: 'text', label: 'Transkripsi', key: 'transkripsi' },
  { href: '#pengaturan-audio', icon: 'mic', label: 'Audio', key: 'audio' },
  { href: '#pengaturan-data', icon: 'shield', label: 'Data dan privasi', key: 'data' },
  { href: '#pengaturan-tampilan', icon: 'sun', label: 'Tampilan', key: 'tampilan' },
];
function shell() {
  $('#app').innerHTML = `${SPRITE}
  <div class="topbar"><button class="btn" data-act="menu" aria-label="Buka menu">${ico('menu')}</button><span class="name" id="topname">wemeet.bot</span></div>
  <div class="app">
    <aside class="sidebar" id="sidebar" aria-label="Navigasi utama">
      <div class="brand">${MARK}<span>wemeet.bot</span><button class="btn text" data-act="menu" aria-label="Tutup menu" style="margin-left:auto;display:none" id="closeMenu">${ico('x')}</button></div>
      <div class="scope"><b>Ruang kerja pribadi</b><span class="mono" style="font-size:11px" title="${esc(FOLDER_RAPAT)}">${esc(FOLDER_RAPAT)}</span></div>
      <nav class="nav" id="nav"></nav>
      <div class="side-bottom">
        <a class="rec-now" id="recnow" href="#rekam" hidden><span class="dot"></span><span>Merekam</span><span class="t" id="recnowt">00:00</span></a>
        <a class="nav-item" id="setlink" href="#pengaturan">${ico('gear')}<span>Pengaturan</span></a>
        <button type="button" class="user" data-act="ubahNama" title="Ubah nama" style="background:none;border:0;width:100%;text-align:left;color:inherit;font:inherit;cursor:pointer"><span class="avatar" id="userAv">D</span><div><b style="font-weight:500" id="userName">Dimas</b><small id="userSub">Windows 11 · RAM 16 GB</small></div></button>
      </div>
    </aside>
    <main class="canvas" id="view" tabindex="-1"></main>
  </div>
  <div id="overlay"></div><div id="toast" aria-live="polite"></div>`;
}
function navHTML(list, cur) {
  return list.map((n) => `<a class="nav-item" href="${n.href}" ${n.key === cur ? 'aria-current="page"' : ''}>${ico(n.icon)}<span>${n.label}</span>${n.count && n.count() ? `<span class="count" aria-label="${n.count()} terbuka">${n.count()}</span>` : ''}</a>`).join('');
}
function toast(msg) {
  const t = $('#toast'); t.innerHTML = `<div class="toast">${esc(msg)}</div>`;
  clearTimeout(S.toastT); S.toastT = setTimeout(() => { t.innerHTML = ''; }, 2400);
}
function setTheme() {
  const t = ST.theme === 'system' ? (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light') : ST.theme;
  document.documentElement.dataset.theme = t;
  document.documentElement.style.setProperty('--fs-transcript', ST.tsize + 'px');
}

function parseRoute() {
  const h = decodeURIComponent((location.hash || '').replace(/^#\/?/, ''));
  const i = h.indexOf('-');
  const p0 = h.startsWith('tindak-lanjut') ? 'tindak-lanjut' : (i < 0 ? h : h.slice(0, i));
  const rest = h.startsWith('tindak-lanjut') ? '' : (i < 0 ? '' : h.slice(i + 1));
  if (!p0 || p0 === 'beranda') return { name: 'home' };
  if (p0 === 'rapat') return rest ? { name: 'detail', id: rest } : { name: 'rapat' };
  if (p0 === 'tindak-lanjut') return { name: 'tindak' };
  if (p0 === 'rekam') return { name: 'rekam' };
  if (p0 === 'proses') return { name: 'proses', id: rest };
  if (p0 === 'pengaturan') return { name: 'set', area: !rest || rest === 'ringkasan' ? 'ai' : rest };
  return { name: 'home' };
}
let ROUTE = { name: 'home' };
let cleanup = [];
function render() {
  cleanup.forEach((f) => f()); cleanup = [];
  ROUTE = parseRoute();
  stopPlayer();
  const v = $('#view');
  const key = ROUTE.name === 'home' ? 'home' : ROUTE.name === 'rapat' || ROUTE.name === 'detail' || ROUTE.name === 'rekam' || ROUTE.name === 'proses' ? 'rapat' : ROUTE.name === 'tindak' ? 'tindak' : ROUTE.area;
  const fn = { home: viewHome, rapat: viewMeetings, detail: viewDetail, tindak: viewActions, rekam: viewLive, proses: viewProcessing, set: viewSettings }[ROUTE.name];
  const out = fn(ROUTE);
  v.innerHTML = out.html;
  const inSet = ROUTE.name === 'set';
  $('#sidebar').classList.toggle('mode-set', inSet);
  if (inSet) {
    const back = S.lastHash && !S.lastHash.startsWith('#pengaturan') ? S.lastHash : '#beranda';
    $('#nav').innerHTML = `<a class="nav-item back-item" href="${esc(back)}">${ico('back')}<span>Kembali ke aplikasi</span></a><div class="group-label">Pengaturan</div>${navHTML(NAV2, ROUTE.area)}`;
  } else {
    $('#nav').innerHTML = navHTML(NAV, key);
  }
  const sl = $('#setlink'); if (ROUTE.name === 'set') sl.setAttribute('aria-current', 'page'); else { sl.removeAttribute('aria-current'); S.lastHash = location.hash || '#beranda'; }
  $('#topname').textContent = out.name || 'wemeet.bot';
  document.title = `${out.name || 'wemeet.bot'} · wemeet.bot`;
  $('#sidebar').classList.remove('open');
  window.scrollTo(0, 0);
  if (out.after) out.after(v);
  paintRecNow();
}
function go(h) { if (location.hash === h) render(); else location.hash = h; }
window.addEventListener('hashchange', render);

const H = {};
document.addEventListener('click', (e) => {
  const el = e.target.closest('[data-act]');
  if (!el) return;
  const fn = H[el.dataset.act];
  if (fn) { fn(el, e); }
});
document.addEventListener('change', (e) => { const el = e.target.closest('[data-chg]'); if (el && H[el.dataset.chg]) H[el.dataset.chg](el, e); });
document.addEventListener('input', (e) => { const el = e.target.closest('[data-inp]'); if (el && H[el.dataset.inp]) H[el.dataset.inp](el, e); });
document.addEventListener('keydown', (e) => {
  if ((e.key === 'Enter' || e.key === ' ') && e.target.matches && e.target.matches('[tabindex][data-act]')) { e.preventDefault(); e.target.click(); }
  if (e.key === 'Escape' && S.dialog) { S.dialog = null; paintDialog(); }
  if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'r') { e.preventDefault(); H.startRec(); }
  if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'm' && S.live && S.live.mode !== 'offline') { e.preventDefault(); H.micToggle(); }
});
H.menu = () => { const sb = $('#sidebar'); sb.classList.toggle('open'); $('#closeMenu').style.display = sb.classList.contains('open') && innerWidth <= 760 ? 'inline-flex' : 'none'; };

function paintDialog() {
  const d = S.dialog, o = $('#overlay');
  if (!d) { o.innerHTML = ''; return; }
  o.innerHTML = `<div class="scrim" data-act="dlgBack"><div class="dialog" role="dialog" aria-modal="true" aria-labelledby="dlgt">
    <h2 id="dlgt">${esc(d.title)}</h2><div>${d.body}</div>
    <div class="btns">${d.buttons.map((b) => `<button class="btn ${b.cls || ''}" data-act="${b.act}" ${b.id ? `data-id="${esc(b.id)}"` : ''}>${b.label}</button>`).join('')}</div></div></div>`;
  const f = $('#overlay .btn.primary') || $('#overlay .btn'); if (f) f.focus();
}
H.dlgBack = (el, e) => { if (e.target === el) { S.dialog = null; paintDialog(); } };
H.dlgClose = () => { S.dialog = null; paintDialog(); };

const pillFor = (m) => {
  if (m.status === 'failed') return '<span class="pill warn">Ringkasan tertunda</span>';
  if (m.status === 'processing') return '<span class="pill">Memproses</span>';
  return '<span class="pill pos">Selesai</span>';
};
// penyedia ringkasan: urutan utama dan cadangan
const MODEL_NAMES = { 'llama-3.3-70b-versatile': 'Llama 3.3 70B', 'llama-3.1-8b-instant': 'Llama 3.1 8B (cepat)', 'claude-haiku-5-5': 'Claude Haiku 5.5', 'claude-sonnet-5-5': 'Claude Sonnet 5.5', 'qwen2.5:7b': 'Qwen 2.5 7B', 'llama3.1:8b': 'Llama 3.1 8B', 'gemma2:9b': 'Gemma 2 9B' };
const modelName = (id) => MODEL_NAMES[id] || id;
const ready = (e) => e.status === 'ok' && (!PROVIDERS[e.prov].needsKey || !!e.last4);
const readyList = () => ST.chain.filter(ready);
const primary = () => readyList()[0] || null;
const hasKey = (prov) => ST.chain.some((e) => e.prov === prov && e.last4 && e.status !== 'invalid');
function runChain(commit) {
  const tried = []; let winner = null; const first = primary();
  for (const e of readyList()) {
    const cloud = PROVIDERS[e.prov].place !== 'local', base = { id: e.id, name: e.name, prov: e.prov, model: e.model, cloud };
    if (S.demoFail && e === first && cloud) {
      tried.push({ ...base, result: 'ditolak (429)' });
      if (commit) { e.status = 'cool'; e.cool = 12; persist(); }
      if (!ST.failover) break;
      continue;
    }
    tried.push({ ...base, result: 'ok' }); winner = e; break;
  }
  return { tried, winner };
}
function applyChain(m) {
  const raw = m.chars || m.turns.reduce((s, t) => s + t[2].length, 0);
  const r = runChain(true); S.logN = (S.logN || 0) + 1;
  const at = `${TODAY} 16:${String(21 + Math.min(S.logN, 37)).padStart(2, '0')}`;
  let sent = false;
  for (const t of [...r.tried].reverse()) if (t.cloud) { sent = true; sendLog.unshift({ at, mid: m.id, to: `${PROVIDERS[t.prov].short} · ${t.name}`, what: 'Teks transkrip untuk ringkasan', chars: raw, result: t.result }); }
  m.chars = sent ? raw : 0;
  if (r.winner) m.sum = { engine: r.winner.prov, model: r.winner.model, name: r.winner.name, tried: r.tried.filter((t) => t.result !== 'ok') };
  return r;
}
const chainFailText = (r) => r && r.tried.length ? 'Semua penyedia di urutan menolak permintaan (429). Coba lagi dalam 12 menit, atau tambahkan cadangan di Pengaturan. Transkrip tersimpan di komputer ini.' : 'Belum ada penyedia yang siap di urutan. Periksa key dan urutannya di Pengaturan. Transkrip tersimpan di komputer ini.';
const isOffline = (m) => !!m && m.mode === 'offline';
const PURPOSES = [
  { id: 'rapat', name: 'Rapat', noun: 'rapat', desc: 'Keputusan, tindak lanjut, pertanyaan terbuka', mic: true, them: 'Mereka' },
  { id: 'belajar', name: 'Belajar dari video atau kuliah', noun: 'materi', desc: 'Inti materi, istilah, contoh, soal latihan', mic: false, them: 'Pembicara' },
  { id: 'seminar', name: 'Seminar atau webinar', noun: 'seminar', desc: 'Pesan utama, poin per sesi, tanya jawab', mic: false, them: 'Pembicara' },
  { id: 'wawancara', name: 'Wawancara atau podcast', noun: 'wawancara', desc: 'Tema dan pernyataan kunci tiap narasumber', mic: true, them: 'Mereka' },
  { id: 'umum', name: 'Umum', noun: 'rekaman', desc: 'Ringkasan bebas', mic: true, them: 'Mereka' },
];
const SECTION_LABELS = {
  rapat: { d: 'Keputusan', a: 'Tindak lanjut', q: 'Pertanyaan terbuka' },
  belajar: { d: 'Poin penting', a: null, q: 'Pertanyaan latihan' },
  seminar: { d: 'Poin penting', a: 'Langkah berikutnya', q: 'Pertanyaan terbuka' },
  wawancara: { d: 'Pernyataan kunci', a: null, q: 'Belum terjawab' },
  umum: { d: 'Poin penting', a: null, q: 'Pertanyaan terbuka' },
};
const sectionLabels = (m) => SECTION_LABELS[(m && m.purpose) || 'rapat'] || SECTION_LABELS.rapat;
const purposeOf = (id) => PURPOSES.find((p) => p.id === id) || PURPOSES[0];
const whoName = (m, w) => (isOffline(m) ? '' : (w === 'me' ? 'Saya' : purposeOf(m && m.purpose).them));
const whoSpan = (m, w) => (isOffline(m) ? '' : `<span class="who">${whoName(m, w)}</span>`);
const srcDetail = (m) => (isOffline(m) ? 'Satu mikrofon di ruangan' : 'Mikrofon + audio sistem');
const engineLabel = (m) => (m.sum ? (m.sum.label || (m.sum.engine === 'ollama' ? 'Ollama (lokal)' : PROVIDERS[m.sum.engine].label)) : '—');
const when = (m) => `${fmtDateShort(m.date)} · ${m.start.replace(':', '.')}`;
function paintRecNow() {
  const r = $('#recnow'); if (!r) return;
  r.hidden = !S.live;
  if (S.live) $('#recnowt').textContent = fmtDur(liveElapsed());
}
function mdExport(m) {
  const L = [`# ${m.title}`, '', `${fmtDateLong(m.date)}, ${m.start.replace(':', '.')}–${endTime(m)} · ${fmtDur(m.dur)}`, ''];
  if (m.summary) {
    L.push('## Ringkasan', '', m.summary.text, '');
    const SL = sectionLabels(m);
    if (m.summary.decisions.length) L.push('## ' + SL.d, '', ...m.summary.decisions.map((d) => `- ${d}`), '');
    const acts = actions.filter((a) => a.mid === m.id);
    if (acts.length && SL.a) L.push('## ' + SL.a, '', ...acts.map((a) => `- [${a.done ? 'x' : ' '}] ${a.text} (${[a.owner, a.due ? fmtDateShort(a.due) : ''].filter(Boolean).join(', ')})`), '');
    if (m.summary.questions && m.summary.questions.length) L.push('## ' + SL.q, '', ...m.summary.questions.map((d) => `- ${d}`), '');
  }
  L.push('## Transkrip', '', ...m.turns.map(([s, w, t]) => `**${fmtDur(s)}${whoName(m, w) ? ' ' + whoName(m, w) : ''}:** ${t}`));
  return L.join('\n');
}
