// Tampilan: rekaman langsung, pemrosesan, pengaturan

// Mesin rekaman tiruan
function liveElapsed() { const L = S.live; return L ? L.base + (L.paused ? 0 : (Date.now() - L.t0) / 1000) : 0; }
function liveStart() {
  S.live = { purpose: S.startPurpose || 'rapat', micOff: (S.startMode || ST.mode) !== 'offline' && !S.startMic, mode: S.startMode || ST.mode, t0: Date.now(), base: 0, paused: false, turns: [], idx: 0, typing: null, idleUntil: Date.now() + 1500, notes: '', title: (S.startTitle || '').trim(), lvl: { me: [], them: [] }, follow: true, sig: '' };
  S.liveTimer = setInterval(liveTick, 100);
}
function liveTick() {
  const L = S.live; if (!L) return;
  if (!L.paused) {
    const now = Date.now();
    if (L.typing) {
      const T = L.typing; T.n = Math.min(T.words.length, T.n + 1);
      if (T.n >= T.words.length) { L.turns.push({ t: T.stamp, who: T.who, text: T.text }); L.typing = null; L.idleUntil = now + 2600; }
    } else if (L.idx < liveScript.length && now >= L.idleUntil) {
      const [who, text] = liveScript[L.idx++]; L.typing = { who, text, words: text.split(' '), n: 0, stamp: liveElapsed() };
    }
    const sp = L.typing ? L.typing.who : null;
    const lv = (on) => (on ? 0.3 + Math.random() * 0.6 : Math.random() * 0.07);
    L.lvl.me.push(lv(sp === 'me')); L.lvl.them.push(lv(sp === 'them'));
    if (L.lvl.me.length > 500) { L.lvl.me.shift(); L.lvl.them.shift(); }
  }
  paintRecNow();
  if (ROUTE.name === 'rekam') paintLive();
}
H.startRec = () => { if (S.live) { go('#rekam'); return; } S.startMode = ST.mode; S.startTitle = ''; S.startPurpose = ST.lastPurpose || 'rapat'; S.startMic = purposeOf(S.startPurpose).mic; startDialog(true); };
function startDialog(first) {
  const md = S.startMode, off = md === 'offline', pu = purposeOf(S.startPurpose);
  const now = new Date(), auto = `${pu.id === 'rapat' ? 'Rapat' : pu.id === 'umum' ? 'Rekaman' : pu.name.split(' ')[0]} ${pad2(now.getDate())}-${pad2(now.getMonth() + 1)}-${now.getFullYear()} ${pad2(now.getHours())}.${pad2(now.getMinutes())}`;
  const name = `<div class="field" style="margin-bottom:16px"><label for="starttitle">Nama ${pu.noun}</label><input id="starttitle" class="input" value="${esc(S.startTitle || '')}" placeholder="${esc(auto)}" maxlength="120" autocomplete="off" spellcheck="false" data-inp="startTitle"><span class="hint">Boleh dikosongkan; bisa diganti nanti di halaman ${pu.noun}.</span></div>`;
  const purpose = `<div class="field" style="margin-bottom:16px"><label for="startpurpose">Untuk apa rekaman ini</label><select id="startpurpose" class="select" data-chg="pickPurpose">${PURPOSES.map((x) => `<option value="${x.id}" ${x.id === pu.id ? 'selected' : ''}>${esc(x.name)}</option>`).join('')}</select><span class="hint">${esc(pu.desc)}. Ringkasan disusun sesuai tujuan ini.</span></div>`;
  const opt = (k, t, d) => `<button class="opt" role="radio" aria-checked="${md === k}" data-act="pickMode" data-id="${k}"><b>${t}</b><span>${d}</span></button>`;
  const micRow = `<div class="sw-row" style="align-items:center;margin-top:12px"><div class="grow"><b>Ikutkan mikrofon</b><p>${S.startMic ? 'Suaramu ikut direkam sebagai Saya.' : 'Hanya suara dari komputer yang direkam. Kamu bisa menyalakannya kapan saja saat merekam.'}</p></div><label class="switch"><input type="checkbox" ${S.startMic ? 'checked' : ''} data-chg="startMic" aria-label="Ikutkan mikrofon"><i></i></label></div>`;
  const detail = off
    ? `<dl class="kv"><div><dt>Mikrofon</dt><dd>${esc(ST.audio.roomMic)}</dd></div><div><dt>Transkrip</dt><dd>Satu aliran<small>Semua yang terdengar dicatat, tanpa label pembicara, lalu dirangkum.</small></dd></div></dl><p class="meta">Taruh laptop atau mikrofon di tengah meja. Suara terbaca jelas sampai sekitar 2 meter.</p>`
    : `<dl class="kv"><div><dt>Audio sistem</dt><dd>${esc(ST.audio.sys)}<small>${REAL ? `Jalur ${pu.them} · suara dari speaker atau headset komputer ini` : 'Jalur Mereka · rapat terdeteksi: Google Meet di Chrome'}</small></dd></div>${S.startMic ? `<div><dt>Mikrofon</dt><dd>${esc(ST.audio.mic)}<small>Jalur Saya</small></dd></div>` : ''}</dl>${micRow}<p class="meta">Tidak ada bot yang masuk ke rapat. Peserta lain tidak melihat apa pun.</p>`;
  S.dialog = { title: 'Mulai merekam', body: `${name}${purpose}<div class="opts" role="radiogroup" aria-label="Sumber suara" style="margin-bottom:16px">${opt('online', 'Audio komputer', 'Zoom, Meet, Teams, video, atau webinar')}${opt('offline', 'Tatap muka', 'Satu mikrofon di ruangan, misalnya seminar langsung')}</div>${detail}`, buttons: [{ label: 'Batal', act: 'dlgClose' }, { label: `${ico('mic')}Mulai merekam`, act: 'startGo', cls: 'primary' }] };
  paintDialog();
  const f = first ? $('#starttitle') : $('#overlay [aria-checked="true"]'); if (f) f.focus();
}
H.pickPurpose = (el) => { S.startPurpose = el.value; S.startMic = purposeOf(el.value).mic; startDialog(); const f = $('#startpurpose'); if (f) f.focus(); };
H.startMic = (el) => { S.startMic = el.checked; startDialog(); const f = $('#overlay .switch input'); if (f) f.focus(); };
H.startTitle = (el) => { S.startTitle = el.value; };
H.pickMode = (el) => { S.startMode = el.dataset.id; startDialog(); };
H.startGo = () => { ST.mode = S.startMode; ST.lastPurpose = S.startPurpose; persist(); S.dialog = null; paintDialog(); liveStart(); S.startTitle = ''; go('#rekam'); };
document.addEventListener('keydown', (e) => { if (e.key === 'Enter' && e.target.id === 'starttitle') { e.preventDefault(); H.startGo(); } });
H.pauseRec = () => {
  const L = S.live; if (!L) return;
  if (L.paused) { L.paused = false; L.t0 = Date.now(); } else { L.base = liveElapsed(); L.paused = true; }
  const b = $('#pausebtn'); if (b) { b.innerHTML = L.paused ? `${ico('play')}Lanjutkan` : `${ico('pause')}Jeda`; }
  paintLive(true);
};
function drawLane(cv, arr) {
  if (!cv) return; const dpr = window.devicePixelRatio || 1, w = cv.clientWidth, h = cv.clientHeight;
  if (cv.width !== Math.round(w * dpr)) { cv.width = Math.round(w * dpr); cv.height = Math.round(h * dpr); }
  const c = cv.getContext('2d'); c.setTransform(dpr, 0, 0, dpr, 0, 0); c.clearRect(0, 0, w, h);
  c.fillStyle = getComputedStyle(document.documentElement).getPropertyValue('--hue').trim() || '#1d5fbf';
  const n = Math.floor(w / 3), s = arr.slice(-n);
  s.forEach((v, i) => { const x = w - (s.length - i) * 3, bh = Math.max(2, v * (h - 4)); c.fillRect(x, (h - bh) / 2, 2, bh); });
}
const dbOf = (v) => `−${Math.round(60 - Math.min(1, v) * 50)}`;
function liveTurnsHTML(L) {
  const lm = { mode: L.mode, purpose: L.purpose }, nl = L.mode === 'offline' ? ' nolab' : ''; const rows = L.turns.map((t) => `<div class="turn ${t.who === 'me' ? 'me' : 'them'}${nl}"><span class="t">${fmtDur(t.t)}</span>${whoSpan(lm, t.who)}<span class="tx">${esc(t.text)}</span></div>`);
  if (L.typing) { const T = L.typing; rows.push(`<div class="turn partial ${T.who === 'me' ? 'me' : 'them'}${nl}"><span class="t">${fmtDur(T.stamp)}</span>${whoSpan(lm, T.who)}<span class="tx">${esc(T.words.slice(0, T.n).join(' '))}</span></div>`); }
  if (!rows.length) return '<div class="empty-frame">Menunggu suara pertama. Bicaralah, atau putar audio rapat.</div>';
  return rows.join('');
}
function paintLive(force) {
  const L = S.live; if (!L) return;
  const tm = $('#livetimer'); if (!tm) return;
  tm.textContent = fmtDur(liveElapsed());
  $('#livestate').textContent = L.paused ? 'Dijeda' : L.micOff ? 'Merekam · mikrofon mati' : 'Merekam';
  $('#recdot').classList.toggle('paused', L.paused);
  const sig = L.turns.length + ':' + (L.typing ? L.typing.n : 'x') + ':' + L.paused;
  if (force || sig !== L.sig) {
    L.sig = sig; const box = $('#liveturns'); box.innerHTML = liveTurnsHTML(L);
    if (L.follow) { const sc = $('#livescroll'); sc.scrollTop = sc.scrollHeight; }
  }
  $('#livecount').textContent = `${L.turns.length} giliran bicara`;
  const off = L.mode === 'offline';
  const mix = off ? L.lvl.me.map((v, i) => Math.max(v, L.lvl.them[i])) : L.lvl.me;
  drawLane($('#cv-me'), mix); if (!off) drawLane($('#cv-them'), L.lvl.them);
  const a = L.micOff && !off ? 0 : (mix.at(-1) || 0), b = L.lvl.them.at(-1) || 0;
  $('#db-me').textContent = L.paused ? '—' : dbOf(a); if (!off) $('#db-them').textContent = L.paused ? '—' : dbOf(b);
  const lg = $('#livelag'); if (lg && L.lagText) lg.textContent = L.lagText;
  const mt = $('#mt-me'), mt2 = $('#mt-them');
  mt.style.width = (L.paused ? 0 : a * 100) + '%'; if (mt2) mt2.style.width = (L.paused ? 0 : b * 100) + '%';
}
const micBtn = (L) => `<button class="btn${L.micOff ? ' micoff' : ''}" id="micbtn" data-act="micToggle" aria-pressed="${L.micOff ? 'true' : 'false'}" title="Matikan atau nyalakan mikrofon (Ctrl Shift M)">${ico(L.micOff ? 'micoff' : 'mic')}${L.micOff ? 'Mic mati' : 'Mic menyala'}</button>`;
H.micToggle = () => {
  const L = S.live; if (!L || L.mode === 'offline') return;
  L.micOff = !L.micOff;
  if (REAL) tauri('mic_rekam', { aktif: !L.micOff }).catch((e) => toast(String(e)));
  const b = $('#micbtn'); if (b) b.outerHTML = micBtn(L);
  toast(L.micOff ? 'Mikrofon dimatikan, suaramu tidak direkam' : 'Mikrofon menyala');
  paintLive(true);
};
function viewLive() {
  const L = S.live;
  if (!L) {
    return { name: 'Rekaman', html: `<div class="title-row"><div><h1>Rekaman</h1><p class="sub">Tidak ada rekaman yang berjalan.</p></div><div class="actions"><button class="btn primary" data-act="startRec">${ico('mic')}Mulai merekam</button></div></div><div class="empty-frame">Tekan <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>R</kbd> dari aplikasi apa pun untuk mulai merekam.</div>` };
  }
  const sttCloud = ST.stt.engine === 'groq', off = L.mode === 'offline', pr = primary(), pu = purposeOf(L.purpose), isRapat = pu.id === 'rapat';
  const sttName = sttCloud ? 'Groq Whisper' : whisperOf(ST.stt.model).label;
  return {
    name: 'Rekaman', html: `
    <div class="title-row"><div style="min-width:0;flex:1">
      <h1><input class="title-edit" id="livetitle" value="${esc(L.title)}" placeholder="${isRapat ? 'Rapat tanpa judul' : 'Tanpa judul'}" aria-label="Judul ${pu.noun}" data-inp="liveTitle" autocomplete="off"></h1>
      <p class="sub">Mulai ${L.startLabel || '16.20'} · ${off ? (isRapat ? 'rapat tatap muka, satu mikrofon ruangan' : `${pu.noun} tatap muka, satu mikrofon ruangan`) : isRapat ? 'rapat online, mikrofon dan audio sistem' : `${pu.name.toLowerCase()}, ${L.micOff ? 'audio komputer' : 'audio komputer dan mikrofon'}`} · transkrip oleh ${esc(sttName)}${sttCloud ? ' (cloud)' : ' di komputer ini'}, ${pr ? `ringkasan oleh ${esc(pr.name)} setelah rapat selesai` : 'ringkasan dibuat setelah kamu menambahkan penyedia di Pengaturan'}.</p></div>
      <div class="actions">${off ? '' : micBtn(L)}<button class="btn" id="pausebtn" data-act="pauseRec">${L.paused ? ico('play') + 'Lanjutkan' : ico('pause') + 'Jeda'}</button><button class="btn primary" data-act="endAsk">${ico('stop')}${isRapat ? 'Akhiri rapat' : 'Selesai merekam'}</button></div></div>
    <div class="live-grid">
      <section class="panel" aria-label="Transkrip langsung">
        <div class="live-head" style="margin-bottom:16px"><span class="rec-dot" id="recdot"></span><span class="timer" id="livetimer">00:00</span><span class="muted" id="livestate">Merekam</span><span class="meta" id="livelag" style="margin-left:auto">${L.lagText || 'Transkrip tertinggal ±2 dtk'}</span></div>
        <div class="live-lanes" style="margin-bottom:16px">
          <div class="live-lane"><span class="lname">${off ? 'Ruangan' : 'Saya'}</span><canvas id="cv-me" aria-label="${off ? 'Level suara ruangan' : 'Level suara mikrofon'}"></canvas><span class="db"><span id="db-me">—</span> dB</span></div>
          ${off ? '' : `<div class="live-lane"><span class="lname">${purposeOf(L.purpose).them}</span><canvas id="cv-them" aria-label="Level audio sistem"></canvas><span class="db"><span id="db-them">—</span> dB</span></div>`}
        </div>
        <header style="margin-bottom:4px"><h2>Transkrip langsung</h2><span class="meta" id="livecount"></span></header>
        <div class="live-scroll" id="livescroll"><div class="turns" id="liveturns"></div></div>
        <div class="jump" id="jump" hidden><button class="btn sm" data-act="followOn">${ico('download')}Ke yang terbaru</button></div>
      </section>
      <div style="display:grid;gap:var(--gap)">
        <section class="panel" aria-labelledby="h-notes"><header><h2 id="h-notes">Catatan saya</h2><button class="btn sm" data-act="markMoment">${ico('bookmark')}Tandai momen</button></header>
          <label class="sr" for="livenotes">Catatan saya</label>
          <textarea id="livenotes" class="textarea" rows="9" placeholder="Tulis apa pun. Catatan digabung ke ringkasan saat rapat berakhir." data-inp="liveNotes">${esc(L.notes)}</textarea></section>
        <section class="panel" aria-labelledby="h-src"><header><h2 id="h-src">Sumber audio</h2></header>
          <div class="rows">
            <div class="row" style="display:grid;gap:6px;align-items:stretch"><div style="display:flex;justify-content:space-between;gap:8px"><span class="title">${off ? 'Mikrofon ruangan' : 'Mikrofon'}</span></div><span class="sub">${esc(off ? ST.audio.roomMic : ST.audio.mic)}</span><div class="meter"><i id="mt-me"></i></div></div>
            ${off ? '' : `<div class="row" style="display:grid;gap:6px;align-items:stretch"><div style="display:flex;justify-content:space-between;gap:8px"><span class="title">Audio sistem</span></div><span class="sub">${esc(ST.audio.sys)}</span><div class="meter"><i id="mt-them"></i></div></div>`}
          </div>
          <p class="meta" style="margin-top:8px">${off ? 'Semua suara di ruangan dicatat. Taruh mikrofon di tengah meja.' : ST.audio.follow ? 'Perangkat keluaran berganti? Rekaman mengikuti otomatis.' : 'Mengikuti perangkat keluaran otomatis dimatikan.'}</p></section>
      </div>
    </div>`,
    after() {
      paintLive(true);
      const sc = $('#livescroll');
      sc.addEventListener('scroll', () => { const atEnd = sc.scrollHeight - sc.scrollTop - sc.clientHeight < 24; S.live.follow = atEnd; $('#jump').hidden = atEnd; });
      const onR = () => paintLive(); window.addEventListener('resize', onR); cleanup.push(() => window.removeEventListener('resize', onR));
    },
  };
}
H.followOn = () => { S.live.follow = true; const sc = $('#livescroll'); sc.scrollTop = sc.scrollHeight; $('#jump').hidden = true; };
H.liveTitle = (el) => { S.live.title = el.value; };
H.liveNotes = (el) => { S.live.notes = el.value; };
H.markMoment = () => { const t = $('#livenotes'); t.value += `${t.value && !t.value.endsWith('\n') ? '\n' : ''}[${fmtDur(liveElapsed())}] `; S.live.notes = t.value; t.focus(); toast(`Momen ditandai pada ${fmtDur(liveElapsed())}`); };
H.endAsk = () => {
  const L = S.live, pr = primary(), P = pr ? PROVIDERS[pr.prov] : null, bk = ST.failover ? readyList().slice(1) : [];
  const who = !pr ? 'Belum ada penyedia yang siap, jadi ringkasan akan tertunda sampai kamu memperbaikinya di Pengaturan.' : `Ringkasan dibuat oleh ${esc(pr.name)} (${esc(P.short)})${P.place === 'local' ? ' di komputer ini' : ', hanya teks transkrip yang dikirim'}${bk.length ? `. Kalau gagal, otomatis pindah ke ${esc(bk[0].name)}` : ''}.`;
  S.dialog = { title: `Akhiri “${L.title || 'Rapat tanpa judul'}”?`, body: `<p class="muted">Durasi ${fmtDur(liveElapsed())}, ${L.turns.length} giliran bicara. ${who}</p>`, buttons: [{ label: 'Lanjut merekam', act: 'dlgClose' }, { label: 'Akhiri dan ringkas', act: 'endDo', cls: 'primary' }] };
  paintDialog();
};
H.endDo = () => {
  const L = S.live, pr = primary() || ST.chain[0]; clearInterval(S.liveTimer);
  const turns = L.turns.map((t) => [Math.round(t.t), t.who, t.text]);
  const dur = Math.max(Math.round(liveElapsed()), (turns.length ? turns.at(-1)[0] : 0) + 5);
  S.newN = (S.newN || 0) + 1; const uid = 'mn' + S.newN;
  const chars = turns.reduce((s, t) => s + t[2].length, 0);
  const m = { id: uid, title: L.title.trim() || `Rapat ${fmtDateShort(TODAY)}, 16.20`, date: TODAY, start: '16:20', dur, src: L.mode === 'offline' ? 'Tatap muka' : 'Rapat online', mode: L.mode, stt: ST.stt.engine === 'groq' ? 'Groq Whisper' : whisperOf(ST.stt.model).label, sum: { engine: pr.prov, model: pr.model, name: pr.name }, chars, status: 'processing', summary: null, turns, notes: L.notes, cites: {} };
  meetings.unshift(m);
  S.live = null; S.dialog = null; paintDialog(); paintRecNow();
  S.proc = { mid: m.id, step: 0 };
  go('#proses-' + m.id);
};

