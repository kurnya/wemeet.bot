// Tampilan: Beranda, Rapat, Tindak lanjut, Detail
const hmParts = (sec) => { const m = Math.round(sec / 60), h = Math.floor(m / 60); return h ? `${h}<small>j</small> ${pad2(m % 60)}<small>m</small>` : `${m}<small>m</small>`; };
const actionRow = (a, opts = {}) => {
  const m = mById(a.mid), d = dueLabel(a);
  return `<div class="row ${a.done ? 'done' : ''}">
    <input type="checkbox" class="check" ${a.done ? 'checked' : ''} data-chg="toggleAct" data-id="${a.id}" aria-label="Tandai selesai: ${esc(a.text)}">
    <div class="grow"><span class="title">${esc(a.text)}</span>${opts.grouped ? (opts.owner ? `<span class="sub">${esc(a.owner)}</span>` : '') : `<a class="sub" href="#rapat-${a.mid}">dari ${esc(m ? m.title : 'rapat')}${opts.owner ? ' · ' + esc(a.owner) : ''}</a>`}</div>
    <div class="end"><span class="${d.cls}">${d.t}</span></div></div>`;
};
H.toggleAct = (el) => {
  const a = actions.find((x) => x.id === el.dataset.id); if (!a) return;
  a.done = el.checked; ST.done[a.id] = a.done; persist();
  const y = window.scrollY;
  if (ROUTE.name === 'detail') { paintPane(); paintSide(); } else { render(); window.scrollTo(0, y); }
  $('#nav').innerHTML = navHTML(NAV, ROUTE.name === 'home' ? 'home' : ROUTE.name === 'tindak' ? 'tindak' : ROUTE.name === 'rapat' || ROUTE.name === 'detail' ? 'rapat' : '');
};

// Beranda
function viewHome() {
  const wk = meetings.filter(isWeek), wkSec = wk.reduce((s, m) => s + m.dur, 0);
  const mine = openMine().sort(byDue);
  const overdue = mine.filter((a) => dayDiff(a.due, TODAY) < 0).length, dueToday = mine.filter((a) => a.due === TODAY).length;
  const pend = meetings.filter((m) => m.status === 'failed');
  const bits = [];
  if (overdue) bits.push(`<b>${overdue} tindak lanjut lewat tempo</b>`);
  if (dueToday) bits.push(`${dueToday} jatuh tempo hari ini`);
  if (pend.length) bits.push(`${pend.length} ringkasan tertunda`);
  const finding = bits.length ? bits.join(', ') + '.' : 'Semua tindak lanjut terkendali.';
  const recent = sortedMeetings().slice(0, 5);
  const wkLog = sendLog.filter((l) => l.at >= WEEK_START);
  const wkChars = wkLog.reduce((s, l) => s + l.chars, 0), rejected = wkLog.filter((l) => l.result !== 'ok').length;
  const claudeN = 0;
  const html = `
  <div class="title-row"><div><h1>Beranda</h1><p class="sub">${fmtDateLong(TODAY)}. ${finding}</p></div>
    <div class="actions"><button class="btn" data-act="importAudio">${ico('upload')}Impor audio</button><button class="btn primary" data-act="startRec">${ico('mic')}${S.live ? 'Kembali ke rekaman' : 'Mulai merekam'}</button></div></div>
  <section class="kpis" aria-label="Ringkasan minggu ini">
    <div class="kpi lead"><div class="kpi-label">Tindak lanjut milik saya</div><div class="kpi-value num">${mine.length}</div>
      <div class="kpi-note">${overdue ? `<span class="neg">${overdue} lewat tempo</span>` : '0 lewat tempo'} · ${dueToday} jatuh tempo hari ini</div></div>
    <div class="kpi"><div class="kpi-label">Rapat minggu ini</div><div class="kpi-value num">${wk.length}</div><div class="kpi-note">${fmtDateShort(WEEK_START)} – ${fmtDateShort(TODAY)}</div></div>
    <div class="kpi"><div class="kpi-label">Waktu terekam</div><div class="kpi-value num">${hmParts(wkSec)}</div><div class="kpi-note">${wk.length ? `Rata-rata ${Math.round(wkSec / wk.length / 60)} m per rapat` : 'Belum ada rapat minggu ini'}</div></div>
    <div class="kpi"><div class="kpi-label">Ringkasan tertunda</div><div class="kpi-value num ${pend.length ? '' : 'muted'}">${pend.length}</div><div class="kpi-note">${pend.length ? esc(pend[0].title) : 'Semua rapat sudah diringkas'}</div></div>
  </section>
  <div class="grid">
    <section class="panel s7" aria-labelledby="h-act">
      <header><h2 id="h-act">Tindak lanjut milik saya</h2><a class="linkbtn chev" href="#tindak-lanjut">Lihat semua ${mine.length}</a></header>
      <div class="rows">${mine.length ? mine.slice(0, 5).map((a) => actionRow(a)).join('') : '<div class="empty-frame">Tidak ada tindak lanjut terbuka.</div>'}</div>
    </section>
    <section class="panel s5" aria-labelledby="h-rec">
      <header><h2 id="h-rec">Rapat terbaru</h2><a class="linkbtn chev" href="#rapat">Lihat semua ${meetings.length}</a></header>
      <div class="rows">${recent.length ? '' : '<div class="empty-frame">Belum ada rapat. Tekan Mulai merekam saat rapat dimulai.</div>'}${recent.map((m) => `<a class="row link" href="#rapat-${m.id}"><div class="grow"><span class="title">${esc(m.title)}</span><span class="sub">${when(m)} · ${esc(m.src)}</span></div><div class="end">${m.status === 'failed' ? '<span class="pill warn">Tertunda</span>' : fmtDur(m.dur)}</div></a>`).join('')}</div>
    </section>
    <section class="panel s7" aria-labelledby="h-chart">
      <header><h2 id="h-chart">Waktu rapat per hari</h2><span class="meta">10 hari kerja terakhir, dalam menit</span></header>
      <div class="chart" id="homechart" role="img" aria-label="Waktu rapat per hari"></div>
    </section>
    <section class="panel s5" aria-labelledby="h-priv">
      <header><h2 id="h-priv">Yang keluar dari komputer minggu ini</h2></header>
      <div class="rows">
        <div class="row"><div class="grow"><span class="title">Audio</span><span class="sub">Tidak pernah dikirim</span></div><div class="end num">0 berkas</div></div>
        <div class="row"><div class="grow"><span class="title">Teks transkrip ke Groq</span><span class="sub">${wkLog.length} permintaan${rejected ? `, ${rejected} ditolak (429)` : ''}</span></div><div class="end num">${fmtN(wkChars)} karakter</div></div>
        <div class="row"><div class="grow"><span class="title">Ke Claude</span><span class="sub">Belum dipakai</span></div><div class="end num">${claudeN || '<span class="dash">—</span>'}</div></div>
      </div>
      <div class="foot"><a class="linkbtn chev" href="#pengaturan-data">Lihat log pengiriman</a></div>
    </section>
  </div>`;
  return {
    name: 'Beranda', html,
    after() {
      // 10 hari kerja terakhir sampai hari ini.
      const days = [];
      for (let d = parseDate(TODAY); days.length < 10; d = new Date(d.getTime() - 86400000)) {
        if (d.getDay() !== 0 && d.getDay() !== 6) days.unshift(`${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`);
      }
      const vals = days.map((d) => Math.round(meetings.filter((m) => m.date === d).reduce((s, m) => s + m.dur, 0) / 60));
      const labels = days.map((d) => { const x = parseDate(d); return `${DAYS[x.getDay()]} ${x.getDate()}`; });
      const draw = () => { const el = $('#homechart'); if (el && window.Charts) { el.innerHTML = ''; Charts.bars(el, { labels, values: vals, highlight: days[9] === TODAY ? [9] : [], height: 190, format: (v) => `${fmtN(v)} m` }); } };
      (document.fonts && document.fonts.ready ? document.fonts.ready : Promise.resolve()).then(draw);
      const onR = () => draw(); window.addEventListener('resize', onR); cleanup.push(() => window.removeEventListener('resize', onR));
    },
  };
}
H.importAudio = () => toast('Impor audio: pilih berkas .wav, .mp3, atau .m4a (belum aktif di prototipe)');

