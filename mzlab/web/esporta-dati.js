// @ts-strict
// The copy of the user's work: the notice at the old address (tools/moved_stub) makes one, importa-dati.js makes one before it replaces anything. It gathers what the user made in THIS browser (settings and views in localStorage, notebook, lists
// and molecules in IndexedDB, saved libraries in OPFS), adds manifesto.json (what is in, what is left out and why) and downloads one mzlab-dati-<date>.zip.
// The ZIP is written by Rust (esporta-dati-worker.js); nothing leaves the computer. Format and inventory: docs/agenti/export-data.md.

import { lab, openOldDatabase, DB_NAME, DB_OLD } from "./qqq-db.js";

/** @type {any} */
const W = window;
const FORMAT = "mzlab-dati/1";
const enc = new TextEncoder();

// localStorage keys the export never takes, with the reason written in the manifest
export const SECRET = /token|key|secret|passw/i;
export const RUNTIME = /^(mzlab|qqq)\.(run|launches|nbpending|migrated|memProbe|memBudget(\.log)?|memLevel|kprefetch|session(\.row)?)$/;
export const DEV = /^(mzlab|qqq)\.(admin|dev\..*)$/;
export const OURS = /^(mzlab|qqq)[.-]/;
// IndexedDB stores worth keeping; the others are rebuilt (manifest of OPFS) or are file copies
export const IDB_STORES = ["kv", "user_lists", "molecules"];
// ... and of the store `kv` only the user's own record: the others are the state of the database itself (schema, migration) or a folder handle, which JSON cannot hold
export const KV_KEEP = ["notebook"];
/** A saved notebook as an object, null when it is not one. @param {unknown} text @returns {Record<string, any> | null} */
export function notebookOf(text) {
  try { const j = typeof text === "string" ? JSON.parse(text) : null; return j && typeof j === "object" && !Array.isArray(j) && !j.error ? j : null; } catch (_) { return null; }
}

/** @typedef {{ name: string, bytes: Uint8Array, what: string }} Entry */
/** @typedef {{ item: string, reason: string }} Left */

/** JSON that survives binary values (typed arrays become base64) and drops what cannot be written (blobs, functions). @param {unknown} v */
function jsonSafe(v) {
  return JSON.stringify(v, (_k, x) => {
    if (x instanceof ArrayBuffer) x = new Uint8Array(x);
    if (ArrayBuffer.isView(x)) {
      const u = new Uint8Array(x.buffer, x.byteOffset, x.byteLength); let s = "";
      for (let i = 0; i < u.length; i += 0x8000) s += String.fromCharCode(...u.subarray(i, i + 0x8000));
      return { $base64: btoa(s) };
    }
    if (typeof Blob !== "undefined" && x instanceof Blob) return { $omitted: "blob" };
    return x;
  }, 1);
}
const text = (/** @type {string} */ s) => enc.encode(s);

/** localStorage: every mzlab/qqq key except the secrets, the run state and the developer flags (a legacy qqq.* key only when no mzlab.* one replaces it). */
function localKeys() {
  /** @type {Record<string, string>} */ const kept = {};
  /** @type {Left[]} */ const left = [];
  /** @type {string[]} */ const names = [];
  try { for (let i = 0; i < localStorage.length; i++) { const k = localStorage.key(i); if (k && OURS.test(k)) names.push(k); } } catch (_) { return { kept, left: [{ item: "localStorage", reason: "blocked" }] }; }
  const have = new Set(names);
  for (const k of names.sort()) {
    if (SECRET.test(k)) { left.push({ item: k, reason: "secret" }); continue; }
    if (RUNTIME.test(k)) { left.push({ item: k, reason: "run state" }); continue; }
    if (DEV.test(k)) { left.push({ item: k, reason: "developer flag" }); continue; }
    if (k.startsWith("qqq") && have.has("mzlab" + k.slice(3))) { left.push({ item: k, reason: "legacy copy" }); continue; }
    try { const v = localStorage.getItem(k); if (v !== null) kept[k] = v; } catch (_) { left.push({ item: k, reason: "unreadable" }); }
  }
  return { kept, left };
}

/** @param {IDBDatabase} db @param {string} store */
const allOf = (db, store) => new Promise(res => {
  const tx = db.transaction(store, "readonly"), os = tx.objectStore(store), out = /** @type {{ key: any, value: any }[]} */ ([]);
  const cur = os.openCursor();
  cur.onsuccess = () => { const c = cur.result; if (c) { out.push({ key: c.key, value: c.value }); c.continue(); } else res(out); };
  cur.onerror = tx.onabort = () => res(null);
});