// Pemrosesan
function procItems(m) {
  const P = PROVIDERS[m.sum.engine];
  return [['Menyelesaikan transkrip', `${m.stt} · di komputer ini`], ['Membuat ringkasan', `${P.short} · ${m.sum.model}${P.place === 'local' ? ' · di komputer ini' : ''}`], ['Menyimpan ke D:\\Rapat\\wemeet', `${m.turns.length} giliran bicara, ${fmtDur(m.dur)}`]];
}
function stepsHTML(m) {
  const st = S.proc.step, items = procItems(m);
  return items.map(([t, s], i) => `<div class="step ${i < st ? 'done' : i === st ? 'run' : 'wait'}"><span class="mk">${i < st ? ico('check', 'sm') : ''}</span><div><b style="font-weight:500">${t}</b><div class="meta">${esc(s)}</div></div><span class="meta">${i < st ? 'Selesai' : i === st ? 'Berjalan' : 'Menunggu'}</span></div>`).join('');
}
function viewProcessing({ id }) {
  const m = mById(id);
  if (!m || !S.proc || S.proc.mid !== id) return { name: 'Memproses', html: '', after() { go('#rapat-' + id); } };
  return {
    name: 'Memproses', html: `<div class="title-row"><div><h1>Memproses rapat</h1><p class="sub">${esc(m.title)} · ${fmtDur(m.dur)}. Kamu boleh membuka layar lain, hasilnya tersimpan otomatis.</p></div></div>
    <section class="panel" style="max-width:640px"><div class="steps" id="steps">${stepsHTML(m)}</div></section>`,
    after() {
      const n = procItems(m).length, t = n === 4 ? [1100, 900, 1800, 700] : [1100, 1800, 700]; let i = 0;
      const next = () => {
        if (ROUTE.name !== 'proses') return;
        if (i >= n) { finalizeMeeting(m); S.proc = null; go('#rapat-' + m.id); return; }
        S.proc.step = i; const s = $('#steps'); if (s) s.innerHTML = stepsHTML(m);
        const to = setTimeout(() => { i++; next(); }, t[i]); cleanup.push(() => clearTimeout(to));
      };
      next();
    },
  };
}
function buildLiveSummary(m) {
  const n = m.turns.length; if (n < 4) return null;
  const text = liveSummaryParts.text.filter(([k]) => n >= k).map(([, s]) => s).join(' ');
  const decisions = liveSummaryParts.decisions.filter(([k]) => n >= k).map(([, s]) => s);
  for (const [k, a] of liveSummaryParts.actions) if (n >= k && !actions.find((x) => x.mid === m.id && x.text === a.text)) actions.push({ id: 'n' + m.id + k, mid: m.id, text: a.text, owner: a.owner, due: a.due, done: false });
  return { text: text || 'Rapat singkat tanpa keputusan yang tercatat.', decisions, questions: [] };
}
function finalizeMeeting(m) {
  const r = applyChain(m);
  if (!r.winner) { m.status = 'failed'; m.error = { msg: chainFailText(r) }; m.summary = null; return; }
  m.status = 'ok'; m.summary = buildLiveSummary(m);
}

