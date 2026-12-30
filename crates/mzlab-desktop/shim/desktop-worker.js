// Replaces static/rust-worker.js in the desktop app (prepare.py): the same messages as the WASM worker, but every answer comes from the native engine
// through the mzlab:// protocol (files are memory-mapped from the disk, no 150 MB limit for .raw). Nothing else answers: the operations of the page are
// `rpc` (a JSON body with the operation and its parameters, crates/mzlab-desktop/src/rpc.rs), the traces `tic`/`xic`/`spectra` come back as binary.
// A file is known by the number the window gave it: the tag in `File.type` (files picked in the system dialog), the number of a converted .raw
// (`mzlabId`) or, for a File that only exists in the page (dragged in, no tag), the bytes are sent once to the app (`lr/upload`) and get a number.
const BASE = /Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/";
const CHUNK = 32 << 20;
const tag = id => "application/x-mzlab-file;id=" + id;

const url = (route, p) => BASE + route + (p ? "?" + Object.entries(p).map(([k, v]) => k + "=" + encodeURIComponent(v)).join("&") : "");

// An engine error is a JSON string { error_key, params } (same as the WASM engine); anything else is a fault of the worker.
async function get(route, p) {
  const r = await fetch(url(route, p));
  if (r.status !== 200) throw await r.text();
  return r;
}
async function post(route, p, body) {
  const r = await fetch(url(route, p), { method: "POST", body });
  if (r.status !== 200) throw await r.text();
  return r;
}

const tileName = new Map();             // slot -> name of the file whose index it holds (idxopen), which `msngrafo` reads the index of
const known = new WeakMap();            // Blob -> number, or its promise (a file sent as bytes is sent once)
let sending = Promise.resolve();        // one file at a time: a piece is 32 MB of memory
async function fileId(blob, name) {
  const m = /id=(\d+)/.exec(blob.type || "");
  if (m) return Number(m[1]);
  if (blob.mzlabId != null) return blob.mzlabId;
  if (known.has(blob)) return known.get(blob);
  const sent = sending.then(() => sendBytes(blob, name));
  known.set(blob, sent);
  sending = sent.catch(() => { known.delete(blob); });
  return sent;
}
async function sendBytes(blob, name) {
  const nm = name || blob.name;
  if (!nm) throw JSON.stringify({ error_key: "err.file.raw", params: { detail: "no file" } });
  let id = null;
  // the File's date goes along: the app keeps it, and a file of the same name, size and date already there answers at the first piece (nothing sent again)
  const q = blob.lastModified ? { mtime: blob.lastModified } : {};
  for (let off = 0; off === 0 || off < blob.size; off += CHUNK) {
    // bytes, not a Blob: WKWebView (macOS) hands a custom-scheme handler an empty body for a Blob
    const piece = new Uint8Array(await blob.slice(off, off + CHUNK).arrayBuffer());
    const j = await (await post("lr/upload", { name: nm, off, total: blob.size, ...q }, piece)).json();
    if (j.id) { id = j.id; break; }
  }
  if (!id) throw JSON.stringify({ error_key: "err.file.unknown", params: { detail: "upload" } });
  return id;
}

// the members of a dataset (`[{ name, blob }]`, the Files of the window) as `[{ name, fid }]`; a member sent as bytes is named by its path in the picked
// folder (`/` -> `~`), so the MSScan.bin of two .D folders are two files
const members = list => Promise.all(list.map(async x => ({ name: x.name, fid: await fileId(x.blob, (x.blob.webkitRelativePath || x.name).replace(/[\\/]/g, "~")) })));

// the File the bridge keeps for a file of the app: empty, with its number in `type` (the bridge only passes it back)
const stub = (name, id) => new File([], name, { type: tag(id) });