/** The last flush of the notebook that no engine confirmed (nb-pendiente.js), when it is newer than the stored one: the next start of the page would have used it. @param {{ key: any, value: any }[]} rows */
function withPending(rows) {
  let raw = null; try { raw = localStorage.getItem("mzlab.nbpending"); } catch (_) { /* blocked */ }
  const last = notebookOf(raw), at = rows.findIndex(r => r.key === "notebook"), now = at < 0 ? null : notebookOf(rows[at].value);
  if (!last || (last._t || 0) <= (now?._t || 0)) return rows;
  return [...rows.filter(r => r.key !== "notebook"), { key: "notebook", value: raw }];
}

/** Adds to `rows` the records that the legacy database holds and `rows` lacks. @param {{ key: any, value: any }[]} rows @param {IDBDatabase | null} old @param {string} store */
async function withLegacy(rows, old, store) {
  const from = store === "user_lists" ? "liste_utente" : store;
  if (!old || !old.objectStoreNames.contains(from)) return rows;
  const more = /** @type {{ key: any, value: any }[] | null} */ (await allOf(old, from)); if (!more) throw new Error("unreadable");
  const have = new Set(rows.map(r => r.key));
  return [...rows, ...more.filter(r => !have.has(r.key))];
}

/** The records of the stores of mzlab_lab, one JSON per store. `look`: only read, as the notice at the old address must (no upgrade, no migration: the legacy database, if any, is read where it is). @param {Entry[]} files @param {Left[]} left @param {boolean} look */
async function indexed(files, left, look) {
  if (!W.indexedDB) return;
  try {
    const db = /** @type {IDBDatabase | null} */ (look ? await openOldDatabase(DB_NAME) : await lab()()), old = /** @type {IDBDatabase | null} */ (look ? await openOldDatabase(DB_OLD) : null);
    // a database that is there and does not open is told, not taken for an empty one
    if (look && indexedDB.databases) for (const d of await indexedDB.databases()) if ((d.name === DB_NAME && !db) || (d.name === DB_OLD && !old)) left.push({ item: `indexeddb/${d.name}`, reason: "unreadable" });
    for (const s of IDB_STORES) {
      let rows = /** @type {{ key: any, value: any }[] | null} */ (db && db.objectStoreNames.contains(s) ? await allOf(db, s) : []);
      if (rows) rows = await withLegacy(rows, old, s).catch(() => null);
      if (rows === null) { left.push({ item: `indexeddb/${s}`, reason: "unreadable" }); continue; }
      if (s === "kv") rows = withPending(rows.filter(r => KV_KEEP.includes(r.key)));
      if (rows.length) files.push({ name: `indexeddb/${s}.json`, bytes: text(jsonSafe(rows)), what: `IndexedDB mzlab_lab/${s}` });
    }
    for (const s of ["files", "manifest"]) if (db?.objectStoreNames.contains(s)) left.push({ item: `indexeddb/${s}`, reason: s === "files" ? "copies of the loaded files" : "rebuilt from the files" });
    db?.close(); old?.close();
  } catch (_) { left.push({ item: "indexeddb", reason: "unreadable" }); }
}

/** The saved libraries (OPFS `librerie/`), the only OPFS folder that holds something the user chose to keep. @param {Entry[]} files @param {Left[]} left */
async function libraries(files, left) {
  try {
    if (!(navigator.storage && /** @type {any} */ (navigator.storage).getDirectory)) return;
    const root = /** @type {any} */ (await navigator.storage.getDirectory());
    for await (const [n] of root.entries()) if (n !== "librerie") left.push({ item: `opfs/${n}`, reason: "loaded files and indexes: rebuilt from the original files" });
    /** @type {any} */ let dir; try { dir = await root.getDirectoryHandle("librerie"); } catch (_) { return; }
    /** @param {any} d @param {string} prefix */
    const walk = async (d, prefix) => {
      for await (const [n, h] of d.entries()) {
        if (h.kind === "directory") { await walk(h, `${prefix}${n}/`); continue; }
        if (/\.tmp$/.test(n)) continue;
        files.push({ name: `opfs/librerie/${prefix}${n}`, bytes: new Uint8Array(await (await h.getFile()).arrayBuffer()), what: "saved library" });
      }
    };
    await walk(dir, "");
  } catch (_) { left.push({ item: "opfs/librerie", reason: "unreadable" }); }
}

