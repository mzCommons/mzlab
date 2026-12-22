// mzlab/web/registro-serie.js with a fake engine: a list opened file by file (new file objects at every step, as explore.js bootSession0 makes them) asks each file once.
// See tests/test_instrument_log_once.py.
import { readFileSync } from "node:fs";
import vm from "node:vm";
const WEB = new URL("../mzlab/web/", import.meta.url), asked = [], refused = new Set(["R"]);
let fail = false;
const ctx = vm.createContext({
  window: {}, navigator: {}, console, I18N: { t: k => k }, EH: s => s, ctl() {}, draw() {}, tabFiles: () => [], loadScript: async () => {},
  CHROM1: { ready: Promise.resolve() }, E: { panels: [], files: [] },
  J: async u => {
    asked.push(u);
    if (fail) throw new Error("lost");
    const name = ctx.E.files[+new URL(u, "http://x/").searchParams.get("k")].file;
    if (u.startsWith("api/registro")) { if (refused.has(name)) throw new Error("not served"); return {}; }
    return { method: { log_series: [{ id: "s:" + name, name, n: 1, min: 0, max: 1 }], log: [{ t_min: 1, text: name }] } };
  },
});
for (const f of ["cache-dati.js", "registro-serie.js"]) vm.runInContext(readFileSync(new URL(f, WEB), "utf8"), ctx);
const R = ctx.window.REGISTRO, tick = () => new Promise(r => setTimeout(r, 5)), clear = () => vm.runInContext("CACHE.clear()", ctx);
const open = names => { ctx.E.files = names.map((file, k) => ({ file, k })); return ctx.E.files; };
const out = {}, all = ["A", "B", "R", "C"];
for (let n = 1; n <= all.length; n++) { R.has(open(all.slice(0, n))); R.eventCount(ctx.E.files); await tick(); }
out.grown = asked.splice(0);
out.known = [R.has(open(all)), R.union(ctx.E.files).map(v => v.id), R.eventCount(ctx.E.files)];        // new objects, answered at once
out.again = asked.splice(0);
clear(); R.eventCount(open(["C", "A"])); await tick();                       // the indexes moved (bootSession0 clears CACHE): asked again, never the answer of another file
out.moved = [asked.splice(0).length, R.union(ctx.E.files).map(v => v.id)];
clear(); fail = true; R.has(open(["A"])); await tick();
out.failed = R.has(ctx.E.files); fail = false; asked.length = 0;
R.has(open(["A"])); await tick();                                            // a failed read is not kept for the next object
out.retried = [asked.length, R.has(ctx.E.files)];
console.log(JSON.stringify(out));
