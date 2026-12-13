
let PDF_READY = false;
function pdfInit() {
  if (PDF_READY) return;
  pdfMake.addVirtualFileSystem(window.__GEIST_VFS);
  pdfMake.addFonts({
    Geist: { normal: 'geist-400.woff', bold: 'geist-600.woff', italics: 'geist-400.woff', bolditalics: 'geist-600.woff' },
    GeistMedium: { normal: 'geist-500.woff', bold: 'geist-600.woff', italics: 'geist-500.woff', bolditalics: 'geist-600.woff' },
  });
  PDF_READY = true;
}

const PDF_INK = '#16181c', PDF_MUTED = '#646a73', PDF_RULE = '#e2e5ea', PDF_TINT = '#f3f4f6';

function pdfInline(t) {
  const parts = nz(String(t)).split(/(\*\*[^*]+\*\*|\*[^*\s][^*]*\*)/g).filter(Boolean);
  return parts.map((p) => (p.startsWith('**') && p.endsWith('**') && p.length > 4 ? { text: p.slice(2, -2), bold: true } : p.startsWith('*') && p.endsWith('*') && p.length > 2 ? { text: p.slice(1, -1), italics: true } : p));
}

function pdfFromMarkdown(md) {
  const out = []; let list = null, para = [];
  const item = (x) => (x.kids.length ? { stack: [{ text: pdfInline(x.t), style: 'body' }, { ul: x.kids.map((k) => ({ text: pdfInline(k), style: 'body' })), margin: [0, 2, 0, 0], markerColor: PDF_MUTED }] } : { text: pdfInline(x.t), style: 'body' });
  const flushP = () => { if (para.length) { out.push({ text: pdfInline(para.join(' ')), style: 'body', margin: [0, 0, 0, 8] }); para = []; } };
  const flushL = () => { if (list) { out.push({ ul: list.map(item), margin: [0, 0, 0, 10], markerColor: PDF_MUTED }); list = null; } };
  for (const raw of String(md).split('\n')) {
    const l = raw.trim();
    if (!l) { flushP(); flushL(); continue; }
    const h = l.match(/^(#{1,4})\s+(.*)$/);
    if (h) { flushP(); flushL(); out.push({ text: nz(h[2]).replace(/\*+/g, ''), style: h[1].length <= 2 ? 'h2' : 'h3' }); continue; }
    const b = l.match(/^(?:[-*•]|\d+[.)])\s+(.*)$/);
    if (b) {
      flushP();
      const nested = list && list.length && /^\s{2,}/.test(raw);
      if (nested) list[list.length - 1].kids.push(b[1]); else (list = list || []).push({ t: b[1], kids: [] });
      continue;
    }
    if (list && /^\s{2,}/.test(raw)) { const last = list[list.length - 1]; if (last.kids.length) last.kids[last.kids.length - 1] += ' ' + l; else last.t += ' ' + l; continue; }
    flushL(); para.push(l);
  }
  flushP(); flushL();
  return out;
}

const pdfDuration = (sec) => { const t = Math.max(1, Math.round(sec / 60)), h = Math.floor(t / 60), mm = t % 60; return h ? `${h} jam${mm ? ` ${mm} menit` : ''}` : `${t} menit`; };
const pdfSection = (title, first) => ({ text: title, style: 'h1', pageBreak: first ? undefined : 'before' });
const pdfList = (items) => ({ ul: items.map((x) => ({ text: pdfInline(x), style: 'body' })), margin: [0, 0, 0, 12], markerColor: PDF_MUTED });
const pdfLabel = (t) => ({ text: t, style: 'h2' });
const pdfRuleLayout = {
  hLineWidth: (i, node) => (i === 0 || i === node.table.body.length ? 0 : 0.6),
  vLineWidth: () => 0,
  hLineColor: () => PDF_RULE,
  paddingLeft: (i) => (i === 0 ? 0 : 8), paddingRight: () => 8, paddingTop: () => 6, paddingBottom: () => 6,
};

function pdfDoc(m, opt) {
  const acts = actions.filter((a) => a.mid === m.id);
  const when = `${fmtDateLong(m.date)}, ${m.start.replace(':', '.')}–${endTime(m)}`;
  const metaRows = [
    ['Waktu', when],
    ['Durasi', pdfDuration(m.dur)],
    ['Jenis', m.src || (m.mode === 'offline' ? 'Tatap muka' : 'Rapat online')],
    ['Transkripsi', m.stt || '—'],
  ];
  if (opt.ringkasan && m.sum) metaRows.push(['Ringkasan oleh', `${engineLabel(m)} · ${m.sum.model}`]);
  if (opt.rangkuman && m.docBy) metaRows.push(['Rangkuman oleh', `${m.docBy.penyedia} · ${m.docBy.model}`]);

  const content = [
    { text: m.title, style: 'title' },
    {
      table: { widths: [92, '*'], body: metaRows.map(([k, v]) => [{ text: k, style: 'metaKey' }, { text: v, style: 'meta' }]) },
      layout: { hLineWidth: () => 0, vLineWidth: () => 0, paddingLeft: () => 0, paddingRight: () => 8, paddingTop: () => 1.5, paddingBottom: () => 1.5 },
      margin: [0, 10, 0, 22],
    },
  ];
  let first = true;
  const section = (title) => { content.push(pdfSection(title, first)); first = false; };

  if (opt.ringkasan && m.summary) {
    section('Ringkasan');
    if (m.summary.text) content.push({ text: pdfInline(m.summary.text), style: 'lead', margin: [0, 0, 0, 14] });
    const SL = sectionLabels(m);
    if (m.summary.decisions && m.summary.decisions.length) content.push(pdfLabel(SL.d), pdfList(m.summary.decisions));
    if (m.purpose && m.purpose !== 'rapat' && (m.suggest || []).length && SL.a) content.push(pdfLabel(SL.a), pdfList(m.suggest));
    else if (acts.length && SL.a) {
      content.push(pdfLabel(SL.a), {
        table: {
          headerRows: 1, widths: ['*', 110, 78],
          body: [
            ['Tugas', 'Pemilik', 'Tenggat'].map((t) => ({ text: t, style: 'th' })),
            ...acts.map((a) => [
              { text: a.done ? [a.text, { text: '  selesai', color: PDF_MUTED }] : a.text, style: 'td' },
              { text: a.owner || '—', style: 'td' },
              { text: a.due ? fmtDateShort(a.due) : '—', style: 'td' },
            ]),
          ],
        },
        layout: pdfRuleLayout, margin: [0, 0, 0, 14],
      });
    }
    if (m.summary.questions && m.summary.questions.length) content.push(pdfLabel(SL.q), pdfList(m.summary.questions));
  }
  if (opt.rangkuman && m.doc) {
    section('Rangkuman lengkap');
    content.push(...pdfFromMarkdown(m.doc));
  }
  if (opt.catatan && (m.notes || '').trim()) {
    section('Catatan saya');
    m.notes.trim().split(/\n{2,}/).forEach((p) => content.push({ text: p.replace(/\n/g, ' '), style: 'body', margin: [0, 0, 0, 8] }));
  }
  if (opt.transkrip && m.turns.length) {
    section('Transkrip');
    const online = m.mode !== 'offline';
    content.push({
      table: {
        headerRows: 0, widths: online ? [40, 46, '*'] : [40, '*'],
        body: m.turns.map((t) => {
          const row = [{ text: fmtDur(t[0]), style: 'time' }];
          if (online) row.push({ text: t[1] === 'me' ? 'Saya' : 'Mereka', style: 'who' });
          row.push({ text: t[2], style: 'td' });
          return row;
        }),
      },
      layout: { ...pdfRuleLayout, paddingTop: () => 4, paddingBottom: () => 4 },
    });
  }
  if (first) content.push({ text: 'Tidak ada bagian yang dipilih.', style: 'body' });

  const made = new Date();
  const stamp = `${made.getDate()} ${MONTHS_LONG[made.getMonth()]} ${made.getFullYear()}`;
  return {
    pageSize: 'A4',
    pageMargins: [56, 64, 56, 60],
    info: { title: m.title, creator: 'wemeet.bot', producer: 'wemeet.bot' },
    header: (page) => (page === 1 ? { text: 'wemeet.bot', style: 'brand', margin: [56, 30, 56, 0] }
      : { columns: [{ text: m.title, style: 'running' }, { text: 'wemeet.bot', style: 'running', alignment: 'right', width: 'auto' }], margin: [56, 30, 56, 0] }),
    footer: (page, pages) => ({ columns: [{ text: `Dibuat ${stamp}`, style: 'running' }, { text: `Halaman ${page} dari ${pages}`, style: 'running', alignment: 'right' }], margin: [56, 20, 56, 0] }),
    defaultStyle: { font: 'Geist', fontSize: 10, color: PDF_INK, lineHeight: 1.35, fontFeatures: { liga: false, clig: false, dlig: false } },
    styles: {
      brand: { font: 'GeistMedium', fontSize: 9, color: PDF_MUTED },
      running: { fontSize: 8, color: PDF_MUTED },
      title: { font: 'GeistMedium', fontSize: 22, lineHeight: 1.15, characterSpacing: -0.2 },
      meta: { fontSize: 9.5 },
      metaKey: { fontSize: 9.5, color: PDF_MUTED },
      h1: { font: 'GeistMedium', fontSize: 15, margin: [0, 0, 0, 10] },
      h2: { font: 'GeistMedium', fontSize: 11.5, margin: [0, 10, 0, 6] },
      h3: { bold: true, fontSize: 10.5, margin: [0, 8, 0, 4] },
      lead: { fontSize: 11, lineHeight: 1.45 },
      body: { fontSize: 10, lineHeight: 1.45 },
      th: { fontSize: 8.5, color: PDF_MUTED },
      td: { fontSize: 9.5, lineHeight: 1.35 },
      time: { fontSize: 8.5, color: PDF_MUTED },
      who: { fontSize: 8.5, color: PDF_MUTED },
    },
    content,
  };
}

const pdfFileName = (m, what) => `${m.title.replace(/[\\/:*?"<>|]+/g, ' ').replace(/\s+/g, ' ').trim() || 'Rapat'} - ${what} ${m.date}.pdf`;

H.pdfAsk = (el) => {
  const m = mById(el.dataset.id); if (!m) return;
  if (!m.summary && !m.doc) { toast('Belum ada ringkasan atau rangkuman lengkap untuk diunduh'); return; }
  const pick = m.doc ? 'rangkuman' : 'ringkasan';
  const opt = (k, label, ok, note) => `<label class="pdf-opt ${ok ? '' : 'off'}"><input type="radio" name="pdfkind" value="${k}" ${k === pick ? 'checked' : ''} ${ok ? '' : 'disabled'}><span><b>${label}</b><small>${note}</small></span></label>`;
  S.dialog = {
    title: 'Unduh sebagai PDF',
    body: `<div class="pdf-opts" role="radiogroup" aria-label="Isi PDF">
      ${opt('ringkasan', 'Ringkasan', !!m.summary, m.summary ? 'Ringkasan singkat, keputusan, tindak lanjut, dan pertanyaan terbuka' : 'Belum ada ringkasan')}
      ${opt('rangkuman', 'Rangkuman lengkap', !!m.doc, m.doc ? 'Dokumen panjang berisi semua yang dibahas' : 'Belum dibuat; buat dulu di tab Rangkuman lengkap')}
    </div>`,
    buttons: [{ label: 'Batal', act: 'dlgClose' }, { label: 'Simpan PDF', act: 'pdfDo', id: m.id, cls: 'primary' }],
  };
  paintDialog();
};

H.pdfDo = async (el) => {
  const m = mById(el.dataset.id); if (!m) return;
  const c = document.querySelector('input[name="pdfkind"]:checked');
  if (!c) { toast('Pilih Ringkasan atau Rangkuman lengkap'); return; }
  const kind = c.value;
  el.disabled = true; el.textContent = 'Menyusun PDF…';
  try {
    pdfInit();
    const buf = await pdfMake.createPdf(pdfDoc(m, { [kind]: true })).getBuffer();
    const name = pdfFileName(m, kind === 'rangkuman' ? 'Rangkuman lengkap' : 'Ringkasan');
    if (REAL) {
      const path = await tauri('simpan_pdf', { nama: name, data: Array.from(buf) });
      S.dialog = null; paintDialog();
      if (path) toast(`PDF tersimpan di ${path}`);
    } else {
      const a = document.createElement('a');
      a.href = URL.createObjectURL(new Blob([buf], { type: 'application/pdf' })); a.download = name; a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 4000);
      S.dialog = null; paintDialog(); toast('PDF diunduh');
    }
  } catch (e) {
    el.disabled = false; el.textContent = 'Simpan PDF';
    toast(`PDF belum tersimpan: ${e && e.message ? e.message : e}`);
  }
};