// Pengaturan
const setRow = (title, desc, body) => `<section class="set-row"><div class="lbl"><h2>${title}</h2><p>${desc}</p></div><div class="set-panel">${body}</div></section>`;
function flowData() {
  const pr = primary(), P = pr ? PROVIDERS[pr.prov] : PROVIDERS.ollama, sttCloud = ST.stt.engine === 'groq';
  const sttLabel = sttCloud ? 'Whisper large-v3-turbo' : whisperOf(ST.stt.model).label;
  const nodes = [{ t: 'Audio rapat', s: 'Mikrofon, plus audio sistem untuk rapat online', place: 'local' }, { t: 'Transkrip', s: sttLabel, place: sttCloud ? 'Groq' : 'local' }, { t: 'Ringkasan', s: pr ? modelName(pr.model) : 'Belum ada penyedia', place: P.place }];
  const groups = [];
  for (const n of nodes) { const g = groups.at(-1); if (g && g.place === n.place) g.nodes.push(n); else groups.push({ place: n.place, nodes: [n] }); }
  return { groups, sttCloud, P };
}
function flowHTML() {
  const { groups, sttCloud, P } = flowData(); let out = '';
  groups.forEach((g, i) => {
    if (i > 0) {
      const first = g.nodes[0].t, cloud = g.place !== 'local';
      const label = !cloud ? 'Hasil teks kembali' : first === 'Transkrip' ? 'Potongan audio 30 dtk' : 'Teks transkrip';
      out += `<div class="flow-arrow ${cloud ? 'out' : ''}"><span>${label}</span><i></i></div>`;
    }
    const cloud = g.place !== 'local';
    out += `<div class="flow-group ${cloud ? 'cloud' : ''}"><div class="place">${ico(cloud ? 'cloud' : 'lock', 'sm')}${cloud ? esc(g.place) : 'Di komputer ini'}</div><div class="flow-nodes">${g.nodes.map((n) => `<div class="flow-node"><b>${n.t}</b><span>${esc(n.s)}</span></div>`).join('')}</div></div>`;
  });
  const items = [], to = [];
  if (sttCloud) { items.push('potongan audio'); to.push('Groq'); }
  if (P.place !== 'local') { items.push('teks transkrip'); if (!to.includes(P.place)) to.push(P.place); }
  const bk = ST.failover ? [...new Set(readyList().slice(1).map((e) => PROVIDERS[e.prov]).filter((p) => p.place !== 'local' && p.place !== P.place).map((p) => p.place))] : [];
  const bkNote = bk.length ? ` Jika penyedia utama gagal, teks transkrip yang sama dikirim ke ${bk.join(' dan ')}.` : '';
  const note = items.length ? `<b>Keluar dari komputer:</b> ${items.join(' dan ')}, ke ${to.join(' dan ')}. ${sttCloud ? '' : 'Audio tidak pernah dikirim.'}${bkNote}` : `<b>${bk.length ? 'Selama Ollama berjalan, tidak ada yang keluar dari komputer ini.' : 'Tidak ada yang keluar dari komputer ini.'}</b> Audio, transkrip, dan ringkasan diproses lokal.${bkNote}`;
  return `<div class="flow">${out}</div><p class="flow-note">${note}</p>`;
}
function viewSettings({ area }) {
  const f = { ai: setAI, hasil: setHasil, transkripsi: setTranskripsi, audio: setAudio, data: setData, tampilan: setTampilan }[area] || setAI;
  const out = f();
  return {
    ...out,
    after(v) {
      const cur = v.querySelector('.set-tabs [aria-current="page"]');
      if (cur) cur.scrollIntoView({ block: 'nearest', inline: 'center' });
      if (out.after) out.after(v);
    },
    html: `<div class="settings">
      <nav class="set-tabs" aria-label="Bagian pengaturan">${NAV2.map((n) => `<a href="${n.href}" ${n.key === area ? 'aria-current="page"' : ''}>${n.label}</a>`).join('')}</nav>
      <div class="set-main">${out.html}</div>
    </div>`,
  };
}

