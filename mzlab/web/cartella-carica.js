// @ts-strict
"use strict";
// Loading a whole folder (docs/agenti/data.md): a folder chosen with the «Load a folder» button (input webkitdirectory) or dropped on the start box is read
// recursively and every compatible file in it goes through the usual upload(); the others are only counted. Files keep the folder they came from (`dir`): a
// .wiff and its .wiff.scan are paired only inside the same folder, and two files with the same name in different folders are told apart.
// The pure parts (dir, kind, split, pairKey, uniqueNames, readEntries) have no DOM and are tested in node (tests/test_cartella_carica.py).

// members of a .D run (Agilent, Bruker): dropped without their folder they cannot be read as a run
const LOOSE_D = /^(MSScan\.bin|MSPeak\.bin|MSProfile\.bin|analysis\.(tdf|tsf|baf|yep)(_bin)?|.+\.(ms2spectrum|msframe|mzcalib|timscalib|globalmetadata)\.(parquet|bin))$/i;
const CART_CAP = 16;
const cartCall = (o, m, ...a) => new Promise((ok, ko) => o[m](...a, ok, ko));
// The entries are read in parallel (one IPC per file in the desktop app) with at most CART_CAP calls in flight; each walk returns its own array and the
// arrays are flattened in order, so the result is the same as a sequential walk (uniqueNames depends on that order). One unreadable entry rejects the walk.
async function cartWalkEntries(entries, onFile, HIDDEN, setDir, base = "") {
  let live = 0, done = 0, failed = false;
  const waiting = [];
  // a freed slot goes straight to the first waiter, so the count never passes CART_CAP
  const slot = async () => { if (live < CART_CAP) live++; else await new Promise(r => waiting.push(r)); };
  const free = () => { const w = waiting.shift(); if (w) w(); else live--; };
  const limited = async (o, m) => { await slot(); try { if (failed) return []; return await cartCall(o, m); } catch (x) { failed = true; throw x; } finally { free(); } };
  async function walk(e, d) {
    if (e.isFile) { if (HIDDEN(e.name)) return []; const f = setDir(await limited(e, "file"), d); if (onFile) onFile(++done); return [f]; }
    if (!e.isDirectory || HIDDEN(e.name)) return [];
    const rd = e.createReader(), parts = [];
    for (;;) {                                  // readEntries gives the folder in batches until an empty one
      const batch = await limited(rd, "readEntries");
      if (!batch.length) break;
      parts.push(...batch.map(x => walk(x, d + e.name + "/")));
    }
    return (await Promise.all(parts)).flat();
  }
  return (await Promise.all(entries.map(e => walk(e, base)))).flat();
}
// A directory handle (File System Access API, «Open folder») seen as a FileSystemEntry: a pointed folder or folder dataset goes through the SAME walk and the same
// CartCarica.load() as a dropped one, so .D / .d / Waters .raw are told, grouped and reported (incomplete .D notice included) by one code path.
const cartEntry = h => h.kind === "directory"
  ? { isFile: false, isDirectory: true, name: h.name, createReader: () => { let done = false; return { readEntries: async (ok, ko) => { if (done) return ok([]); done = true; try { const l = []; for await (const [, e] of h.entries()) l.push(cartEntry(e)); ok(l); } catch (x) { ko(x); } } }; } }
  : { isFile: true, isDirectory: false, name: h.name, file: (ok, ko) => h.getFile().then(ok, ko) };
// the same file under another name: a file of the disk in the desktop app is a stub with no bytes, its number is in `type` and its real size is set apart (desktop-shim.js)
function cartRenamed(/** @type {File} */ f, /** @type {string} */ name) {
  const g = new File([f], name, { type: f.type, lastModified: f.lastModified });
  if (g.size !== f.size) Object.defineProperty(g, "size", { value: f.size });
  return CartCarica.setDir(g, CartCarica.dir(f));
}

// the stand-in of a run or file that cannot be read: it goes on with the batch and is a line of its notice (zip-open.js), which shows wherever the user is
function cartFailed(/** @type {string} */ name, /** @type {string} */ message) {
  return /** @type {File} */ (Object.defineProperty(new File([], name), "mzlabZipError", { value: JSON.stringify({ message }) }));
}

// ---- reading (DataTransferItem.webkitGetAsEntry): the entries must be taken in the drop event itself, before any await
function cartEntriesOf(dt) {
  const es = (dt?.items ? [...dt.items] : []).map(i => (i.kind === "file" && i.webkitGetAsEntry ? i.webkitGetAsEntry() : null)).filter(Boolean);
  return es.some(e => e.isDirectory) ? es : null;
}

/** @param {string[][]} batches */
function cartApplyBatch(batches) {
  if (batches.some(b => b.length)) {
    ST.order = AgilentD.batchRows(ST.files.map(x => x.name), ST.order || [], batches);
    sortFiles(); renderFiles();
  }
}

