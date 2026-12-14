
const tauri = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
const APP = { info: null };
const fmtLag = (sec) => { const t = Math.round(sec); if (t < 60) return `${t} dtk`; const m = Math.floor(t / 60); if (m < 60) return `${m} mnt${t % 60 && m < 5 ? ` ${t % 60} dtk` : ''}`; return `${Math.floor(m / 60)} jam ${m % 60} mnt`; };
let upsertMeeting = null, realSummary = null, loadLog = async () => {};

const hashId = (s) => {
  let h = 5381;
  for (const c of s) h = ((h << 5) + h + c.codePointAt(0)) >>> 0;
  return 'r' + h.toString(36);
};

const nz = (t) => (typeof t === 'string' ? t.replace(/[\u00A0\u1680\u2000-\u200A\u202F\u205F\u3000]/g, ' ').replace(/[\u2010\u2011]/g, '-').replace(/[\u00AD\u200B-\u200D\u2060\uFEFF]/g, '') : t);

const ISO_DATE = /^\d{4}-\d{2}-\d{2}$/;
function rapatToMeeting(r) {
  const id = hashId(r.id), s = r.ringkasan, tries = r.percobaan || [];
  const won = s ? tries.find((p) => p.berhasil) : null;
  const jenis = won && PROVIDERS[won.jenis] ? won.jenis : 'compat';
  const turns = r.segmen.map((x) => [Math.floor(x.mulai_ms / 1000), x.pembicara === 'Mereka' ? 'them' : 'me', x.teks, x.selesai_ms / 1000]);
  const chars = turns.reduce((n, t) => n + t[2].length, 0);
  const m = {
    id, real: true, folder: r.folder,
    title: r.judul, date: r.mulai.slice(0, 10), start: r.mulai.slice(11, 16),
    dur: Math.max(1, Math.round(r.durasi_ms / 1000)),
    purpose: r.tujuan || 'rapat',
    src: r.mode === 'offline' ? 'Tatap muka' : (r.tujuan || 'rapat') === 'rapat' ? 'Rapat online' : purposeOf(r.tujuan).name, mode: r.mode,
    micOffSecs: Math.round((r.mic_mati || []).reduce((n, g) => n + Math.max(0, g[1] - g[0]), 0) / 1000),
    stt: whisperOf(r.model).label + (r.gpu ? ' · GPU' : ''),
    sum: won ? { engine: jenis, model: won.model, name: won.penyedia, label: won.penyedia && won.penyedia !== PROVIDERS[jenis].short ? `${PROVIDERS[jenis].short} (${won.penyedia})` : PROVIDERS[jenis].short, tried: tries.filter((p) => !p.berhasil).map((p) => ({ name: p.penyedia, result: p.hasil })) } : null,
    chars: won && PROVIDERS[jenis].place !== 'local' ? chars : 0,
    status: s ? 'ok' : 'failed',
    error: s ? null : r.ringkasan_galat ? { msg: r.ringkasan_galat } : { msg: 'Rapat ini belum diringkas.', never: true },
    summary: s ? { text: nz(s.ringkasan || ''), decisions: (s.keputusan || []).map(nz), questions: (s.pertanyaan_terbuka || []).map(nz) } : null,
    turns, notes: r.catatan || '', cites: {}, files: r.berkas || [],
    doc: nz(r.rangkuman || null), docBy: r.rangkuman_oleh || null, docError: r.rangkuman_galat || null,
  };
  m._acts = s ? (s.tindak_lanjut || []).map((x, i) => {
    const aid = `${id}-a${i}`;
    return { id: aid, mid: id, text: nz(x.tugas), owner: x.pemilik || 'Belum ditentukan', due: ISO_DATE.test(x.tenggat || '') ? x.tenggat : '', done: !!ST.done[aid] };
  }) : [];
  if (m.purpose !== 'rapat') { m.suggest = m._acts.map((a) => a.text); m._acts = []; }
  S.qa[id] = (r.tanya || []).slice().reverse().map((x) => ({ q: x.tanya, a: { text: x.jawab, cites: x.waktu || [], by: x.oleh, prov: x.jenis } }));
  return m;
}