// The WASM worker does one thing at a time, in the order of the messages (a `reset` sent just before the `idxopen` of the new session cannot overtake it).
// The native engine answers from several threads, so the messages are put in a line here. These do not wait in it:
//  - the long ones that have a thread pool or a progress of their own (index builds, the mzML of a sample written on request), «Cancel» of the loading (lr_cancel),
//    which stops them, and the samples of a picked file (natsamples), which touch neither the list of files nor the engine;
//  - what opens a file (LOOSE): with 100 files these answers came one after the other behind everything else. A file that arrives says its place
//    (`turn`), so the app keeps the order of the list whatever ends first.
// An operation on the list itself (SESSION) waits for all that was sent before it, and what is sent after waits for it.
// Taken and dropped, never answered: nothing of the WASM worker's memory protocol applies here. There is no .wasm to compile and the native engine keeps its
// own memory, so the four messages `ordered()` sends first (rust-supervisor.js) would come back from the native `rpc` as operations it has not (#7642).
const DROPPED = new Set(["recycle", "module", "policy", "budget", "down"]);
const FREE = new Set(["lr_index", "lr_index_cen", "lr_cancel", "lr_warm", "nat2mzml", "mzml2cen", "mzpeak", "natscan", "natsamples", "lr_pepsearch", "lr_pepsearch_stop", "lr_pepsearch_csv", "lr_proteins", "lr_proteins_csv", "lr_proteins_file", "lr_dia", "lr_dia_csv"]);
const LOOSE = new Set(["lr_put", "lr_warm_claim", "lr_entry"]);
const SESSION = new Set(["lr_clear", "lr_boot", "lr_remove"]);
let line = Promise.resolve(), session = line, turn = Date.now();   // later than every place given in the runs before
const loose = new Set(), places = new Map();
onmessage = ev => {
  const m = ev.data;
  if (DROPPED.has(m.op)) return;
  if (FREE.has(m.op)) { handle(m); return; }
  if (SESSION.has(m.op)) { places.clear(); session = line = Promise.all([line, ...loose]).then(() => handle(m)); return; }
  if (!LOOSE.has(m.op)) { line = line.then(() => handle(m)); return; }
  if (m.op !== "lr_entry") {                                        // the page asks lr_warm_claim, then sends the same file with lr_put: one place for both
    m.turn = m.op === "lr_put" && places.get(m.name) || ++turn;
    if (m.op === "lr_put") places.delete(m.name); else places.set(m.name, m.turn);
  }
  const p = session.then(() => handle(m)).then(() => { loose.delete(p); });
  loose.add(p);
};

// The index build of `name` is one long native call: ask `idxprogress` now and then and pass it on as the `progress` messages the worker of the site sends
// (phase, share done, bytes or scans, and once the provisional TIC the page draws while the index is built). Returns the function that stops asking.
function indexWatch(id, name) {
  let busy = false;
  const t = setInterval(async () => {
    if (busy) return; busy = true;
    try {
      const p = await (await get("idxprogress", { name })).json(), scans = p.phase === "scans";
      // the TIC of a big .raw is ready before the first phase starts, and it is handed out once
      if (p.phase || p.tic) postMessage({ id, op: "progress", phase: p.phase || "open", frac: p.total ? p.done / p.total : 0, linear: scans, size: p.size, done: scans ? p.done : 0, total: scans ? p.total : 0, early_tic: p.tic ? { rt: p.tic.rt, tic: p.tic.tic, y: p.tic.tic } : undefined });
    } catch (_) { /* optional: the build goes on without its percent */ }
    busy = false;
  }, 100);
  return () => clearInterval(t);
}

