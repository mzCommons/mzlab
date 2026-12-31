// @ts-strict
// IndexedDB for mzLab ("mzlab_lab", migrated from legacy "qqq_lab"):
// manages stores (files, kv, user_lists, manifest, molecules), connection lifecycle, and transparent migration.
export const DB_NAME = typeof NOMI !== "undefined" ? NOMI.DB : "mzlab_lab";
export const DB_OLD = typeof NOMI !== "undefined" && NOMI.DB_OLD ? NOMI.DB_OLD : "qqq_lab";
export const DB_VER = 6;
export const SCHEMA = 3;

/**
 * Upgrade schema to ensure all required stores exist.
 * @param {IDBDatabase} db
 */
export function upgrade(db) {
  if (!db.objectStoreNames.contains("files")) db.createObjectStore("files");
  if (!db.objectStoreNames.contains("kv")) db.createObjectStore("kv");
  if (!db.objectStoreNames.contains("user_lists")) db.createObjectStore("user_lists", { keyPath: "id" });
  if (!db.objectStoreNames.contains("manifest")) db.createObjectStore("manifest", { keyPath: "path" });
  // the molecules of the user (molecules/1 records, one per id); added in version 4, nothing else is touched
  if (!db.objectStoreNames.contains("molecules")) db.createObjectStore("molecules", { keyPath: "id" });
}

/** @param {string} name */
export function openOldDatabase(name) {
  return new Promise(resolve => {
    let createdEmpty = false;
    /** @type {IDBOpenDBRequest} */ let req;
    try {
      req = indexedDB.open(name);
    } catch (_) {
      return resolve(null);
    }
    req.onupgradeneeded = e => {
      if (e.oldVersion === 0) createdEmpty = true;
    };
    req.onsuccess = () => {
      const db = req.result;
      if (createdEmpty) {
        db.close();
        try { indexedDB.deleteDatabase(name); } catch (_) {}
        resolve(null);
      } else {
        resolve(db);
      }
    };
    req.onerror = () => resolve(null);
    req.onblocked = () => resolve(null);
  });
}

/** @param {IDBDatabase} db @param {string} storeName */
export function countStore(db, storeName) {
  return new Promise(resolve => {
    if (!db.objectStoreNames.contains(storeName)) return resolve(0);
    try {
      const tx = db.transaction(storeName, "readonly");
      const req = tx.objectStore(storeName).count();
      req.onsuccess = () => resolve(req.result || 0);
      req.onerror = () => resolve(0);
    } catch (_) {
      resolve(0);
    }
  });
}

/** Every record of a store with its key; the store may be missing. @param {IDBDatabase} db @param {string} store @returns {Promise<[any, any][]>} */
function rowsOf(db, store) {
  return new Promise((resolve, reject) => {
    if (!db.objectStoreNames.contains(store)) return resolve([]);
    const tx = db.transaction(store, "readonly"), rows = /** @type {[any, any][]} */ ([]), req = tx.objectStore(store).openCursor();
    req.onsuccess = () => { const c = req.result; if (c) { rows.push([c.key, c.value]); c.continue(); } else resolve(rows); };
    req.onerror = tx.onabort = () => reject(req.error || tx.error);
  });
}

/** What the user made (lists, notebook) in ONE transaction together with its mark: an interrupted copy leaves nothing behind and is done again from the start.
 * A record the new database already holds stays. @param {IDBDatabase} oldDb @param {IDBDatabase} newDb @param {string} oldName @param {boolean} fresh */
async function copyWork(oldDb, newDb, oldName, fresh) {
  const lists = await rowsOf(oldDb, "liste_utente"), kv = (await rowsOf(oldDb, "kv")).filter(([k]) => k !== "schema");      // schema: the state of the old database, not the user's
  await new Promise((resolve, reject) => {
    const tx = newDb.transaction(["user_lists", "kv"], "readwrite"), L = tx.objectStore("user_lists"), K = tx.objectStore("kv");
    tx.oncomplete = () => resolve(true); tx.onerror = tx.onabort = () => reject(tx.error);
    const missing = (/** @type {IDBObjectStore} */ os, /** @type {[any, any][]} */ rows, /** @type {(k: any, v: any) => void} */ put) => { const q = os.getAllKeys(); q.onsuccess = () => { const have = new Set(q.result); for (const [k, v] of rows) if (!have.has(k)) put(k, v); }; };
    missing(L, lists, (_k, v) => L.put(v)); missing(K, kv, (k, v) => K.put(v, k));
    K.put(oldName, "migrated_from"); K.put(1, "migration_runs"); K.put(fresh ? "files" : "kept", "migration_status");
  });
}

