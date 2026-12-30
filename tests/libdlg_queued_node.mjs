// Regression test for #7176: when a first library download finishes while a second library is queued,
// libdlg must stay open until the queued download finishes, and still re-run window.LIB.pending once idle.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const web = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../mzlab/web");
const src = fs.readFileSync(path.join(web, "libreria-corpo.js"), "utf8");

function makeHarness(results) {
  let closed = 0, closedWhileBusy = false, againCalls = 0, runIdx = 0;
  const resolvers = [];
  const listEl = { innerHTML: "", _html: "", _first: null, querySelectorAll: () => [], firstElementChild: null };
  const btn = () => ({ dataset: {}, disabled: false, textContent: "", onclick: null });
  const stubEl = () => ({ hidden: false, innerHTML: "", textContent: "", dataset: {}, value: "", style: {}, querySelector: () => stubEl(), querySelectorAll: () => [], addEventListener() {}, appendChild() {}, replaceChildren() {}, setAttribute() {} });
  const dialog = {
    open: true,
    dataset: {},
    close() { closed++; if (resolvers.some(r => !r.done)) closedWhileBusy = true; dialog.open = false; },
    showModal() { dialog.open = true; },
    querySelector(sel) {
      if (sel === "#lib-avail-list") return listEl;
      if (sel === "#lib-avail-st" || sel === "#lib-avail-cancel") return stubEl();
      return stubEl();
    },
    querySelectorAll: () => [],
    addEventListener() {},
  };
  const cat = { libraries: [{ id: "lib1", name: "Lib 1", size: 1, spectra: 1 }, { id: "lib2", name: "Lib 2", size: 1, spectra: 1 }], external: [] };
  const ctx = {
    console, Promise, Map, Set, Array, Object, Number, String, Boolean, Math, Date, JSON, RegExp, Error, URL, Blob,
    setTimeout, clearTimeout,
    I18N: { t: k => k, num: String, err: m => new Error(m.key) },
    document: { getElementById: id => (id === "libdlg" ? dialog : null), createElement: () => stubEl(), addEventListener() {} },
    localStorage: { getItem: () => null, setItem() {}, removeItem() {} },
    navigator: { userAgent: "", storage: { getDirectory: () => Promise.reject(new Error("no opfs")) } },
    LIB: { pending: () => { againCalls++; } },
    addEventListener() {}, dispatchEvent() {},
    toast() {},
  };
  ctx.window = ctx;
  ctx.globalThis = ctx;
  const loader = src
    .replace('const A = (await import("./avanzamento.js")).avanza(', 'const A = ({ item() {}, set() {}, fail() {}, ok() {}, end() {} }) || (')
    .replace('import("./libreria-pick.js")', 'Promise.reject(0)')
    .replace('import("./libreria-zip.js")', 'Promise.reject(0)');
  // Extract the exact close/queue lines inside downloadTicked with a real Worker mock via LIBCORE
  assert.ok(src.includes("if (pending.size)"), "expected pending queue block in libreria-corpo.js");
  // Wait: run the actual source by injecting a small async harness calling the exact downloadTicked body.
  const fnStart = src.indexOf("  async function downloadTicked(");
  const fnEnd = src.indexOf("  /** Imports library files.", fnStart);
  assert.ok(fnStart > 0 && fnEnd > fnStart, "could not locate downloadTicked");
  const rawFn = src.slice(fnStart, fnEnd);
  const stateStart = src.indexOf("let /** @type {any} */ avail = null");
  const stateLine = src.slice(stateStart, src.indexOf("\n", stateStart));
  const script = `
    ${stateLine}
    const active = new Set(), pending = new Set();
    avail = { cat: ${JSON.stringify(cat)}, avail: [], cfg: {} };
    const T = () => null, nativeJson = async () => { throw new Error("unused"); };
    const call = async (cmd, args) => {
      if (cmd === "catalog") return { cat: avail.cat, avail: [], cfg: {} };
      if (cmd === "list") return { list: [] };
      if (cmd === "download") {
        const k = runIdx++;
        return await new Promise(resolve => { resolvers.push({ ids: args.ids, done: false, finish: () => { resolvers[k].done = true; resolve(results[k]); } }); });
      }
      return {};
    };
    const prendi = async () => ({ turn: job => job() });
    const refresh = async () => {};
    const renderAvail = () => {};
    const indexOne = async () => {};
    const errText = (k) => k;
    const mb = n => String(n);
    const A = { item() {}, set() {}, fail() {}, ok() {}, end() {} };
    const avanzaMod = { avanza: () => A };
    ${rawFn.replace('(await import("./avanzamento.js")).avanza(st, { title: I18N.t(auto ? "lib.auto.job" : "lib.avail.job"), n: all.length, cancel: false })', 'avanzaMod.avanza()')}
    globalThis.__run = { downloadTicked, pending, active, isBusy: () => busy, finishNext: () => { const r = resolvers.find(x => !x.done); if (r) r.finish(); }, count: () => resolvers.length, state: () => ({ closed, closedWhileBusy, againCalls, open: dialog.open, busy, pending: [...pending], active: [...active] }) };
  `;
  ctx.runIdx = runIdx;
  ctx.resolvers = resolvers;
  ctx.results = results;
  ctx.dialog = dialog;
  ctx.getStats = () => ({ closed, closedWhileBusy, againCalls });
  const wrapped = script
    .replace("let runIdx", "let _unused")
    .replace("resolvers.push", "globalThis.resolvers.push")
    .replace("resolvers[k]", "globalThis.resolvers[k]")
    .replace("resolvers.find", "globalThis.resolvers.find")
    .replace("resolvers.length", "globalThis.resolvers.length")
    .replace("results[k]", "globalThis.results[k]")
    .replace("({ closed, closedWhileBusy, againCalls,", "({ ...globalThis.getStats(),");
  vm.runInNewContext(wrapped, ctx, { filename: "libreria-corpo-test.js" });
  return ctx.__run;
}

