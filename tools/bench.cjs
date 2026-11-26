#!/usr/bin/env node
/*
 * Giả lập máy yếu để đo tối ưu.
 *   node tools/bench.cjs --dir dist --label rust --cpu 4 --cores 2 --mem 2 --bg 1
 *
 *  - CPU throttle (CDP Emulation.setCPUThrottlingRate)   -> --cpu N  (N lần chậm hơn)
 *  - navigator.hardwareConcurrency / deviceMemory        -> --cores / --mem
 *  - Mạng: chặn host ngoài (font, discord CDN…) để kết quả ổn định, mock Lanyard WebSocket
 *  - Phục vụ file qua HTTP + gzip (giống GitHub Pages) để đo dung lượng truyền tải
 *  - Chạy 4 pha sau khi bấm "Come inside": enter / idle / scroll / hover
 *  - Mỗi pha: fps, p95/p99 khung, khung >33ms, % main-thread bận, ms script/layout/style
 *  - --budget: thoát mã 1 nếu vượt ngưỡng (dùng trong CI)
 */
const http = require('http'), fs = require('fs'), path = require('path'), zlib = require('zlib');
const { chromium } = require('playwright');

const A = Object.fromEntries(process.argv.slice(2).reduce((a, v, i, r) => {
  if (v.startsWith('--')) a.push([v.slice(2), r[i + 1] && !r[i + 1].startsWith('--') ? r[i + 1] : '1']); return a; }, []));
const DIR = path.resolve(A.dir || 'dist'), LABEL = A.label || 'run';
const CPU = +(A.cpu || 4), CORES = +(A.cores || 2), MEM = +(A.mem || 2), QS = A.qs || '';
const PH = { enter: 3500, idle: 6000, scroll: 5000, hover: 4000 };
const MIME = { '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm',
  '.jpg': 'image/jpeg', '.webp': 'image/webp', '.png': 'image/png', '.svg': 'image/svg+xml', '.json': 'application/json' };
const sent = [];

const server = http.createServer((req, res) => {
  let p = decodeURIComponent(req.url.split('?')[0]); if (p.endsWith('/')) p += 'index.html';
  const f = path.join(DIR, p);
  if (!f.startsWith(DIR) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) { res.writeHead(404); return res.end(); }
  let b = fs.readFileSync(f); const ext = path.extname(f), h = { 'content-type': MIME[ext] || 'application/octet-stream', 'cache-control': 'no-store' };
  const raw = b.length;
  if (/html|css|javascript|wasm|svg|json/.test(h['content-type'])) { b = zlib.gzipSync(b, { level: 6 }); h['content-encoding'] = 'gzip'; }
  sent.push({ url: p, raw, wire: b.length }); res.writeHead(200, h); res.end(b);
});

const PRESENCE = () => ({
  discord_status: 'online', listening_to_spotify: true,
  discord_user: { id: '726040172600361011', username: 'user', global_name: 'User', avatar: 'deadbeef',
    primary_guild: { tag: 'WSH', badge: 'x', identity_guild_id: '1', identity_enabled: true } },
  activities: [
    { type: 4, state: 'while they\'re out partying', emoji: { name: '❄️' } },
    { type: 0, name: 'Some Game With A Rather Long Title', details: 'Ranked – level 42', state: 'In a match', application_id: '1',
      timestamps: { start: Date.now() - 3.6e6 }, assets: { large_image: '123' } }],
  spotify: { song: 'A song title that is long enough to need the marquee', artist: 'Some Artist', album_art_url: 'https://i.scdn.co/x',
    timestamps: { start: Date.now() - 6e4, end: Date.now() + 18e4 } }
});

const pct = (a, q) => { if (!a.length) return 0; const s = [...a].sort((x, y) => x - y); return s[Math.min(s.length - 1, Math.floor(q * s.length))]; };
const r1 = x => Math.round(x * 10) / 10;

