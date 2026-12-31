// Notebook double failure: nb-pendiente.js (the real file, run in node) with a localStorage that refuses the copy, and nb-non-salvato.js + dirty-registry.js
// behind it. Prints one JSON line per scenario. See tests/test_nb_lost.py.
import assert from "node:assert/strict";
import vm from "node:vm";
import { readFileSync } from "node:fs";
const web = new URL("../mzlab/web/", import.meta.url);
const calls = [];
class HTMLElement {
  listeners = new Map();
  addEventListener(type, fn) { this.listeners.set(type, fn); }
  contains(node) { return node === this || this.children.some(child => child.contains(node)); }
  focus() { document.activeElement = this; }
}
globalThis.HTMLElement = HTMLElement;
const el = tag => Object.assign(new HTMLElement(), { tag, style: {}, children: [], textContent: "", attrs: {}, setAttribute(k, v) { this.attrs[k] = v; }, append(...c) { this.children.push(...c); }, appendChild(c) { this.children.push(c); },
  remove() { this.removed = true; }, querySelector(sel) { const k = sel.slice(1); const walk = n => n.className === k ? n : n.children.map(walk).find(Boolean); return this.children.map(walk).find(Boolean) || null; } });
const body = el("body");
const store = new Map(); let full = false;
globalThis.localStorage = { getItem: k => store.has(k) ? store.get(k) : null, removeItem: k => store.delete(k), setItem(k, v) { if (full) throw new DOMException("quota", "QuotaExceededError"); store.set(k, v); } };
globalThis.document = { createElement: el, body, getElementById: () => null };
globalThis.window = { I18N: { t: k => k }, addEventListener(n) { calls.push("add:" + n); }, removeEventListener(n) { calls.push("remove:" + n); } };
let quits = 0;       // the desktop app: who answers its close button and its Quit
window.__TAURI__ = { core: { invoke: async () => null }, event: { listen: async n => { if (n === "quit-requested") quits++; } }, window: { getCurrentWindow: () => ({ onCloseRequested() { quits++; } }) } };
globalThis.NOMI = { KEY: k => "mzlab." + k };
const file = new URL("nb-pendiente.js", web).href;
vm.runInThisContext(readFileSync(new URL(file), "utf8") + "\nglobalThis.NBP = NBP;", { filename: file, importModuleDynamically: vm.constants.USE_MAIN_CONTEXT_DEFAULT_LOADER });
const L = await import(new URL("nb-non-salvato.js", web).href), R = await import(new URL("dirty-registry.js", web).href);
L.config.delay = 20; calls.length = 0;       // drop the storage listener of NBP itself
const nb = t => JSON.stringify({ _t: t, ui: { files: [] } });
const tick = (ms = 60) => new Promise(r => setTimeout(r, ms));
const notice = () => body.children.filter(c => !c.removed).map(c => c.id);
const out = {};
const snap = async name => { await tick(); out[name] = { calls: calls.splice(0), dirty: R.dirtyIds(), notice: notice() }; };

full = true; NBP.keep(nb(100)); NBP.done(nb(100));                       // quota refuses the copy but the engine confirms at once
await tick(5); await snap("engine_confirms");
NBP.keep(nb(200));                                                       // both fail: the engine never answers ok
await snap("both_fail");
NBP.done(nb(100));                                                       // a late answer for an older write changes nothing
await snap("stale_answer");
let saved;
window.nbMerge = base => ({ ...base, ket: "current" });
window.saveBlob = (blob, name) => { saved = { blob, name }; };
const alert = body.children.find(c => c.id === "nb-lost");
const [retry, copy] = alert.children[2].children;
const opener = el("button");
opener.focus();
alert.listeners.get("focusin")({ relatedTarget: document.activeElement });
retry.focus();
copy.onclick();
out.copy = { name: saved.name, data: JSON.parse(await saved.blob.text()), dirty: R.dirtyIds() };
window.saveBlob = () => { throw new Error("blocked"); };
copy.onclick();
out.downloadError = body.children.find(c => c.id === "nb-lost").children[1].textContent;
let again = 0;
globalThis.window.nbSave = async () => { again++; NBP.keep(nb(300)); };    // «Try again» while the quota still refuses
body.children.find(c => c.id === "nb-lost").children[2].children[0].onclick();
await snap("retry_still_failing"); out.retry_still_failing.state = body.children.find(c => c.id === "nb-lost").children[1].textContent;
full = false;
body.children.find(c => c.id === "nb-lost").children[2].children[0].onclick();   // the quota is free: the pending copy is taken
await snap("retry_ok");
assert.equal(document.activeElement, opener, "a successful retry restores the previous focus");
out.again = again;
NBP.keep(nb(400));                                                       // one store only: the pending copy is there, the engine has not answered
await snap("copy_only");
full = true; NBP.keep(nb(500)); NBP.done(nb(500));                       // a write that lands later clears it
await snap("late_ok");
full = false; NBP.keep(nb(600)); NBP.refused(nb(600)); await tick(1100);     // the engine refused the write, the copy stays: silent
await snap("refused_copy_kept");
NBP.keep(nb(700)); NBP.refused(nb(700)); store.clear(); await tick(1100);     // WebKit on a full disk: the copy was taken without an error, then dropped
await snap("refused_copy_dropped");
out.quits = quits;
console.log(JSON.stringify(out));
process.exit(0);