// converted copies of a folder: an mzML/mzXML whose run name is exactly that of a maker's file or run folder of the same batch, beside it, below it or in a folder «…mzML…»
// next to it. They stay on disk and open when chosen by hand; only a folder load leaves them out. `runs` are the grouped run folders ({name, root}).
function cartCopies(files, runs = []) {
  const CONVERTED = /\.(mzml|mzxml)(\.gz)?$/i, ORIGINAL = /\.(raw|wiff|d|lcd|qgd)$/i;
  const stem = n => n.replace(CONVERTED, "").replace(ORIGINAL, ""), parent = d => d.replace(/[^/]+\/$/, "");
  const at = new Map();                                   // run name -> folders that hold an original of it
  const add = (n, d) => at.set(stem(n), [...(at.get(stem(n)) || []), d]);
  for (const f of files) if (ORIGINAL.test(f.name)) add(f.name, CartCarica.dir(f));
  for (const r of runs) if (r.root) add(r.name, parent(r.root));
  return new Set(files.filter(f => CONVERTED.test(f.name) && (at.get(stem(f.name)) || []).some(d => {
    const own = CartCarica.dir(f);
    return own.startsWith(d) || (/mz.?x?ml[^/]*\/$/i.test(own) && d.startsWith(parent(own)));
  })));
}

