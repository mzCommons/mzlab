// @ts-check
// «Drawing check» card of Draw: sends the molfile of the canvas to the Rust check (`check` of the molkit .wasm, `check/1`; the app asks `feat/grafo`) and
// lists its remarks, each with a text row (role=status, level written out, not only a colour), a click that selects its atoms on the canvas and a «Why?»
// that opens the three parts (problem, why it matters, next step). It speaks of the drawing only; auto-run after each change is off by default.
import { featModule } from "./feat-manifesto.js";
import { molfileOf } from "./disegno-molfile.js";

const t = (/** @type {string} */ k, /** @type {Record<string, any>} */ p = {}) => I18N.t(k, p);
/** @type {any} */ let last = null;          // the last answer, with the Ketcher ids of its atoms
let auto = false, timer = 0, run = 0;

/** @type {Map<string, Promise<any>>} */ const modules = new Map();

/** the .wasm `key` of the manifest (molkit: the kit of Draw, loaded on the first check; parentcard: the parent card of the Flow; proofs: the hr module, for the BioTransformer exchange),
 * checked against its SHA-256 and the bridge version `version` (null: the SHA-256 alone, as the Flow opens the hr module) */
function load(/** @type {string} */ key, /** @type {string | null} */ version) {
  const seen = modules.get(key);
  if (seen) return seen;
  const loaded = (async () => {
    const mod = await featModule(new URL("./wasm-feat/", import.meta.url), key);
    if (version !== null && mod.version() !== version) throw new Error(key + " version");
    return mod;
  })();
  modules.set(key, loaded);
  loaded.catch(() => { modules.delete(key); });
  return loaded;
}

/** the molkit module */
export const loadWasm = () => load("molkit", "molkit/2");

/** Ketcher of the frame, once Draw has started it */
export async function ketcher() {
  await /** @type {any} */ (window).TPDraw.when();
  return /** @type {any} */ (document.querySelector("#kframe")).contentWindow.ketcher;
}

/** The answer of the native engine (`feat/grafo`) to a request of `kind`: a failure throws the engine's error text. */
async function rpc(/** @type {string} */ kind, /** @type {string} */ request) {
  const base = /Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/";
  const r = await fetch(base + "rpc", { method: "POST", body: JSON.stringify({ op: "feat/grafo", kind, request }) });
  const x = await r.text();
  if (r.status !== 200) throw x;
  return x;
}

/** `check/1` (or, with kind `draw`, the molfile of `draw/1`; with kind `cip`, `cip/1`; with kind `hilite`, `highlight/1`; with kind `parent`, `parent/1`; with kind `biot`, the BioTransformer input file or `imported/1` of
 * `mzlab-cli mol biot`) text of a request: the native engine in the app, the molkit .wasm on the site (the parentcard .wasm for the card, `tp_biot` of the hr .wasm for biot) */
export async function ask(/** @type {string} */ request, /** @type {"check" | "cip" | "hilite" | "parent" | "biot" | "draw" | "descriptors"} */ kind = "check") {
  if (/** @type {any} */ (window).MZLAB_DESKTOP) return rpc(kind, request);
  if (kind === "parent") return (await load("parentcard", "parentcard/1")).parent(request);
  if (kind === "biot") return (await load("proofs", null)).tp_biot(request);
  const mod = await loadWasm();
  if (kind === "descriptors") return mod.descriptors(request);
  return kind === "draw" ? mod.draw(request) : kind === "cip" ? mod.cip(request) : kind === "hilite" ? mod.hilite(request) : mod.check(request);
}

/** `open/1` of the bytes of a structure file: the text Ketcher reads and the changes made to it (`{fix: "charset", charset}`, `{fix: "replaced", count}` or `{fix: "empty", names: [..]}`), by the same engine function as `mzlab-cli mol open`.
 * @returns {Promise<{ text: string, changes: { fix: string, charset?: string, count?: number, names?: string[] }[] }>} */
export async function openFile(/** @type {Uint8Array} */ bytes) {
  if (/** @type {any} */ (window).MZLAB_DESKTOP) {
    let bin = "";
    for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    return JSON.parse(await rpc("open", JSON.stringify({ data: btoa(bin) })));
  }
  return JSON.parse((await loadWasm()).open_file(bytes));
}

/** the number of a file of the disk in the app (the shim's stub carries it in `type`, `application/x-mzlab-file;id=N`), else null @param {Blob} f */
const diskId = f => { const m = /;id=(\d+)$/.exec(f.type || ""); return m ? Number(m[1]) : null; };

