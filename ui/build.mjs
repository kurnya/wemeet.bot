import fs from 'node:fs';
const r = (p) => fs.readFileSync(p, 'utf8');
const b64 = (p) => fs.readFileSync(p).toString('base64');
const G = 'node_modules/@fontsource-variable/geist/files/geist-latin-wght-normal.woff2';
const M = 'node_modules/@fontsource-variable/geist-mono/files/geist-mono-latin-wght-normal.woff2';
const fonts = `@font-face{font-family:"Geist";font-weight:100 900;font-style:normal;font-display:swap;src:url(data:font/woff2;base64,${b64(G)}) format("woff2")}
@font-face{font-family:"Geist Mono";font-weight:100 900;font-style:normal;font-display:swap;src:url(data:font/woff2;base64,${b64(M)}) format("woff2")}`;
const js = ['src/data.js', 'src/core.js', 'src/views1.js', 'src/views2.js', 'src/real.js', 'src/pdf.js'].map(r).join('\n');
const GS = (w) => b64(`node_modules/@fontsource/geist/files/geist-latin-${w}-normal.woff`);
const vfs = `window.__GEIST_VFS=${JSON.stringify({ 'geist-400.woff': GS(400), 'geist-500.woff': GS(500), 'geist-600.woff': GS(600) })};`;
const html = `<!doctype html>
<html lang="id">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>wemeet.bot</title>
<style>${fonts}
${r('src/style.css')}</style>
</head>
<body>
<div id="app"></div>
<script>${r('src/charts.js')}</script>
<script>${r('node_modules/pdfmake/build/pdfmake.min.js').replace(/\/\/# sourceMappingURL=.*$/m, '')}</script>
<script>${vfs}</script>
<script>${js}</script>
</body>
</html>`;
fs.mkdirSync('dist', { recursive: true });
fs.writeFileSync('dist/index.html', html);
console.log('dist/index.html', (html.length / 1024).toFixed(0) + ' KB');