/** The copies of the loaded files, one at a time: each leaves the old database once the new one holds it, so two copies of all of them never need room together. @param {IDBDatabase} oldDb @param {IDBDatabase} newDb */
async function moveFiles(oldDb, newDb) {
  const done = (/** @type {IDBTransaction} */ tx) => new Promise((resolve, reject) => { tx.oncomplete = () => resolve(true); tx.onerror = tx.onabort = () => reject(tx.error); });
  if (oldDb.objectStoreNames.contains("files")) for (;;) {
    const row = await new Promise((resolve, reject) => { const q = oldDb.transaction("files", "readonly").objectStore("files").openCursor(); q.onsuccess = () => resolve(q.result ? [q.result.key, q.result.value] : null); q.onerror = () => reject(q.error); });
    if (!row) break;
    const to = newDb.transaction("files", "readwrite"); to.objectStore("files").put(row[1], row[0]); await done(to);
    const from = oldDb.transaction("files", "readwrite"); from.objectStore("files").delete(row[0]); await done(from);
  }
  await putKv(newDb, "migration_status", "ok");
}

/** @param {IDBDatabase} db @param {string} key */
export function getKv(db, key) {
  return new Promise(resolve => {
    if (!db.objectStoreNames.contains("kv")) return resolve(undefined);
    try {
      const tx = db.transaction("kv", "readonly");
      const req = tx.objectStore("kv").get(key);
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => resolve(undefined);
    } catch (_) {
      resolve(undefined);
    }
  });
}

/** @param {IDBDatabase} db @param {string} key @param {unknown} val */
export function putKv(db, key, val) {
  return new Promise((resolve, reject) => {
    try {
      const tx = db.transaction("kv", "readwrite");
      tx.objectStore("kv").put(val, key);
      tx.oncomplete = () => resolve(true);
      tx.onerror = () => reject(tx.error);
      tx.onabort = () => reject(tx.error);
    } catch (e) {
      reject(e);
    }
  });
}

/** @param {IDBDatabase} newDb @param {string} oldName */
async function doMigration(newDb, oldName) {
  if (typeof indexedDB === "undefined") return;
  try {
    if (typeof indexedDB.databases === "function") {
      const dbs = await indexedDB.databases();
      if (!dbs.some(d => d.name === oldName)) return;
    }
  } catch (_) {}

  const oldDb = await openOldDatabase(oldName);
  if (!oldDb) return;

  try {
    // migration_status: "files" = the user's work is over, the files are moving; "ok" = all over; "kept" = the new database already held something: the old one is never deleted
    if (!(await getKv(newDb, "migrated_from"))) {
      const cKv = await countStore(newDb, "kv"), schema = await getKv(newDb, "schema");
      await copyWork(oldDb, newDb, oldName, !(await countStore(newDb, "files")) && !(await countStore(newDb, "user_lists")) && (!cKv || (schema !== undefined && cKv <= 1)));
    } else if ((await getKv(newDb, "migrated_from")) !== oldName) return;
    const status = await getKv(newDb, "migration_status");
    if (status === "files") await moveFiles(oldDb, newDb);
    else if (status === "ok") {
      const runs = Number((await getKv(newDb, "migration_runs")) || 1) + 1;
      await putKv(newDb, "migration_runs", runs);
      if (runs >= 3) {
        oldDb.close();
        await new Promise(r => {
          const req = indexedDB.deleteDatabase(oldName);
          req.onsuccess = req.onerror = req.onblocked = () => r(true);
        });
        await putKv(newDb, "migration_status", "cleaned");
      }
    }
  } finally {
    try { oldDb.close(); } catch (_) {}
  }
}

/** @param {IDBDatabase} newDb @param {string} [oldName] */
export function migrateIdb(newDb, oldName = DB_OLD) {
  const L = typeof navigator !== "undefined" && navigator.locks;
  return L ? L.request("mzlab-idb-migra", { mode: "exclusive" }, () => doMigration(newDb, oldName)) : doMigration(newDb, oldName);
}

/**
 * Calls `tell` once when another tab keeps the upgrade of the main database waiting. Chrome fires `blocked` for the first open that waits, not for the one of a
 * page loaded again meanwhile (#8588): an open still silent after `ms` is judged on the version the database has.
 * @param {IDBOpenDBRequest} req an open of DB_NAME at DB_VER @param {() => void} tell @param {number} [ms]
 */