/** `parentms2/1` of the reference MS2 of the parent card (`mzlab-cli mol parent-ms2`, one Rust function): the app reads a file of the disk by its number
 * (a stub of the system dialog, any size; a File the page holds goes as base64, as `open/1`), the site's engine worker reads the file in blocks (`parent_ms2`
 * of the engine .wasm, any size). A scan the file does not hold throws `err.parent.scan`; resolves null when the site's engine is not running.
 * @param {File} file @param {number} scan @param {string | undefined} sha the card's SHA-256 */
export async function parentMs2(file, scan, sha) {
  const W = /** @type {any} */ (window);
  if (W.MZLAB_DESKTOP) {
    const fid = diskId(file), rest = { file: file.name, scan, ...(sha ? { card_sha256: sha } : {}) };
    if (fid != null) return JSON.parse(await rpc("parentms2", JSON.stringify({ fid, ...rest })));
    const bytes = new Uint8Array(await file.arrayBuffer());
    let bin = "";
    for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    return JSON.parse(await rpc("parentms2", JSON.stringify({ data: btoa(bin), ...rest })));
  }
  if (!W.MZLAB_RUST || !W.MZLAB_RUST.rpc) return null;
  const r = await W.MZLAB_RUST.rpc({ op: "parentms2", blob: file, file: file.name, scan, sha });   // the engine worker's op (rust-worker.js)
  if (r.dead) return null;
  if (r.error) throw r.error;
  return JSON.parse(r.info);
}

/** `parentms2/1` of a reference MS2 recorded in a vendor file (`.raw`, `.wiff` + `.wiff.scan`, a `.D` folder: `mzlab-cli mol parent-ms2`, `parentms2_set` in Rust):
 * `set.members` its Files with their names relative to the dataset (`x.D/AcqData/MSScan.bin`), `set.file` the name the card keeps, `set.sample` the sample id
 * (undefined: the first). The app reads members of the disk by number (stubs of the system dialogs; Files the page holds go as base64), the site's engine worker reads them in blocks (`parent_ms2_native`, a `.raw` through the `thermo` module).
 * Resolves null when the site's engine is not running. @param {{ file: string, sample?: number, members: { name: string, blob: File }[] }} set @param {number} scan @param {string | undefined} sha */
export async function parentMs2Set(set, scan, sha) {
  const W = /** @type {any} */ (window);
  if (W.MZLAB_DESKTOP) {
    const members = [];
    for (const m of set.members) {
      const fid = diskId(m.blob);
      if (fid != null) { members.push({ name: m.name, fid }); continue; }
      const bytes = new Uint8Array(await m.blob.arrayBuffer());
      let bin = "";
      for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
      members.push({ name: m.name, data: btoa(bin) });
    }
    return JSON.parse(await rpc("parentms2", JSON.stringify({ members, file: set.file, scan, ...(set.sample != null ? { sample: set.sample } : {}), ...(sha ? { card_sha256: sha } : {}) })));
  }
  if (!W.MZLAB_RUST || !W.MZLAB_RUST.rpc) return null;
  const r = await W.MZLAB_RUST.rpc({ op: "parentms2", members: set.members, file: set.file, sample: set.sample, scan, sha });
  if (r.dead) return null;
  if (r.error) throw r.error;
  return JSON.parse(r.info);
}

/** Whether a file of this many bytes is read: `{limit}`, else the engine refuses (`error.open.tooBig`, with the size and the limit). Asked before the file is read, so a huge drop costs nothing.
 * @returns {Promise<{ limit: number }>} */
export async function openSize(/** @type {number} */ size) {
  if (/** @type {any} */ (window).MZLAB_DESKTOP) return JSON.parse(await rpc("open", JSON.stringify({ size })));
  return JSON.parse((await loadWasm()).open_size(size));
}

/** the message of an engine error (`{error_key, params}` text) or of anything else */
export function message(/** @type {any} */ e) {
  try { const j = JSON.parse(String(e)); if (j.error_key) return t(j.error_key, j.params || {}); } catch (_) { /* not JSON */ }
  return e && e.message ? e.message : String(e);
}

/** the parameters of the texts of a remark */
function params(/** @type {any} */ w) {
  const sign = (/** @type {number} */ q) => q > 0 ? "+" + q : q < 0 ? "−" + -q : "0";
  return { el: w.el || "", valence: w.valence, allowed: (w.allowed || []).join("/"), q: sign(w.q || 0), fix: sign(w.fix || 0), iso: w.iso, n: w.n };
}

