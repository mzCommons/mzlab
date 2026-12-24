// @ts-check
// @ts-strict
// @ts-noany
"use strict";
// The «Cartella delle librerie» (docs/agenti/libraries.md): ONE folder holds the spectral libraries of the user. It is read by libreria-worker.js (classic script,
// loaded with importScripts; node loads it in tests/test_libreria_cartella.py for the pure parts).
//   desktop app  -> a native folder, read by the native side (memory-mapped) through the mzlab:// protocol (`nativeDir`)
//   Chrome, Edge -> a folder chosen once with showDirectoryPicker (the handle lives in IndexedDB of the page), read and written through the handle (`handleDir`)
//   Safari, Firefox (and the default everywhere) -> the private file system of the browser (OPFS), directory `librerie/` (`handleDir` on it)
// Layout of the folder:
//   <name>.msp|.msl|.mgf|.json…      sources of the user (never modified)
//   <name>.mzlib                 packages (downloaded and verified, or exported); the sidecar `.mzlab/<name>.pkg.json` says which version they are
//   .mzlab/<name>.mzlib          the index of a source, written once (read by every browser and by the app)
//   .mzlab/<name>.idx.json       { v, origin: { name, size, mtime, sha256 }, info, bytes } of that index (older folders say `origine` and `nome`: still read, rewritten as `origin` when the entry changes)
// States of an entry: ready (pronta), to index (da_indicizzare), update available (aggiornamento), damaged (danneggiata). A SHA-256 is computed only when the size or
// the date of a file changed since the last time it was seen.