// Ringkasan AI: urutan utama dan cadangan
const rerender = () => { const y = scrollY; render(); scrollTo(0, y); };
const draftNew = (prov) => ({ id: null, prov, name: '', key: '', model: REAL ? '' : PROVIDERS[prov].models[0] || '', tested: !REAL && prov === 'ollama', replaceKey: true, custom: false, msg: null, url: PROVIDERS[prov].base || '', models: null });
const draftEdit = (e) => ({ id: e.id, prov: e.prov, name: e.name, key: '', model: e.model, tested: e.tested, replaceKey: false, custom: !REAL && !PROVIDERS[e.prov].models.includes(e.model) && e.prov !== 'compat', msg: null, url: e.url || PROVIDERS[e.prov].base || '', models: REAL ? [e.model] : null });
const modelList = (d) => d.models || (REAL ? [] : PROVIDERS[d.prov].models);
const statusPill = (e) => {
  if (e.status === 'invalid') return '<span class="pill neg">Key tidak valid</span>';
  if (e.status === 'cool') return `<span class="pill warn">Istirahat ${e.cool} mnt</span>`;
  if (PROVIDERS[e.prov].needsKey && !e.last4) return '<span class="pill warn">Belum ada key</span>';
  return '<span class="pill pos">Siap</span>';
};
function chainHTML() {
  const n = ST.chain.length;
  if (!n) return '<div class="empty-frame">Belum ada penyedia. Tambahkan minimal satu supaya rapat bisa diringkas.</div>';
  return `<div class="chain">${ST.chain.map((e, i) => {
    const P = PROVIDERS[e.prov];
    return `<div class="crow">${REAL ? '' : `<div class="rank">${i === 0 ? 'Utama' : 'Cadangan ' + i}</div>`}
      <div class="grow"><b>${esc(e.name)}</b><span class="meta">${esc(P.short)}${e.last4 ? ' · ····' + e.last4 : ''} · bawaan ${esc(modelName(e.model))}${REAL && e.models && e.models.length > 1 ? ' · ' + e.models.length + ' model tersedia' : ''}</span></div>
      ${statusPill(e)}
      <div class="crow-btns">${REAL ? '' : `<button class="iconbtn up" data-act="chMove" data-id="${e.id}" data-d="-1" aria-label="Naikkan ${esc(e.name)}" ${i === 0 ? 'disabled' : ''}>${ico('chev', 'sm')}</button><button class="iconbtn down" data-act="chMove" data-id="${e.id}" data-d="1" aria-label="Turunkan ${esc(e.name)}" ${i === n - 1 ? 'disabled' : ''}>${ico('chev', 'sm')}</button>`}<button class="btn sm" data-act="chEdit" data-id="${e.id}">Ubah</button></div></div>`;
  }).join('')}</div>`;
}
function editorHTML() {
  const d = S.edit; if (!d) return '';
  const P = PROVIDERS[d.prov], isNew = !d.id, existing = d.id && ST.chain.find((x) => x.id === d.id);
  const provOpt = (k) => `<button class="opt" role="radio" aria-checked="${k === d.prov}" data-act="chProv" data-id="${k}"><b>${esc(PROVIDERS[k].label)}</b><span>${esc(PROVIDERS[k].blurb)}</span></button>`;
  let f = '';
  if (isNew) f += `<div class="field"><span class="label" id="lb-prov">Penyedia</span><div class="opts" role="radiogroup" aria-labelledby="lb-prov">${PROV_ORDER.map(provOpt).join('')}</div></div>`;
  f += `<div class="field"><label for="drname">Nama</label><input id="drname" class="input" value="${esc(d.name)}" placeholder="${esc(P.short)} ${isNew ? 'cadangan' : ''}" data-inp="drName" autocomplete="off"><span class="hint">Nama bebas, supaya kamu bisa membedakan beberapa key dari penyedia yang sama.</span></div>`;
  if (d.prov === 'ollama') f += `<div class="field"><label for="ourl">Alamat server Ollama</label><input id="ourl" class="input mono" value="${esc(d.url)}" data-inp="drUrl"></div>`;
  if (d.prov === 'compat') f += `<div class="field"><label for="curl">Alamat API</label><input id="curl" class="input mono" value="${esc(d.url)}" data-inp="drUrl" placeholder="https://…/v1"><span class="hint">Alamat yang diakhiri /v1, misalnya https://api.openai.com/v1.</span></div>`;
  if (P.needsKey) {
    f += `<div class="field"><label for="keyin">API key ${esc(P.short)}</label>${d.replaceKey
      ? `<input class="input mono" id="keyin" type="password" value="${esc(d.key)}" placeholder="${esc(P.keyHint || 'Tempel key di sini')}…" autocomplete="off" spellcheck="false" data-inp="drKey">`
      : `<div class="input-join"><input class="input" id="keyin" value="••••••••••••${existing.last4}" disabled aria-label="Key tersimpan, berakhir ${existing.last4}"><button class="btn" data-act="drReplace">Ganti key</button></div>`}
      <span class="hint">Disimpan di Windows Credential Manager, bukan di berkas pengaturan. Setelah disimpan, key tidak ditampilkan lagi.${P.keyUrl ? ` Buat key di <span class="mono">${esc(P.keyUrl)}</span> <button type="button" class="linkbtn" data-act="copyText" data-t="https://${esc(P.keyUrl)}">salin alamat</button>` : ''}</span></div>`;
  } else if (P.keyUrl) {
    f += `<p class="meta">Pasang Ollama dari <span class="mono">${esc(P.keyUrl)}</span>, lalu unduh model, misalnya <span class="mono">ollama pull qwen2.5:7b</span>.</p>`;
  }
  const mid = d.msg ? `<span class="meta" role="status" style="color:${d.msg.ok === true ? 'var(--positive)' : d.msg.ok === false ? 'var(--negative)' : ''}">${esc(d.msg.t)}</span>` : '';
  f += `<div style="display:flex;gap:12px;align-items:center;flex-wrap:wrap"><button class="btn" data-act="chTest">Tes koneksi</button>${mid}</div>`;
  if (d.prov === 'compat' && !modelList(d).length) {
    f += `<div class="field"><label for="drmodel">Nama model</label><input id="drmodel" class="input mono" value="${esc(d.model || 'gpt-4o-mini')}" data-inp="drModel"><span class="hint">Penyedia ini tidak selalu punya daftar model, jadi tulis namanya sendiri.</span></div>`;
  } else {
    const list = modelList(d), locked = !d.tested && !(REAL && list.length);
    f += `<div class="field"><label for="msel">Model bawaan</label><select id="msel" class="select" data-chg="drSel" ${locked ? 'disabled' : ''}>${locked ? '<option>Tes koneksi dulu</option>' : list.map((x) => `<option value="${esc(x)}" ${!d.custom && x === d.model ? 'selected' : ''}>${esc(modelName(x))}</option>`).join('') + `<option value="__custom" ${d.custom ? 'selected' : ''}>Tulis nama model sendiri…</option>`}</select>
      ${d.custom && !locked ? `<input class="input mono" aria-label="Nama model sendiri" value="${esc(d.model)}" data-inp="drModel" placeholder="nama-model">` : ''}
      <span class="hint">${locked ? `Daftar model diambil dari ${esc(P.url)} setelah koneksi berhasil dites, jadi hanya model yang boleh dipakai key ini yang muncul.` : `Dipakai kalau sebuah tugas tidak memilih model lain. Semua model dari key ini bisa dipilih per tugas di Ringkasan dan dokumen. ID: <span class="mono">${esc(d.model)}</span>${d.prov === 'ollama' ? ` · memakai sekitar ${fmtDec(P.ram[d.model] || 5)} GB RAM` : ''}`}</span></div>`;
  }
  f += `<div id="editerr" class="notice" role="alert" hidden></div>
    <div style="display:flex;gap:8px;justify-content:space-between;flex-wrap:wrap"><div style="display:flex;gap:8px"><button class="btn primary" data-act="drSave">${isNew ? 'Tambahkan ke urutan' : 'Simpan'}</button><button class="btn" data-act="drCancel">Batal</button></div>${isNew ? '' : `<button class="btn text neg" data-act="chDelAsk" data-id="${d.id}">${ico('trash')}Hapus dari urutan</button>`}</div>`;
  return `<div class="editor" role="group" aria-label="${isNew ? 'Tambah penyedia' : 'Ubah ' + esc(d.name)}">${f}</div>`;
}
const paintEditor = () => { const e = $('#editor'); if (e) e.innerHTML = editorHTML(); };
// Penyedia AI
function setAI() {
  const n = ST.chain.length, ready = readyList().length;
  const trig = ['kena batas pemakaian (429)', 'server penyedia bermasalah', 'waktu habis atau jaringan putus', 'model tidak ada atau transkrip terlalu panjang untuk penyedia itu'];
  return {
    name: 'Penyedia AI',
    after() { cleanup.push(() => { if (!location.hash.startsWith('#pengaturan-ai')) S.edit = null; }); },
    html: `
    <div class="title-row"><div><h1>Penyedia AI</h1><p class="sub">${n ? `${n} key tersimpan, ${ready} siap dipakai.` : 'Belum ada key.'} Key disimpan di Windows Credential Manager, tidak di berkas pengaturan, dan hanya empat karakter terakhirnya yang ditampilkan.</p></div></div>
    ${setRow('Key API', (REAL ? 'Satu key cukup untuk satu akun: semua model dari akun itu bisa dipilih untuk tiap tugas di Ringkasan dan dokumen. Groq dan Gemini punya tier gratis.' : 'Tambahkan key dari penyedia mana pun. Groq dan Gemini punya tier gratis. Siapa memakai key yang mana diatur di Ringkasan dan dokumen.'), `${chainHTML()}
      <div id="editor">${editorHTML()}</div>
      <div style="display:flex;gap:8px;flex-wrap:wrap"><button class="btn" data-act="chAdd">${ico('plus')}Tambah key</button>${REAL && n ? `<button class="btn" data-act="simChain">Cek semua key</button>` : ''}</div>
      <div id="simres" class="simres" role="status"></div>`)}
    ${setRow('Kalau gagal', 'Rekaman dan transkrip sudah aman di komputer ini; yang dicoba ulang hanya langkah AI.', `
      <div class="sw-row" style="align-items:center"><div class="grow"><b>Pindah otomatis ke cadangan</b><p>Saat penyedia ${trig.join(', ')}.</p></div><label class="switch"><input type="checkbox" ${ST.failover ? 'checked' : ''} data-chg="failSw" aria-label="Pindah otomatis ke cadangan"><i></i></label></div>
      <p class="meta">Batas pemakaian sebagian penyedia berlaku per akun, jadi dua key dari satu akun belum tentu saling menggantikan. Setiap percobaan tercatat di log pengiriman.</p>`)}
    ${REAL ? '' : setRow('Uji perpindahan', 'Khusus prototipe: pura-pura penyedia utama kena batas, lalu lihat apa yang terjadi.', `
      <div class="sw-row" style="align-items:center"><div class="grow"><b>Anggap penyedia utama kena batas (429)</b><p>Berlaku untuk ringkasan berikutnya.</p></div><label class="switch"><input type="checkbox" ${S.demoFail ? 'checked' : ''} data-chg="demoSw" aria-label="Anggap penyedia utama kena batas"><i></i></label></div>
      <div><button class="btn" data-act="simChain">Jalankan uji sekarang</button></div>`)}`,
  };
}

// Ringkasan dan dokumen
function setHasil() {
  const sec = ST.sections, m1 = mById('m1') || meetings.find((m) => m.summary) || { title: 'contoh', summary: null }, s = m1.summary || { text: 'Ringkasan rapat ditulis di sini dalam bahasa Indonesia.', decisions: ['Keputusan yang disepakati'], questions: ['Hal yang belum terjawab'] };
  const sentence = s.text.split('. ')[0] + '.';
  return {
    name: 'Ringkasan dan dokumen',
    html: `
    <div class="title-row"><div><h1>Ringkasan dan dokumen</h1><p class="sub">Semua hasil ditulis dalam bahasa Indonesia, apa pun bahasa rapatnya. Nama, angka, dan istilah teknis dipertahankan.</p></div></div>
    ${REAL ? setRow('Penyedia per tugas', 'Yang utama dicoba dulu; cadangan dipakai bila utama gagal atau kena batas. Tiap baris memilih penyedia, lalu modelnya. Penyedia yang sama boleh muncul di beberapa baris dengan model berbeda: jatah gratis dihitung per model, jadi kalau satu model kena batas, model lain dari penyedia itu tetap jalan.', `<div id="tasks">${ST.chain.length ? tasksHTML() : '<div class="empty-frame">Belum ada key. <a href="#pengaturan-ai" style="text-decoration:underline">Tambahkan di Penyedia AI</a>.</div>'}</div>`) : ''}
    ${setRow('Isi ringkasan', 'Bagian yang ditulis di tab Ringkasan setiap rapat.', `
      <div>${[['ringkasan', 'Ringkasan singkat'], ['keputusan', 'Keputusan'], ['tindak', 'Tindak lanjut'], ['pertanyaan', 'Pertanyaan terbuka']].map(([k, l]) => `<div class="sw-row" style="align-items:center"><div class="grow"><b>${l}</b></div><label class="switch"><input type="checkbox" ${sec[k] ? 'checked' : ''} data-chg="secChk" data-k="${k}" aria-label="${l}"><i></i></label></div>`).join('')}</div>
      <div id="preview" class="preview">${previewHTML(s, sentence)}</div>`)}`,
  };
}