if (REAL) {
  // tanpa data contoh: aplikasi mulai kosong
  const iso = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  const now = new Date();
  TODAY = iso(now);
  WEEK_START = iso(new Date(now.getFullYear(), now.getMonth(), now.getDate() - ((now.getDay() + 6) % 7)));
  meetings.length = 0;
  actions.length = 0;
  sendLog.length = 0;
  storage.audioMB = 0; storage.textMB = 0; storage.models = {};
  ST.chain = []; persist();
  render();

  const sampleLanes = buildLanes;
  buildLanes = (m) => {
    if (!m.real) return sampleLanes(m);
    if (m._lanes) return m._lanes;
    const me = [], them = [];
    for (const [s, w, , e] of m.turns) (w === 'them' ? them : me).push([s, Math.max(e || s + 2, s + 0.5)]);
    const len = (a) => a.reduce((x, [s, e]) => x + (e - s), 0);
    const a = len(me), b = len(them);
    m._lanes = { me, them, mePct: a + b ? Math.round((a / (a + b)) * 100) : 100 };
    return m._lanes;
  };

  // pemutaran audio asli di detail rapat
  const samplePlay = H.play, sampleSeek = seekTime, sampleStop = stopPlayer, sampleSpeed = H.speed;
  const audioFor = async (m) => {
    if (m._audio) return m._audio;
    const path = await tauri('berkas_putar', { folder: m.folder });
    const a = new Audio(window.__TAURI__.core.convertFileSrc(path));
    a.preload = 'auto';
    a.addEventListener('timeupdate', () => { if (S.player && S.player.audio === a) { S.player.t = a.currentTime; playerUI(); } });
    a.addEventListener('ended', () => { if (S.player && S.player.audio === a) { S.player.playing = false; playerUI(); } });
    a.addEventListener('error', () => { toast('Audio rapat tidak bisa diputar'); if (S.player) { S.player.playing = false; playerUI(); } });
    m._audio = a;
    return a;
  };
  H.play = async () => {
    const m = mById(ROUTE.id);
    if (!m || !m.real) return samplePlay();
    let p = S.player;
    if (!p) p = S.player = { t: 0, speed: S.speed || 1, playing: false };
    try {
      const a = await audioFor(m);
      p.audio = a;
      if (p.playing) { a.pause(); p.playing = false; }
      else {
        if (p.t >= m.dur - 0.5) p.t = 0;
        a.currentTime = p.t; a.playbackRate = p.speed;
        await a.play(); p.playing = true;
      }
    } catch (e) { toast(String(e)); p.playing = false; }
    playerUI();
  };
  seekTime = (t) => {
    sampleSeek(t);
    if (S.player && S.player.audio) S.player.audio.currentTime = S.player.t;
  };
  stopPlayer = () => {
    if (S.player && S.player.audio) S.player.audio.pause();
    sampleStop();
  };
  H.speed = (el) => {
    sampleSpeed(el);
    if (S.player && S.player.audio) S.player.audio.playbackRate = S.player.speed;
  };

  // perekaman
  liveElapsed = () => (S.live ? S.live.realSecs || 0 : 0);
  liveStart = () => {
    const mode = S.startMode || ST.mode;
    S.live = { real: true, mode, realSecs: 0, paused: false, turns: [], typing: null, notes: '', title: (S.startTitle || '').trim(), purpose: S.startPurpose || 'rapat', micOff: mode !== 'offline' && !S.startMic, lvl: { me: [], them: [] }, follow: true, sig: '', lagText: 'Memuat model…', startLabel: new Date().toTimeString().slice(0, 5).replace(':', '.') };
    const off = mode === 'offline';
    tauri('mulai_rekam', {
      mode, model: ST.stt.model,
      mikrofon: off ? ST.audio.roomMic : ST.audio.mic,
      keluaran: off ? null : ST.audio.sys,
      bahasa: ST.stt.langs,
      teliti: ST.stt.mode !== 'cepat',
      judul: (S.startTitle || '').trim() || null,
      tujuan: S.startPurpose || 'rapat',
      micMati: mode !== 'offline' && !S.startMic,
    }).catch((e) => {
      S.live = null; paintRecNow();
      S.dialog = { title: 'Rekaman tidak bisa dimulai', body: `<p class="muted">${esc(String(e))}</p>`, buttons: [{ label: 'Tutup', act: 'dlgClose', cls: 'primary' }] };
      paintDialog();
      if (ROUTE.name === 'rekam') render();
    });
  };
  H.pauseRec = () => {
    const L = S.live; if (!L) return;
    L.paused = !L.paused;
    tauri('jeda_rekam', { jeda: L.paused }).catch((e) => toast(String(e)));
    const b = $('#pausebtn'); if (b) b.innerHTML = L.paused ? `${ico('play')}Lanjutkan` : `${ico('pause')}Jeda`;
    paintLive(true);
  };
  H.endDo = async () => {
    const L = S.live; if (!L) return;
    L.ending = true;
    const left = L.lagSecs || 0;
    S.dialog = { title: 'Menyelesaikan transkrip', body: `<p class="muted">Rekaman sudah berhenti. Sisa audio yang belum terbaca sedang ditranskripsi dengan teliti, lalu rapat disimpan dan diringkas.</p><p id="endprog" role="status" style="margin-top:12px;font-weight:500">${left > 5 ? `Sisa sekitar ${fmtLag(left)} audio` : 'Hampir selesai…'}</p><p class="meta" style="margin-top:4px">Jangan tutup aplikasi. Kamu boleh meninggalkannya berjalan.</p>`, buttons: [] };
    paintDialog();
    try {
      const r = await tauri('akhiri_rekam', { judul: L.title || '', catatan: L.notes || '' });
      S.live = null;
      const m = upsertMeeting(r);
      S.dialog = null; paintDialog(); paintRecNow();
      go('#rapat-' + m.id);
      loadSizes();
      if (primary() && m.turns.length) realSummary(m.id);
      else toast('Rapat tersimpan');
    } catch (e) {
      S.dialog = { title: 'Rapat gagal disimpan', body: `<p class="muted">${esc(String(e))}</p>`, buttons: [{ label: 'Tutup', act: 'dlgClose', cls: 'primary' }] };
      paintDialog();
    }
  };

  const repaint = () => { paintRecNow(); if (ROUTE.name === 'rekam') paintLive(); };
  const listen = (name, fn) => window.__TAURI__.event.listen(name, (e) => { if (S.live && S.live.real) fn(e.payload); });
  listen('rekam://level', (p) => {
    const L = S.live;
    L.realSecs = p.detik;
    L.lvl.me.push(Math.min(1, p.saya)); L.lvl.them.push(Math.min(1, p.mereka));
    if (L.lvl.me.length > 500) { L.lvl.me.shift(); L.lvl.them.shift(); }
    repaint();
  });
  listen('rekam://segmen', (s) => {
    S.live.turns.push({ t: s.mulai_ms / 1000, who: s.pembicara === 'Mereka' ? 'them' : 'me', text: s.teks });
    repaint();
  });
  listen('ringkas://progres', (p) => {
    const doc = p.jenis === 'rangkuman';
    const busy = (x) => (doc ? x._docLoading : x._loading);
    const m = meetings.find((x) => x.real && x.folder === p.folder && busy(x)) || meetings.find((x) => x.real && busy(x));
    if (!m) return;
    if (doc) m._docProg = p.teks; else m._prog = p.teks;
    const el = $(doc ? '#docprog' : '#sumprog'); if (el && ROUTE.id === m.id) el.textContent = p.teks;
  });
  listen('rekam://status', (p) => {
    const L = S.live;
    L.lagSecs = p.tertinggal || 0;
    const careful = ST.stt.mode !== 'cepat';
    if (p.tahap === 'mengompres') { const e = $('#endprog'); if (e) e.textContent = 'Mengompres audio ke Opus…'; return; }
    L.lagText = p.tahap === 'memuat-model' ? (p.pesan || 'Memuat model…')
      : p.tahap === 'menyelesaikan' ? `Menyelesaikan transkrip, sisa ${fmtLag(p.tertinggal)} audio`
      : p.tertinggal > (careful ? 45 : 0.5) ? `Transkrip tertinggal ${fmtLag(p.tertinggal)}${careful ? ', hasil lengkap ada setelah rapat' : ''}`
      : careful ? 'Mode teliti: transkrip muncul bertahap' : 'Transkrip terkini';
    if (L.ending) { const e = $('#endprog'); if (e) e.textContent = p.tertinggal > 5 ? `Sisa sekitar ${fmtLag(p.tertinggal)} audio` : 'Menyimpan rapat…'; }
    repaint();
  });
  listen('rekam://galat', (msg) => toast(msg));

  // ringkasan AI: pengaturan penyedia
  const provKey = (p, url) => (p === 'groq' || p === 'claude' || p === 'ollama' ? p
    : url.includes('generativelanguage') ? 'gemini' : url.includes('openrouter') ? 'openrouter' : url.includes('cerebras') ? 'cerebras' : 'compat');
  const urlFor = (d) => (d.prov === 'groq' || d.prov === 'claude' ? null : (d.url || PROVIDERS[d.prov].base || '').trim() || null);
  const applySettings = (v) => {
    const t = Date.now() / 1000;
    ST.chain = v.penyedia.map((e) => ({
      id: e.id, prov: provKey(e.provider, e.base_url || ''), name: e.name, last4: e.key_last4, model: e.model, models: e.models || [], url: e.base_url || '', tested: true,
      status: e.invalid ? 'invalid' : e.cooling_until && e.cooling_until > t ? 'cool' : 'ok',
      cool: e.cooling_until && e.cooling_until > t ? Math.max(1, Math.ceil((e.cooling_until - t) / 60)) : 0,
    }));
    ST.failover = v.failover;
    ST.sections = { ringkasan: v.bagian.summary, keputusan: v.bagian.decisions, tindak: v.bagian.actions, pertanyaan: v.bagian.open_questions };
    ST.tugas = v.tugas || { ringkasan: [], rangkuman: [], tanya: [] };
    ST.rkAuto = !!v.rangkuman_otomatis;
    ST.formatAudio = v.format_audio || 'opus';
    persist();
  };
  // penyedia per tugas
  const saveTasks = async (tugas, auto = ST.rkAuto) => {
    try { applySettings(await tauri('atur_tugas', { tugas, rangkumanOtomatis: auto })); } catch (e) { toast(String(e)); }
    const box = $('#tasks'); if (box) box.innerHTML = tasksHTML();
  };
  const editTask = (k, fn) => {
    const t = { ringkasan: [], rangkuman: [], tanya: [], ...(ST.tugas || {}) };
    const list = taskPicks(k).map((p) => ({ id: p.id, model: p.model || null }));
    fn(list);
    t[k] = list;
    return saveTasks(t);
  };
  const nextModel = (e, rows, skip) => {
    const used = new Set(rows.filter((p, k) => k !== skip && p.id === e.id).map((p) => p.model || e.model));
    const score = (m) => { const l = m.toLowerCase(); return (m === e.model ? -1 : /(^|[-_.\/])(flash|lite|mini|instant|small)([-_.\/]|$)/.test(l) ? 0 : 1) + (/preview|exp|latest|live|thinking/.test(l) ? 2 : 0) + (/gemma/.test(l) ? 1 : 0); };
    const left = entryModels(e).filter((m) => !used.has(m)).sort((a, b) => score(a) - score(b) || a.localeCompare(b));
    return left.length ? left[0] : null;
  };
  H.tkEntry = (el) => editTask(el.dataset.t, (l) => {
    const i = +el.dataset.i, e = ST.chain.find((x) => x.id === el.value), m = e && nextModel(e, l, i);
    l[i] = { id: el.value, model: m && m !== e.model ? m : null };
  });
  H.tkModel = (el) => editTask(el.dataset.t, (l) => { const p = l[+el.dataset.i]; const e = ST.chain.find((x) => x.id === p.id); p.model = el.value === e.model ? null : el.value; });
  H.tkDel = (el) => editTask(el.dataset.t, (l) => { l.splice(+el.dataset.i, 1); });
  H.tkMove = (el) => editTask(el.dataset.t, (l) => { const i = +el.dataset.i, j = i + Number(el.dataset.d); if (j >= 0 && j < l.length) [l[i], l[j]] = [l[j], l[i]]; }).then(() => { const b = $(`[data-act="tkMove"][data-t="${el.dataset.t}"][data-i="${+el.dataset.i + Number(el.dataset.d)}"][data-d="${el.dataset.d}"]`); if (b && !b.disabled) b.focus(); });
  H.tkAdd = (el) => {
    const t = el.dataset.t; let at = 0;
    return editTask(t, (l) => {
      const firstId = l.length ? l[0].id : null;
      const order = [...ST.chain.filter((e) => e.id === firstId), ...ST.chain.filter((e) => e.id !== firstId)];
      let pick = null;
      for (const e of order) { const m = nextModel(e, l, -1); if (m) { pick = { id: e.id, model: m === e.model ? null : m }; break; } }
      l.push(pick || { id: ST.chain[0].id, model: null });
      at = l.length - 1;
    }).then(() => { const s = $(`#tk-${t}-${at}-m`); if (s) s.focus(); });
  };
  H.tkReset = (el) => { const t = { ringkasan: [], rangkuman: [], tanya: [], ...(ST.tugas || {}) }; t[el.dataset.t] = []; saveTasks(t); };
  H.rkAuto = (el) => saveTasks(ST.tugas || { ringkasan: [], rangkuman: [], tanya: [] }, el.checked);
  const reloadSettings = async () => applySettings(await tauri('pengaturan_ringkasan'));
  const keepScroll = () => { const y = scrollY; render(); scrollTo(0, y); };
  const bagian = () => ({ summary: !!ST.sections.ringkasan, decisions: !!ST.sections.keputusan, actions: !!ST.sections.tindak, open_questions: !!ST.sections.pertanyaan });
  const failMsg = (d, t) => { d.msg = { ok: false, t }; if (S.edit === d) paintEditor(); };

  H.chMove = async (el) => {
    const ids = ST.chain.map((e) => e.id), i = ids.indexOf(el.dataset.id), j = i + Number(el.dataset.d);
    if (i < 0 || j < 0 || j >= ids.length) return;
    [ids[i], ids[j]] = [ids[j], ids[i]];
    try { applySettings(await tauri('urutkan_penyedia', { urutan: ids })); } catch (e) { toast(String(e)); }
    keepScroll();
    const b = $(`[data-act="chMove"][data-id="${el.dataset.id}"][data-d="${el.dataset.d}"]`); if (b && !b.disabled) b.focus();
  };
  H.chTest = async () => {
    const d = S.edit, P = PROVIDERS[d.prov];
    const p = keyProblem(d); if (p) return failMsg(d, 'Gagal: ' + p);
    if ((d.prov === 'compat' || d.prov === 'ollama') && !urlFor(d)) return failMsg(d, 'Isi alamat API dulu.');
    d.msg = { t: 'Menguji koneksi…' }; paintEditor();
    try {
      const r = await tauri('tes_penyedia', { provider: P.backend, baseUrl: urlFor(d), key: d.replaceKey && P.needsKey ? d.key : null, id: d.id });
      if (S.edit !== d) return;
      d.tested = true; d.models = r.model; d.custom = false;
      if (!d.model || !r.model.includes(d.model)) d.model = r.saran || r.model[0] || '';
      d.msg = { ok: true, t: `Terhubung ke ${P.short} · ${r.model.length} model tersedia` };
    } catch (e) { d.tested = false; d.msg = { ok: false, t: String(e) }; }
    if (S.edit === d) paintEditor();
  };
  H.drSave = async () => {
    const d = S.edit, P = PROVIDERS[d.prov], err = $('#editerr'), p = keyProblem(d);
    const fail = (t) => { err.textContent = t; err.hidden = false; };
    if (p) return fail(p);
    if (!d.model.trim()) return fail('Tes koneksi dulu, lalu pilih model.');
    if (P.needsKey && d.replaceKey && !d.tested) return fail('Tes koneksi dulu supaya key terbukti bisa dipakai.');
    const name = d.name.trim() || `${P.short}${d.id ? '' : ST.chain.some((e) => e.prov === d.prov) ? ' cadangan' : ''}`;
    try {
      applySettings(await tauri('simpan_penyedia', { penyedia: { id: d.id, name, provider: P.backend, model: d.model.trim(), base_url: urlFor(d), key: d.replaceKey && P.needsKey ? d.key : null, models: d.models && d.models.length ? d.models : null } }));
    } catch (e) { return fail(String(e)); }
    S.edit = null; keepScroll();
    toast(P.needsKey && d.replaceKey ? `Key ${name} disimpan di Windows Credential Manager` : `${name} disimpan`);
  };
  H.chDel = async (el) => {
    try { applySettings(await tauri('hapus_penyedia', { id: el.dataset.id })); } catch (e) { toast(String(e)); }
    S.edit = null; S.dialog = null; paintDialog(); keepScroll(); toast('Dihapus dari urutan');
  };
  const saveRingkasan = async () => { try { applySettings(await tauri('atur_ringkasan', { failover: ST.failover, bagian: bagian() })); } catch (e) { toast(String(e)); } };
  H.failSw = async (el) => { ST.failover = el.checked; await saveRingkasan(); keepScroll(); };
  const sampleSec = H.secChk;
  H.secChk = (el) => { sampleSec(el); saveRingkasan(); };
  H.simChain = async () => {
    const out = $('#simres'); out.innerHTML = '';
    let okCount = 0;
    for (const e of ST.chain) {
      const P = PROVIDERS[e.prov], who = `${esc(e.name)} (${esc(P.short)})`;
      out.insertAdjacentHTML('beforeend', `<div class="sim" data-sim="${e.id}"><span>${who}</span><span class="pill">Mengecek…</span></div>`);
      const row = $(`[data-sim="${e.id}"]`, out);
      let pill;
      try {
        const r = await tauri('tes_penyedia', { provider: P.backend, baseUrl: e.prov === 'groq' || e.prov === 'claude' ? null : e.url || P.base, key: null, id: e.id });
        if (r.model.includes(e.model)) { pill = '<span class="pill pos">Siap</span>'; okCount++; if (e.status !== 'ok') applySettings(await tauri('pulihkan_penyedia', { id: e.id })); }
        else pill = `<span class="pill warn">Model ${esc(e.model)} tidak ada; pilih model lain</span>`;
      } catch (x) { pill = `<span class="pill neg">${esc(String(x))}</span>`; }
      if (row) row.lastElementChild.outerHTML = pill;
    }
    out.insertAdjacentHTML('beforeend', `<div class="sim"><b>${okCount ? `${okCount} dari ${ST.chain.length} penyedia siap.` : 'Tidak ada penyedia yang siap. Ringkasan akan tertunda sampai salah satunya diperbaiki.'}</b></div>`);
    const list = $('.chain'); if (list) list.outerHTML = chainHTML();
  };

  // ringkasan, tindak lanjut, tanya rapat
  upsertMeeting = (r) => {
    const m = rapatToMeeting(r), i = meetings.findIndex((x) => x.id === m.id);
    if (i >= 0) { m._audio = meetings[i]._audio; m._lanes = meetings[i]._lanes; meetings[i] = m; } else meetings.unshift(m);
    for (let k = actions.length - 1; k >= 0; k--) if (actions[k].mid === m.id) actions.splice(k, 1);
    actions.push(...m._acts);
    return m;
  };
  const repaintMeeting = (id) => {
    if (ROUTE.name === 'detail' && ROUTE.id === id) { paintPane(); paintSide(); $('#nav').innerHTML = navHTML(NAV, 'rapat'); playerUI(); } else render();
  };
  realSummary = async (id) => {
    const m = mById(id); if (!m) return;
    if (!primary()) { toast('Belum ada penyedia ringkasan yang siap. Tambahkan di Pengaturan'); go('#pengaturan-ai'); return; }
    m._loading = true; m._prog = ''; S.dtab[id] = 'ringkasan'; repaintMeeting(id);
    try {
      if (m._notesDirty) { await tauri('simpan_catatan', { folder: m.folder, catatan: m.notes }); m._notesDirty = false; }
      const n = upsertMeeting(await tauri('ringkas_rapat', { folder: m.folder }));
      toast(n.status === 'ok' ? (n.sum && n.sum.tried.length ? `Ringkasan selesai lewat ${n.sum.name} (cadangan)` : 'Ringkasan selesai') : 'Ringkasan belum berhasil. Alasannya ada di rapat');
      if (n.status === 'ok' && ST.rkAuto && !n.doc) setTimeout(() => realDoc(n.id, true), 0);
    } catch (e) {
      m._loading = false; m.status = 'failed'; m.error = { msg: String(e) };
      toast('Ringkasan belum berhasil');
    }
    repaintMeeting(id);
    reloadSettings().catch(() => {}); loadLog();
  };
  const realDoc = async (id, auto = false) => {
    const m = mById(id); if (!m || m._docLoading) return;
    m._docLoading = true; m._docProg = ''; if (!auto) S.dtab[id] = 'rangkuman'; repaintMeeting(id);
    try {
      if (m._notesDirty) { await tauri('simpan_catatan', { folder: m.folder, catatan: m.notes }); m._notesDirty = false; }
      const r = await tauri('rangkum_rapat', { folder: m.folder });
      const cur = mById(id);
      cur.doc = r.rangkuman || null; cur.docBy = r.rangkuman_oleh || null; cur.docError = r.rangkuman_galat || null; cur._docLoading = false;
      toast(cur.doc && !cur.docError ? 'Rangkuman lengkap selesai' : 'Rangkuman lengkap belum berhasil. Alasannya ada di tab Rangkuman lengkap');
    } catch (e) {
      const cur = mById(id); cur._docLoading = false; cur.docError = String(e);
      toast('Rangkuman lengkap belum berhasil');
    }
    repaintMeeting(id);
    reloadSettings().catch(() => {}); loadLog();
  };
  H.changePurpose = async (el) => {
    const m = mById(el.dataset.id); if (!m || m._loading || m._docLoading) return;
    const to = el.value; if (to === purposeOf(m.purpose).id) return;
    let r;
    try { r = await tauri('ganti_tujuan', { folder: m.folder, tujuan: to }); } catch (e) { toast(String(e)); repaintMeeting(m.id); return; }
    const n = upsertMeeting(r), pu = purposeOf(n.purpose), had = !!n.summary, hadDoc = !!n.doc;
    repaintMeeting(n.id);
    if (!had && !hadDoc) { toast(`Tujuan diubah menjadi ${pu.name}`); return; }
    S.dialog = {
      title: `Tujuan diubah menjadi ${esc(pu.name)}`,
      body: `<p class="muted">${hadDoc && had ? 'Ringkasan dan rangkuman lengkap' : hadDoc ? 'Rangkuman lengkap' : 'Ringkasan'} yang ada masih disusun untuk tujuan lama. Susun ulang sekarang agar isi dan susunannya sesuai ${esc(pu.noun)}?</p><p class="meta" style="margin-top:8px">Teks transkrip dikirim lagi ke penyedia AI yang kamu pilih. Hasil lama diganti.</p>`,
      buttons: [{ label: 'Nanti saja', act: 'dlgClose' }, { label: `${ico('refresh')}Susun ulang`, act: 'purposeRedo', id: n.id, cls: 'primary' }],
    };
    paintDialog();
  };
  H.purposeRedo = async (el) => {
    const id = el.dataset.id, m = mById(id); if (!m) return;
    const hadDoc = !!m.doc, hadSum = !!m.summary;
    S.dialog = null; paintDialog();
    if (hadSum || !hadDoc) await realSummary(id);
    const n = mById(id);
    if (hadDoc && n && !n._docLoading) await realDoc(id, true);
  };
  H.docMake = (el) => realDoc(el.dataset.id);
  H.docCopy = async (el) => {
    const m = mById(el.dataset.id); if (!m || !m.doc) return;
    const md = `# ${m.title}\n\n${fmtDateLong(m.date)}, ${m.start.replace(':', '.')}–${endTime(m)} · ${fmtDur(m.dur)}\n\n${m.doc}\n`;
    try { await navigator.clipboard.writeText(md); toast('Rangkuman lengkap tersalin sebagai Markdown'); } catch { toast('Tidak bisa menyalin'); }
  };
  const sampleRetry = H.retry, sampleResum = H.resum, sampleDel = H.delDo, sampleNotes = H.notesIn;
  H.retry = (el) => ((mById(el.dataset.id) || {}).real ? realSummary(el.dataset.id) : sampleRetry(el));
  H.resum = (el) => ((mById(el.dataset.id) || {}).real ? realSummary(el.dataset.id) : sampleResum(el));
  let notesTimer = null;
  H.notesIn = (el) => {
    sampleNotes(el);
    const m = mById(el.dataset.id); if (!m || !m.real) return;
    m._notesDirty = true; clearTimeout(notesTimer);
    notesTimer = setTimeout(() => tauri('simpan_catatan', { folder: m.folder, catatan: m.notes }).then(() => { m._notesDirty = false; }).catch((e) => toast(String(e))), 600);
  };
  const sampleAsk = doAsk;
  doAsk = (id, q) => {
    const m = mById(id); if (!m || !m.real) return sampleAsk(id, q);
    q = q.trim(); if (!q) return;
    if (!primary()) { toast('Tambahkan penyedia ringkasan di Pengaturan dulu'); return; }
    const item = { q, a: null }; (S.qa[id] = S.qa[id] || []).unshift(item); paintSide();
    tauri('tanya_rapat', { folder: m.folder, pertanyaan: q })
      .then((x) => { item.a = { text: x.jawab, cites: x.waktu || [], by: x.oleh, prov: x.jenis }; })
      .catch((e) => { item.err = String(e); })
      .finally(() => { if (ROUTE.id === id && $('#answers')) paintSide(); reloadSettings().catch(() => {}); loadLog(); });
  };

  // log pengiriman
  loadLog = async () => {
    try {
      const v = await tauri('log_pengiriman');
      sendLog.length = 0;
      for (const l of v) if (l.keluar_komputer) sendLog.push({ at: l.waktu.slice(0, 16).replace('T', ' '), mid: hashId(l.rapat_id || l.rapat), title: l.rapat, to: `${l.penyedia} · ${l.model}`, what: l.jenis === 'tanya' ? 'Pertanyaan dan potongan transkrip' : 'Teks transkrip untuk ringkasan', chars: l.karakter, result: l.berhasil ? 'ok' : l.hasil });
      if (ROUTE.name === 'home' || (ROUTE.name === 'set' && ROUTE.area === 'data')) keepScroll();
    } catch (e) { console.warn('log_pengiriman gagal', e); }
  };

  // yang belum tersambung
  H.wipeAsk = () => toast(`Hapus semua rapat dari aplikasi belum tersedia. Folder: ${FOLDER_RAPAT}`);
  // rekaman yang terhenti
  let stopped = [];
  const checkStopped = async () => {
    try { stopped = await tauri('rapat_terhenti'); } catch (e) { console.warn('rapat_terhenti gagal', e); stopped = []; }
    if (stopped.length && !S.dialog) askStopped();
  };
  const askStopped = () => {
    const t = stopped[0]; if (!t) return;
    const r = t.rapat, more = stopped.length - 1;
    const left = Math.max(0, t.durasi_ms - t.sampai_ms) / 1000;
    S.dialog = {
      title: 'Ada rapat yang terhenti',
      body: `<p><b style="font-weight:500">${esc(r.judul)}</b><br><span class="muted">${fmtDateLong(r.mulai.slice(0, 10))}, ${r.mulai.slice(11, 16).replace(':', '.')} · ${fmtLag(t.durasi_ms / 1000)} terekam</span></p>
        <p class="muted" style="margin-top:10px">Aplikasi tertutup sebelum rekaman ini selesai disimpan. Audionya aman${t.sampai_ms > 0 ? `, dan transkrip sudah sampai menit ${Math.floor(t.sampai_ms / 60000)}` : ''}. Pulihkan untuk ${left > 5 ? `mentranskripsi sisa ${fmtLag(left)} audio, lalu ` : ''}menyimpan dan meringkasnya seperti biasa.</p>
        ${more ? `<p class="meta" style="margin-top:8px">Ada ${more} rapat terhenti lainnya; akan ditawarkan setelah ini.</p>` : ''}`,
      buttons: [{ label: 'Hapus rekaman', act: 'stopDel', id: r.folder }, { label: 'Nanti saja', act: 'stopLater' }, { label: 'Pulihkan', act: 'stopRecover', id: r.folder, cls: 'primary' }],
    };
    paintDialog();
  };
  H.stopLater = () => { S.dialog = null; paintDialog(); toast('Rapat terhenti akan ditawarkan lagi saat aplikasi dibuka'); };
  H.stopDel = (el) => {
    const t = stopped.find((x) => x.rapat.folder === el.dataset.id); if (!t) return;
    S.dialog = { title: `Hapus “${esc(t.rapat.judul)}”?`, body: '<p class="muted">Audio dan transkrip yang sempat terekam dipindahkan ke Recycle Bin.</p>', buttons: [{ label: 'Batal', act: 'stopBack' }, { label: 'Hapus rekaman', act: 'stopDelDo', id: t.rapat.folder, cls: 'primary' }] };
    paintDialog();
  };
  H.stopBack = () => askStopped();
  H.stopDelDo = async (el) => {
    try { await tauri('hapus_rapat', { folder: el.dataset.id }); toast('Rekaman dipindahkan ke Recycle Bin'); } catch (e) { toast(String(e)); }
    stopped = stopped.filter((x) => x.rapat.folder !== el.dataset.id);
    S.dialog = null; paintDialog(); if (stopped.length) askStopped(); loadSizes();
  };
  let recovering = null;
  H.stopRecover = async (el) => {
    const folder = el.dataset.id;
    recovering = folder;
    S.dialog = { title: 'Memulihkan rapat', body: '<p class="muted">Melanjutkan transkrip dengan teliti dari bagian terakhir, lalu menyimpan rapat.</p><p id="pulihprog" role="status" style="margin-top:12px;font-weight:500">Membaca rekaman…</p><p class="meta" style="margin-top:4px">Jangan tutup aplikasi.</p>', buttons: [] };
    paintDialog();
    try {
      const r = await tauri('pulihkan_rapat', { folder });
      const m = upsertMeeting(r);
      stopped = stopped.filter((x) => x.rapat.folder !== folder);
      S.dialog = null; paintDialog();
      go('#rapat-' + m.id); loadSizes();
      if (primary() && m.turns.length) realSummary(m.id); else toast('Rapat dipulihkan');
      if (stopped.length) setTimeout(askStopped, 600);
    } catch (e) {
      S.dialog = { title: 'Rapat belum bisa dipulihkan', body: `<p class="muted">${esc(String(e))}</p><p class="meta" style="margin-top:8px">Audionya tetap ada di folder rapat. Coba lagi nanti.</p>`, buttons: [{ label: 'Tutup', act: 'dlgClose', cls: 'primary' }] };
      paintDialog();
    }
    recovering = null;
  };
  window.__TAURI__.event.listen('pulih://status', (e) => {
    const p = e.payload; if (!recovering || p.folder !== recovering) return;
    const el = $('#pulihprog'); if (el) el.textContent = p.sisa_detik > 5 ? `${p.pesan} Sisa ${fmtLag(p.sisa_detik)} audio.` : p.pesan;
  });

  // impor audio atau video
  let importing = false;
  const baseName = (p) => p.split(/[\\/]/).pop().replace(/\.[^.]+$/, '');
  const importDialog = () => {
    const pu = purposeOf(S.impPurpose);
    S.dialog = {
      title: 'Impor rekaman',
      body: `<p class="muted" style="margin-bottom:12px">Berkas: <b style="font-weight:500">${esc(S.impFile.split(/[\\/]/).pop())}</b></p>
        <div class="field" style="margin-bottom:16px"><label for="imptitle">Nama ${pu.noun}</label><input id="imptitle" class="input" value="${esc(S.impTitle || '')}" placeholder="${esc(baseName(S.impFile))}" maxlength="120" autocomplete="off" spellcheck="false" data-inp="impTitle"></div>
        <div class="field" style="margin-bottom:8px"><label for="imppurpose">Untuk apa rekaman ini</label><select id="imppurpose" class="select" data-chg="impPurpose">${PURPOSES.map((x) => `<option value="${x.id}" ${x.id === pu.id ? 'selected' : ''}>${esc(x.name)}</option>`).join('')}</select><span class="hint">${esc(pu.desc)}. Ringkasan disusun sesuai tujuan ini.</span></div>
        <p class="meta">Audio dibaca dari berkas lalu ditranskripsi dengan teliti di komputer ini. Berkas aslinya tidak diubah. Rekaman yang panjang butuh waktu.</p>`,
      buttons: [{ label: 'Batal', act: 'dlgClose' }, { label: `${ico('upload')}Mulai impor`, act: 'impGo', cls: 'primary' }],
    };
    paintDialog();
    const f = $('#imptitle'); if (f) f.focus();
  };
  H.importAudio = async () => {
    if (importing) { toast('Impor sedang berjalan'); return; }
    if (S.live) { toast('Selesaikan rekaman yang berjalan dulu'); return; }
    const path = await tauri('pilih_audio').catch((e) => { toast(String(e)); return null; });
    if (!path) return;
    S.impFile = path; S.impTitle = ''; S.impPurpose = ST.lastImportPurpose || 'belajar';
    importDialog();
  };
  H.impTitle = (el) => { S.impTitle = el.value; };
  H.impPurpose = (el) => { S.impPurpose = el.value; importDialog(); const f = $('#imppurpose'); if (f) f.focus(); };
  H.impGo = async () => {
    const path = S.impFile, purpose = S.impPurpose, title = S.impTitle;
    ST.lastImportPurpose = purpose; persist();
    importing = true;
    S.dialog = { title: 'Mengimpor rekaman', body: '<p class="muted">Membaca berkas, lalu mentranskripsi dengan teliti dan menyimpannya sebagai rekaman baru.</p><p id="impprog" role="status" style="margin-top:12px;font-weight:500">Membaca berkas…</p><p class="meta" style="margin-top:4px">Jangan tutup aplikasi. Kamu boleh meninggalkannya berjalan.</p>', buttons: [] };
    paintDialog();
    try {
      const r = await tauri('impor_audio', { path, judul: title.trim() || null, tujuan: purpose, model: ST.stt.model || null });
      const m = upsertMeeting(r);
      S.dialog = null; paintDialog();
      go('#rapat-' + m.id); loadSizes();
      if (primary() && m.turns.length) realSummary(m.id); else toast('Rekaman diimpor');
    } catch (e) {
      S.dialog = { title: 'Rekaman belum bisa diimpor', body: `<p class="muted">${esc(String(e))}</p>`, buttons: [{ label: 'Tutup', act: 'dlgClose', cls: 'primary' }] };
      paintDialog();
    }
    importing = false;
  };
  window.__TAURI__.event.listen('impor://status', (e) => {
    const p = e.payload; if (!importing) return;
    const el = $('#impprog'); if (el) el.textContent = p.sisa_detik > 5 ? `${p.pesan} Sisa ${fmtLag(p.sisa_detik)} audio.` : p.pesan;
  });

  // format rekaman
  H.fmtPick = async (el) => {
    try { ST.formatAudio = await tauri('atur_format_rekaman', { format: el.dataset.id }); persist(); toast(`Rekaman berikutnya disimpan sebagai ${ST.formatAudio === 'wav' ? 'WAV' : 'Opus'}`); } catch (e) { toast(String(e)); }
    keepScroll();
  };

  // folder rapat dan pemakaian disk
  const loadSizes = async () => {
    try { const u = await tauri('ukuran_penyimpanan'); storage.audioMB = u.audio_mb; storage.textMB = u.teks_mb; } catch (e) { console.warn('ukuran_penyimpanan gagal', e); }
    if (ROUTE.name === 'set' && ROUTE.area === 'data') keepScroll();
  };
  const setFolderLabel = (f) => {
    FOLDER_RAPAT = f;
    const scope = $('.scope .mono'); if (scope) { scope.textContent = f; scope.title = f; }
  };
  H.pickFolder = async () => {
    const path = await tauri('pilih_folder').catch((e) => { toast(String(e)); return null; });
    if (!path) return;
    const n = meetings.filter((m) => m.real).length;
    S.dialog = {
      title: 'Pindahkan folder rapat?',
      body: `<p class="muted">Rapat baru akan disimpan di <span class="mono" style="font-size:12px">${esc(path)}</span>${n ? `, dan ${n} rapat yang sudah ada ikut dipindahkan ke sana` : ''}. Kalau folder itu sudah berisi berkas lain, rapat ditaruh di subfolder “wemeet.bot Rapat” supaya tidak tercampur.</p>
        <p class="meta" style="margin-top:8px">Antar-drive (misalnya C: ke D:), rapat disalin dulu lalu yang lama dihapus; bisa butuh beberapa menit kalau audionya besar. Kalau ada yang gagal, semuanya dikembalikan ke folder lama.</p>`,
      buttons: [{ label: 'Batal', act: 'dlgClose' }, { label: n ? 'Pindahkan' : 'Pakai folder ini', act: 'moveFolder', id: path, cls: 'primary' }],
    };
    paintDialog();
  };
  H.moveFolder = async (el) => {
    stopPlayer();
    for (const m of meetings) if (m._audio) { m._audio.pause(); m._audio.removeAttribute('src'); m._audio.load(); m._audio = null; }
    S.dialog = { title: 'Memindahkan rapat', body: '<p class="muted">Jangan tutup aplikasi sampai selesai.</p>', buttons: [] }; paintDialog();
    try {
      const r = await tauri('pindah_folder_rapat', { tujuan: el.dataset.id });
      setFolderLabel(r.folder);
      for (let i = meetings.length - 1; i >= 0; i--) if (meetings[i].real) meetings.splice(i, 1);
      for (let k = actions.length - 1; k >= 0; k--) if (!mById(actions[k].mid)) actions.splice(k, 1);
      for (const x of (await tauri('daftar_rapat')).reverse()) upsertMeeting(x);
      S.dialog = null; paintDialog();
      toast(r.dipindah ? `${r.dipindah} rapat dipindahkan ke ${r.folder}` : `Folder rapat sekarang ${r.folder}`);
      await loadSizes(); keepScroll();
    } catch (e) {
      S.dialog = { title: 'Folder belum dipindahkan', body: `<p class="muted">${esc(String(e))}</p>`, buttons: [{ label: 'Tutup', act: 'dlgClose', cls: 'primary' }] };
      paintDialog();
    }
  };
  const sampleDelAsk = H.delAsk;
  H.delAsk = (el) => {
    const m = mById(el.dataset.id);
    if (!m || !m.real) return sampleDelAsk(el);
    const n = actions.filter((a) => a.mid === m.id).length;
    S.dialog = { title: `Hapus “${esc(m.title)}”?`, body: `<p class="muted">Folder rapat ini (audio, transkrip, ringkasan${n ? `, dan ${n} tindak lanjut` : ''}) dipindahkan ke Recycle Bin. Kalau terhapus tidak sengaja, pulihkan dari Recycle Bin lalu buka ulang aplikasi.</p>`, buttons: [{ label: 'Batal', act: 'dlgClose' }, { label: 'Hapus rapat', act: 'delDo', id: m.id, cls: 'primary' }] };
    paintDialog();
  };
  H.delDo = async (el) => {
    const m = mById(el.dataset.id);
    if (!m || !m.real) return sampleDel(el);
    stopPlayer();
    if (m._audio) { m._audio.pause(); m._audio.removeAttribute('src'); m._audio.load(); m._audio = null; }
    S.dialog = { title: 'Menghapus rapat', body: '<p class="muted">Memindahkan folder rapat ke Recycle Bin…</p>', buttons: [] }; paintDialog();
    try {
      await tauri('hapus_rapat', { folder: m.folder });
      const i = meetings.findIndex((x) => x.id === m.id); if (i >= 0) meetings.splice(i, 1);
      for (let k = actions.length - 1; k >= 0; k--) if (actions[k].mid === m.id) actions.splice(k, 1);
      delete S.qa[m.id];
      S.dialog = null; paintDialog(); toast('Rapat dipindahkan ke Recycle Bin'); go('#rapat'); loadSizes();
    } catch (e) {
      S.dialog = { title: 'Rapat belum terhapus', body: `<p class="muted">${esc(String(e))}</p>`, buttons: [{ label: 'Tutup', act: 'dlgClose', cls: 'primary' }] };
      paintDialog();
    }
  };
  const setProfil = (i) => {
    const nama = i.nama_khusus || i.pengguna || 'Pengguna';
    $('#userAv').textContent = nama.trim().charAt(0).toUpperCase() || 'P';
    $('#userName').textContent = nama;
    $('#userSub').textContent = [i.sistem, i.ram_gb ? `RAM ${i.ram_gb} GB` : ''].filter(Boolean).join(' · ');
  };
  H.ubahNama = () => {
    const now = APP.info.nama_khusus || '';
    S.dialog = {
      title: 'Nama yang ditampilkan',
      body: `<div class="field"><label for="namaprofil">Nama</label><input id="namaprofil" class="input" value="${esc(now)}" placeholder="${esc(APP.info.pengguna)}" maxlength="40" autocomplete="off" spellcheck="false"></div><p class="meta" style="margin-top:8px">Dikosongkan, aplikasi memakai nama akun Windows (${esc(APP.info.pengguna)}). Nama ini hanya tampil di aplikasi ini.</p>`,
      buttons: [{ label: 'Simpan', act: 'simpanNama', cls: 'primary' }, { label: 'Batal', act: 'dlgClose' }],
    };
    paintDialog();
    const el = $('#namaprofil');
    if (el) { el.focus(); el.select(); }
  };
  H.simpanNama = async () => {
    const v = $('#namaprofil').value;
    try {
      APP.info.nama_khusus = await tauri('atur_nama', { nama: v });
      setProfil(APP.info);
      S.dialog = null; paintDialog();
    } catch (err) { toast(String(err)); }
  };
  const refreshInfo = async () => {
    const info = await tauri('info_aplikasi');
    APP.info = info;
    ST.stt.installed = info.model.filter((x) => x.ada).map((x) => x.id);
    if (!ST.stt.installed.includes(ST.stt.model)) ST.stt.model = ST.stt.installed.includes(info.model_bawaan) ? info.model_bawaan : (ST.stt.installed[0] || info.model_bawaan);
    ST.stt.vulkan = info.gpu;
    setProfil(info);
    for (const m of info.model) if (m.ada) storage.models[m.id] = m.ukuran_mb;
    persist();
    return info;
  };
  const repaintStt = () => { if (ROUTE.area === 'transkripsi') { const y = scrollY; render(); scrollTo(0, y); } };
  const paintDl = () => {
    const bar = $('.progress i');
    if (!bar || !S.dl) return repaintStt();
    bar.style.width = S.dl.p + '%';
    bar.parentElement.nextElementSibling.textContent = `${Math.round(S.dl.p)}% dari ${fmtMB(whisperOf(S.dl.id).mb)}`;
  };
  window.__TAURI__.event.listen('model://unduh', async (e) => {
    const p = e.payload;
    if (p.status === 'jalan') {
      const first = !S.dl;
      S.dl = { id: p.id, p: p.total ? Math.min(100, (p.selesai / p.total) * 100) : 0 };
      if (first) repaintStt(); else paintDl();
      return;
    }
    S.dl = null;
    if (p.status === 'selesai') { await refreshInfo(); toast('Model terpasang dan siap dipakai'); }
    else if (p.status === 'batal') toast('Unduhan dihentikan. Unduh lagi untuk melanjutkan.');
    else toast(p.pesan || 'Unduhan gagal');
    repaintStt();
  });
  H.sttDl = async (el) => {
    if (S.dl) return;
    const id = el.dataset.id;
    S.dl = { id, p: 0 };
    repaintStt();
    try { await tauri('unduh_model', { id }); } catch (err) { S.dl = null; toast(String(err)); repaintStt(); }
  };
  H.sttDlBatal = (el) => { tauri('batal_unduh', { id: el.dataset.id }); };
  H.ubahFolderModel = async () => {
    const dir = await tauri('pilih_folder_model');
    if (!dir) return;
    try {
      await tauri('atur_folder_model', { folder: dir });
      await refreshInfo();
      toast('Folder model diubah');
      if (S.dialog && S.dialog.setup) showSetup(); else repaintStt();
    } catch (err) { toast(String(err)); }
  };
  const showSetup = () => {
    const m = APP.info.model.find((x) => x.id === APP.info.model_bawaan);
    S.dialog = {
      setup: true,
      title: 'Pasang model transkripsi',
      body: `<p class="muted" style="margin-bottom:12px">wemeet.bot mentranskripsi di komputer ini dengan Whisper, jadi audio tidak keluar. Modelnya diunduh sekali, lalu dipakai tanpa internet.</p>
        <dl class="kv"><div><dt>Model</dt><dd>${esc(m.label)}, ${fmtMB(m.ukuran_mb)}</dd></div><div><dt>Disimpan di</dt><dd class="mono" style="font-size:12px;word-break:break-all">${esc(APP.info.folder_model)}</dd></div></dl>
        <p class="meta" style="margin-top:12px">${APP.info.gpu ? 'Versi ini memakai GPU, jadi model Turbo yang paling akurat dipilih.' : 'Tanpa GPU, model Medium ringkas paling seimbang.'} Model lain bisa dipilih nanti di Pengaturan > Transkripsi.</p>`,
      buttons: [{ label: `Unduh ${fmtMB(m.ukuran_mb)}`, act: 'setupUnduh', id: m.id, cls: 'primary' }, { label: 'Ubah folder', act: 'ubahFolderModel' }, { label: 'Nanti saja', act: 'dlgClose' }],
    };
    paintDialog();
  };
  H.setupUnduh = (el) => {
    S.dialog = null; paintDialog();
    go('#pengaturan-transkripsi');
    H.sttDl({ dataset: { id: el.dataset.id } });
  };

  // data awal
  (async () => {
    try {
      const info = await refreshInfo();
      if (info.mengunduh.length) S.dl = { id: info.mengunduh[0], p: 0 };
      setFolderLabel(info.folder_rapat);
    } catch (e) { console.warn('info_aplikasi gagal', e); }
    try {
      const d = await tauri('perangkat_audio');
      if (d.mikrofon.length) MICS = d.mikrofon.map((x) => x.nama);
      if (d.keluaran.length) SPKS = d.keluaran.map((x) => x.nama);
      const def = (list) => (list.find((x) => x.bawaan) || list[0] || {}).nama;
      if (!MICS.includes(ST.audio.mic)) ST.audio.mic = def(d.mikrofon) || ST.audio.mic;
      if (!MICS.includes(ST.audio.roomMic)) ST.audio.roomMic = def(d.mikrofon) || ST.audio.roomMic;
      if (!SPKS.includes(ST.audio.sys)) ST.audio.sys = def(d.keluaran) || ST.audio.sys;
      persist();
    } catch (e) { console.warn('perangkat_audio gagal', e); }
    try { await reloadSettings(); } catch (e) { console.warn('pengaturan_ringkasan gagal', e); }
    try {
      const list = await tauri('daftar_rapat');
      for (const r of list.reverse()) upsertMeeting(r);
    } catch (e) { console.warn('daftar_rapat gagal', e); }
    await loadLog();
    await loadSizes();
    await checkStopped();
    render();
    if (APP.info && !APP.info.model.some((x) => x.ada) && !APP.info.mengunduh.length && !S.dialog) showSetup();
  })();
}