// Rapat (daftar)
function filteredMeetings() {
  let l = sortedMeetings();
  if (S.mtab === 'week') l = l.filter(isWeek);
  if (S.mtab === 'pending') l = l.filter((m) => m.status === 'failed');
  if (S.q.trim()) l = l.filter((m) => m.title.toLowerCase().includes(S.q.trim().toLowerCase()));
  return l;
}
function meetingsBody() {
  const l = filteredMeetings();
  if (!l.length) return `<div class="empty-frame">${S.q ? `Tidak ada rapat yang cocok dengan “${esc(S.q)}”.` : 'Tidak ada rapat di tampilan ini.'}</div>`;
  return `<div class="tbl-wrap"><table class="tbl"><thead><tr><th>Rapat</th><th>Waktu</th><th class="num">Durasi</th><th class="num">Tindak lanjut</th><th>Diringkas oleh</th><th>Status</th></tr></thead><tbody>
  ${l.map((m) => { const c = actionCount(m); return `<tr class="link" tabindex="0" data-act="openMeeting" data-id="${m.id}">
    <td><a class="ident" href="#rapat-${m.id}">${esc(m.title)}</a><span class="ident-sub">${esc(m.src)} · ${esc(m.stt)}</span></td>
    <td>${when(m)}</td><td class="num">${fmtDur(m.dur)}</td>
    <td class="num">${c.total ? `${c.done}/${c.total}` : '<span class="dash">—</span>'}</td>
    <td class="hide-m">${m.status === 'failed' ? '<span class="dash">—</span>' : esc(engineLabel(m))}</td><td class="hide-m">${pillFor(m)}</td></tr>`; }).join('')}</tbody></table></div>
  <p class="meta" style="margin-top:12px" id="mcount">1–${l.length} dari ${l.length}</p>`;
}
H.openMeeting = (el, e) => { if (e.target.closest('a')) return; go('#rapat-' + el.dataset.id); };
function viewMeetings() {
  const all = meetings, wk = all.filter(isWeek).length, pend = all.filter((m) => m.status === 'failed').length;
  const total = all.reduce((s, m) => s + m.dur, 0);
  const tab = (k, label, n) => `<button role="tab" aria-selected="${S.mtab === k}" data-act="mtab" data-id="${k}">${label}<span class="n">${n}</span></button>`;
  return {
    name: 'Rapat', html: `
    <div class="title-row"><div><h1>Rapat</h1><p class="sub">${all.length} rapat, ${fmtHM(total)} terekam. Semua tersimpan di komputer ini.</p></div>
      <div class="actions"><button class="btn" data-act="importAudio">${ico('upload')}Impor audio</button><button class="btn primary" data-act="startRec">${ico('mic')}${S.live ? 'Kembali ke rekaman' : 'Mulai merekam'}</button></div></div>
    <div class="panel">
      <div style="display:flex;gap:16px;align-items:flex-end;flex-wrap:wrap;margin-bottom:4px">
        <div class="tabs" role="tablist" style="flex:1;margin-bottom:0;border-bottom:0;min-width:0">${tab('all', 'Semua', all.length)}${tab('week', 'Minggu ini', wk)}${tab('pending', 'Ringkasan tertunda', pend)}</div>
        <div style="width:min(100%,280px);padding-bottom:8px"><label class="sr" for="msearch">Cari rapat</label><input id="msearch" class="input search sm" placeholder="Cari judul rapat" value="${esc(S.q)}" data-inp="msearch" autocomplete="off"></div>
      </div>
      <div id="mbody" style="border-top:1px solid var(--border);padding-top:4px">${meetingsBody()}</div>
    </div>`,
  };
}
H.mtab = (el) => { S.mtab = el.dataset.id; render(); };
H.msearch = (el) => { S.q = el.value; $('#mbody').innerHTML = meetingsBody(); };