function setRingkasan() {
  const pr = primary(), bk = readyList().length - (pr ? 1 : 0);
  const sec = ST.sections, m1 = mById('m1') || meetings.find((m) => m.summary) || { title: 'contoh', summary: null }, s = m1.summary || { text: 'Ringkasan rapat ditulis di sini dalam bahasa Indonesia.', decisions: ['Keputusan yang disepakati'], questions: ['Hal yang belum terjawab'] };
  const sentence = s.text.split('. ')[0] + '.';
  const sub = pr ? `Utama: ${esc(pr.name)} · <span class="mono">${esc(modelName(pr.model))}</span>${ST.failover && bk ? `, dengan ${bk} cadangan siap` : ''}.` : 'Belum ada penyedia yang siap.';
  const trig = ['kena batas permintaan (429)', 'server penyedia bermasalah (5xx)', 'waktu habis atau jaringan putus', 'key ditolak (401): ditandai tidak valid dan dilewati'];
  return {
    name: 'Ringkasan AI',
    after() { cleanup.push(() => { if (!location.hash.startsWith('#pengaturan-ai')) S.edit = null; }); },
    html: `
    <div class="title-row"><div><h1>Ringkasan AI</h1><p class="sub">${sub} Ringkasan dibuat setelah rapat selesai; transkripnya sendiri tidak berubah.</p></div></div>
    <section class="panel" style="margin-bottom:8px" aria-labelledby="h-flow"><header><h2 id="h-flow">Yang keluar dari komputer dengan pengaturan ini</h2></header>${flowHTML()}</section>
    ${setRow(REAL ? 'Penyedia dan key' : 'Urutan penyedia', REAL ? 'Semua API key yang kamu punya. Di bagian berikutnya kamu memilih key dan model mana yang dipakai untuk setiap tugas; urutan di sini jadi urutan bawaan.' : 'Aplikasi mencoba dari atas. Kalau satu gagal, otomatis lanjut ke berikutnya dan rapat tidak terputus. Setiap pengguna memasukkan key-nya sendiri.', `${chainHTML()}
      <div id="editor">${editorHTML()}</div>
      <div><button class="btn" data-act="chAdd">${ico('plus')}Tambah penyedia atau key</button></div>`)}
    ${REAL ? setRow('Dipakai untuk', 'Setiap tugas punya urutan sendiri: yang utama dicoba dulu, cadangan dipakai bila utama gagal atau kena batas. Tiap baris memilih penyedia, lalu modelnya. Penyedia yang sama boleh muncul di beberapa baris dengan model berbeda: jatah gratis dihitung per model, jadi kalau satu model kena batas, model lain dari penyedia itu tetap jalan.', `<div id="tasks">${tasksHTML()}</div>`) : ''}
    ${setRow('Kalau gagal', 'Yang dipindahkan hanya langkah ringkasan. Rekaman dan transkrip sudah aman di komputer ini.', `
      <div class="sw-row" style="align-items:center"><div class="grow"><b>Pindah otomatis ke berikutnya</b><p>Dipicu oleh: ${trig.join('; ')}. Permintaan yang tidak akan berhasil di mana pun (misalnya transkrip terlalu panjang) tidak memicu perpindahan.</p></div><label class="switch"><input type="checkbox" ${ST.failover ? 'checked' : ''} data-chg="failSw" aria-label="Pindah otomatis ke berikutnya"><i></i></label></div>
      <p class="meta">Key yang kena batas istirahat sesuai waktu dari penyedia, lalu kembali ke urutan teratas. Pindah ke penyedia lain berarti transkrip dikirim ke pihak itu; setiap percobaan tercatat di log pengiriman. Batas laju sebagian penyedia berlaku per akun, jadi dua key dari satu akun belum tentu saling menggantikan.</p>`)}
    ${REAL ? setRow('Uji urutan', 'Cek setiap penyedia: apakah key diterima dan model yang dipilih tersedia. Tidak ada transkrip yang dikirim.', `
      <div style="display:flex;gap:12px;align-items:center;flex-wrap:wrap"><button class="btn" data-act="simChain" ${ST.chain.length ? '' : 'disabled'}>Cek semua penyedia</button></div><div id="simres" class="simres" role="status"></div>`)
    : setRow('Uji perpindahan', 'Khusus prototipe: pura-pura penyedia utama kena batas, lalu lihat apa yang terjadi.', `
      <div class="sw-row" style="align-items:center"><div class="grow"><b>Anggap penyedia utama kena batas (429)</b><p>Berlaku untuk ringkasan berikutnya: akhiri rekaman, atau tekan Coba lagi pada “Retrospektif sprint 11”.</p></div><label class="switch"><input type="checkbox" ${S.demoFail ? 'checked' : ''} data-chg="demoSw" aria-label="Anggap penyedia utama kena batas"><i></i></label></div>
      <div style="display:flex;gap:12px;align-items:center;flex-wrap:wrap"><button class="btn" data-act="simChain">Jalankan uji sekarang</button></div><div id="simres" class="simres" role="status"></div>`)}
    ${setRow('Bahasa dan isi', 'Atur bahasa ringkasan dan bagian apa saja yang ditulis. Pratinjau di bawah memakai rapat “' + esc(m1.title) + '”.', `
      ${REAL ? '<div class="field"><span class="label">Bahasa ringkasan</span><div>Bahasa Indonesia, apa pun bahasa rapatnya. Nama, angka, dan istilah teknis dipertahankan.</div></div>' : `<div class="field"><label for="lang">Bahasa ringkasan</label><select id="lang" class="select" data-chg="langSel">${['Indonesia', 'English', 'Ikuti bahasa rapat'].map((x) => `<option ${x === ST.lang ? 'selected' : ''}>${x}</option>`).join('')}</select></div>`}
      <div>${[['ringkasan', 'Ringkasan singkat'], ['keputusan', 'Keputusan'], ['tindak', 'Tindak lanjut'], ['pertanyaan', 'Pertanyaan terbuka']].map(([k, l]) => `<div class="sw-row" style="align-items:center"><div class="grow"><b>${l}</b></div><label class="switch"><input type="checkbox" ${sec[k] ? 'checked' : ''} data-chg="secChk" data-k="${k}" aria-label="${l}"><i></i></label></div>`).join('')}</div>
      <div id="preview" style="background:var(--raised);border-radius:var(--radius-control);padding:14px 16px;display:grid;gap:10px">${previewHTML(s, sentence)}</div>`)}
    `,
  };
}
const TASKS = [
  ['ringkasan', 'Ringkasan', 'Dibuat otomatis setelah rapat. Model cepat sudah cukup.'],
  ['rangkuman', 'Rangkuman lengkap', 'Dokumen panjang; model besar dengan konteks panjang (misalnya Gemini) memberi hasil paling rinci.'],
  ['tanya', 'Tanya rapat ini', 'Jawaban singkat tentang isi rapat. Model cepat sudah cukup.'],
];
const taskPicks = (k) => {
  const own = ((ST.tugas || {})[k] || []).filter((p) => ST.chain.some((e) => e.id === p.id));
  return own.length ? own : ST.chain.map((e) => ({ id: e.id, model: null }));
};
const keyLabel = (e) => (e.name.toLowerCase() === PROVIDERS[e.prov].short.toLowerCase() ? e.name : `${e.name} (${PROVIDERS[e.prov].short})`);
const entryModels = (e) => { const list = (e.models && e.models.length ? e.models : [e.model]).slice(); if (!list.includes(e.model)) list.unshift(e.model); return list; };
function tasksHTML() {
  if (!ST.chain.length) return '<div class="empty-frame">Tambahkan penyedia dulu di bagian sebelumnya.</div>';
  S.taskOpen = S.taskOpen || {};
  return TASKS.map(([k, label, desc]) => {
    const picks = taskPicks(k), own = ((ST.tugas || {})[k] || []).length > 0, open = !!S.taskOpen[k];
    const info = (p) => { const e = ST.chain.find((x) => x.id === p.id); return { e, model: p.model || e.model }; };
    const status = (e) => (e.status && e.status !== 'ok' ? statusPill(e) : '');
    const chain = `<ol class="tchain">${picks.map((p, i) => { const { e, model } = info(p); return `<li><span class="ord">${i + 1}</span><span class="who">${esc(e.name)}<small>${i === 0 ? 'Utama' : 'Cadangan'} · ${esc(PROVIDERS[e.prov].short)}</small></span><span class="model mono" title="${esc(model)}">${esc(model)}</span>${status(e)}</li>`; }).join('')}</ol>`;
    const editor = `<div class="tedit-list"><div class="tedit thead" aria-hidden="true"><span></span><span>Penyedia (key)</span><span>Model</span><span></span></div>${picks.map((p, i) => {
      const { e, model } = info(p), n = i + 1;
      return `<div class="tedit"><span class="ord">${n}</span>
        <div class="tfield"><label class="sr" for="tk-${k}-${i}-e">Penyedia ke-${n}</label><select id="tk-${k}-${i}-e" class="select" data-chg="tkEntry" data-t="${k}" data-i="${i}">${ST.chain.map((x) => `<option value="${x.id}" ${x.id === p.id ? 'selected' : ''}>${esc(keyLabel(x))}</option>`).join('')}</select></div>
        <div class="tfield"><label class="sr" for="tk-${k}-${i}-m">Model ke-${n}</label><select id="tk-${k}-${i}-m" class="select mono" data-chg="tkModel" data-t="${k}" data-i="${i}">${entryModels(e).map((mm) => `<option value="${esc(mm)}" ${mm === model ? 'selected' : ''}>${esc(mm)}</option>`).join('')}</select></div>
        <div class="tbtns"><button class="iconbtn up" data-act="tkMove" data-t="${k}" data-i="${i}" data-d="-1" aria-label="Naikkan urutan ${n}" ${i === 0 ? 'disabled' : ''}>${ico('chev', 'sm')}</button><button class="iconbtn down" data-act="tkMove" data-t="${k}" data-i="${i}" data-d="1" aria-label="Turunkan urutan ${n}" ${i === picks.length - 1 ? 'disabled' : ''}>${ico('chev', 'sm')}</button><button class="iconbtn" data-act="tkDel" data-t="${k}" data-i="${i}" aria-label="Hapus urutan ${n}" ${picks.length < 2 ? 'disabled' : ''}>${ico('x', 'sm')}</button></div>
      </div>`;
    }).join('')}
      <div class="tedit-foot"><button class="btn sm" data-act="tkAdd" data-t="${k}" ${picks.length >= 6 ? 'disabled' : ''}>${ico('plus', 'sm')}Tambah cadangan</button>${own ? `<button class="linkbtn" data-act="tkReset" data-t="${k}">Kembali ke urutan bawaan</button>` : ''}</div></div>`;
    return `<section class="task" aria-labelledby="tk-h-${k}">
      <div class="task-head"><div class="grow"><h3 id="tk-h-${k}">${label}</h3><p>${desc}</p></div>
        <button class="btn sm" data-act="tkOpen" data-t="${k}" aria-expanded="${open}">${open ? 'Selesai' : 'Ubah urutan'}</button></div>
      ${open ? editor : chain}
      ${!own && !open ? '<p class="meta">Mengikuti urutan daftar key di Penyedia AI.</p>' : ''}
      ${k === 'rangkuman' ? `<div class="sw-row task-auto"><div class="grow"><b>Buat otomatis setelah rapat</b><p>Kalau mati, dibuat saat kamu menekan tombolnya di rapat. Dokumen panjang memakai kuota lebih banyak.</p></div><label class="switch"><input type="checkbox" ${ST.rkAuto ? 'checked' : ''} data-chg="rkAuto" aria-label="Buat rangkuman lengkap otomatis setelah rapat"><i></i></label></div>` : ''}
    </section>`;
  }).join('');
}
H.tkOpen = (el) => { S.taskOpen = S.taskOpen || {}; S.taskOpen[el.dataset.t] = !S.taskOpen[el.dataset.t]; const box = $('#tasks'); if (box) box.innerHTML = tasksHTML(); const b = $(`[data-act="tkOpen"][data-t="${el.dataset.t}"]`); if (b) b.focus(); };
function previewHTML(s, sentence) {
  const sec = ST.sections, a = actions.find((x) => x.mid === 'm1' && x.owner === 'Saya');
  const bits = [];
  if (sec.ringkasan) bits.push(`<div><div class="meta">Ringkasan</div><div>${esc(sentence)}</div></div>`);
  if (sec.keputusan && s.decisions[0]) bits.push(`<div><div class="meta">Keputusan</div><div>${esc(s.decisions[0])}</div></div>`);
  if (sec.tindak && a) bits.push(`<div><div class="meta">Tindak lanjut</div><div>${esc(a.text)} · ${esc(a.owner)}, ${fmtDateShort(a.due)}</div></div>`);
  if (sec.pertanyaan && s.questions[0]) bits.push(`<div><div class="meta">Pertanyaan terbuka</div><div>${esc(s.questions[0])}</div></div>`);
  return bits.length ? bits.join('') : '<div class="muted">Pilih setidaknya satu bagian untuk ditulis.</div>';
}
H.urlIn = (el) => { ST[el.dataset.k] = el.value; persist(); };
H.langSel = (el) => { ST.lang = el.value; persist(); };
H.secChk = (el) => { ST.sections[el.dataset.k] = el.checked; persist(); const m1 = mById('m1') || meetings.find((m) => m.summary), s = (m1 && m1.summary) || { text: 'Ringkasan rapat ditulis di sini dalam bahasa Indonesia.', decisions: ['Keputusan yang disepakati'], questions: ['Hal yang belum terjawab'] }; $('#preview').innerHTML = previewHTML(s, s.text.split('. ')[0] + '.'); };
H.failSw = (el) => { ST.failover = el.checked; persist(); rerender(); };
H.demoSw = (el) => { S.demoFail = el.checked; for (const e of ST.chain) if (e.status === 'cool') { e.status = 'ok'; e.cool = 0; } persist(); rerender(); };
H.chMove = (el) => { const i = ST.chain.findIndex((e) => e.id === el.dataset.id), j = i + Number(el.dataset.d); if (i < 0 || j < 0 || j >= ST.chain.length) return; [ST.chain[i], ST.chain[j]] = [ST.chain[j], ST.chain[i]]; persist(); rerender(); const b = $(`[data-act="chMove"][data-id="${el.dataset.id}"][data-d="${el.dataset.d}"]`); if (b && !b.disabled) b.focus(); };
H.chAdd = () => { S.edit = draftNew('groq'); paintEditor(); $('#drname').focus(); };
H.chEdit = (el) => { const e = ST.chain.find((x) => x.id === el.dataset.id); S.edit = draftEdit(e); paintEditor(); $('#editor').scrollIntoView({ block: 'nearest' }); };
H.chProv = (el) => { S.edit = Object.assign(draftNew(el.dataset.id), { name: S.edit.name }); paintEditor(); };
H.drName = (el) => { S.edit.name = el.value; };
H.drKey = (el) => { S.edit.key = el.value.trim(); S.edit.tested = false; };
H.drModel = (el) => { S.edit.model = el.value; };
H.drUrl = (el) => { S.edit.url = el.value.trim(); S.edit.tested = false; S.edit.models = null; };
H.copyText = async (el) => { try { await navigator.clipboard.writeText(el.dataset.t); toast('Alamat tersalin'); } catch { toast(el.dataset.t); } };
H.drReplace = () => { S.edit.replaceKey = true; S.edit.tested = false; paintEditor(); $('#keyin').focus(); };
H.drSel = (el) => { if (el.value === '__custom') { S.edit.custom = true; S.edit.model = ''; } else { S.edit.custom = false; S.edit.model = el.value; } paintEditor(); };
H.drCancel = () => { S.edit = null; paintEditor(); };
const keyProblem = (d) => { const P = PROVIDERS[d.prov]; if (!P.needsKey || !d.replaceKey) return ''; if (d.key.length < 8) return 'Isi API key lengkap dari konsol penyedia.'; if (/\s/.test(d.key.trim())) return 'Key berisi spasi. Salin ulang dari konsol penyedia.'; if (!REAL && P.keyHint && !d.key.startsWith(P.keyHint)) return `Key ${P.short} biasanya diawali ${P.keyHint}. Periksa lagi.`; return ''; };
H.chTest = () => {
  const d = S.edit, P = PROVIDERS[d.prov]; d.msg = { t: 'Menguji koneksi…' }; paintEditor();
  setTimeout(() => {
    if (S.edit !== d) return;
    const p = keyProblem(d);
    if (p) d.msg = { ok: false, t: 'Gagal: ' + p };
    else {
      d.tested = true; if (!d.model && P.models.length) d.model = P.models[0];
      d.msg = { ok: true, t: `Terhubung ke ${P.short}${P.models.length ? ` · ${P.models.length} model ditemukan` : ''}` };
    }
    paintEditor();
  }, 900);
};
H.drSave = () => {
  const d = S.edit, P = PROVIDERS[d.prov], err = $('#editerr'), p = keyProblem(d);
  const fail = (t) => { err.textContent = t; err.hidden = false; };
  if (p) return fail(p);
  if (!d.model.trim()) return fail('Pilih atau tulis nama model.');
  if (P.needsKey && !d.tested && d.replaceKey) return fail('Tes koneksi dulu supaya key terbukti bisa dipakai.');
  const name = d.name.trim() || `${P.short}${d.id ? '' : ' cadangan'}`;
  if (d.id) {
    const e = ST.chain.find((x) => x.id === d.id);
    Object.assign(e, { name, model: d.model.trim(), tested: d.tested });
    if (d.replaceKey && P.needsKey) { e.last4 = d.key.slice(-4); e.status = 'ok'; e.cool = 0; }
  } else ST.chain.push({ id: 'k' + Date.now(), prov: d.prov, name, last4: P.needsKey ? d.key.slice(-4) : null, model: d.model.trim(), tested: true, status: 'ok', cool: 0 });
  S.edit = null; persist(); rerender(); toast(P.needsKey ? `Key ${name} disimpan di Windows Credential Manager` : `${name} masuk ke urutan`);
};
H.chDelAsk = (el) => {
  const e = ST.chain.find((x) => x.id === el.dataset.id);
  S.dialog = { title: `Hapus “${esc(e.name)}” dari urutan?`, body: `<p class="muted">${e.last4 ? 'Key dihapus dari Windows Credential Manager di komputer ini. ' : ''}Rapat yang sudah diringkas tidak terpengaruh. Ringkasan berikutnya memakai penyedia lain di urutan.</p>`, buttons: [{ label: 'Batal', act: 'dlgClose' }, { label: 'Hapus', act: 'chDel', id: e.id, cls: 'primary' }] };
  paintDialog();
};
H.chDel = (el) => { ST.chain = ST.chain.filter((e) => e.id !== el.dataset.id); S.edit = null; persist(); S.dialog = null; paintDialog(); rerender(); toast('Dihapus dari urutan'); };
H.simChain = () => {
  const out = $('#simres'), r = runChain(false), lines = [];
  let done = false;
  for (const e of ST.chain) {
    const P = PROVIDERS[e.prov], t = r.tried.find((x) => x.id === e.id), who = `${esc(e.name)} (${esc(P.short)})`;
    if (t) { lines.push(`<div class="sim"><span>${who}</span>${t.result === 'ok' ? '<span class="pill pos">Berhasil, dipakai</span>' : `<span class="pill neg">${esc(t.result)}</span>`}</div>`); if (t.result === 'ok') done = true; }
    else if (e.status === 'cool') lines.push(`<div class="sim"><span>${who}</span><span class="pill warn">Dilewati, istirahat ${e.cool} mnt</span></div>`);
    else if (e.status === 'invalid') lines.push(`<div class="sim"><span>${who}</span><span class="pill neg">Dilewati, key tidak valid</span></div>`);
    else if (!ready(e)) lines.push(`<div class="sim"><span>${who}</span><span class="pill warn">Dilewati, belum ada key</span></div>`);
    else lines.push(`<div class="sim"><span>${who}</span><span class="pill">Tidak dipakai</span></div>`);
  }
  if (!r.winner) lines.push('<div class="sim"><b>Tidak ada penyedia yang berhasil. Ringkasan akan tertunda dan bisa dicoba lagi.</b></div>');
  out.innerHTML = ''; lines.forEach((l, i) => setTimeout(() => { if ($('#simres') === out) out.insertAdjacentHTML('beforeend', l); }, i * 650));
};

