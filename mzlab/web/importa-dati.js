// @ts-strict
// Brings back a copy of the user's work, the mzlab-dati-<date>.zip of esporta-dati.js: opened like any other .zip (zip-open.js sends it here), read by Rust (CRC checked, unsafe names
// refused). A dialog says what it holds and what it replaces; only after the confirmation the present work is downloaded as a copy of its own and the archive is written: settings
// (localStorage) and records (IndexedDB) all or none, then the saved libraries. The page then reloads. Nothing leaves the computer. Site only: the app keeps its work in its own folder.
import { lab } from "./qqq-db.js";
import { SECRET, RUNTIME, DEV, OURS, IDB_STORES, KV_KEEP, notebookOf, run as makeCopy, work } from "./esporta-dati.js";

/** @type {any} */
const W = window;
/** @param {string} k @param {Record<string, any>} [p] @returns {string} */
const T = (k, p) => W.I18N.t(k, p);
const dec = new TextDecoder();
const PENDING = "mzlab.nbpending";

/** @typedef {{ key: any, value: any }} Row */
/** @typedef {{ ls: [string, string][], changed: string[], idb: { store: string, rows: Row[] }[], libs: { path: string, bytes: Uint8Array }[], missing: string[], notebook: Record<string, any> | null }} Plan */

/** The entries of the packed buffer of the worker (u16 name length, u32 data length, name, data). @param {Uint8Array} packed */
function unpack(packed) {
  const dv = new DataView(packed.buffer, packed.byteOffset, packed.byteLength), m = new Map();
  for (let p = 0; p < packed.length;) {
    const nl = dv.getUint16(p, true), dl = dv.getUint32(p + 2, true); p += 6;
    const name = dec.decode(packed.subarray(p, p + nl)); p += nl;
    m.set(name, packed.subarray(p, p + dl)); p += dl;
  }
  return m;
}
/** JSON with the binary values of the export ({ $base64 }) restored. @param {Uint8Array} b */
const parse = b => JSON.parse(dec.decode(b), (_k, x) => x && typeof x === "object" && typeof x.$base64 === "string" ? Uint8Array.from(atob(x.$base64), c => c.charCodeAt(0)) : x);
const allowed = (/** @type {string} */ k) => OURS.test(k) && !SECRET.test(k) && !RUNTIME.test(k) && !DEV.test(k);
/** a record the store can take: the user's own ones, whole @param {string} store @param {any} r */
const sound = (store, r) => !!r && typeof r === "object" && (store === "kv" ? KV_KEEP.includes(r.key) && !!notebookOf(r.value) : !!r.value && typeof r.value === "object" && typeof r.value.id === "string");

/** What the file would restore; null when it is not a file of the export. `missing`: what its manifest lists and it does not hold, or could not be read when it was made. @param {Map<string, Uint8Array>} e @returns {Plan | null} */
export function plan(e) {
  const man = e.get("manifesto.json"); let doc;
  try { doc = man && JSON.parse(dec.decode(man)); if (doc?.format !== "mzlab-dati/1") return null; } catch (_) { return null; }
  /** @type {Plan} */ const out = { ls: [], changed: [], idb: [], libs: [], missing: [], notebook: null };
  for (const f of Array.isArray(doc.files) ? doc.files : []) if (e.get(f?.name)?.length !== f?.bytes) { out.missing.push(String(f?.name)); e.delete(f?.name); }
  for (const x of Array.isArray(doc.excluded) ? doc.excluded : []) if (x?.reason === "unreadable" || x?.reason === "blocked") out.missing.push(String(x.item));
  const ls = e.get("localStorage.json");
  if (ls) try {
    for (const [k, v] of Object.entries(JSON.parse(dec.decode(ls)))) {
      if (typeof v !== "string" || !allowed(k)) continue;
      out.ls.push([k, v]);
      let now = null; try { now = localStorage.getItem(k); } catch (_) { /* blocked: nothing to compare */ }
      if (now !== null && now !== v) out.changed.push(k);
    }
  } catch (_) { out.missing.push("localStorage.json"); }
  for (const store of IDB_STORES) {
    const name = `indexeddb/${store}.json`, b = e.get(name); if (!b) continue;
    let all = null; try { all = parse(b); } catch (_) { /* told below */ }
    // the exports of October 2026 hold every record of `kv`: the ones of the database itself are left out without a word
    const own = Array.isArray(all) ? all.filter(r => store !== "kv" || KV_KEEP.includes(r?.key)) : [], rows = own.filter(r => sound(store, r));
    if (!Array.isArray(all) || rows.length < own.length) out.missing.push(name);
    if (rows.length) out.idb.push({ store, rows });
    if (store === "kv" && rows.length) out.notebook = notebookOf(rows[0].value);
  }
  for (const [n, bytes] of e) if (n.startsWith("opfs/librerie/") && n.length > 14) out.libs.push({ path: n.slice(5), bytes });
  return out;
}

