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

/** @param {IDBDatabase} oldDb @param {IDBDatabase} newDb @param {string} storeName */
export function copyStore(oldDb, newDb, storeName, oldStoreName = storeName) {
  return new Promise((resolve, reject) => {
    try {
      const oldTx = oldDb.transaction(oldStoreName, "readonly");
      const oldStore = oldTx.objectStore(oldStoreName);
      const isKeyPath = !!oldStore.keyPath;
      /** @type {any[]} */
      const entries = [];

      const req = oldStore.openCursor();
      req.onsuccess = () => {
        try {
          const cursor = req.result;
          if (cursor) {
            entries.push(isKeyPath ? cursor.value : [cursor.value, cursor.key]);
            cursor.continue();
          } else {
            if (entries.length === 0) return resolve(true);
            const newTx = newDb.transaction(storeName, "readwrite");
            const newStore = newTx.objectStore(storeName);
            for (const item of entries) {
              if (isKeyPath) newStore.put(item);
              else newStore.put(item[0], item[1]);
            }
            newTx.oncomplete = () => resolve(true);
            newTx.onerror = () => reject(newTx.error);
            newTx.onabort = () => reject(newTx.error);
          }
        } catch (err) {
          reject(err);
        }
      };
      req.onerror = () => reject(req.error);
      oldTx.onerror = () => reject(oldTx.error);
      oldTx.onabort = () => reject(oldTx.error);
    } catch (e) {
      reject(e);
    }
  });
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
    // [store in the legacy qqq_lab database, store in the new one]: the legacy database only has the Italian name
    const STORES = [["files", "files"], ["kv", "kv"], ["liste_utente", "user_lists"]];
    const migratedFrom = await getKv(newDb, "migrated_from");
    const cFiles = await countStore(newDb, "files");
    const cListe = await countStore(newDb, "user_lists");
    const cKv = await countStore(newDb, "kv");
    const schema = await getKv(newDb, "schema");
    const isEmpty = cFiles === 0 && cListe === 0 && (cKv === 0 || (schema !== undefined && cKv <= 1));

    if (!migratedFrom && isEmpty) {
      for (const [o, n] of STORES) {
        if (oldDb.objectStoreNames.contains(o) && newDb.objectStoreNames.contains(n)) {
          await copyStore(oldDb, newDb, n, o);
        }
      }
      await putKv(newDb, "migrated_from", oldName);
      await putKv(newDb, "migration_runs", 1);
      const matchFiles = (await countStore(newDb, "files")) === (await countStore(oldDb, "files"));
      const matchListe = (await countStore(newDb, "user_lists")) === (await countStore(oldDb, "liste_utente"));
      const matchKv = (await countStore(newDb, "kv")) >= (await countStore(oldDb, "kv"));
      if (matchFiles && matchListe && matchKv) {
        await putKv(newDb, "migration_status", "ok");
      }
    } else if (migratedFrom === oldName) {
      const matchFiles = (await countStore(newDb, "files")) >= (await countStore(oldDb, "files"));
      const matchListe = (await countStore(newDb, "user_lists")) >= (await countStore(oldDb, "liste_utente"));
      const matchKv = (await countStore(newDb, "kv")) >= (await countStore(oldDb, "kv"));
      if (matchFiles && matchListe && matchKv) {
        const runs = Number((await getKv(newDb, "migration_runs")) || 1) + 1;
        await putKv(newDb, "migration_runs", runs);
        if (runs >= 3) {
          oldDb.close();
          await new Promise(r => {
            const req = indexedDB.deleteDatabase(oldName);
            req.onsuccess = req.onerror = req.onblocked = () => r(true);
          });
          await putKv(newDb, "migration_status", "cleaned");
          return;
        }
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

// A function that gives one connection for the whole life of the worker; it closes itself when another tab needs to upgrade the database.
/** @param {() => void} [onblocked] */
export function lab(onblocked) {
  /** @type {Promise<IDBDatabase> | null} */ let dbP = null;
  return () => dbP || (dbP = new Promise((res, rej) => {
    const r = indexedDB.open(DB_NAME, DB_VER);
    r.onupgradeneeded = () => upgrade(r.result);
    if (onblocked) r.onblocked = onblocked;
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
 * folder handle (kv), the parts of the notebook that name files (open-files list, panels, sample roles). Everything else stays: drawing, saved lists
 * (user_lists), molecules (store molecules), the rest of the notebook.
 */
export const RESET_FILES = Object.freeze({ stores: ["files", "manifest"], kv: ["cartella.puntata"], notebook: ["session", "ui", "sampleCols", "sampleEx"] });

/**
 * Applies RESET_FILES to an open database. Resolves true when done, false when it could not be done (a broken notebook, a failed transaction).
 * @param {IDBDatabase} db
 * @returns {Promise<boolean>}
 */
export function clearFilesIn(db) {
  return new Promise(resolve => {
    const names = [...RESET_FILES.stores, "kv"].filter(n => db.objectStoreNames.contains(n));
    if (!names.length) { resolve(true); return; }
    let ok = true;
    const tx = db.transaction(names, "readwrite");
    for (const n of RESET_FILES.stores) if (names.includes(n)) tx.objectStore(n).clear();
    if (names.includes("kv")) {
      const kv = tx.objectStore("kv");
      RESET_FILES.kv.forEach(k => kv.delete(k));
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
 * @returns {Promise<boolean>}
 */
export function clearFilesKeepWork() {
  return new Promise(resolve => {
    let q;
    try { q = indexedDB.open(DB_NAME); } catch (_) { resolve(false); return; }
    q.onupgradeneeded = () => { q.transaction?.abort(); resolve(true); };      // no such database: nothing to clear
    q.onerror = q.onblocked = () => resolve(false);
    q.onsuccess = () => { const db = q.result; clearFilesIn(db).then(ok => { db.close(); resolve(ok); }); };
  });
}