(async () => {
  await new Promise(r => server.listen(0, r));
  const base = `http://127.0.0.1:${server.address().port}/`;
  const browser = await chromium.launch({ args: ['--disable-gpu-vsync', '--enable-precise-memory-info', '--autoplay-policy=no-user-gesture-required'] });
  const ctx = await browser.newContext({ viewport: { width: +(A.w || 412), height: +(A.h || 860) }, deviceScaleFactor: +(A.dpr || 2),
    isMobile: A.mobile !== '0', hasTouch: A.mobile !== '0' });
  await ctx.addInitScript(([c, m, css]) => {
    Object.defineProperty(navigator, 'hardwareConcurrency', { get: () => c });
    Object.defineProperty(navigator, 'deviceMemory', { get: () => m });
    window.__lt = 0; window.__fcp = 0; window.__lcp = 0;
    try { new PerformanceObserver(l => l.getEntries().forEach(e => window.__lt += Math.max(0, e.duration - 50))).observe({ type: 'longtask', buffered: true }); } catch (e) {}
    try { new PerformanceObserver(l => l.getEntries().forEach(e => { if (e.name === 'first-contentful-paint') window.__fcp = e.startTime; })).observe({ type: 'paint', buffered: true }); } catch (e) {}
    try { new PerformanceObserver(l => l.getEntries().forEach(e => window.__lcp = e.startTime)).observe({ type: 'largest-contentful-paint', buffered: true }); } catch (e) {}
    window.__frames = null;
    if (css) document.addEventListener('DOMContentLoaded', () => { const st = document.createElement('style'); st.textContent = css; document.head.appendChild(st); });
    window.__rec = (ms) => new Promise(res => { const t = []; const t0 = performance.now(); (function f(n) { t.push(n); if (n - t0 < ms) requestAnimationFrame(f); else res(t); })(t0); requestAnimationFrame(function f(n) {}); });
  }, [CORES, MEM, A.css || '']);
  const page = await ctx.newPage();
  const errors = [];
  page.on('pageerror', e => errors.push(String(e).slice(0, 200)));
  page.on('console', m => { if (m.type() === 'error' && !/net::ERR|Failed to load resource/.test(m.text())) errors.push(m.text().slice(0, 200)); });
  await page.route('**/*', r => { const u = r.request().url(); if (u.startsWith(base)) return r.continue(); r.abort(); });
  await page.routeWebSocket(/lanyard/, ws => {
    ws.send(JSON.stringify({ op: 1, d: { heartbeat_interval: 30000 } }));
    ws.onMessage(m => { try { if (JSON.parse(m).op === 2) ws.send(JSON.stringify({ op: 0, t: 'INIT_STATE', d: PRESENCE() })); } catch (e) {} });
  });
  const cdp = await ctx.newCDPSession(page);
  await cdp.send('Performance.enable');
  await cdp.send('Emulation.setCPUThrottlingRate', { rate: CPU });
  const metrics = async () => Object.fromEntries((await cdp.send('Performance.getMetrics')).metrics.map(m => [m.name, m.value]));

  const t0 = Date.now();
  await page.goto(base + (QS ? '?' + QS : ''), { waitUntil: 'load' });
  const loadMs = Date.now() - t0;
  await page.waitForSelector('#open', { state: 'visible' });
  await page.waitForTimeout(1500);
  const load = await page.evaluate(() => ({ fcp: window.__fcp, lcp: window.__lcp, tbt: window.__lt,
    nodes: document.getElementsByTagName('*').length, cls: document.documentElement.className, cores: navigator.hardwareConcurrency }));

  const out = { label: LABEL, cpu: CPU, cores: CORES, mem: MEM, load: { ...load, loadMs, fcp: r1(load.fcp), lcp: r1(load.lcp), tbt: r1(load.tbt) }, phases: {}, errors };
  await page.click('#open');
  const run = async (name, ms, act) => {
    const m0 = await metrics(); const p = page.evaluate(ms => window.__rec(ms), ms); const a = act ? act(ms) : null;
    const t = await p; if (a) await a; const m1 = await metrics();
    const d = []; for (let i = 1; i < t.length; i++) d.push(t[i] - t[i - 1]);
    const wall = (m1.Timestamp - m0.Timestamp) * 1000, ds = k => (m1[k] - m0[k]) * 1000;
    out.phases[name] = { fps: r1(1000 / (d.reduce((a, b) => a + b, 0) / Math.max(1, d.length))), p95: r1(pct(d, .95)), p99: r1(pct(d, .99)),
      slow33: d.filter(x => x > 33.4).length, frames: d.length, busy: r1(ds('TaskDuration') / wall * 100), script: r1(ds('ScriptDuration')),
      layout: r1(ds('LayoutDuration')), style: r1(ds('RecalcStyleDuration')), layouts: m1.LayoutCount - m0.LayoutCount, recalcs: m1.RecalcStyleCount - m0.RecalcStyleCount };
  };
  const only = A.only ? A.only.split(',') : null, want = n => !only || only.includes(n);
  if (want('enter')) await run('enter', PH.enter); else await page.waitForTimeout(PH.enter);
  if (want('idle')) await run('idle', PH.idle);
  if (want('scroll')) await run('scroll', PH.scroll, async ms => { await page.evaluate(ms => new Promise(res => { const h = () => document.documentElement.scrollHeight - innerHeight; const t0 = performance.now();
    (function f(n) { const k = (n - t0) / ms, tri = k < .5 ? k * 2 : 2 - k * 2; scrollTo({ top: h() * tri, behavior: 'instant' }); if (n - t0 < ms) requestAnimationFrame(f); else res(); })(t0); }), ms); });
  await page.evaluate(() => scrollTo({ top: 0, behavior: 'instant' }));
  if (want('hover')) await run('hover', PH.hover, async ms => { const t1 = Date.now(); let i = 0; while (Date.now() - t1 < ms) { i++; await page.mouse.move(200 + 160 * Math.cos(i / 9), 250 + 190 * Math.sin(i / 7)); await page.waitForTimeout(16); } });

  const fin = await metrics();
  out.final = { heapMB: r1(fin.JSHeapUsedSize / 1048576), nodes: fin.Nodes, tier: await page.evaluate(() => document.documentElement.className) };
  const tot = sent.reduce((a, s) => ({ raw: a.raw + s.raw, wire: a.wire + s.wire }), { raw: 0, wire: 0 });
  out.weight = { requests: sent.length, rawKB: r1(tot.raw / 1024), wireKB: r1(tot.wire / 1024),
    files: sent.map(s => `${s.url} ${r1(s.wire / 1024)}KB`) };
  if (A.shot) await page.screenshot({ path: A.shot, fullPage: false });
  await browser.close(); server.close();

  const P = out.phases; P.idle = P.idle || { busy: 0 }; P.scroll = P.scroll || { busy: 0, p95: 0 };
  console.log(`\n== ${LABEL}  cpu×${CPU}  cores=${CORES}  mem=${MEM}GB  ${QS} ==`);
  console.log(`load: FCP ${out.load.fcp}ms  LCP ${out.load.lcp}ms  TBT ${out.load.tbt}ms  nodes ${load.nodes}  class="${out.load.cls}"`);
  console.log(`wire: ${out.weight.wireKB} KB (${out.weight.requests} req)   heap ${out.final.heapMB} MB   final class="${out.final.tier}"`);
  console.log('phase   fps   p95   p99  >33ms  busy%  script  layout  style  (ms)');
  for (const k of Object.keys(P)) { const x = P[k]; console.log(`${k.padEnd(7)} ${String(x.fps).padStart(4)} ${String(x.p95).padStart(5)} ${String(x.p99).padStart(5)} ${String(x.slow33).padStart(5)} ${String(x.busy).padStart(6)} ${String(x.script).padStart(7)} ${String(x.layout).padStart(7)} ${String(x.style).padStart(6)}`); }
  if (errors.length) console.log('page errors:', errors);
  if (A.json) fs.writeFileSync(A.json, JSON.stringify(out, null, 1));
  if (A.budget) {
    const B = { idleBusy: +(A['max-idle-busy'] || 35), scrollP95: +(A['max-scroll-p95'] || 50), wireKB: +(A['max-wire-kb'] || 120) }, bad = [];
    if (P.idle.busy > B.idleBusy) bad.push(`idle busy ${P.idle.busy}% > ${B.idleBusy}%`);
    if (P.scroll.p95 > B.scrollP95) bad.push(`scroll p95 ${P.scroll.p95}ms > ${B.scrollP95}ms`);
    if (out.weight.wireKB > B.wireKB) bad.push(`wire ${out.weight.wireKB}KB > ${B.wireKB}KB`);
    if (errors.length) bad.push('page errors');
    if (bad.length) { console.error('BUDGET FAIL:\n - ' + bad.join('\n - ')); process.exit(1); } else console.log('budget OK');
  }
})().catch(e => { console.error(e); process.exit(2); });