// Transkripsi
function setTranskripsi() {
  const st = ST.stt, local = st.engine === 'local', dl = S.dl;
  const eng = (k, t, d) => `<button class="opt" role="radio" aria-checked="${st.engine === k}" data-act="sttEngine" data-id="${k}"><b>${t}</b><span>${d}</span></button>`;
  const models = WHISPER.map((w) => {
    const inst = st.installed.includes(w.id), sel = st.model === w.id;
    const right = dl && dl.id === w.id ? `<div style="display:flex;align-items:center;gap:12px"><div style="width:120px"><div class="progress"><i style="width:${dl.p}%"></i></div><div class="meta num" style="margin-top:4px">${Math.round(dl.p)}% dari ${fmtMB(w.mb)}</div></div>${REAL ? `<button class="btn sm" data-act="sttDlBatal" data-id="${w.id}">Batal</button>` : ''}</div>`
      : inst ? (sel ? '<span class="pill pos">Dipakai</span>' : `<button class="btn sm" data-act="sttModel" data-id="${w.id}">Pakai</button>`) : `<button class="btn sm" data-act="sttDl" data-id="${w.id}">${ico('download')}Unduh ${fmtMB(w.mb)}</button>`;
    return `<div class="row" style="min-height:56px"><div class="grow"><span class="title">${w.label}${w.rec ? ` <span class="pill" style="margin-left:6px">${w.rec}</span>` : ''}</span><span class="sub">${w.note} · ${fmtMB(w.mb)}</span></div><div class="end">${right}</div></div>`;
  }).join('');
  const needKey = !local && !hasKey('groq');
  return {
    name: 'Transkripsi', html: `
    <div class="title-row"><div><h1>Transkripsi</h1><p class="sub">${local ? `Whisper berjalan di komputer ini. Audio tidak pernah keluar.` : 'Audio dikirim ke Groq per potongan 30 detik, lalu teksnya kembali.'}</p></div></div>
    ${REAL ? '' : setRow('Mesin', 'Lokal paling privat dan gratis, tetapi memakai CPU atau GPU komputermu. Groq lebih cepat di komputer yang lemah.', `<div class="opts" role="radiogroup" aria-label="Mesin transkripsi">${eng('local', 'Lokal (Whisper)', 'whisper.cpp, offline setelah model diunduh')}${eng('groq', 'Groq (cloud)', 'whisper-large-v3-turbo lewat API key')}</div>
      ${needKey ? `<div class="notice" role="alert">API key Groq belum diisi. <a href="#pengaturan-ai" style="text-decoration:underline">Isi di Penyedia AI</a>; key yang sama dipakai di sini.</div>` : ''}`)}
    ${local ? setRow('Cara transkripsi', 'Aplikasi ini dibuat untuk membaca hasil setelah rapat, jadi bawaannya Teliti: transkrip tidak berpacu dengan rapat dan boleh tertinggal, supaya hasilnya lebih akurat.', `<div class="opts" role="radiogroup" aria-label="Cara transkripsi">
      <button class="opt" role="radio" aria-checked="${st.mode !== 'cepat'}" data-act="sttMode" data-id="teliti"><b>Teliti</b><span>Lebih akurat. Transkrip boleh tertinggal; setelah rapat diakhiri, sisanya diselesaikan dulu, beberapa menit untuk rapat panjang.</span></button>
      <button class="opt" role="radio" aria-checked="${st.mode === 'cepat'}" data-act="sttMode" data-id="cepat"><b>Cepat</b><span>Teks muncul hampir langsung saat rapat, tetapi lebih sering salah dengar.</span></button></div>`) : ''}
    ${local ? setRow('Model', 'Model yang lebih besar lebih akurat, tetapi lebih lambat dan memakai lebih banyak RAM. Versi ringkas berukuran sekitar sepertiga dengan akurasi hampir sama. Semua model multibahasa.', `<div class="rows">${models}</div>`) : ''}
    ${local && REAL && typeof APP !== 'undefined' && APP.info ? setRow('Folder model', 'Model Whisper disimpan di folder ini. Mengubah folder tidak memindahkan model yang sudah ada.', `<div class="rows"><div class="row" style="min-height:48px"><span class="grow mono" style="font-size:12px;word-break:break-all">${esc(APP.info.folder_model)}</span><button class="btn sm" data-act="ubahFolderModel">Ubah folder</button></div></div>`) : ''}
    ${setRow('Bahasa', 'Bahasa dideteksi otomatis, tetapi hanya di antara yang kamu centang. Ini mencegah bahasa Indonesia terbaca sebagai Melayu. Ringkasan selalu ditulis dalam bahasa Indonesia.', `
      <div class="langs" role="group" aria-label="Bahasa yang mungkin muncul di rapat">${LANGS.map(([c, l]) => `<label class="check-chip"><input type="checkbox" ${st.langs.includes(c) ? 'checked' : ''} data-chg="sttLang" data-k="${c}"><span>${l}</span></label>`).join('')}</div>
      ${REAL ? '' : `<div class="field"><label for="sdet">Periksa ulang bahasa</label><select id="sdet" class="select" data-chg="sttNum" data-k="detectEvery">${[[1, 'Setiap 30 detik, paling tepat untuk rapat campuran'], [3, 'Setiap 1,5 menit, lebih cepat'], [6, 'Setiap 3 menit, paling cepat; bahasa jarang berganti']].map(([v, l]) => `<option value="${v}" ${st.detectEvery === v ? 'selected' : ''}>${l}</option>`).join('')}</select></div>`}`)}
    ${REAL ? setRow('Performa', 'Diatur otomatis sesuai komputer ini.', `<div class="rows"><div class="row" style="min-height:44px"><span class="grow">Percepatan GPU (Vulkan)</span>${typeof APP !== 'undefined' && APP.info && APP.info.gpu ? '<span class="pill pos">Aktif</span>' : '<span class="pill">Tidak aktif di versi ini</span>'}</div><div class="row" style="min-height:44px"><span class="grow">Lewati bagian hening</span><span class="pill pos">Aktif</span></div></div>`) : setRow('Performa', 'Atur cara memakai perangkat keras komputer ini.', `
      <div class="field"><label for="sthr">Thread CPU</label><select id="sthr" class="select" data-chg="sttNum" data-k="threads">${[[0, 'Otomatis (sesuai jumlah inti)'], [4, '4 thread'], [6, '6 thread'], [8, '8 thread']].map(([v, l]) => `<option value="${v}" ${st.threads === v ? 'selected' : ''}>${l}</option>`).join('')}</select></div>
      <div class="sw-row"><div class="grow"><b>Percepatan GPU (Vulkan)</b><p>Memakai kartu grafis bila tersedia, termasuk grafis terintegrasi. Paling terasa pada model Turbo.</p></div><label class="switch"><input type="checkbox" ${st.vulkan ? 'checked' : ''} data-chg="sttOpt" data-k="vulkan" aria-label="Percepatan GPU"><i></i></label></div>
      <div class="sw-row"><div class="grow"><b>Lewati bagian hening</b><p>Memotong jeda dan keheningan sebelum transkripsi supaya lebih cepat dan tidak menghasilkan teks khayalan.</p></div><label class="switch"><input type="checkbox" ${st.vad ? 'checked' : ''} data-chg="sttOpt" data-k="vad" aria-label="Lewati bagian hening"><i></i></label></div>`)}`,
  };
}
H.sttMode = (el) => { ST.stt.mode = el.dataset.id; persist(); const y = scrollY; render(); scrollTo(0, y); };
H.sttEngine = (el) => { ST.stt.engine = el.dataset.id; persist(); const y = scrollY; render(); scrollTo(0, y); };
H.sttModel = (el) => { ST.stt.model = el.dataset.id; persist(); const y = scrollY; render(); scrollTo(0, y); };
H.sttLang = (el) => { const L = ST.stt.langs, c = el.dataset.k; if (el.checked) { if (!L.includes(c)) L.push(c); } else if (L.length > 1) L.splice(L.indexOf(c), 1); else { el.checked = true; toast('Pilih minimal satu bahasa'); } persist(); };
H.sttNum = (el) => { ST.stt[el.dataset.k] = Number(el.value); persist(); };
H.sttOpt = (el) => { ST.stt[el.dataset.k] = el.type === 'checkbox' ? el.checked : el.value; persist(); };
H.sttDl = (el) => {
  if (S.dl) return; const id = el.dataset.id; S.dl = { id, p: 0 };
  const y = scrollY; render(); scrollTo(0, y);
  const tm = setInterval(() => {
    S.dl.p = Math.min(100, S.dl.p + 6 + Math.random() * 6);
    if (S.dl.p >= 100) { clearInterval(tm); ST.stt.installed.push(id); persist(); S.dl = null; if (ROUTE.area === 'transkripsi') { const y2 = scrollY; render(); scrollTo(0, y2); } toast('Model terpasang dan siap dipakai'); return; }
    const i = $('.progress i'); if (i) { i.style.width = S.dl.p + '%'; const mb = WHISPER.find((w) => w.id === id).mb; i.parentElement.nextElementSibling.textContent = `${Math.round(S.dl.p)}% dari ${fmtMB(mb)}`; }
  }, 220);
  cleanup.push(() => {});
};

