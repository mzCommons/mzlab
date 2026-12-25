// @ts-check
// @ts-strict
// TPMINE-PRIVATE  Web Worker of mzFinder: it answers the two stateless functions the page calls (`window.TPCALL`, js/19_tpmine_base.js): identity_graph and
// origin_evidence. On the site they are the `finder_edge` exports of the .wasm of crates/mzlab-feat-wasm (wasm-feat/manifest.json, checked against its SHA-256); in the desktop app
// (init.desktop) they are the native routes `finder/*` (crates/mzlab-desktop/src/feat_finder.rs). A site without wasm-feat/ answers with an error.
/** @type {any} */ let init = null;               // the init message: {desktop, base}
/** @type {Promise<any> | null} */ let edge = null;   // the .wasm, loaded at the first call
const FNS = new Set(["identity_graph", "origin_evidence"]);
const APP_ORIGIN = /Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/";
/** @param {string} p */
const featUrl = p => init.base + "wasm-feat/" + p;

/** @param {ArrayBuffer} b */
const sha = async b => [...new Uint8Array(await crypto.subtle.digest("SHA-256", b))].map(x => x.toString(16).padStart(2, "0")).join("");
/** the .wasm of the manifest, checked against its SHA-256 */
async function load() {
  const man = await fetch(featUrl("manifest.json")).then(r => (r.ok ? r.json() : null)).catch(() => null), m = man && man.finder_edge;
  if (!m) throw new Error("mzFinder engine not built: this copy of the site has no wasm-feat/");
  const bytes = await (await fetch(featUrl(m.wasm))).arrayBuffer();
  if (m.sha256 && await sha(bytes) !== m.sha256) throw new Error("the engine of Tabui does not match its manifest: reload the page");
  const mod = await import(featUrl(m.js));
  await mod.default({ module_or_path: bytes });
  return mod;
}
/** the native route of the app; an engine error is `{error_key, params}` (the detail of `error.finder` is the English text of the engine) @param {string} fn @param {string} payload */
async function native(fn, payload) {
  const r = await fetch(APP_ORIGIN + "rpc", { method: "POST", body: JSON.stringify({ op: "finder/" + fn, payload }) }), t = await r.text();
  if (r.status === 200) return t;
  let j = null;
  try { j = JSON.parse(t); } catch (_) { /* not an engine error */ }
  throw new Error(j && (j.params && j.params.detail || j.error_key) || t);
}
/** one call of the page @param {string} fn @param {string} payload */
async function call(fn, payload) {
  if (!FNS.has(fn)) throw new Error("mzFinder engine: no such call: " + fn);
  if (init.desktop) return native(fn, payload);
  if (!edge) { edge = load(); edge.catch(() => { edge = null; }); }
  return (await edge)["finder_" + fn](payload);
}

onmessage = async ev => {
  const m = ev.data;
  try {
    if (m.type === "init") {
      init = m;
      postMessage({ type: "ready" });
    } else if (m.type === "call") {
      postMessage({ id: m.id, result: await call(m.fn, (m.args || [])[0]) });
    }
  } catch (e) {
    const err = /** @type {any} */ (e);
    postMessage({ id: m.id, error: String(err && err.message || err).split("\n").filter(Boolean).slice(-3).join(" | ") });
  }
};