const tick = async (n = 8) => { for (let i = 0; i < n; i++) await new Promise(r => setImmediate(r)); };

// Case 1: lib1 succeeds while lib2 is queued; lib2 then fails -> dialog stays open during lib2, then closes & runs pending once.
{
  const h = makeHarness([{ done: ["lib1"], failed: [] }, { done: [], failed: [{ id: "lib2", key: "err.net", params: {} }] }]);
  const p1 = h.downloadTicked(["lib1"]);
  await tick();
  assert.equal(h.state().busy, true);
  h.downloadTicked(["lib2"]);
  assert.deepEqual([...h.state().pending], ["lib2"]);
  h.finishNext(); // finish lib1
  await p1;
  await tick();
  assert.equal(h.state().open, true, "libdlg must remain open while lib2 is downloading");
  assert.equal(h.state().closedWhileBusy, false, "libdlg must not close while lib2 is active");
  assert.equal(h.state().againCalls, 0, "pending search must wait until queued download finishes");
  h.finishNext(); // finish lib2 (failed)
  await tick();
  assert.equal(h.state().open, false, "libdlg should close once no download is active");
  assert.equal(h.state().againCalls, 1, "pending search should still run because lib1 succeeded");
}

// Case 2: lib1 fails, lib2 is queued and fails -> dialog stays open and pending search never runs.
{
  const h = makeHarness([{ done: [], failed: [{ id: "lib1", key: "err.net", params: {} }] }, { done: [], failed: [{ id: "lib2", key: "err.net", params: {} }] }]);
  const p1 = h.downloadTicked(["lib1"]);
  await tick();
  h.downloadTicked(["lib2"]);
  h.finishNext();
  await p1;
  await tick();
  h.finishNext();
  await tick();
  assert.equal(h.state().open, true);
  assert.equal(h.state().againCalls, 0);
}
console.log("ok");