function viewActions() {
  const mineO = openMine(), allO = actions.filter((a) => !a.done), done = actions.filter((a) => a.done);
  const list = S.atab === 'mine' ? mineO : S.atab === 'all' ? allO : done;
  S.aopen = S.aopen || {};
  const byMeeting = new Map();
  for (const a of list) { if (!byMeeting.has(a.mid)) byMeeting.set(a.mid, []); byMeeting.get(a.mid).push(a); }
  const groups = [...byMeeting.entries()].map(([mid, l]) => ({ mid, m: mById(mid), l: [...l].sort(byDue) }))
    .sort((x, y) => ((y.m ? y.m.date + y.m.start : '') > (x.m ? x.m.date + x.m.start : '') ? 1 : -1));
  const tab = (k, label, n) => `<button role="tab" aria-selected="${S.atab === k}" data-act="atab" data-id="${k}">${label}<span class="n">${n}</span></button>`;
  const others = allO.length - mineO.length;
  const anyOpen = groups.some((g) => S.aopen[g.mid]);
  const group = ({ mid, m, l }) => {
    const open = !!S.aopen[mid], all = actions.filter((a) => a.mid === mid), fin = all.filter((a) => a.done).length;
    const over = S.atab === 'done' ? 0 : l.filter((a) => a.due && dayDiff(a.due, TODAY) < 0).length;
    const today = S.atab === 'done' ? 0 : l.filter((a) => a.due === TODAY).length;
    const flag = over ? `<span class="pill neg">${over} lewat tempo</span>` : today ? `<span class="pill warn">${today} hari ini</span>` : '';
    return `<section class="agroup ${open ? 'open' : ''}">
      <button class="agroup-head" data-act="aToggle" data-id="${mid}" aria-expanded="${open}" aria-controls="ag-${mid}">
        ${ico('chev', 'sm')}
        <span class="grow"><span class="title">${esc(m ? m.title : 'Rapat yang sudah dihapus')}</span><span class="sub">${m ? `${fmtDateShort(m.date)} · ${esc(m.src)}` : ''}</span></span>
        ${flag}<span class="agroup-count"><span><b>${l.length}</b> ${S.atab === 'done' ? 'selesai' : 'terbuka'}</span><small>${fin} dari ${all.length} selesai</small></span>
      </button>
      ${open ? `<div class="agroup-body" id="ag-${mid}"><div class="rows">${l.map((a) => actionRow(a, { owner: S.atab !== 'mine', grouped: true })).join('')}</div>${m ? `<a class="linkbtn agroup-link" href="#rapat-${mid}">Buka rapat ${ico('chev', 'sm')}</a>` : ''}</div>` : ''}
    </section>`;
  };
  return {
    name: 'Tindak lanjut', html: `
    <div class="title-row"><div><h1>Tindak lanjut</h1><p class="sub">${mineO.length} terbuka untukmu, ${others} untuk orang lain, ${done.length} selesai. Diambil otomatis dari ringkasan rapat.</p></div></div>
    <div class="panel"><div class="tabs" role="tablist">${tab('mine', 'Milik saya', mineO.length)}${tab('all', 'Semua terbuka', allO.length)}${tab('done', 'Selesai', done.length)}</div>
      ${groups.length ? `<div class="agroup-bar"><span class="meta">${groups.length} rapat</span><button class="linkbtn" data-act="aAll" data-id="${anyOpen ? '0' : '1'}">${anyOpen ? 'Tutup semua' : 'Buka semua'}</button></div><div class="agroups">${groups.map(group).join('')}</div>`
        : `<div class="empty-frame">${S.atab === 'done' ? 'Belum ada tindak lanjut yang selesai.' : S.atab === 'mine' ? 'Tidak ada tindak lanjut terbuka untukmu.' : 'Tidak ada tindak lanjut terbuka. Semuanya sudah selesai.'}</div>`}
    </div>`,
  };
}
H.atab = (el) => { S.atab = el.dataset.id; render(); };
H.aToggle = (el) => {
  S.aopen = S.aopen || {}; S.aopen[el.dataset.id] = !S.aopen[el.dataset.id];
  const y = scrollY; render(); scrollTo(0, y);
  const b = $(`[data-act="aToggle"][data-id="${el.dataset.id}"]`); if (b) b.focus();
};
H.aAll = (el) => {
  const open = el.dataset.id === '1'; S.aopen = {};
  if (open) actions.forEach((a) => { S.aopen[a.mid] = true; });
  const y = scrollY; render(); scrollTo(0, y);
};