export function whenBlocked(req, tell, ms = 1500) {
  let waits = true;
  const once = () => { if (waits) { waits = false; tell(); } };
  req.addEventListener("blocked", once);
  for (const e of ["upgradeneeded", "success", "error"]) req.addEventListener(e, () => { waits = false; });
  setTimeout(async () => {
    if (!waits || typeof indexedDB.databases !== "function") return;
    const mine = (await indexedDB.databases().catch(() => [])).find(d => d.name === DB_NAME);
    if (mine && mine.version && mine.version < DB_VER) once();
  }, ms);
}

// A function that gives one connection for the whole life of the worker; it closes itself when another tab needs to upgrade the database.
/** @param {() => void} [onblocked] */
export function lab(onblocked) {
  /** @type {Promise<IDBDatabase> | null} */ let dbP = null;
  return () => dbP || (dbP = new Promise((res, rej) => {
    const r = indexedDB.open(DB_NAME, DB_VER);
    r.onupgradeneeded = () => upgrade(r.result);
    if (onblocked) whenBlocked(r, onblocked);
    r.onsuccess = async () => {
      const db = r.result;
      db.onversionchange = () => { db.close(); dbP = null; };
      try {
        await migrateIdb(db, DB_OLD);
      } catch (e) {
        console.warn("[mzLab] idb migration:", e);
      }
      res(db);
    };
    r.onerror = () => rej(r.error);
  }).catch(e => { dbP = null; throw e; }));
}

/**
 * What the reset «Files» removes from the main database, written once: the page's wipe (reset.js), the engine's backstop after the reload (`lr_clear` with this
 * spec, rust-worker.js) and the desktop app's native store (`lr_clear`, store.rs) all apply it. Gone: the loaded files and their manifest (stores), the stored
 * folder handle and the paths removed from its list (kv), the parts of the notebook that name files (open-files list, panels, sample roles). Everything else stays: drawing, saved lists
 * (user_lists), molecules (store molecules), the rest of the notebook.
 */
export const RESET_FILES = Object.freeze({ stores: ["files", "manifest"], kv: ["cartella.puntata", "cartella.puntata.removed"], notebook: ["session", "ui", "sampleCols", "sampleEx", "qcal"] });

/**
 * Applies RESET_FILES to an open database. Resolves true when done, false when it could not be done (a broken notebook, a failed transaction).
 * @param {IDBDatabase} db
 * @param {boolean} [cold] the start of the desktop app: its folder stays, so the paths removed from the list stay too
 * @returns {Promise<boolean>}
 */
export function clearFilesIn(db, cold = false) {
  return new Promise(resolve => {
    const names = [...RESET_FILES.stores, "kv"].filter(n => db.objectStoreNames.contains(n));
    if (!names.length) { resolve(true); return; }
    let ok = true;
    const tx = db.transaction(names, "readwrite");
    for (const n of RESET_FILES.stores) if (names.includes(n)) tx.objectStore(n).clear();
    if (names.includes("kv")) {
      const kv = tx.objectStore("kv");
      RESET_FILES.kv.forEach(k => { if (!cold || k !== "cartella.puntata.removed") kv.delete(k); });
      const g = kv.get("notebook");
      g.onsuccess = () => {
        if (typeof g.result !== "string") return;
        try { const j = JSON.parse(g.result); RESET_FILES.notebook.forEach(k => { delete j[k]; }); j._t = Date.now(); delete j._f; kv.put(JSON.stringify(j), "notebook"); } catch (_) { ok = false; }
      };
    }
    tx.oncomplete = () => resolve(ok);
    tx.onerror = tx.onabort = () => resolve(false);
  });
}

/**
 * The reset «Files» on the main database (RESET_FILES). Never creates the database. Resolves true when done, false when it could not be done (blocked, no such
 * store): the caller then falls back to deleting the database.
 * @param {boolean} [cold] see clearFilesIn
 * @returns {Promise<boolean>}
 */
export function clearFilesKeepWork(cold = false) {
  return new Promise(resolve => {
    let q;
    try { q = indexedDB.open(DB_NAME); } catch (_) { resolve(false); return; }
    q.onupgradeneeded = () => { q.transaction?.abort(); resolve(true); };      // no such database: nothing to clear
    q.onerror = q.onblocked = () => resolve(false);
    q.onsuccess = () => { const db = q.result; clearFilesIn(db, cold).then(ok => { db.close(); resolve(ok); }); };
  });
}