// Audio
let MICS = ['Headset Mic (Logitech G435)', 'Mikrofon laptop (Realtek)', 'Mikrofon USB (Blue Yeti)'];
let SPKS = ['Speaker (Realtek), bawaan Windows', 'Headset (Logitech G435)', 'Monitor HDMI (Intel)'];
function setAudio() {
  const a = ST.audio;
  const sw = (k, t, d) => `<div class="sw-row"><div class="grow"><b>${t}</b><p>${d}</p></div><label class="switch"><input type="checkbox" ${a[k] ? 'checked' : ''} data-chg="audioOpt" data-k="${k}" aria-label="${t}"><i></i></label></div>`;
  return {
    name: 'Audio', html: `
    <div class="title-row"><div><h1>Audio</h1><p class="sub">Rapat online merekam dua jalur terpisah: mikrofonmu (Saya) dan suara dari komputer (Mereka). Rapat tatap muka memakai satu mikrofon ruangan, dan semua yang terdengar dicatat menjadi satu transkrip.</p></div></div>
    ${setRow('Perangkat', REAL ? 'Pilih perangkat untuk tiap jalur. Pilihan ini dipakai saat rekaman berikutnya dimulai.' : 'Pilih perangkat untuk tiap jalur. Meter di bawah bergerak kalau perangkatnya terbaca.', `
      <div class="field"><label for="mic">Mikrofon (jalur Saya)</label><select id="mic" class="select" data-chg="audioSel" data-k="mic">${MICS.map((x) => `<option ${x === a.mic ? 'selected' : ''}>${x}</option>`).join('')}</select>${REAL ? '' : '<div class="meter" style="margin-top:4px"><i id="am-me"></i></div>'}</div>
      <div class="field"><label for="sys">Audio sistem (jalur Mereka)</label><select id="sys" class="select" data-chg="audioSel" data-k="sys">${SPKS.map((x) => `<option ${x === a.sys ? 'selected' : ''}>${x}</option>`).join('')}</select>${REAL ? '' : '<div class="meter" style="margin-top:4px"><i id="am-them"></i></div>'}</div>
      <div class="field"><label for="roommic">Mikrofon rapat tatap muka</label><select id="roommic" class="select" data-chg="audioSel" data-k="roomMic">${MICS.map((x) => `<option ${x === a.roomMic ? 'selected' : ''}>${x}</option>`).join('')}</select><span class="hint">Dipakai saat kamu memilih Rapat tatap muka. Mikrofon laptop biasanya cukup untuk meja kecil.</span></div>
      ${REAL ? '' : '<div style="display:flex;gap:12px;align-items:center;flex-wrap:wrap"><button class="btn" data-act="audioTest">Tes 5 detik</button><span id="atest" class="meta" role="status"></span></div>'}`)}
    ${REAL ? setRow('Pintasan', 'Berlaku saat jendela wemeet.bot aktif.', `<div class="rows"><div class="row" style="min-height:44px"><span class="grow">Mulai merekam</span><span><kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>R</kbd></span></div></div>`) : setRow('Perilaku', 'Atur apa yang terjadi saat rapat berjalan.', sw('follow', 'Ikuti perangkat keluaran saat berganti', 'Kalau headset dicabut atau dicolok, rekaman audio sistem dibuat ulang otomatis.') + sw('autoStop', 'Berhenti otomatis setelah 3 menit hening', 'Mencegah rekaman tiga jam karena lupa menekan berhenti.') + sw('keepAudio', 'Simpan audio asli untuk diputar ulang', `Mematikan ini menghemat sekitar ${fmtMB(storage.audioMB)} untuk rapat yang ada sekarang; transkrip tetap tersimpan.`))}
    ${REAL ? '' : setRow('Pintasan', 'Berlaku dari aplikasi mana pun saat wemeet.bot berjalan di baki sistem.', `<div class="rows"><div class="row" style="min-height:44px"><span class="grow">Mulai atau hentikan merekam</span><span><kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>R</kbd></span></div></div>`)}`,
    after() {
      if (REAL) return;
      let ph = 0; const tm = setInterval(() => { ph += 0.35; const a = 0.12 + Math.abs(Math.sin(ph)) * 0.5 * Math.random() + 0.05, b = 0.05 + Math.abs(Math.sin(ph * 0.6 + 1)) * 0.35 * Math.random(); const x = $('#am-me'), y = $('#am-them'); if (x) x.style.width = a * 100 + '%'; if (y) y.style.width = b * 100 + '%'; }, 120);
      cleanup.push(() => clearInterval(tm));
    },
  };
}
H.audioSel = (el) => { ST.audio[el.dataset.k] = el.value; persist(); };
H.audioOpt = (el) => { ST.audio[el.dataset.k] = el.checked; persist(); };
H.audioTest = () => {
  const r = $('#atest'); r.style.color = ''; r.textContent = 'Merekam 5 detik…';
  setTimeout(() => { r.style.color = 'var(--positive)'; r.textContent = 'Mikrofon terbaca (puncak −12 dB). Audio sistem terbaca (puncak −21 dB).'; }, 1400);
};

