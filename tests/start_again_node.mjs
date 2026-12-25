// The second try of the app's page (crates/mzlab-desktop/shim/start-again.js) on a fake window: one run of the script for each start of the page. See tests/test_start_again.py.
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
const code = readFileSync(new URL("../crates/mzlab-desktop/shim/start-again.js", import.meta.url), "utf-8");
/** A window whose page starts: what it asks for goes in `log`; `store` lives through the starts, as sessionStorage does. */
function page(store, href, extra) {
  const log = [], on = {}, w = { ...extra };
  w.window = w.top = w; w.__TAURI__ = { core: { invoke: async (c, a) => { log.push(a ? [c, a.what] : c); } } };
  Object.assign(w, { URL, console: { error() {} }, location: { ...Object.fromEntries(["href", "protocol"].map(k => [k, new URL(href)[k]])), reload: () => log.push("reload") },
    setTimeout: (f, ms) => { if (ms === 2000) return; log.push(ms); f(); }, Promise, fetch: async (u, o) => { log.push([u, o.cache]); }, addEventListener: (n, f) => { on[n] = f; },
    sessionStorage: store && { getItem: k => store[k] ?? null, setItem: (k, v) => { store[k] = v; }, removeItem: k => { delete store[k]; } } });
  runInNewContext(code, w);
  return { log, lost: (tagName, url, rel) => on.error({ target: { tagName, src: url, href: url, rel } }), load: async () => { on.load?.(); await new Promise(r => setImmediate(r)); }, listens: Object.keys(on) };
}
const out = {}, home = "http://tauri.localhost/", done = { I18N: {}, scriptsListed: Promise.resolve() };
for (const [name, url] of [["windows", home], ["mac", "tauri://localhost/"]]) {      // four starts without the texts
  const store = {}; out[name] = [];
  for (let i = 0; i < 4; i++) { const p = page(store, url, {}); p.lost("SCRIPT", url + "static/i18n.js?v=1"); await p.load(); out[name].push(p.log); }
}
{ const store = {}, a = page(store, home, {}); await a.load(); const kept = store["mzlab.again"], b = page(store, home, done); await b.load(); b.lost("SCRIPT", home + "static/late.js"); out.quiet = [a.log, kept, b.log, store]; }
{ const p = page({}, home, done); p.lost("IMG", home + "static/x.png"); p.lost("LINK", home + "static/x.png", "icon"); p.lost("SCRIPT", "https://example.org/x.js"); out.other = [...p.log]; p.lost("LINK", home + "static/app.css", "stylesheet"); await p.load(); out.style = p.log; }
{ const p = page(null, home, {}); p.lost("SCRIPT", home + "static/i18n.js"); out.nostore = p.log; }
out.blank = page({}, "about:blank", {}).listens;
console.log(JSON.stringify(out));