/** the peptide search, the protein study and the peptides of DIA runs: one long native call, asked now and then how far it is */
async function pepSearch(id, m) {
  const fid = await fileId(m.blob);
  const poll = setInterval(async () => {
    try { const p = await (await post("rpc", undefined, JSON.stringify({ op: "lr_pepsearch_at" }))).json(); if (p.all || p.runs) postMessage({ id, op: "progress", ...p }); } catch (_) { /* optional */ }
  }, 300);
  try { return await (await post("rpc", undefined, JSON.stringify({ op: m.op, name: m.name, names: m.names, query: m.query, fid }))).text(); } finally { clearInterval(poll); }
}
async function handle(m) {
  const { id } = m;
  try {
    let buf = null, len = 0, n = 0, info = null, files = null;
    switch (m.op) {
      case "open": info = await (await get("open", { slot: m.slot, id: await fileId(m.blob) })).text(); break;
      case "nat2mzml": case "mzml2cen": case "mzpeak": {                                                              // «Download .mzML» of a sample of a maker's file: written on the disk by the native side, saved from there
        // one long native call: ask now and then how far it has got (`id` of the message is the number the native side keeps the progress under)
        const poll = setInterval(async () => {
          try { const p = await (await get("rawprogress", { id })).json(); if (p.scansTotal) postMessage(m.op === "mzpeak" ? { id, op: "progress", pc: p.scans } : { id, op: "progress", written: p.written, scans: p.scans, scansTotal: p.scansTotal }); } catch (_) { /* optional */ }
        }, 300);
        let out;
        try { out = await (await post("rpc", undefined, JSON.stringify({ op: m.op, name: m.name, pid: id, compression: m.compression || "standard", dad_delay: m.dad_delay, dad: m.dad, title: m.title, mzml: m.mzml }))).json(); } finally { clearInterval(poll); }
        if (out.none) { postMessage({ id, op: m.op, none: true }); return; }          // mzml2cen: no profile spectrum, nothing to reduce
        postMessage({ id, op: m.op, n: 0, parts: [], tid: out.id, size: out.size, dad_delay: out.dad_delay });      // dad_delay: the evidence of an asked detector delay
        return;
      }
      case "lr_pepsearch": case "lr_proteins": case "lr_dia": info = await pepSearch(id, m); break;
      case "close": await get("close", { slot: m.slot }); await post("rpc", undefined, JSON.stringify({ op: "close", slot: m.slot })); break;
      case "reset": await get("reset"); await post("rpc", undefined, JSON.stringify({ op: "reset" })); break;
      case "crash": throw new Error("crash hook");                                    // test hook: the supervisor must recover
      case "tic": case "xic": case "spectra": {
        const q = m.op === "tic" ? { slot: m.slot, level: m.level, px: m.px || 0 }
          : m.op === "xic" ? { slot: m.slot, level: m.level, mz: m.mz, tol: m.tol, px: m.px || 0 }
          : { slot: m.slot, level: m.level, i0: m.i0, i1: m.i1, bin: m.bin };
        buf = await (await get(m.op, q)).arrayBuffer();
        len = buf.byteLength / 8;
        n = m.op === "spectra" ? len : len / 2;                                       // a trace is [rt(n), y(n)]
        break;
      }
      default: {                                                                      // every other operation of the page: the native `rpc`
        const p = {};
        for (const [k, v] of Object.entries(m)) if (k !== "id" && k !== "blob" && k !== "nat" && k !== "members") p[k] = v;
        if (m.nat) p.nat = { key: m.nat.key, c: m.nat.c, id: m.nat.id, centroid: m.nat.centroid, members: await members(m.nat.members) };      // a sample of a maker's file: its members stay on the disk
        else if (m.blob) p.fid = await fileId(m.blob, m.op === "lr_put" || m.op === "lr_warm" || m.op === "lr_warm_claim" ? m.name : undefined);
        if (m.op === "natsamples" || m.op === "natsame") p.members = await members(m.members);
        if (m.op === "natlabels") p.members = m.members;                              // the samples to name, plain `{ file, id, sample }`: no Blob among them
        if (m.op === "idxopen") tileName.set(m.slot, m.name);
        if (m.op === "lr_metodo_m") {                                                 // the files of a *.m folder: one buffer as base64, the lengths as a list
          let bin = ""; for (let i = 0; i < m.data.length; i += 0x8000) bin += String.fromCharCode(...m.data.subarray(i, i + 0x8000));
          p.data = btoa(bin); p.lens = Array.from(m.lens);
        }
        if (m.op === "pfas") { p.table = new TextDecoder().decode(m.table); p.names = m.slots.map(k => tileName.get(k) || ""); }       // the CSV of the features as text; the file of each slot, by the name it was opened under
        if (m.op === "msngrafo") p.name = tileName.get(m.slot) || "";
        const seen = m.op === "lr_index" ? indexWatch(id, m.name) : null;
        let r; try { r = await post("rpc", undefined, JSON.stringify(p)); } finally { if (seen) seen(); }
        if (m.op === "scanbin" || m.op === "natscan") {                              // natscan: one scan straight from the file, before its index (early.rs)
          buf = await r.arrayBuffer(); len = buf.byteLength; n = len;
          postMessage({ id, op: m.op, n, info: null, buf: len ? buf : null, len }, len ? [buf] : []);
          return;
        }
        if (m.op === "natsrm") {                                                      // the traces as bytes, as the worker of the site gives them
          const b = new Uint8Array(await r.arrayBuffer());
          postMessage({ id, op: m.op, srm: b.length ? b : null }, b.length ? [b.buffer] : []);
          return;
        }
        if (m.op === "natxic") {                                                      // [state, scans read, scans, n, rt(n), y(n)] as doubles, like the worker of the site; nothing: not a maker's sample
          buf = await r.arrayBuffer(); len = buf.byteLength / 8;
          postMessage({ id, op: m.op, n: len ? new Float64Array(buf, 24, 1)[0] : 0, info: null, buf: len ? buf : null, len }, len ? [buf] : []);
          return;
        }
        if (m.op === "idxxicbin") {                                                   // [rt(n), y(n)] as doubles, like the worker of the site
          buf = await r.arrayBuffer(); len = buf.byteLength / 8; n = len / 2;
          postMessage({ id, op: m.op, n, info: null, buf: len ? buf : null, len }, len ? [buf] : []);
          return;
        }
        info = await r.text();
        if (m.op === "lr_boot") files = JSON.parse(info).map(f => [f.name, stub(f.name, f.id)]);
        else if (m.op === "lr_put") files = [[m.name, stub(m.name, JSON.parse(info).id)]];
        else if (m.op === "lr_warm_claim") { const j = JSON.parse(info); if (j.hit) files = [[m.name, stub(m.name, j.id)]]; }
      }
    }
    postMessage({ id, op: m.op, n, info, buf, len, files }, buf ? [buf] : []);
  } catch (e) {
    const text = typeof e === "string" ? e : String(e && e.message || e);
    postMessage({ id, op: m.op, error: text, fatal: !(typeof e === "string" && e.startsWith("{")) });
  }
}
postMessage({ op: "ready" });