// Data dan privasi
function setData() {
  const parts = [['Rekaman audio', storage.audioMB], ['Transkrip dan ringkasan', storage.textMB], ['Model transkripsi', Object.values(storage.models).reduce((s, v) => s + v, 0)]];
  const total = parts.reduce((s, p) => s + p[1], 0);
  const sentTotal = sendLog.reduce((s, l) => s + l.chars, 0);
  return {
    name: 'Data dan privasi', html: `
    <div class="title-row"><div><h1>Data dan privasi</h1><p class="sub">Semua rekaman, transkrip, dan catatan disimpan di komputer ini. Yang pernah dikirim keluar tercatat di log di bawah.</p></div></div>
    ${setRow('Yang keluar dari komputer', 'Audio selalu diproses di komputer ini. Hanya teks transkrip yang dikirim, dan hanya ke penyedia AI yang kamu pilih.', flowHTML())}
    ${setRow('Lokasi penyimpanan', 'Folder tempat semua rapat disimpan. Memindahkan folder juga memindahkan rapat yang sudah ada.', `
      <div class="field"><label for="path">Folder</label><div class="input-join"><input id="path" class="input mono" value="${esc(FOLDER_RAPAT)}" readonly><button class="btn" data-act="pickFolder">${ico('folder')}Ubah folder</button></div></div>
      <div><div class="stackbar" role="img" aria-label="Pemakaian penyimpanan">${parts.map((p) => `<i style="flex:${p[1]}"></i>`).join('')}</div>
      <div class="legend-rows" style="margin-top:8px">${parts.map((p) => `<div><i></i><span>${p[0]}</span><span class="num">${fmtMB(p[1])}</span></div>`).join('')}<div style="border-top:1px solid var(--border)"><span></span><b style="font-weight:500">Total</b><span class="num" style="font-weight:500">${fmtMB(total)}</span></div></div></div>`)}
    ${REAL ? (() => {
      const fmt = ST.formatAudio || 'opus';
      return setRow('Format rekaman', 'Menentukan format untuk rekaman berikutnya. Rekaman yang sudah ada tetap dalam formatnya masing-masing.', `
      <div class="opts" role="radiogroup" aria-label="Format rekaman">
        <button class="opt" role="radio" aria-checked="${fmt === 'opus'}" data-act="fmtPick" data-id="opus"><b>Opus (hemat)</b><span>Sekitar 14 MB per jam per jalur. Suara bicara praktis sama dengan aslinya.</span></button>
        <button class="opt" role="radio" aria-checked="${fmt === 'wav'}" data-act="fmtPick" data-id="wav"><b>WAV (asli)</b><span>Sekitar 115 MB per jam per jalur. Bisa dibuka di aplikasi apa pun.</span></button>
      </div>`);
    })() : ''}
    ${REAL ? '' : setRow('Audio asli', 'Audio makan ruang paling banyak. Transkrip dan ringkasan tidak ikut terhapus.', `<div class="field"><label for="ret">Hapus audio asli otomatis setelah</label><select id="ret" class="select" data-chg="retSel">${[['30', '30 hari'], ['90', '90 hari'], ['0', 'Tidak pernah']].map(([v, l]) => `<option value="${v}" ${ST.retention === v ? 'selected' : ''}>${l}</option>`).join('')}</select><span class="hint">Berlaku untuk rapat baru dan lama. Rapat lain yang lebih tua dari batas ini hanya kehilangan audionya.</span></div>`)}
    ${setRow('Log pengiriman', 'Setiap kali aplikasi mengirim sesuatu ke luar komputer, dicatat di sini. Audio tidak pernah muncul di log karena tidak pernah dikirim.', `
      ${sendLog.length ? '' : '<div class="empty-frame">Belum ada yang dikirim ke luar komputer.</div>'}<div class="tbl-wrap" ${sendLog.length ? '' : 'hidden'}><table class="tbl"><thead><tr><th>Waktu</th><th>Rapat</th><th>Tujuan</th><th class="num">Ukuran</th><th>Hasil</th></tr></thead><tbody>
      ${sendLog.map((l) => { const m = mById(l.mid); return `<tr><td>${l.at.slice(5, 10).split('-').reverse().join('/')} ${l.at.slice(11)}</td><td><a class="ident" style="max-width:24ch" href="#rapat-${l.mid}">${esc(m ? m.title : l.title || l.mid)}</a></td><td>${esc(l.to)}</td><td class="num">${fmtN(l.chars)} kar.</td><td>${l.result === 'ok' ? '<span class="pill pos">Berhasil</span>' : `<span class="pill neg">${esc(l.result)}</span>`}</td></tr>`; }).join('')}</tbody></table></div>
      ${sendLog.length ? `<p class="meta">${sendLog.length} pengiriman, ${fmtN(sentTotal)} karakter teks. Tidak ada audio.</p>` : ''}`)}
    ${REAL ? '' : setRow('Hapus semua data', 'Menghapus seluruh rapat dari komputer ini. Key API yang tersimpan tidak ikut terhapus.', `<div><button class="btn neg" data-act="wipeAsk">${ico('trash')}Hapus semua rapat</button></div>`)}`,
  };
}
H.pickFolder = () => toast('Pemilih folder Windows akan terbuka di aplikasi sungguhan');
H.retSel = (el) => { ST.retention = el.value; persist(); };
H.wipeAsk = () => {
  const total = meetings.reduce((s, m) => s + m.dur, 0);
  S.dialog = { title: `Hapus ${meetings.length} rapat?`, body: `<p class="muted">${meetings.length} rapat (${fmtHM(total)} rekaman), ${fmtMB(storage.audioMB)} audio, transkrip, ringkasan, dan ${actions.length} tindak lanjut dihapus dari ${esc(FOLDER_RAPAT)}. Tindakan ini tidak bisa dibatalkan.</p>`, buttons: [{ label: 'Batal', act: 'dlgClose' }, { label: 'Hapus semua rapat', act: 'wipeDo', cls: 'primary' }] };
  paintDialog();
};
H.wipeDo = () => { S.dialog = null; paintDialog(); toast('Di prototipe ini, data contoh tidak benar-benar dihapus'); };

// Tampilan
function setTampilan() {
  const seg = (k, opts, cur, act) => `<div class="seg" role="group">${opts.map(([v, l]) => `<button aria-pressed="${cur === v}" data-act="${act}" data-id="${v}">${l}</button>`).join('')}</div>`;
  return {
    name: 'Tampilan', html: `
    <div class="title-row"><div><h1>Tampilan</h1><p class="sub">Tema dan ukuran teks. Perubahan langsung terlihat.</p></div></div>
    ${setRow('Tema', 'Ikuti pengaturan Windows, atau pilih sendiri.', seg('theme', [['light', 'Terang'], ['dark', 'Gelap'], ['system', 'Ikuti sistem']], ST.theme, 'setTheme'))}
    ${setRow('Ukuran teks transkrip', 'Hanya mengubah transkrip. Bagian lain tetap.', `${seg('tsize', [['13', 'Kecil'], ['14', 'Sedang'], ['16', 'Besar']], ST.tsize, 'setTsize')}
      <div class="turns" style="margin-top:4px"><div class="turn them" style="cursor:default"><span class="t">25:02</span><span class="who">Saya</span><span class="tx">Oke. Jadi tanggal rilis. Kalau perbaikan loopback selesai Rabu dan QA dua hari, rilis Kamis 17 Desember realistis?</span></div></div>`)}`,
  };
}
H.setTheme = (el) => { ST.theme = el.dataset.id; persist(); setTheme(); $$('[data-act="setTheme"]').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.id === ST.theme))); };
H.setTsize = (el) => { ST.tsize = el.dataset.id; persist(); setTheme(); $$('[data-act="setTsize"]').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.id === ST.tsize))); };

// Mulai
setTheme();
matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => { if (ST.theme === 'system') setTheme(); });
shell();
render();