/** selects the atoms and bonds of a remark on the canvas */
async function select(/** @type {any} */ w) {
  const K = await ketcher(), ids = last ? last.ids : [], atoms = w.atoms.map((/** @type {number} */ i) => ids[i]).filter((/** @type {any} */ x) => x !== undefined);
  const pairs = w.bonds.map((/** @type {number[]} */ p) => [ids[p[0]], ids[p[1]]]), bonds = /** @type {number[]} */ ([]);
  K.editor.struct().bonds.forEach((/** @type {any} */ b, /** @type {number} */ id) => { if (pairs.some((/** @type {number[]} */ p) => (b.begin === p[0] && b.end === p[1]) || (b.begin === p[1] && b.end === p[0]))) bonds.push(id); });
  K.editor.selection(atoms.length || bonds.length ? { atoms, bonds } : null);
}

/** «label: text» as nodes, the label in bold (text only, no HTML) */
function labelled(/** @type {string} */ label, /** @type {string} */ text) {
  const f = document.createDocumentFragment(), b = document.createElement("b");
  b.textContent = label + ":";
  f.append(b, " " + text);
  return f;
}

/** @param {any} w */
export function warningText(w) { return t(`draw.check.${w.code}.what`, params(w)); }

/** one remark: the row (select) and «Why?» with its three parts */
function row(/** @type {any} */ w, /** @type {number} */ k) {
  const li = document.createElement("li"), p = params(w);
  li.className = "chk-" + w.level; li.dataset.code = w.code;
  const atomsText = w.atoms.length ? " (" + t("draw.check.atoms", { list: w.atoms.map((/** @type {number} */ i) => (last.els[i] || "") + (i + 1)).join(", ") }) + ")" : "";
  const sel = document.createElement("button");
  sel.type = "button"; sel.className = "chk-sel"; sel.title = t("draw.check.show.title");
  sel.append(labelled(t(`draw.check.level.${w.level}`), t(`draw.check.${w.code}.what`, p) + atomsText));
  sel.onclick = () => { select(w).catch(() => { /* the canvas went away */ }); };
  const why = document.createElement("button");
  why.type = "button"; why.className = "sm chk-why"; why.textContent = t("draw.check.why"); why.title = t("draw.check.why.title");
  why.setAttribute("aria-expanded", "false"); why.setAttribute("aria-controls", "chk-x" + k);
  const box = document.createElement("div");
  box.id = "chk-x" + k; box.className = "sm chk-x"; box.hidden = true;
  for (const part of ["what", "why", "next"]) {
    const d = document.createElement("div");
    d.append(labelled(t("draw.check.part." + part), t(`draw.check.${w.code}.${part}`, p)));
    box.append(d);
  }
  why.onclick = () => { box.hidden = !box.hidden; why.setAttribute("aria-expanded", String(!box.hidden)); };
  li.append(sel, " ", why, box);
  return li;
}

/** runs the check on the whole canvas and fills the card */
export async function checkNow() {
  const status = /** @type {HTMLElement} */ (document.querySelector("#chk-status")), list = /** @type {HTMLElement} */ (document.querySelector("#chk-list"));
  const me = ++run;
  status.textContent = t("draw.check.busy");
  try {
    const K = await ketcher(), st = K.editor.struct(), ids = [...st.atoms.keys()];
    if (me !== run) return null;
    list.textContent = "";
    if (!ids.length) { last = null; status.textContent = t("draw.check.empty"); return null; }
    const mf = molfileOf(st, ids, undefined, () => true);
    const r = JSON.parse(await ask(JSON.stringify({ molfile: mf })));
    if (me !== run) return null;
    last = { ids, els: ids.map(i => st.atoms.get(i).label), r };
    r.warnings.forEach((/** @type {any} */ w, /** @type {number} */ k) => list.appendChild(row(w, k)));
    status.textContent = r.warnings.length ? t("draw.check.found", { n: r.warnings.length }) : t("draw.check.ok");
    // The summary above the tabs shows the same outcome, but only if the canvas did not change while the check ran.
    const now = K.editor.struct();
    if (molfileOf(now, [...now.atoms.keys()], undefined, () => true) === mf) document.dispatchEvent(new CustomEvent("mzlab-check-done", { detail: { n: r.warnings.length } }));
    return r;
  } catch (e) {
    if (me === run) { list.textContent = ""; status.textContent = t("draw.check.fail", { message: message(e) }); }
    return null;
  }
}