const CartCarica = (() => {
  const OK = /\.(mzml(\.gz)?|mzxml(\.gz)?|mzdata(\.xml)?|mzmlb|mz5|imzml|ibd|mzpeak|cdf|nc|lcd|qgd|ms|uimf|mbi|h5|iarc|t2d|xms|sms|peg|smp|uep|it[am]x?|epos|pos|rhit|mcd|im|sac|datx|icp|op|bin|penx|trift|jpf|jsp|jdx|jcamp|spc|gaml|animl|mea(\.gz)?|qmp|ffc|fft|mzcal|mzdb|run|cal|gcd|unt|u2|arw|cmbx|ch|uv|dx|prm|dat|asc|res|result|dxf|cf|did|caf|scn|env|dam|exp|lcm|raw|wiff|wiff\.scan|yep|baf|zip)$|[^/]\.ms(scan|peak|profile)\.bin$/i;      // a .zip goes on as when it is given alone (zip-open.js)
  const HIDDEN = n => n[0] === "." || n === "__MACOSX";
  // by-products of the tools (msconvert logs, notes, temp files): skipped silently, never counted or reported
  const BYPRODUCT = /\.(log|txt|tmp|bak|ini|lnk)$|^(thumbs\.db|desktop\.ini)$/i;

  // folder of a file: «a/b/» (empty for a file chosen alone); webkitRelativePath starts with the chosen folder, a dropped entry sets `_dir` itself
  function dir(f) {
    if (typeof f._dir === "string") return f._dir;
    const p = f.webkitRelativePath || "";
    return p.slice(0, p.lastIndexOf("/") + 1);
  }
  function setDir(f, d) { Object.defineProperty(f, "_dir", { value: d, configurable: true }); return f; }
  const pairKey = (f, stem) => dir(f) + "\u0000" + stem.toLowerCase(), hiddenIn = f => dir(f).split("/").some(s => s && HIDDEN(s)) || HIDDEN(f.name);

  // compatible files go on, the others are counted
  function split(files, foreign = new Set()) {
    const ok = [], ignored = [];
    for (const f of files) if (!BYPRODUCT.test(f.name)) (OK.test(f.name) && !hiddenIn(f) && !foreign.has(f) ? ok : ignored).push(f);
    return { ok, ignored };
  }

  // two mzML/.dam with the same name in different folders: the second one gets the name of its folder («name (folder).mzML»); .wiff files keep their name (pairing)
  // (`known`: the files that already are a row of the list, givenRows of upload-helpers.js: they keep their name, so the usual notice says they are loaded)
  function uniqueNames(files, taken = [], known = new Map()) {
    const seen = new Set(taken.map(n => n.toLowerCase())), out = [];
    for (const f of files) {
      let name = f.name;
      if (!known.get(f) && !/\.(wiff|wiff\.scan)$/i.test(name)) {
        const m = /^(.+?)((?:\.(?:mz(?:ml|xml|data)|ms(?:scan|peak|profile)))?\.[^.]+)$/i.exec(name) || [null, name, ""], last = dir(f).split("/").filter(Boolean).pop() || "";
        for (let i = 1; seen.has(name.toLowerCase()); i++) name = `${m[1]} (${last || i}${last && i > 1 ? " " + i : ""})${m[2]}`;
        seen.add(name.toLowerCase());
      }
      out.push(name === f.name ? f : cartRenamed(f, name));
    }
    return out;
  }

  // the list `l` by the path `path(x)` of each entry, 2 before 10: the browser gives a folder in the order of the disk, which on macOS and Linux is none
  const inOrder = (l, path) => l.sort((a, b) => naturalCmp(path(a), path(b)));

  const readEntries = (entries, onFile, base = "") => cartWalkEntries(entries, onFile, HIDDEN, setDir, base);
  const rootName = (entries, files) => (entries && entries.length === 1 && entries[0].isDirectory ? entries[0].name : (files[0] && dir(files[0]).split("/")[0]) || "");
  // ---- page part (only where there is a DOM)
  function note(text) { const n = document.getElementById("cartinfo"); if (!n) return; n.textContent = text; n.hidden = !text; }
  async function load(files, name) {
    const wr = WatersRaw.group(files), ag = AgilentD.group(wr.rest), T = (k, p) => I18N.t(k, p), mm = AgilentD.groupMethods(ag.rest);
    // a Thermo sequence (.sld) of the folder is kept, not opened; a folder with nothing else opens it (drop-unico.js)
    const seqs = mm.rest.filter(f => /\.sld$/i.test(f.name) && !hiddenIn(f)), others = mm.rest.filter(f => !seqs.includes(f));
    const logs = others.filter(f => /^batchlog\.csv$/i.test(f.name) && /\.b\/$/i.test(dir(f)) && !hiddenIn(f));
    const foreign = await Promise.all(others.map(AgilentD.foreignMs)), { ok, ignored } = split(others, new Set(others.filter((_, i) => foreign[i]))), twins = cartCopies(ok, [...ag.runs, ...wr.runs]);     // Agilent .D, Bruker .d and Bruker flex folders are read by agilent-d.js, Waters .raw folders by waters-raw.js, .m method folders are held there
    const open = ok.filter(f => !twins.has(f));
    inOrder(open, f => dir(f) + f.name); for (const l of [ag.runs, wr.runs]) inOrder(l, r => r.root);
    const kept = mm.methods.filter(m => m.files.length), meth = kept.map(m => m.name); AgilentD.held.push(...kept);
    const skipped = ignored.length - logs.length;     // Batch logs are metadata, never standalone runs
    const ig = (twins.size ? " " + T("files.copies", { n: twins.size }) : "") + (skipped ? " " + T(skipped === 1 ? "cart.ignored.one" : "cart.ignored", { n: skipped }) : "") + (meth.length ? " " + T(meth.length === 1 ? "cart.method.one" : "cart.method", { n: meth.length, name: meth.join(", ") }) : "");
    const n = open.filter(f => !/\.ms\w+\.bin$/i.test(f.name)).length + ag.runs.length + wr.runs.length; if (seqs.length) SEQUENCES.give(seqs, !n && !meth.length && !skipped); if (!n && seqs.length && !meth.length && !skipped) { note(""); return; } if (!n) { note(meth.length ? ig.trim() : T("cart.none", { name }) + ig); return; }
    const msg = T(n === 1 ? "cart.found.one" : "cart.found", { n, name }) + ig; note(msg);
    if (ag.runs.length && typeof AVVIO !== "undefined" && !(await AVVIO.pronto())) return;
    const batches = logs.length ? await AgilentD.batchOrder(ag.runs, logs) : [];
    await upload([...uniqueNames(open, (ST.files || []).map(x => x.name), await givenRows(open)), ...await AgilentD.toMzml(ag.runs), ...await WatersRaw.toMzml(wr.runs)], null);
    cartApplyBatch(batches);
    if (!ig && document.getElementById("cartinfo")?.textContent === msg) note("");      // loaded: «n files to load» is done; the summary of the ignored files and later notices stay
  }
  function fromDrop(e, /** @type {(() => void) | undefined} */ done) {                // true when the drop was a folder (read and loaded here); the entries are taken before any await
    const es = cartEntriesOf(e.dataTransfer);
    if (!es) { const n = [...(e.dataTransfer?.files || [])].filter(f => LOOSE_D.test(f.name)).length; if (n) note(I18N.t("cart.loose", { n })); return false; }
    note(I18N.t("cart.reading", { n: 0 }));
    // a failure of the walk or of the load shows its message; done() runs either way
    readEntries(es, n => { if (n % 50 === 0) note(I18N.t("cart.reading", { n })); }).then(files => load(files, rootName(es, files))).catch(x => note(String(x.message || x))).then(() => { if (done) done(); });
    return true;
  }
  // a folder of the pointed list (a .D / .raw folder dataset): `base` is the folder it lies in, relative to the pointed root (the notice and the names read it)
  async function fromHandle(h, base) { note(I18N.t("cart.reading", { n: 0 })); const files = await readEntries([cartEntry(h)], null, base); await load(files, h.name); }
  async function fromInput(list) { const files = [...list]; await load(files, rootName(null, files)); }
  // files that come with their folders in ONE list (the desktop app gives a dropped, reopened or unzipped folder so): the ones of a folder go as a chosen folder does, so a .D or a Waters .raw is one sample; the loose ones go on as they are
  async function give(/** @type {File[]} */ list, into) {
    const inFolder = list.filter(f => dir(f)), loose = list.filter(f => !dir(f));
    if (loose.length) await upload(loose, into);
    if (inFolder.length) await load(inFolder, [...new Set(inFolder.map(f => dir(f).split("/")[0]))].join(", "));
  }
  return { give, copies: cartCopies, renamed: cartRenamed, failed: cartFailed, dir, setDir, pairKey, split, inOrder, byproduct: n => BYPRODUCT.test(n), uniqueNames, entriesOf: cartEntriesOf, readEntries, entryOfHandle: cartEntry, fromDrop, fromHandle, fromInput, note, load };
})();
if (typeof module !== "undefined") module.exports = CartCarica;