// An index written before the English keys says `origine` / `nome`: it is read as `origin` / `name`.
const normIdx = (/** @type {any} */ m) => {
  if (m && !m.origin) { m.origin = m.origine; delete m.origine; }
  if (m && m.origin.nome != null && m.origin.name == null) { m.origin.name = m.origin.nome; delete m.origin.nome; }
  return m;
};
// Files written through a sync handle, and one file in the place of another: the old one is there until the new one is whole.
const CARTELLA_SWAP = {
  async drop(/** @type {FileSystemDirectoryHandle} */ d, /** @type {string} */ n) { try { await d.removeEntry(n); } catch (e) { /* not there */ } },
  // the browser swaps the file in when the stream closes: true when it has that (a sync handle writes in place)
  async stream(/** @type {FileSystemFileHandle} */ fh, /** @type {string | Blob | Uint8Array} */ data) {
    if (!fh.createWritable) return false;
    const w = await fh.createWritable();
    try { await w.write(/** @type {FileSystemWriteChunkType} */ (data)); await w.close(); } catch (e) { try { await w.abort(); } catch (e2) { /* closed by the error */ } throw e; }
    return true;
  },
  // the file `name` of `d`; a short write is storage full, and the partial file is removed
  async fill(/** @type {FileSystemDirectoryHandle} */ d, /** @type {string} */ name, /** @type {string | Blob | Uint8Array} */ data) {
    const a = await (await d.getFileHandle(name, { create: true })).createSyncAccessHandle(), CH = 8 << 20;
    const put = (/** @type {Uint8Array} */ u, /** @type {number} */ at) => { if (a.write(u, { at }) !== u.length) throw Object.assign(new Error("storage full"), { name: "QuotaExceededError" }); };
    try {
      a.truncate(0);
      if (data instanceof Blob) { for (let o = 0; o < data.size; o += CH) put(new Uint8Array(await data.slice(o, o + CH).arrayBuffer()), o); } else put(typeof data === "string" ? new TextEncoder().encode(data) : data, 0);
      a.flush();
    } catch (e) { try { a.close(); } catch (e2) { /* closed */ } await this.drop(d, name); throw e; }
    a.close();
  },
  // move() replaces in one step; without it, or when it fails, a copy: with a sync handle that needs the old file kept beside until the copy is whole
  async swap(/** @type {FileSystemDirectoryHandle} */ df, /** @type {string} */ from, /** @type {FileSystemDirectoryHandle} */ dt, /** @type {string} */ to) {
    const fh = await df.getFileHandle(from), get = async (/** @type {string} */ n) => (await dt.getFileHandle(n)).getFile(), keep = to + ".old";
    if (fh.move) { try { await fh.move(dt, to); return; } catch (e) { /* copy instead */ } }
    const old = await get(to).catch(() => null);
    try { if (await this.stream(await dt.getFileHandle(to, { create: true }), await fh.getFile())) return this.drop(df, from); }
    catch (e) { if (!old) await this.drop(dt, to); throw e; }      // the handle made an empty file
    if (old) await this.fill(dt, keep, old);
    try { await this.fill(dt, to, await fh.getFile()); }
    catch (e) { if (old && await this.fill(dt, to, await get(keep)).then(() => true, () => false)) await this.drop(dt, keep); throw e; }
    await this.drop(dt, keep); await this.drop(df, from);
  },
};
// A file and its record change together (storage may fill up at any write): the record is written beside first, so the two steps that follow only rename. A failure
// before the file changes leaves the old pair as it was; a record that cannot take its place goes, because it would call the new file damaged.
async function CARTELLA_PAIR(/** @type {LibDir} */ dir, /** @type {string} */ tmp, /** @type {string} */ rel, /** @type {string} */ side, /** @type {string} */ text, /** @type {(() => unknown) | undefined} */ before = undefined) {
  const staged = side + ".new";
  try { await dir.write(staged, text); } catch (e) { await dir.remove(staged); await dir.remove(tmp); throw e; }
  try { if (before) await before(); await dir.replace(tmp, rel); } catch (e) { await dir.remove(staged); throw e; }
  try { await dir.replace(staged, side); } catch (e) { await dir.remove(side); await dir.remove(staged); await dir.write(side, text); }
}
// The install record of a package is lost, broken or still the one of the file before (stopped between the swap and its write): the catalog entry `e` knows the
// file by its hash. Returns the record as `libreria-scarica.js` writes it, null when the file is not the one of the catalog.
async function CARTELLA_RECORD(/** @type {LibPkg | undefined} */ e, /** @type {{ size: number, mtime: number }} */ f, /** @type {() => Promise<string>} */ sha) {
  if (!e || f.size !== (e.full || e).size || (await sha()) !== e.sha256) return null;
  return { id: e.id, version: e.version, sha256: e.sha256, size: f.size, mtime: f.mtime,
    info: { n: e.spectra, pos: e.polarity === 1 ? e.spectra : 0, neg: e.polarity === -1 ? e.spectra : 0, dropped: 0, peaks: e.peaks, date: f.mtime } };
}
const CARTELLA = (() => {
  const META = ".mzlab", SRC = /\.(msp|msl|mgf|json|jsonl|ndjson)$/i, STATI = ["pronta", "da_indicizzare", "aggiornamento", "danneggiata"];

  // ---------------------------------------------------------------- SHA-256 (streaming: crypto.subtle has no incremental interface)
  const K = new Uint32Array([0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2]);
  class Sha256 {
    constructor() { this.h = new Uint32Array([0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19]); this.buf = new Uint8Array(64); this.fill = 0; this.len = 0; this.w = new Uint32Array(64); }
    block(/** @type {Uint8Array} */ b, /** @type {number} */ o) {
      const w = this.w, h = this.h;
      for (let i = 0; i < 16; i++) w[i] = (b[o + 4 * i] << 24) | (b[o + 4 * i + 1] << 16) | (b[o + 4 * i + 2] << 8) | b[o + 4 * i + 3];
      for (let i = 16; i < 64; i++) {
        const a = w[i - 15], c = w[i - 2], s0 = ((a >>> 7) | (a << 25)) ^ ((a >>> 18) | (a << 14)) ^ (a >>> 3), s1 = ((c >>> 17) | (c << 15)) ^ ((c >>> 19) | (c << 13)) ^ (c >>> 10);
        w[i] = (w[i - 16] + s0 + w[i - 7] + s1) | 0;
      }
      let a = h[0], b2 = h[1], c = h[2], d = h[3], e = h[4], f = h[5], g = h[6], hh = h[7];
      for (let i = 0; i < 64; i++) {
        const S1 = ((e >>> 6) | (e << 26)) ^ ((e >>> 11) | (e << 21)) ^ ((e >>> 25) | (e << 7)), ch = (e & f) ^ (~e & g), t1 = (hh + S1 + ch + K[i] + w[i]) | 0;
        const S0 = ((a >>> 2) | (a << 30)) ^ ((a >>> 13) | (a << 19)) ^ ((a >>> 22) | (a << 10)), mj = (a & b2) ^ (a & c) ^ (b2 & c), t2 = (S0 + mj) | 0;
        hh = g; g = f; f = e; e = (d + t1) | 0; d = c; c = b2; b2 = a; a = (t1 + t2) | 0;
      }
      h[0] = (h[0] + a) | 0; h[1] = (h[1] + b2) | 0; h[2] = (h[2] + c) | 0; h[3] = (h[3] + d) | 0; h[4] = (h[4] + e) | 0; h[5] = (h[5] + f) | 0; h[6] = (h[6] + g) | 0; h[7] = (h[7] + hh) | 0;
    }
    update(/** @type {Uint8Array} */ u8) {
      this.len += u8.length; let i = 0;
      if (this.fill) { const n = Math.min(64 - this.fill, u8.length); this.buf.set(u8.subarray(0, n), this.fill); this.fill += n; i = n; if (this.fill < 64) return this; this.block(this.buf, 0); this.fill = 0; }
      for (; i + 64 <= u8.length; i += 64) this.block(u8, i);
      if (i < u8.length) { this.buf.set(u8.subarray(i), 0); this.fill = u8.length - i; }
      return this;
    }
    hex() {
      const bits = this.len * 8, pad = new Uint8Array(((this.fill < 56 ? 56 : 120) - this.fill) + 8); pad[0] = 0x80;
      const dv = new DataView(pad.buffer); dv.setUint32(pad.length - 8, Math.floor(bits / 4294967296)); dv.setUint32(pad.length - 4, bits >>> 0);
      this.update(pad);
      return [...this.h].map(x => (x >>> 0).toString(16).padStart(8, "0")).join("");
    }
  }
  /** @type {(file: LibFile, onProgress?: (done: number, total: number) => void) => Promise<string>} */ async function sha256Of(file, onProgress) {         // a Blob-like file: by the browser up to 96 MiB (ten times faster, whole in memory), else in slices of 4 MiB
    if (file.size <= (onProgress ? 4 : 96) << 20 && typeof crypto !== "undefined" && crypto.subtle) { const d = await crypto.subtle.digest("SHA-256", await file.slice(0, file.size).arrayBuffer()); return [...new Uint8Array(d)].map(x => x.toString(16).padStart(2, "0")).join(""); }
    const h = new Sha256(), CH = 4 << 20;
    for (let o = 0; o < file.size; o += CH) { h.update(new Uint8Array(await file.slice(o, Math.min(file.size, o + CH)).arrayBuffer())); if (onProgress) onProgress(Math.min(file.size, o + CH), file.size); }
    return h.hex();
  }

  // ---------------------------------------------------------------- states (pure: the callbacks stand for «read the file»)
  // A source: `f` = { size, mtime } of the file, `meta` = the .idx.json (or null), `idxSize` = bytes of the index file (or null if missing), `sha()` = SHA-256 of the source.
  async function statoSorgente(/** @type {{ size: number, mtime: number }} */ f, /** @type {{ origin: { size: number, mtime: number, sha256?: string }, bytes: number } | null} */ meta, /** @type {number | null | undefined} */ idxSize, /** @type {() => Promise<string>} */ sha) {
    if (!meta) return { stato: "da_indicizzare" };
    // the index is missing or not what was written
    if (idxSize == null || idxSize !== meta.bytes) return { stato: "danneggiata" };
    const o = /** @type {NonNullable<typeof meta.origin>} */ (meta.origin || {});
    if (o.size === f.size && o.mtime === f.mtime) return { stato: "pronta" };
    // touched, not changed
    if (o.size === f.size && o.sha256 && (await sha()) === o.sha256) return { stato: "pronta", mtime: f.mtime };
    return { stato: "da_indicizzare" };
  }
  // A package (`.mzlib` at the top of the folder): `side` = its sidecar { id, version, sha256, size, mtime } (or null for a file of the user), `cat` = the catalog entry
  // of that id (if the catalog is known), `headOk` = the file starts with the magic of the format, `sha()` = its SHA-256.
  async function statoPacchetto(/** @type {{ size: number, mtime: number }} */ f, /** @type {{ size: number, mtime: number, sha256: string, version: string } | null} */ side, /** @type {{ sha256: string, version: string } | null | undefined} */ cat, /** @type {boolean} */ headOk, /** @type {() => Promise<string>} */ sha) {
    if (!side) return { stato: headOk ? "pronta" : "danneggiata" };
    if (f.size !== side.size) return { stato: "danneggiata" };
    let mtime;
    if (f.mtime !== side.mtime) { if ((await sha()) !== side.sha256) return { stato: "danneggiata" }; mtime = f.mtime; }
    const newer = cat && (cat.version !== side.version || cat.sha256 !== side.sha256);
    return { stato: newer ? "aggiornamento" : "pronta", mtime, nuova: newer ? cat.version : undefined };
  }
  const idOf = (/** @type {string} */ name) => "f:" + name;
  const nameOfId = (/** @type {string} */ id) => id.slice(2);
  const isFolderId = (/** @type {unknown} */ id) => typeof id === "string" && id.startsWith("f:");
  const stem = (/** @type {string} */ name) => name.replace(/\.(msp|msl|mgf|json|jsonl|ndjson|txt|mzlib)$/i, "");
  // only plain names inside the folder: no «..», no absolute path, no backslash; at most one level (`.mzlab/x`)
  function safeRel(/** @type {string} */ rel) {
    const parts = String(rel).split("/");
    if (!rel || parts.length > 2 || parts.some(p => !p || p === "." || p === ".." || /[\\\0:]/.test(p))) throw new Error("bad path");
    if (parts.length === 2 && parts[0] !== META) throw new Error("bad path");
    return rel;
  }

  // ---------------------------------------------------------------- directories (same interface for handles and for the native folder)
  const splitRel = (/** @type {string} */ rel) => { const i = rel.lastIndexOf("/"); return [i < 0 ? "" : rel.slice(0, i), rel.slice(i + 1)]; };
  // a FileSystemDirectoryHandle (OPFS `librerie/` or the folder chosen with showDirectoryPicker)
  function handleDir(/** @type {FileSystemDirectoryHandle} */ root, /** @type {string} */ kind) {
    const walk = async (/** @type {string} */ sub, /** @type {boolean} */ create) => { let d = root; for (const p of sub.split("/").filter(Boolean)) d = await d.getDirectoryHandle(p, { create }); return d; };
    return /** @type {LibDir} */ ({
      kind, name: root.name,
      async list(sub = "") {
        let d; try { d = await walk(sub, false); } catch (e) { return []; }
        const out = []; for await (const [name, h] of d.entries()) if (h.kind === "file") { try { const f = await /** @type {FileSystemFileHandle} */ (h).getFile(); out.push({ name, size: f.size, mtime: f.lastModified }); } catch (e) { /* written or removed just now (a switch, a sidecar): the next scan sees it */ } }
        return out;
      },
      async file(rel) { safeRel(rel); const [sub, name] = splitRel(rel); return (await (await walk(sub, false)).getFileHandle(name)).getFile(); },
      // through a sync handle a file already there stays until the new one, written beside it as `<rel>.new`, is whole
      async write(rel, data) {
        safeRel(rel); const [sub, name] = splitRel(rel), d = await walk(sub, true), old = await d.getFileHandle(name).then(() => true, e => !(e && e.name === "NotFoundError"));
        const side = name + ".new";
        try { if (await CARTELLA_SWAP.stream(await d.getFileHandle(name, { create: !old }), data)) return; } catch (e) { if (!old) await CARTELLA_SWAP.drop(d, name); throw e; }
        await CARTELLA_SWAP.fill(d, old ? side : name, data);
        if (old) { try { await CARTELLA_SWAP.swap(d, side, d, name); } catch (e) { await CARTELLA_SWAP.drop(d, side); throw e; } }
      },
      async remove(rel) { safeRel(rel); const [sub, name] = splitRel(rel); try { await (await walk(sub, false)).removeEntry(name); } catch (e) { /* not there */ } },
      // tmp -> rel: the old content stays until the new file is complete
      async replace(tmp, rel) {
        safeRel(tmp); safeRel(rel); const [sub, name] = splitRel(rel);
        const from = splitRel(tmp); await CARTELLA_SWAP.swap(await walk(from[0], false), from[1], await walk(sub, true), name);
      },
      reader: file => { const fr = new FileReaderSync(); return (off, len) => new Uint8Array(fr.readAsArrayBuffer(/** @type {Blob} */ (file.slice(off, off + len)))); },
    });
  }
  // the folder of the desktop app, through mzlab://localhost/lib/<route> (crates/mzlab-desktop/src/libraries.rs)
  function nativeDir(/** @type {string} */ base) {
    const url = (/** @type {string} */ route, /** @type {LibQuery} */ p) => base + "lib/" + route + "?" + Object.entries(p || {}).map(([k, v]) => k + "=" + encodeURIComponent(v)).join("&");
    const get = async (/** @type {string} */ route, /** @type {LibQuery} */ p) => { const r = await fetch(url(route, p)); if (r.status !== 200) throw new Error(await r.text()); return r; };
    const CH = 8 << 20;
    const syncRead = (/** @type {string} */ rel, /** @type {number} */ off, /** @type {number} */ len) => { const x = new XMLHttpRequest(); x.open("GET", url("read", { name: rel, off, len }), false); x.responseType = "arraybuffer"; x.send(); if (x.status !== 200) throw new Error("read"); return new Uint8Array(x.response); };
    const asyncRead = async (/** @type {string} */ rel, /** @type {number} */ off, /** @type {number} */ len) => new Uint8Array(await (await get("read", { name: rel, off, len })).arrayBuffer());
    const wrap = (/** @type {string} */ rel, /** @type {{ size: number, mtime: number }} */ st) => /** @type {LibNative} */ ({
      name: splitRel(rel)[1], size: st.size, lastModified: st.mtime, rel,
      slice(a, b) { const s = Math.max(0, a), e = Math.min(st.size, b); return { size: e - s, arrayBuffer: async () => /** @type {ArrayBuffer} */ ((await asyncRead(rel, s, e - s)).buffer), text: async () => new TextDecoder().decode(await asyncRead(rel, s, e - s)) }; },
      stream() { let off = 0; return { getReader: () => ({ read: async () => { if (off >= st.size) return { done: true }; const v = await asyncRead(rel, off, Math.min(CH, st.size - off)); off += v.length; return { done: false, value: v }; } }) }; },
      async text() { return new TextDecoder().decode(await asyncRead(rel, 0, st.size)); },
      readSync: (off, len) => syncRead(rel, off, len),
    });
    return /** @type {LibDir} */ ({
      kind: "native", name: "",
      async list(sub = "") { return (await (await get("list", { sub })).json()).files; },
      async file(rel) { safeRel(rel); return wrap(rel, await (await get("stat", { name: rel })).json()); },
      async write(rel, /** @type {string | Blob} */ data) {
        safeRel(rel); const u8 = typeof data === "string" ? new TextEncoder().encode(data) : null, total = u8 ? u8.length : /** @type {Blob} */ (data).size;
        for (let off = 0; off === 0 || off < total; off += CH) {
          const part = u8 ? u8.subarray(off, off + CH) : new Uint8Array(await /** @type {Blob} */ (data).slice(off, off + CH).arrayBuffer());
          const r = await fetch(url("put", { name: rel, off, total }), { method: "POST", body: part }); if (r.status !== 200) throw new Error(await r.text());
          if (total === 0) break;
        }
      },
      async remove(rel) { safeRel(rel); await get("remove", { name: rel }); },
      async replace(tmp, rel) { safeRel(tmp); safeRel(rel); await get("rename", { from: tmp, to: rel }); },
      reader: (/** @type {LibNative} */ file) => (off, len) => file.readSync(off, len),
    });
  }

  // ---------------------------------------------------------------- the inventory
  // sidecars come from a folder that may be shared: a size cap, no prototype keys, and a shape check (null = unreadable, so the entry shows as damaged instead of breaking the inventory)
  const MAX_SIDE = 16 << 20, plain = (/** @type {unknown} */ v) => !!v && typeof v === "object" && !Array.isArray(v), num = (/** @type {unknown} */ v) => typeof v === "number" && Number.isFinite(v);
  const okIdx = (/** @type {any} */ j) => { const o = plain(j) && (j.origin || j.origine); return !!o && plain(o) && num(o.size) && num(o.mtime) && num(j.bytes); };
  const okPkg = (/** @type {any} */ j) => plain(j) && typeof j.id === "string";
  const readJson = async (/** @type {LibDir} */ dir, /** @type {string} */ rel, /** @type {(j: any) => boolean} */ ok = plain) => {
    try {
      const f = await dir.file(rel); if (f.size > MAX_SIDE) return null;
      const j = JSON.parse(await f.text(), (k, v) => (k === "__proto__" || k === "constructor" || k === "prototype" ? undefined : v));
      return ok(j) ? j : null;
    } catch (e) { return null; }
  };
  const HEAD = [0x4d, 0x5a, 0x4c, 0x42];
  // the 36-byte header of a .mzlib (docs/agenti/libraries.md): null if it is not one
  async function readHead(/** @type {LibFile} */ file) {
    try { const b = new Uint8Array(await file.slice(0, 36).arrayBuffer()); if (b.length < 36 || !HEAD.every((x, i) => b[i] === x)) return null; const dv = new DataView(b.buffer); return { n: dv.getUint32(8, true), peaks: Number(dv.getBigUint64(16, true)), minReader: dv.getUint16(6, true) }; } catch (e) { return null; }
  }
  // The state of every entry. `cat` = the catalog (or null). Returns { voci: [{ nome, tipo, id, size, mtime, stato, info, nuova }] } sorted by name.
  async function scan(/** @type {LibDir} */ dir, /** @type {{ libraries?: LibPkg[] } | null} */ cat) {
    // a record brought up to date only saves the next hash: storage full must not hide the libraries
    const note = async (/** @type {string} */ rel, /** @type {object} */ j) => { try { await dir.write(rel, JSON.stringify(j)); } catch (e) { /* hashed again next time */ } };
    const top = await dir.list(""), sub = await dir.list(META), subSize = new Map(sub.map(f => [f.name, f.size]));
    const catBy = new Map(((cat && cat.libraries) || []).map(e => [e.id, e.full ? { ...e, sha256: e.full.sha256 } : e])), voci = /** @type {LibVoce[]} */ ([]), seen = new Set(); // slim package: the sidecar holds the hash of the complete file (`full`)
    for (const f of top) {
      if (f.name.startsWith(".")) continue;
      if (SRC.test(f.name)) {
        const meta = subSize.has(f.name + ".idx.json") ? normIdx(await readJson(dir, META + "/" + f.name + ".idx.json", okIdx)) : null;
        const st = await statoSorgente(f, meta, subSize.has(f.name + ".mzlib") ? subSize.get(f.name + ".mzlib") : null, async () => sha256Of(await dir.file(f.name)));
        if (st.mtime != null && meta) { meta.origin.mtime = st.mtime; await note(META + "/" + f.name + ".idx.json", meta); }
        seen.add(f.name);
        voci.push({ nome: f.name, tipo: "sorgente", id: idOf(f.name), size: f.size, mtime: f.mtime, stato: st.stato, info: st.stato === "pronta" || st.stato === "danneggiata" ? meta && meta.info : null });
      } else if (/\.mzlib$/i.test(f.name)) {
        const file = await dir.file(f.name), head = await readHead(file), sha = () => sha256Of(file); let side = await readJson(dir, META + "/" + f.name + ".pkg.json", okPkg), st = await statoPacchetto(f, side, side && catBy.get(side.id), !!head, sha);
        const whole = head && (!side || st.stato === "danneggiata") && await CARTELLA_RECORD(catBy.get(stem(f.name)), f, sha); if (whole) { side = whole; st = { stato: "pronta", mtime: f.mtime, nuova: undefined }; }
        if (st.mtime != null && side) { side.mtime = st.mtime; await note(META + "/" + f.name + ".pkg.json", side); }
        voci.push({ nome: f.name, tipo: "pacchetto", id: idOf(f.name), size: f.size, mtime: f.mtime, stato: st.stato, versione: side && side.version, nuova: st.nuova, info: st.stato === "pronta" || st.stato === "aggiornamento" ? (side && side.info) || (head && { n: head.n, pos: 0, neg: 0, dropped: 0, peaks: head.peaks }) : null });
        seen.add(f.name);
      }
    }
    // indexes of files that are not in the folder (imported with the button or by drop): nothing to compare, ready while the index is whole
    for (const f of sub) {
      const m = /^(.*)\.idx\.json$/.exec(f.name); if (!m || seen.has(m[1])) continue;
      const meta = normIdx(await readJson(dir, META + "/" + f.name, okIdx)), ok = meta && subSize.get(m[1] + ".mzlib") === meta.bytes;
      voci.push({ nome: m[1], tipo: "importata", id: idOf(m[1]), size: meta ? meta.origin.size : 0, mtime: meta ? meta.origin.mtime : 0, stato: ok ? "pronta" : "danneggiata", info: meta && meta.info });
    }
    return { voci: voci.sort((a, b) => a.nome.localeCompare(b.nome)) };
  }
  // the file the engine reads for an entry of the folder: the package itself, or the index of a source
  const blobPath = (/** @type {LibVoce} */ voce) => (voce.tipo === "pacchetto" ? voce.nome : META + "/" + voce.nome + ".mzlib");
  const metaOf = (/** @type {string} */ name, /** @type {number} */ size, /** @type {number} */ mtime, /** @type {string} */ sha, /** @type {LibInfo | null | undefined} */ info, /** @type {number} */ bytes) => ({ v: 1, origin: { name, size, mtime, sha256: sha }, info, bytes, date: Date.now() });

  return { pair: CARTELLA_PAIR, Sha256, sha256Of, readHead, statoSorgente, statoPacchetto, scan, handleDir, nativeDir, idOf, nameOfId, isFolderId, stem, safeRel, blobPath, metaOf, MAX_SIDE, META, SRC, STATI };
})();
if (typeof module !== "undefined") module.exports = CARTELLA;