/** Everything to export: the entries (without the manifest) and what is left out. `libs` false: without the saved libraries; `look`: nothing is written or moved. @param {{ libs?: boolean, look?: boolean }} [opt] */
export async function collect({ libs = true, look = false } = {}) {
  /** @type {Entry[]} */ const files = [];
  const { kept, left } = localKeys();
  if (Object.keys(kept).length) files.push({ name: "localStorage.json", bytes: text(JSON.stringify(kept, null, 1)), what: "settings and views (localStorage)" });
  await indexed(files, left, look);
  if (libs) await libraries(files, left); else left.push({ item: "opfs/librerie", reason: "not asked for" });
  left.push({ item: "sessionStorage", reason: "state of this run only" }, { item: "cache of the app and service worker", reason: "offline copy of the program" });
  return { files, left };
}

/** manifesto.json as bytes. @param {Entry[]} files @param {Left[]} left @param {Date} when */
export function manifest(files, left, when) {
  return text(JSON.stringify({
    format: FORMAT, app: W.APP_NAME || "", version: W.MZLAB_VERSION || null, created: when.toISOString(),
    files: files.map(f => ({ name: f.name, bytes: f.bytes.length, what: f.what })), excluded: left,
  }, null, 1));
}

/** The packed buffer of esporta-dati-worker.js: per entry u16 name length, u32 data length (little endian), name, data. @param {{ name: string, bytes: Uint8Array }[]} entries */
export function pack(entries) {
  const names = entries.map(e => enc.encode(e.name));
  const total = entries.reduce((s, e, i) => s + 6 + names[i].length + e.bytes.length, 0), out = new Uint8Array(total), dv = new DataView(out.buffer);
  let p = 0;
  entries.forEach((e, i) => { dv.setUint16(p, names[i].length, true); dv.setUint32(p + 2, e.bytes.length, true); p += 6; out.set(names[i], p); p += names[i].length; out.set(e.bytes, p); p += e.bytes.length; });
  return out;
}

/** zip / unzip in the app, which carries no engine .wasm: the same Rust writer and reader, native (crates/mzlab-desktop/src/rpc_peaks.rs). @param {Record<string, any>} msg */
async function appZip(msg) {
  const base = /Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/";
  const r = await fetch(base + msg.op, { method: "POST", body: msg.op === "unzip" ? msg.zip : msg.packed });
  if (!r.ok) throw new Error(await r.text());
  const out = await r.arrayBuffer();
  return msg.op === "unzip" ? { packed: out } : { zip: out };
}

/** One request to the worker of the ZIP (esporta-dati-worker.js); the buffers in `transfer` are handed over. @param {Record<string, any>} msg @param {ArrayBuffer[]} [transfer] @returns {Promise<any>} */
export const work = (msg, transfer = []) => window.MZLAB_DESKTOP && msg.op !== "opfs" ? appZip(msg) : new Promise((res, rej) => {
  const w = new Worker(new URL("esporta-dati-worker.js", import.meta.url), { type: "module" });
  w.onmessage = ev => { w.terminate(); ev.data.error ? rej(new Error(ev.data.error)) : res(ev.data); };
  w.onerror = ev => { w.terminate(); rej(new Error(ev.message || "worker")); };
  w.postMessage({ id: 1, ...msg }, transfer);
});

/** @param {Uint8Array} packed @returns {Promise<Uint8Array>} */
const zipIt = async packed => {
  const buf = /** @type {ArrayBuffer} */ (packed.buffer.slice(packed.byteOffset, packed.byteOffset + packed.byteLength));
  return new Uint8Array((await work({ op: "zip", packed: buf }, [buf])).zip);
};

/** The export, end to end: collect, pack, download. Returns the archive name, the number of entries and what could not be read. @param {{ libs?: boolean, label?: string }} [opt] */
export async function run({ libs = true, label = "" } = {}) {
  const when = new Date(), { files, left } = await collect({ libs });
  const all = [{ name: "manifesto.json", bytes: manifest(files, left, when) }, ...files];
  const zip = await zipIt(pack(all));
  const name = `mzlab-dati-${label}${when.toISOString().slice(0, 10)}.zip`;
  saveBlob(new Blob([/** @type {BlobPart} */ (zip)], { type: "application/zip" }), name, 30000);
  return { name, n: all.length, unread: left.filter(x => x.reason === "unreadable" || x.reason === "blocked").map(x => x.item) };
}