// Detail rapat
function stopPlayer() { if (S.player) { clearInterval(S.player.timer); S.player = null; } }
const findingLine = (m) => {
  if (m.status === 'failed') return `Ringkasan belum dibuat: ${esc(errText(m))}`;
  if (!m.summary) return 'Rekaman ini terlalu singkat untuk diringkas.';
  const n = actions.filter((a) => a.mid === m.id).length;
  const d = m.summary.decisions[0];
  return `${d ? `<b>Keputusan utama:</b> ${esc(d)}. ` : ''}${n ? `${n} tindak lanjut tercatat.` : 'Tidak ada tindak lanjut.'}`;
};
function errText(m) {
  const e = m.error; if (!e) return 'terjadi kesalahan.';
  if (e.msg) return e.msg;
  return `${PROVIDERS[m.sum.engine].short} membatasi permintaan (${e.code}). Coba lagi dalam ${e.wait} menit.`;
}
function lanesSvg(list, dur, cls) {
  const min = dur / 700;
  return `<svg class="${cls}" viewBox="0 0 ${dur} 30" preserveAspectRatio="none" aria-hidden="true">${list.map(([s, e]) => `<rect x="${s.toFixed(1)}" y="5" width="${Math.max(e - s, min).toFixed(1)}" height="20"/>`).join('')}</svg>`;
}
function viewDetail({ id }) {
  const m = mById(id);
  if (!m) return { name: 'Rapat', html: '<div class="title-row"><div><h1>Rapat tidak ditemukan</h1><p class="sub">Rapat ini mungkin sudah dihapus. <a class="linkbtn" href="#rapat">Kembali ke daftar rapat</a></p></div></div>' };
  const L = buildLanes(m), tab = S.dtab[id] || 'ringkasan';
  const tk = [0, 0.25, 0.5, 0.75, 1].map((f) => fmtDur(m.dur * f));
  return {
    name: m.title, html: `
    <div class="crumbs"><a href="#rapat">Rapat</a>${ico('chev', 'sm')}<span>${fmtDateShort(m.date)}</span></div>
    <div class="title-row"><div><h1><input class="title-edit" id="mtitle" value="${esc(m.title)}" aria-label="Judul rapat" title="Klik untuk mengganti judul" maxlength="120" autocomplete="off" spellcheck="false" data-id="${m.id}"></h1>
      <p class="sub">${fmtDateLong(m.date)}, ${m.start.replace(':', '.')}–${endTime(m)} · ${fmtDur(m.dur)} · ${esc(m.src)}</p>
      <p class="sub" id="finding">${findingLine(m)}</p></div>
      <div class="actions"><button class="btn" data-act="copyMd" data-id="${m.id}">${ico('copy')}Salin Markdown</button><button class="btn primary" data-act="pdfAsk" data-id="${m.id}">${ico('download')}Unduh PDF</button></div></div>
    <section class="panel lanes-card" aria-label="Jalur suara" style="margin-bottom:var(--gap)">
      <div class="lanes-bar"><button class="play" id="playbtn" data-act="play" aria-label="Putar rekaman">${ico('play')}</button>
        <div class="time" id="ptime">00:00 <span>/ ${fmtDur(m.dur)}</span></div>
        <span class="meta">${isOffline(m) ? 'Suara dari satu mikrofon di ruangan' : `Saya berbicara ${L.mePct}% · Mereka ${100 - L.mePct}%`}</span><span class="spacer"></span>
        <div class="seg" role="group" aria-label="Kecepatan putar">${[1, 1.5, 2].map((s) => `<button aria-pressed="${s === 1}" data-act="speed" data-id="${s}">${String(s).replace('.', ',')}×</button>`).join('')}</div></div>
      <div class="lanes${isOffline(m) ? ' one' : ''}" id="lanes" data-act="seek" style="--p:0%">
        ${isOffline(m)
          ? `<div class="lname">Ruangan</div><div class="track me">${lanesSvg([...L.me, ...L.them], m.dur, 'b')}${lanesSvg([...L.me, ...L.them], m.dur, 'p')}</div>`
          : `<div class="lname">Saya</div><div class="track me">${lanesSvg(L.me, m.dur, 'b')}${lanesSvg(L.me, m.dur, 'p')}</div>
        <div class="gap"></div>
        <div class="lname">Mereka</div><div class="track them">${lanesSvg(L.them, m.dur, 'b')}${lanesSvg(L.them, m.dur, 'p')}</div>`}
        <div class="area"><div class="head" id="phead"></div></div>
      </div>
      <div class="ticks"><span></span><div>${tk.map((t) => `<span>${t}</span>`).join('')}</div></div>
    </section>
    <div class="detail-grid" style="display:grid;grid-template-columns:minmax(0,1fr) 340px;gap:var(--gap);align-items:start">
      <div class="panel" id="mainpanel"><div class="tabs" role="tablist" id="dtabs">${detailTabs(m, tab)}</div><div id="pane">${paneHTML(m, tab)}</div></div>
      <div style="display:grid;gap:var(--gap)" id="side">${sideHTML(m)}</div>
    </div>`,
    after() { bindDetail(m); },
  };
}
function detailTabs(m, tab) {
  const t = (k, label, n) => `<button role="tab" aria-selected="${tab === k}" data-act="dtab" data-id="${k}">${label}${n != null ? `<span class="n">${n}</span>` : ''}</button>`;
  return t('ringkasan', 'Ringkasan') + (m.real ? t('rangkuman', 'Rangkuman lengkap') : '') + t('transkrip', 'Transkrip', m.turns.length) + t('catatan', 'Catatan saya');
}
function mdHTML(md) {
  const inline = (t) => esc(t).replace(/\*\*(.+?)\*\*/g, '<b>$1</b>').replace(/\*([^*\s][^*]*?)\*/g, '<i>$1</i>');
  const out = []; let list = null, para = [];
  const flushP = () => { if (para.length) { out.push(`<p>${inline(para.join(' '))}</p>`); para = []; } };
  const li = (x) => `<li>${inline(x.t)}${x.kids.length ? `<ul>${x.kids.map((k) => `<li>${inline(k)}</li>`).join('')}</ul>` : ''}</li>`;
  const flushL = () => { if (list) { out.push(`<ul>${list.map(li).join('')}</ul>`); list = null; } };
  for (const raw of md.split('\n')) {
    const l = raw.trim();
    if (!l) { flushP(); flushL(); continue; }
    const h = l.match(/^(#{1,4})\s+(.*)$/);
    if (h) { flushP(); flushL(); out.push(h[1].length <= 2 ? `<h3>${inline(h[2])}</h3>` : `<h4>${inline(h[2])}</h4>`); continue; }
    const b = l.match(/^(?:[-*•]|\d+[.)])\s+(.*)$/);
    if (b) {
      flushP();
      if (list && list.length && /^\s{2,}/.test(raw)) list[list.length - 1].kids.push(b[1]); else (list = list || []).push({ t: b[1], kids: [] });
      continue;
    }
    if (list && /^\s{2,}/.test(raw)) { const last = list[list.length - 1]; if (last.kids.length) last.kids[last.kids.length - 1] += ' ' + l; else last.t += ' ' + l; continue; }
    flushL(); para.push(l);
  }
  flushP(); flushL();
  return out.join('');
}
function docHTML(m) {
  const first = typeof taskPicks === 'function' && ST.chain.length ? ST.chain.find((e) => e.id === taskPicks('rangkuman')[0].id) : null;
  if (m._docLoading) return `<div style="display:grid;gap:12px"><span class="skel l w40"></span><span class="skel w80"></span><span class="skel w80"></span><span class="skel w60"></span><span class="skel l w40" style="margin-top:12px"></span><span class="skel w80"></span><span class="skel w80"></span><p class="meta" id="docprog" role="status">${esc(m._docProg || 'Menulis rangkuman lengkap…')}</p><p class="meta">Dokumen panjang bisa butuh satu sampai beberapa menit. Kamu boleh membuka halaman lain.</p></div>`;
  const make = (label, cls) => first ? `<button class="btn ${cls}" data-act="docMake" data-id="${m.id}">${ico('refresh')}${label}</button>` : `<a class="btn ${cls}" href="#pengaturan-ai">Tambah penyedia</a>`;
  if (m.doc) {
    const by = m.docBy ? `${esc(m.docBy.penyedia)} · <span class="mono">${esc(m.docBy.model)}</span>` : '';
    return `<div style="display:flex;gap:8px;align-items:center;flex-wrap:wrap;margin-bottom:16px"><button class="btn" data-act="docCopy" data-id="${m.id}">${ico('copy')}Salin Markdown</button>${make('Buat ulang', '')}<span class="meta" style="margin-left:auto">${by}</span></div>
      ${m.docError ? `<div class="notice" role="status" style="margin-bottom:12px">Pembuatan ulang terakhir gagal: ${esc(m.docError)}</div>` : ''}
      <article class="doc">${mdHTML(m.doc)}</article>`;
  }
  if (m.docError) return `<div class="notice neg" role="alert">Rangkuman lengkap belum dibuat. ${esc(m.docError)}</div><div style="display:flex;gap:8px;margin-top:12px;flex-wrap:wrap">${make('Coba lagi', 'primary')}<a class="btn" href="#pengaturan-hasil">Ganti penyedia</a></div>`;
  return `<div class="empty-frame" style="text-align:left;display:grid;gap:10px"><b style="font-weight:500">Belum ada rangkuman lengkap</b><span class="muted">Dokumen panjang berisi gambaran umum, setiap topik yang dibahas beserta pendapat dan sanggahannya, poin penting, keputusan, tindak lanjut, dan pertanyaan terbuka.${first ? ` Akan ditulis oleh ${esc(first.name)}.` : ''}</span><div>${make('Buat rangkuman lengkap', 'primary')}</div></div>`;
}
function paneHTML(m, tab) {
  if (tab === 'rangkuman') return docHTML(m);
  if (tab === 'transkrip') return transcriptHTML(m);
  if (tab === 'catatan') return `<div class="field"><label for="notes">Catatan saya</label><textarea id="notes" class="textarea" rows="8" data-inp="notesIn" data-id="${m.id}" placeholder="Tulis catatan pribadi untuk rapat ini">${esc(m.notes || '')}</textarea>
    <span class="hint" id="notestamp">Tersimpan otomatis di komputer ini. Catatan ikut dibaca saat ringkasan dibuat ulang.</span></div>
    <div style="margin-top:12px"><button class="btn" data-act="resum" data-id="${m.id}">${ico('refresh')}Ringkas ulang dengan catatan</button></div>`;
  return summaryHTML(m);
}
function summaryHTML(m) {
  if (m._loading) return `<div style="display:grid;gap:12px"><span class="skel l w40"></span><span class="skel w80"></span><span class="skel w80"></span><span class="skel w60"></span><span class="skel l w40" style="margin-top:12px"></span><span class="skel w80"></span><span class="skel w60"></span><p class="meta" id="sumprog" role="status">${esc(m._prog || `Membuat ringkasan dengan ${primary() ? primary().name : PROVIDERS[m.sum.engine].short}…`)}</p></div>`;
  if (m.status === 'failed') {
    if (m.real && m.error && m.error.never) return `<div class="notice" role="status"><b style="font-weight:500">Rapat ini belum diringkas.</b> ${primary() ? 'Ringkasan dibuat dalam bahasa Indonesia oleh penyedia di urutanmu.' : 'Tambahkan penyedia ringkasan (misalnya key gratis Groq atau Gemini) di Pengaturan.'}</div>
    <div style="display:flex;gap:8px;margin-top:12px;flex-wrap:wrap">${primary() ? `<button class="btn primary" data-act="retry" data-id="${m.id}">${ico('refresh')}Ringkas sekarang</button>` : `<a class="btn primary" href="#pengaturan-ai">Tambah penyedia</a>`}<button class="btn" data-act="dtab" data-id="transkrip">Buka transkrip</button></div>`;
    return `<div class="notice err" role="alert"><b style="font-weight:500">Ringkasan belum dibuat.</b> ${esc(errText(m))} Transkrip tersimpan di komputer ini, tidak ada yang hilang.</div>
    <div style="display:flex;gap:8px;margin-top:12px;flex-wrap:wrap"><button class="btn primary" data-act="retry" data-id="${m.id}">${ico('refresh')}Coba lagi</button><a class="btn" href="#pengaturan-hasil">Ganti penyedia</a></div>`;
  }
  if (!m.summary) return `<div class="empty-frame">Rekaman terlalu singkat untuk diringkas (kurang dari 4 giliran bicara). Transkrip tetap tersimpan.</div>`;
  const s = m.summary, acts = actions.filter((a) => a.mid === m.id), SL = sectionLabels(m), rapat = !m.purpose || m.purpose === 'rapat';
  return `<h2 class="meta" style="margin-bottom:6px">Ringkasan</h2><p style="max-width:72ch;line-height:22px;font-size:15px">${esc(s.text)}</p>
  ${s.decisions.length || rapat ? `<h2 class="meta" style="margin:24px 0 2px">${SL.d} · ${s.decisions.length}</h2>` : ''}
  ${s.decisions.length ? `<div class="rows">${s.decisions.map((d) => `<div class="row" style="min-height:44px"><span class="grow">${esc(d)}</span></div>`).join('')}</div>` : rapat ? '<div class="empty-frame" style="margin-top:6px">Tidak ada keputusan yang tercatat.</div>' : ''}
  ${SL.a && (acts.length || rapat) ? `<h2 class="meta" style="margin:24px 0 2px">${SL.a} · ${acts.length}</h2>` : ''}
  ${!rapat && SL.a && (m.suggest || []).length ? `<h2 class="meta" style="margin:24px 0 2px">${SL.a} · ${m.suggest.length}</h2><div class="rows">${m.suggest.map((t) => `<div class="row" style="min-height:44px"><span class="grow">${esc(t)}</span></div>`).join('')}</div>` : ''}
  ${!SL.a || !rapat ? '' : acts.length ? `<div class="rows">${acts.map((a) => { const d = dueLabel(a); return `<div class="row ${a.done ? 'done' : ''}" style="min-height:48px"><input type="checkbox" class="check" ${a.done ? 'checked' : ''} data-chg="toggleAct" data-id="${a.id}" aria-label="Tandai selesai: ${esc(a.text)}"><div class="grow"><span class="title" style="white-space:normal">${esc(a.text)}</span><span class="sub">${esc(a.owner)}</span></div><div class="end"><span class="${d.cls}">${d.t}</span></div></div>`; }).join('')}</div>` : '<div class="empty-frame" style="margin-top:6px">Tidak ada tindak lanjut.</div>'}
  ${s.questions.length ? `<h2 class="meta" style="margin:24px 0 2px">${SL.q} · ${s.questions.length}</h2><div class="rows">${s.questions.map((d) => `<div class="row" style="min-height:44px"><span class="grow">${esc(d)}</span></div>`).join('')}</div>` : ''}`;
}
function transcriptHTML(m, q = '') {
  const hl = (t) => { if (!q) return esc(t); const re = new RegExp('(' + q.replace(/[.*+?^${}()|[\]\\]/g, '\\$&') + ')', 'ig'); return esc(t).replace(re, '<mark>$1</mark>'); };
  const rows = m.turns.map((tn, i) => [tn, i]).filter(([tn]) => !q || tn[2].toLowerCase().includes(q.toLowerCase()));
  return `<div style="display:flex;gap:12px;align-items:center;margin-bottom:8px;flex-wrap:wrap"><div style="width:min(100%,280px)"><label class="sr" for="tsearch">Cari di transkrip</label><input id="tsearch" class="input search sm" placeholder="Cari di transkrip" value="${esc(q)}" data-inp="tsearch" data-id="${m.id}" autocomplete="off"></div><span class="meta" id="tcount">${rows.length} dari ${m.turns.length} giliran bicara</span></div>
  <div class="turns" id="turns">${rows.length ? rows.map(([[s, w, t], i]) => `<div class="turn ${w === 'me' ? 'me' : 'them'}${isOffline(m) ? ' nolab' : ''}" data-act="seekTo" data-t="${s}" data-i="${i}" tabindex="0"><span class="t">${fmtDur(s)}</span>${whoSpan(m, w)}<span class="tx">${hl(t)}</span></div>`).join('') : `<div class="empty-frame">Tidak ada yang cocok dengan “${esc(q)}”.</div>`}</div>`;
}
function sideHTML(m) {
  const P = m.sum ? PROVIDERS[m.sum.engine] : null, qa = S.qa[m.id] || [];
  const place = !P ? '' : P.place === 'local' ? 'Diproses di komputer ini' : `Teks dikirim ke ${P.short}${m.chars ? ' · ' + fmtN(m.chars) + ' karakter' : ''}`;
  return `<section class="panel" aria-labelledby="h-proc"><header><h2 id="h-proc">Pemrosesan</h2></header>
    <dl class="kv">
      <div><dt>Direkam</dt><dd>${fmtDateShort(m.date)} 2026, ${m.start.replace(':', '.')}</dd></div>
      <div><dt>Sumber</dt><dd>${esc(m.src)}<small>${srcDetail(m)}</small></dd></div>
      ${m.real ? `<div><dt><label for="purposesel">Tujuan</label></dt><dd><select id="purposesel" class="select" style="width:100%" data-chg="changePurpose" data-id="${m.id}" ${m._loading || m._docLoading ? 'disabled' : ''}>${PURPOSES.map((x) => `<option value="${x.id}" ${x.id === purposeOf(m.purpose).id ? 'selected' : ''}>${esc(x.name.split(' ')[0])}</option>`).join('')}</select><small>Ringkasan disusun sesuai tujuan. Ganti bila tujuannya salah, lalu ringkas ulang.</small></dd></div>` : ''}
      <div><dt>Transkripsi</dt><dd>${esc(m.stt)}<small>Di komputer ini</small></dd></div>
      <div><dt>Ringkasan</dt><dd>${P ? esc(engineLabel(m)) : '—'}<small class="mono">${m.sum ? esc(m.sum.model) : ''}</small><small>${place}</small>${m.sum && m.sum.tried && m.sum.tried.length ? `<small>Cadangan dipakai: ${m.sum.tried.map((t) => esc(t.name)).join(', ')} ${esc(m.sum.tried[0].result)}</small>` : ''}</dd></div>
      ${m.real ? `<div><dt>Rangkuman lengkap</dt><dd>${m.docBy ? esc(m.docBy.penyedia) : '—'}${m.docBy ? `<small class="mono">${esc(m.docBy.model)}</small><small>${PROVIDERS[m.docBy.jenis] && PROVIDERS[m.docBy.jenis].place === 'local' ? 'Di komputer ini' : 'Teks dikirim ke ' + esc((PROVIDERS[m.docBy.jenis] || PROVIDERS.compat).place)}</small>` : ''}</dd></div>` : ''}
      <div><dt>Berkas</dt><dd class="mono" style="font-size:12px">${m.folder ? esc(m.folder) : `D:\\Rapat\\wemeet\\${m.date} ${esc(m.title)}`}</dd></div>
    </dl>
    <div class="foot" style="display:flex;gap:8px;justify-content:space-between;align-items:center"><button class="btn sm" data-act="resum" data-id="${m.id}">${ico('refresh')}Ringkas ulang</button><button class="btn sm text neg" data-act="delAsk" data-id="${m.id}">Hapus rapat</button></div></section>
  <section class="panel" aria-labelledby="h-ask"><header><h2 id="h-ask">Tanya rapat ini</h2></header>
    <form data-submit="ask" data-id="${m.id}" style="display:grid;gap:10px"><label class="sr" for="askq">Pertanyaan</label>
      <div class="input-join"><input id="askq" class="input" placeholder="Misalnya: apa yang diputuskan?" autocomplete="off"><button class="btn primary" type="submit">Tanya</button></div>
      <div class="chips">${suggestions(m).map((q) => `<button type="button" class="chip" data-act="askChip" data-id="${m.id}" data-q="${esc(q)}">${esc(q)}</button>`).join('')}</div></form>
    <div id="answers" style="margin-top:8px">${qa.map((x) => answerHTML(m, x)).join('')}</div></section>`;
}
function answerHTML(m, x) {
  const P = (x.a && x.a.prov && PROVIDERS[x.a.prov]) || (m.sum && PROVIDERS[m.sum.engine]) || PROVIDERS.ollama;
  if (x.err) return `<div class="answer"><div class="q">${esc(x.q)}</div><div class="a" style="color:var(--negative)">${esc(x.err)}</div></div>`;
  return `<div class="answer"><div class="q">${esc(x.q)}</div>${x.a ? `<div class="a">${esc(x.a.text)}</div>${(x.a.cites || []).map((s) => `<button class="cite" data-act="seekTo" data-t="${s}">${fmtDur(s)}</button>`).join('')}<div class="meta" style="margin-top:6px">${P.place === 'local' ? 'Dijawab di komputer ini' : 'Dijawab oleh ' + esc(x.a.by || P.short) + ', ringkasan dan potongan transkrip dikirim'}</div>` : '<div class="a" style="display:grid;gap:6px"><span class="skel w80"></span><span class="skel w40"></span></div>'}</div>`;
}
function paintPane() {
  const m = mById(ROUTE.id); if (!m) return;
  const tab = S.dtab[m.id] || 'ringkasan';
  $('#dtabs').innerHTML = detailTabs(m, tab); $('#pane').innerHTML = paneHTML(m, tab);
  const f = $('#finding'); if (f) f.innerHTML = findingLine(m);
}
function paintSide() { const m = mById(ROUTE.id); if (m) $('#side').innerHTML = sideHTML(m); }
H.dtab = (el) => { const m = mById(ROUTE.id); S.dtab[m.id] = el.dataset.id; paintPane(); };

function playerUI() {
  const p = S.player, m = mById(ROUTE.id); if (!m) return;
  const t = p ? p.t : 0, pct = (t / m.dur) * 100;
  const head = $('#phead'); if (!head) return;
  head.style.left = pct + '%'; $('#lanes').style.setProperty('--p', pct + '%');
  $('#ptime').innerHTML = `${fmtDur(t)} <span>/ ${fmtDur(m.dur)}</span>`;
  const cur = m.turns.reduce((acc, tn, i) => (tn[0] <= t ? i : acc), -1);
  $$('#turns .turn').forEach((n) => n.classList.toggle('now', +n.dataset.i === cur && !!p));
  const b = $('#playbtn'); if (b) { const pl = p && p.playing; b.innerHTML = ico(pl ? 'pause' : 'play'); b.setAttribute('aria-label', pl ? 'Jeda rekaman' : 'Putar rekaman'); }
}
H.play = () => {
  const m = mById(ROUTE.id); let p = S.player;
  if (!p) p = S.player = { t: 0, speed: S.speed || 1, playing: false };
  if (p.playing) { p.playing = false; clearInterval(p.timer); }
  else {
    if (p.t >= m.dur - 1) p.t = 0;
    p.playing = true;
    p.timer = setInterval(() => { p.t += 0.1 * p.speed; if (p.t >= m.dur) { p.t = m.dur; p.playing = false; clearInterval(p.timer); } playerUI(); }, 100);
  }
  playerUI();
};
H.speed = (el) => { S.speed = +el.dataset.id; if (S.player) S.player.speed = S.speed; $$('[data-act="speed"]').forEach((b) => b.setAttribute('aria-pressed', String(+b.dataset.id === S.speed))); };
function seekTime(t) {
  const m = mById(ROUTE.id); if (!S.player) S.player = { t: 0, speed: S.speed || 1, playing: false };
  S.player.t = Math.max(0, Math.min(m.dur, t)); playerUI();
}
H.seek = (el, e) => { const m = mById(ROUTE.id), r = $('#lanes .area').getBoundingClientRect(); if (e.clientX < r.left) return; seekTime(((e.clientX - r.left) / r.width) * m.dur); };
H.seekTo = (el) => { seekTime(+el.dataset.t); if (S.player && !S.player.playing) H.play(); };
function bindDetail() { playerUI(); }
H.tsearch = (el) => { const m = mById(el.dataset.id); const html = transcriptHTML(m, el.value); const tmp = document.createElement('div'); tmp.innerHTML = html; $('#turns').innerHTML = $('#turns', tmp).innerHTML; $('#tcount').textContent = $('#tcount', tmp).textContent; playerUI(); };
H.notesIn = (el) => { const m = mById(el.dataset.id); m.notes = el.value; const s = $('#notestamp'); if (s) s.textContent = 'Tersimpan.'; };
H.copyMd = async (el) => {
  const m = mById(el.dataset.id), md = mdExport(m);
  try { await navigator.clipboard.writeText(md); toast('Markdown tersalin ke papan klip'); } catch { toast('Tidak bisa menyalin di sini, tetapi ekspor sudah siap'); }
};

document.addEventListener('submit', (e) => { const f = e.target.closest('[data-submit]'); if (f) { e.preventDefault(); H[f.dataset.submit](f, e); } });
function doAsk(id, q) {
  q = q.trim(); if (!q) return;
  const m = mById(id); const list = (S.qa[id] = S.qa[id] || []);
  const item = { q, a: null }; list.unshift(item); paintSide();
  setTimeout(() => { item.a = askMeeting(m, q); if (ROUTE.id === id && $('#answers')) paintSide(); }, 900);
}
H.ask = (f) => { const i = $('#askq', f); doAsk(f.dataset.id, i.value); };
H.askChip = (el) => doAsk(el.dataset.id, el.dataset.q);

H.retry = (el) => runSummary(el.dataset.id);
H.resum = (el) => runSummary(el.dataset.id);
function runSummary(id) {
  const m = mById(id);
  if (!primary()) { toast('Belum ada penyedia yang siap. Periksa urutannya di Pengaturan'); go('#pengaturan-ai'); return; }
  m._loading = true; S.dtab[id] = 'ringkasan';
  if (ROUTE.name === 'detail' && ROUTE.id === id) paintPane();
  setTimeout(() => {
    m._loading = false;
    const wasFailed = m.status === 'failed', r = applyChain(m);
    if (!r.winner) {
      if (wasFailed) m.error = { msg: chainFailText(r) };
      if (ROUTE.name === 'detail' && ROUTE.id === id) { paintPane(); paintSide(); } else render();
      toast('Semua penyedia gagal. Coba lagi nanti'); return;
    }
    if (wasFailed) {
      m.status = 'ok'; m.error = null;
      if (m.pending) { m.summary = m.pending.summary; for (const a of m.pending.actions) { if (!actions.find((x) => x.id === a.id)) actions.push(a); } m.pending = null; }
      else m.summary = buildLiveSummary(m);
    }
    if (ROUTE.name === 'detail' && ROUTE.id === id) { paintPane(); paintSide(); $('#nav').innerHTML = navHTML(NAV, 'rapat'); } else render();
    toast(r.tried.length > 1 ? `Ringkasan selesai lewat ${r.winner.name} (cadangan)` : 'Ringkasan selesai');
  }, 1500);
}
H.delAsk = (el) => {
  const m = mById(el.dataset.id);
  S.dialog = { title: `Hapus “${m.title}”?`, body: `<p class="muted">Audio, transkrip, ringkasan, dan ${actions.filter((a) => a.mid === m.id).length} tindak lanjut dari rapat ini dihapus dari komputer ini. Tindakan ini tidak bisa dibatalkan.</p>`, buttons: [{ label: 'Batal', act: 'dlgClose' }, { label: 'Hapus rapat', act: 'delDo', id: m.id, cls: 'primary' }] };
  paintDialog();
};
H.delDo = (el) => {
  const id = el.dataset.id; const i = meetings.findIndex((m) => m.id === id);
  if (i >= 0) meetings.splice(i, 1);
  for (let k = actions.length - 1; k >= 0; k--) if (actions[k].mid === id) actions.splice(k, 1);
  S.dialog = null; paintDialog(); toast('Rapat dihapus'); go('#rapat');
};

document.addEventListener('keydown', (e) => {
  if (e.target.id !== 'mtitle') return;
  if (e.key === 'Enter') { e.preventDefault(); e.target.blur(); }
  if (e.key === 'Escape') { const m = mById(e.target.dataset.id); e.target.value = m ? m.title : e.target.value; e.target.dataset.cancel = '1'; e.target.blur(); }
});
document.addEventListener('focusout', async (e) => {
  const el = e.target; if (el.id !== 'mtitle') return;
  const m = mById(el.dataset.id); if (!m) return;
  if (el.dataset.cancel) { delete el.dataset.cancel; return; }
  const v = el.value.replace(/\s+/g, ' ').trim();
  if (!v) { el.value = m.title; toast('Judul tidak boleh kosong'); return; }
  if (v === m.title) { el.value = v; return; }
  try {
    const saved = REAL ? await tauri('ganti_judul', { folder: m.folder, judul: v }) : v;
    m.title = saved; el.value = saved;
    document.title = `${saved} · wemeet.bot`; const tn = $('#topname'); if (tn) tn.textContent = saved;
    toast('Judul disimpan');
  } catch (err) { el.value = m.title; toast(String(err)); }
});