/** Writes the records, all stores in one transaction: a full disk or a closed page leaves every one as it was. @param {Plan["idb"]} idb */
async function writeRecords(idb) {
  if (!idb.length) return;
  const db = await lab()(), use = idb.filter(d => db.objectStoreNames.contains(d.store));
  try {
    await new Promise((res, rej) => {
      const tx = db.transaction(use.map(d => d.store), "readwrite");
      tx.oncomplete = () => res(null); tx.onerror = tx.onabort = () => rej(tx.error || new Error("aborted"));
      for (const { store, rows } of use) { const os = tx.objectStore(store); for (const r of rows) { if (os.keyPath !== null) os.put(r.value); else os.put(r.value, r.key); } }
    });
  } finally { db.close(); }
}

/** Writes the plan. Settings and records go in whole or not at all (then it throws); returns the library files that could not be written. @param {Plan} pl */
export async function apply(pl) {
  // from here the page may not save: its own notebook would land over the restored one (explore.js nbSave)
  W.QQ_RESETTING = true;
  /** @type {[string, string | null][]} */ const before = [];
  try {
    await Promise.race([Promise.allSettled([typeof nbQueue === "undefined" ? null : nbQueue, typeof nbFlight === "undefined" ? null : nbFlight]), new Promise(r => setTimeout(r, 5000))]);
    // A browser can allow removal but reject every write, including rollback.
    // Keep the pending notebook intact until all settings have been accepted.
    for (const [k, v] of pl.ls) {
      const old = localStorage.getItem(k);
      localStorage.setItem(k, v);
      before.push([k, old]);
    }
    if (pl.notebook) {
      const pending = localStorage.getItem(PENDING);
      if (pending !== null) {
        localStorage.removeItem(PENDING);      // an older session must not replace the restored notebook on reload
        before.push([PENDING, pending]);
      }
    }
    await writeRecords(pl.idb);
  } catch (e) {
    for (const [k, v] of before.reverse()) try { if (v === null) localStorage.removeItem(k); else localStorage.setItem(k, v); } catch (_) { /* it held this value a moment ago */ }
    W.QQ_RESETTING = false;
    throw e;
  }
  if (typeof BroadcastChannel === "function") { const c = new BroadcastChannel("mzlab-notebook"); c.postMessage(1); c.close(); }      // the other tabs read the notebook again (nb-tabs.js)
  if (!pl.libs.length) return [];
  try { return /** @type {string[]} */ ((await work({ op: "opfs", files: pl.libs })).failed); } catch (_) { return pl.libs.map(f => f.path); }
}

/** An element with its text or children. @param {string} tag @param {...(string | Node)} kids */
const el = (tag, ...kids) => { const e = document.createElement(tag); e.append(...kids); return e; };
/** a closed list of names @param {string} title @param {string[]} l */
const names = (title, l) => el("details", el("summary", title), el("ul", ...l.map(k => el("li", el("code", k)))));