/** the card, after the properties card; the auto-run listens to the editor once it is on */
export function mountCheck() {
  if (document.querySelector("#chk-card")) return;
  const card = document.createElement("div");
  card.className = "card"; card.id = "chk-card";
  card.innerHTML = '<h2 data-i18n="draw.check.heading"></h2><p class="rq-d" data-i18n="draw.check.intro"></p>'
    + '<div class="bar"><button type="button" id="chk-run" data-i18n="draw.check.run" data-i18n-title="draw.check.run.title"></button></div>'
    + '<div style="margin:3px 0"><label><input type="checkbox" autocomplete="off" id="chk-auto"> <span data-i18n="draw.check.auto"></span></label></div>'
    + '<div id="chk-status" class="sm" role="status"></div><ul id="chk-list" class="sm"></ul>';
  card.querySelectorAll("[data-i18n]").forEach(e => { e.textContent = t(/** @type {string} */ (e.getAttribute("data-i18n"))); });
  card.querySelectorAll("[data-i18n-title]").forEach(e => { e.setAttribute("title", t(/** @type {string} */ (e.getAttribute("data-i18n-title")))); });
  const css = document.createElement("style");
  css.textContent = "#chk-list{list-style:none;padding:0;margin:4px 0 0}#chk-list li{margin:4px 0;padding-left:6px;border-left:3px solid var(--muted)}#chk-list li.chk-warn{border-left-color:var(--bad)}"
    + "#chk-list button{min-height:24px;min-width:24px}.chk-sel{text-align:left;background:none;border:0;padding:2px 0;color:var(--ink);cursor:pointer;font:inherit}.chk-x{margin:2px 0 4px}";
  card.appendChild(css);
  const after = document.querySelector("#anal-card");
  if (!after || !after.parentNode) return;
  after.parentNode.insertBefore(card, after.nextSibling);
  /** @type {HTMLElement} */ (card.querySelector("#chk-run")).onclick = () => { checkNow(); };
  let listening = false;
  /** @type {HTMLInputElement} */ (card.querySelector("#chk-auto")).onchange = async (e) => {
    auto = /** @type {HTMLInputElement} */ (e.target).checked;
    if (!auto) return;
    checkNow();
    if (listening) return;
    listening = true;
    (await ketcher()).editor.subscribe("change", () => { if (!auto) return; clearTimeout(timer); timer = window.setTimeout(checkNow, 700); });
  };
  const menu = /** @type {any} */ (window).TPDraw && /** @type {any} */ (window).TPDraw.menu;
  if (menu) menu.add({ id: "check-why", order: 70, rows: whyRows });
}

/** «Why?» rows of the canvas menu: the remarks of the last check on the atom or bond under the pointer, or on the selection */
async function whyRows(/** @type {any} */ c) {
  if (!last || !last.r.warnings.length) return [];
  const K = c.K, st = K.editor.struct(), on = new Set(c.atoms);
  if (c.whole && c.ev) {
    const hit = K.editor.findItem(c.ev, ["atoms", "bonds"]), b = hit && hit.map === "bonds" ? st.bonds.get(hit.id) : null;
    if (b) on.add(b.begin).add(b.end); else if (hit) on.add(hit.id);
  }
  /** @type {{text: string, title: string, run: () => void}[]} */ const rows = [];
  last.r.warnings.forEach((/** @type {any} */ w, /** @type {number} */ k) => {
    const ids = [...w.atoms, ...w.bonds.flat()].map((/** @type {number} */ i) => last.ids[i]);
    if (!ids.some((/** @type {number} */ id) => on.has(id))) return;
    rows.push({ text: t("draw.check.ctx", { what: t(`draw.check.${w.code}.what`, params(w)) }), title: t("draw.check.why.title"), run: () => openWhy(k) });
  });
  return rows;
}

/** opens the three parts of remark k in the card and moves the focus to its «Why?» */
function openWhy(/** @type {number} */ k) {
  const box = document.getElementById("chk-x" + k), why = document.querySelector(`[aria-controls="chk-x${k}"]`);
  if (!box || !(why instanceof HTMLElement)) return;
  document.dispatchEvent(new CustomEvent("mzlab-card-open", { detail: document.getElementById("chk-card") }));
  box.hidden = false; why.setAttribute("aria-expanded", "true");
  why.scrollIntoView({ block: "nearest" }); why.focus();
}
