(() => {
  const NS = 'http://www.w3.org/2000/svg';
  const css = (el, name, fallback) => getComputedStyle(el).getPropertyValue(name).trim() || fallback;
  const svg = (tag, attrs = {}, parent) => {
    const n = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(attrs)) if (v != null) n.setAttribute(k, v);
    if (parent) parent.appendChild(n);
    return n;
  };
  const text = (parent, str, attrs) => { const t = svg('text', attrs, parent); t.textContent = str; return t; };
  const nf = (o) => new Intl.NumberFormat(document.documentElement.lang || 'en', o);
  const fmt = { int: (v) => nf({ maximumFractionDigits: 0 }).format(v) };

  function ticks(min, max, count = 4) {
    if (max === min) max = min + 1;
    const raw = (max - min) / count, mag = 10 ** Math.floor(Math.log10(raw));
    const step = [1, 2, 2.5, 5, 10].map((m) => m * mag).find((s) => s >= raw) || 10 * mag;
    const lo = Math.floor(min / step) * step;
    let hi = Math.ceil(max / step) * step;
    if (hi <= max) hi += step;
    const out = [];
    for (let v = lo; v <= hi + step / 2; v += step) out.push(+v.toFixed(10));
    return out;
  }

  function labelPicks(labels, span) {
    const n = labels.length;
    if (n <= 1) return n ? [0] : [];
    const longest = Math.max(...labels.map((l) => String(l).length));
    const cap = Math.max(2, Math.min(8, Math.floor(span / (longest * 7 + 18))));
    if (n <= cap) return [...Array(n).keys()];
    let step = 1;
    while (Math.floor((n - 1) / step) + 1 > cap) step++;
    const out = [];
    for (let i = 0; i < n; i += step) out.push(i);
    return out;
  }

  function measure(s, str, size = 12) {
    const t = text(s, str, { x: -999, y: -999, 'font-size': size, visibility: 'hidden' });
    let w = 0;
    try { w = t.getComputedTextLength(); } catch {}
    t.remove();
    return w > 0 ? w : String(str).length * size * 0.56;
  }

  function bars(el, { labels, values, format = fmt.int, height = 200, highlight = null }) {
    const lit = (i) => highlight == null || (Array.isArray(highlight) ? highlight.includes(i) : highlight === i);
    const draw = () => {
      el.innerHTML = '';
      const w = Math.max(240, el.clientWidth || 600), h = typeof height === 'function' ? height() : height;
      const s = svg('svg', { viewBox: `0 0 ${w} ${h}`, width: '100%', height: h, role: 'img', style: 'display:block;overflow:visible;font-variant-numeric:tabular-nums' }, el);
      const yt = ticks(0, Math.max(...values), 4);
      const padT = 8, padB = 26, padL = 12 + Math.max(...yt.map((v) => measure(s, format(v))));
      const band = (w - padL) / values.length, bw = Math.max(2, band * 0.62);
      const x = (i) => padL + band * i + band / 2;
      const y = (v) => padT + (h - padT - padB) * (1 - v / yt.at(-1));
      const grid = css(el, '--grid', '#e8e8e8'), ink = css(el, '--axis-ink', '#6b6b6b');
      const main = css(el, '--chart-1', '#2f6fdf'), muted = css(el, '--chart-muted', '#c9c9c9');
      const g = svg('g', {}, s);

      for (const v of yt) {
        svg('line', { x1: padL, x2: w, y1: y(v), y2: y(v), stroke: grid, 'stroke-width': 1, 'shape-rendering': 'crispEdges' }, g);
        text(g, format(v), { x: padL - 8, y: y(v) + 4, 'text-anchor': 'end', 'font-size': 12, fill: ink });
      }
      for (const i of labelPicks(labels, w - padL)) {
        const label = String(labels[i]), tw = measure(s, label);
        const left = Math.max(0, Math.min(w - tw, x(i) - tw / 2));
        text(g, label, { x: left, y: h - padB + 18, 'font-size': 12, fill: ink });
      }
      values.forEach((v, i) => {
        const r = svg('rect', { x: x(i) - bw / 2, y: y(v), width: bw, height: Math.max(0, y(0) - y(v)), fill: lit(i) ? main : muted, 'shape-rendering': 'crispEdges' }, g);
        svg('title', {}, r).textContent = `${labels[i]}: ${format(v)}`;
      });
      s.setAttribute('aria-label', `${labels.length} bars from ${labels[0]} to ${labels.at(-1)}; highest ${format(Math.max(...values))}`);
    };

    draw();
    if (document.fonts) document.fonts.ready.then(draw);
    if ('ResizeObserver' in window) {
      let width = el.clientWidth;
      new ResizeObserver(() => { if (Math.abs(el.clientWidth - width) > 4) { width = el.clientWidth; draw(); } }).observe(el);
    }
  }

  window.Charts = { bars, ticks, fmt };
})();