/** The lines of the preview. @param {Plan} pl */
function preview(pl) {
  const n = (/** @type {string} */ s) => pl.idb.find(d => d.store === s)?.rows.length || 0, ul = el("ul");
  if (pl.missing.length) { const li = el("li", names(T("import.missing", { n: pl.missing.length }), pl.missing)); li.id = "uip-import-missing"; ul.append(li); }
  if (pl.notebook) ul.append(el("li", T("import.notebook")));
  if (n("user_lists")) ul.append(el("li", T("import.lists", { n: n("user_lists") })));
  if (n("molecules")) ul.append(el("li", T("import.molecules", { n: n("molecules") })));
  if (pl.ls.length) ul.append(el("li", T("import.ls", { n: pl.ls.length, m: pl.changed.length }), ...(pl.changed.length ? [names(T("import.keys"), pl.changed)] : [])));
  if (pl.libs.length) ul.append(el("li", T("import.lib", { n: pl.libs.length })));
  return ul;
}

/** Reads the archive, shows what it holds and restores it after the confirmation. Resolves when the dialog closes. @param {File} file */
export async function open(file) {
  document.getElementById("impdlg")?.remove();
  const d = document.createElement("dialog"); d.id = "impdlg"; d.setAttribute("aria-labelledby", "impdlg-t"); d.dataset.keep = "1"; d.style.maxWidth = "520px";
  d.innerHTML = `<h3 id="impdlg-t"></h3><div id="uip-import-box"></div><p id="uip-import-st" role="status"></p>`
    + `<div class="row"><button type="button" class="sec" id="uip-import-no"></button><button type="button" class="go" id="uip-import-go" hidden></button></div>`;
  document.body.append(d);
  const at = (/** @type {string} */ id) => /** @type {HTMLElement} */ (d.querySelector(id)), st = at("#uip-import-st"), box = at("#uip-import-box");
  const go = /** @type {HTMLButtonElement} */ (at("#uip-import-go")), no = /** @type {HTMLButtonElement} */ (at("#uip-import-no"));
  at("#impdlg-t").textContent = T("import.preview"); go.textContent = T("import.go"); no.textContent = T("import.cancel"); st.textContent = T("import.busy");
  let busy = false;
  const closed = new Promise(res => d.addEventListener("close", () => { d.remove(); res(null); }));
  d.addEventListener("cancel", e => { if (busy) e.preventDefault(); });
  no.addEventListener("click", () => d.close());
  d.showModal();
  let pl = /** @type {Plan | null} */ (null);
  try { const buf = await file.arrayBuffer(); pl = plan(unpack(new Uint8Array((await work({ op: "unzip", zip: buf }, [buf])).packed))); } catch (_) { /* damaged: told below */ }
  if (!pl) { st.textContent = T("import.bad"); return closed; }
  const what = pl;
  if (!pl.ls.length && !pl.idb.length && !pl.libs.length) { st.textContent = T("import.nothing"); box.replaceChildren(preview(pl)); return closed; }
  st.textContent = ""; box.replaceChildren(preview(pl), el("p", T("import.first"))); go.hidden = false; go.focus();
  go.addEventListener("click", async () => {
    busy = go.disabled = no.disabled = true; st.textContent = T("import.busy");
    try {
      if (typeof nbSave === "function") await Promise.race([Promise.resolve(nbSave(true)), new Promise(r => setTimeout(r, 3000))]);      // the last change goes into the copy too
      const kept = await makeCopy({ libs: false, label: "before-" });
      if (kept.unread.length) throw new Error("the present work could not be read: " + kept.unread.join(", "));
      const failed = await apply(what);
      box.textContent = ""; st.textContent = failed.length ? T("import.partial", { n: failed.length, names: failed.map(p => p.split("/").pop()).join(", ") }) : T("import.done");
      if (!failed.length) { setTimeout(() => location.reload(), 1500); return; }
      no.hidden = true; go.disabled = false; go.textContent = T("import.reload"); go.focus();      // a loss is read before the page goes
      go.addEventListener("click", e => { e.stopImmediatePropagation(); location.reload(); }, { capture: true });
    } catch (_) { st.textContent = T("import.err"); busy = go.disabled = no.disabled = false; }
  });
  return closed;
}
