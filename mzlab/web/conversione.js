// @ts-strict
// @ts-noany
"use strict";
// Thermo .raw and SCIEX .wiff -> mzML (rawToMzml, wiffToMzml of shell.js): the progress of the conversion and the download of the converted files. The DOM part first (only runs in the page), the pure helpers
// below (also run by node in tests/test_conversione.py). Classic script, loaded after i18n.js.

// the mzML files made in this page: mzML name -> Blob (with .mzlabId in the desktop app); they are what the program reads, so a saved copy opens without converting again
const CONV = {
  files: new Map(),
  compression: "standard", // «Download .mzML»: "standard" (zlib), "smallest" (zlib and MS-Numpress) or "none"; the same names as `convert --compression`
  nameBy: "file",          // «Name files by»: "file" (the name in the list) or "sample" (the sample name of the reader, from the route `mzml_names` of the engine: `convert --name sample`)
  meta: /** @type {Map<string, { members: { name: string, blob: Blob }[], c: number, id: number }>} */ (new Map()),   // list name -> the members and sample of a maker's file (NATIVO.sample): the reader's sample name is asked for when «sample name» is chosen
  renames: /** @type {Map<string, { out: string, note: string | null }>} */ (new Map()),                                // list name -> the name and note the route gave, for the files of `sig`
  notes: /** @type {string[]} */ ([]),   // the notes of the route (every automatic rename), shown under the choice
  sig: "",
  busy: /** @type {Promise<void> | null} */ (null),
  // rough size of the mzML as a fraction of the maker's file, by kind of compression (shown as an estimate before the conversion; the real size is shown after)
  RATIO: /** @type {Record<string, number>} */ ({ standard: 1, smallest: 0.55, none: 1.6 }),
  key(/** @type {string} */ name) { const d = this.delayOf(name); return this.compression + (d ? "@" + d : "") + (this.uvSpectra ? "+uv" : "") + ":" + name; }, uvSpectra: false, dad: "", delayOf(/** @type {string} */ n) { return this.dad ? /** @type {any} */ (window).CONVDAD.delayOf(this, n) : ""; }, told(/** @type {string} */ n, /** @type {Blob} */ b) { if (this.delayOf(n)) /** @type {any} */ (window).CONVDAD.note(n, b); },      // conv-dad.js
  // the estimate of the mzML files still to be written, "" when there is nothing to write
  estimate() {
    const todo = (typeof ST !== "undefined" && ST.files || []).filter((/** @type {Bag} */ x) => this.writes(x.name) && !this.made.has(this.key(x.name)));
    const total = todo.reduce((/** @type {number} */ a, /** @type {Bag} */ x) => a + (x.size || 0), 0) * (this.RATIO[this.compression] || 1);
    return total ? "≈ " + (total > 1e6 ? (total / 1e6).toFixed(1) + " MB" : Math.max(1, Math.round(total / 1e3)) + " kB") : "";
  },
  // the tooltip of each «Download mzML» button of the table (in place: the table is not drawn again)
  paintSizes() {
    document.querySelectorAll("#flist [data-dl]").forEach((/** @type {HTMLElement} */ b) => { const n = this.realSize(b.dataset.dl || ""); b.title = I18N.t("conv.dl.title") + (n ? ` (${n})` : ""); });
  },
  // the real size of the mzML already written for `name` (in the desktop app the file stays on the disk and its size comes from the native side)
  realSize(/** @type {string} */ name) {
    const b = this.held(name);
    const n = b ? b.size || /** @type {any} */ (b).mzlabSize || 0 : 0;
    return n ? (n > 1e6 ? (n / 1e6).toFixed(1) + " MB" : Math.max(1, Math.round(n / 1e3)) + " kB") : "";
  },
  made: new Map(),        // name -> mzML written on request for a sample of a maker's file (nativo.js)
  // name -> how the readers module wrote the mzML at the loading ({fam, mem, c}): the download is written again from there
  sources: /** @type {Map<string, { fam: string, mem: { name: string, blob: Blob }[], c: number }>} */ (new Map()),
  add(/** @type {string} */ name, /** @type {Blob} */ blob, /** @type {{ fam: string, mem: { name: string, blob: Blob }[], c: number } | undefined} */ src) { this.files.set(name, blob); if (src) this.sources.set(name, src); },
  // samples that left the list: their mzML and source go, so a later file of the same name is neither taken for them (NATIVO.cachedModulo) nor downloaded as them
  forget(/** @type {string[]} */ names) { for (const n of names) { this.files.delete(n); this.sources.delete(n); this.meta.delete(n); for (const k of [...this.made.keys()]) if (k.slice(k.indexOf(":") + 1) === n) this.made.delete(k); } },
  // the mzML the module wrote into conv/ is copied into the engine's store (files/) by the loading: the reference moves to that copy and conv/ lets its own go (else two copies of each sample)
  async settle(/** @type {string} */ name) {
    const b = this.files.get(name);
    if (!this.sources.has(name) || !(b instanceof File) || !/^[0-9a-z]+-[0-9a-z]+\.mzML$/.test(b.name) || !navigator.storage) return;      // the name shell.js moduloToMzml gave it in conv/
    try {
      const root = await (await navigator.storage.getDirectory()).getDirectoryHandle("mzlab"), copy = await (await (await root.getDirectoryHandle("files")).getFileHandle(name)).getFile();
      if (copy.size !== b.size) return;
      this.files.set(name, copy); await (await root.getDirectoryHandle("conv")).removeEntry(b.name);
    } catch (_) { /* not in the browser store (desktop), or already gone: the reference stays */ }
  },
  // the mzML ready for `name` in the chosen compression (the file of the loading carries the optical matrix for the UV panel: never the download of a sample of the module)
  held(/** @type {string} */ name) { return this.sources.has(name) ? this.made.get(this.key(name)) : this.files.get(name) || this.made.get(this.key(name)); },
  // whether the mzML of `name` in the chosen compression is written on request
  writes(/** @type {string} */ name) { return this.native().includes(name) || this.sources.has(name); },
  // the samples of the maker's files of this page: their mzML is written when it is asked for
  native() { const rb = typeof window !== "undefined" && window.MZLAB_RUST; return rb && rb.nativeNames ? rb.nativeNames() : []; },
  has(/** @type {string} */ name) { return this.files.has(name) || this.native().includes(name); },
  get size() { return new Set([...this.files.keys(), ...this.native()]).size; },
  // the mzML of a sample of a maker's file, written now into the box of the loading (a panel with the scans done and the cancel button); null if it was cancelled or failed
  async make(/** @type {string} */ name) {
    const src = this.sources.get(name);
    if (src) return this.again(name, src);
    const rb = window.MZLAB_RUST, box = document.getElementById("up");
    if (!rb || !rb.nativeToMzml || !rb.isNative(name) || !box) return null;
    const f = (typeof ST !== "undefined" && ST.files || []).find((/** @type {Bag} */ x) => x.name === name), g = await ConvUI.card(box, [1]), ui = g.start(1, name);
    try { const blob = await rb.nativeToMzml(name, f ? f.size : 0, (/** @type {Bag} */ p) => ui.update(p), g.signal, this.compression, this.delayOf(name), false, this.uvSpectra); ui.done(); g.end(); this.made.set(this.key(name), blob); this.told(name, blob); this.paintSizes(); return blob; }
    catch (e_) { const e = /** @type {Lanciato} */ (e_); if (e.cancelled) { ui.done(); g.end(); } else { ui.fail(e.json ? I18N.err(e.json).message : e.message); g.end(); } return null; }
  },
  // a sample the readers module converted at the loading, written again in the chosen compression, with the UV spectra when they are asked for: the file of
  // `mzlab-cli file convert --compression C` (conv.dad as the choice), as the download of a sample the engine reads; null if it was cancelled or failed
  async again(/** @type {string} */ name, /** @type {{ fam: string, mem: { name: string, blob: Blob }[], c: number }} */ src) {
    const M = window.LETTORI_MOD, box = document.getElementById("up");
    if (!M || !box) return null;
    const g = await ConvUI.card(box, [1]), ui = g.start(1, name), dest = `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}.mzML`;
    try {
      const blob = await M.toMzml(src.fam, src.mem, src.c, dest, (/** @type {Bag} */ p) => ui.update(p), g.signal, { dad: this.uvSpectra, compression: this.compression, .../^(sciex|thermo)$/.test(src.fam) && this.delayOf(name) && { dadDelay: this.delayOf(name) } });
      ui.done(); g.end(); this.made.set(this.key(name), blob); this.told(name, blob); this.paintSizes(); return blob;
    }
    catch (e_) { const e = /** @type {Lanciato} */ (e_); if (e.cancelled) { ui.done(); g.end(); } else { ui.fail(e.json ? I18N.err(e.json).message : e.message); g.end(); } return null; }
  },
  // the files that can be saved, in the order of the list; the samples of one maker's file by their number: they are ready in any order, and of two with one name the later one yields, as in the CLI
  listed() {
    const list = [...new Set([...this.files.keys(), ...this.native()])], id = (/** @type {string} */ n) => this.meta.get(n)?.id ?? 0, sets = /** @type {Map<string, string[]>} */ (new Map());
    const of = (/** @type {string} */ n) => { const m = this.meta.get(n)?.members[0]; return m ? m.name.split("/")[0] + ":" + m.blob.size : n; };
    for (const n of list) sets.set(of(n), [...sets.get(of(n)) || [], n]);
    for (const v of sets.values()) v.sort((a, b) => id(a) - id(b));
    return list.map(n => /** @type {string} */ (/** @type {string[]} */ (sets.get(of(n))).shift()));
  },
  // the name a file is saved under: its own, or with «sample name» the one the route gave
  nameOf(/** @type {string} */ name) { const r = this.nameBy === "sample" ? this.renames.get(name) : null; return r ? r.out : name; },
  // the names of every file as the engine gives them (`api/samples/mzml_names`, the function of `mzlab-cli file convert --name sample`): the page only tells it, per file, the file it came from, the sample
  // name the reader reports and the sample number; the cleaning, the clashes and the notes are the engine's. A file with no sample name (a plain mzML) keeps its name.
  async syncNames() {
    const list = this.listed(), sig = this.nameBy + "\n" + list.join("\n");
    if (this.busy) await this.busy;
    if (sig === this.sig) { if (this.notes.length) await this.paintNotes(); return; }
    this.sig = sig; this.renames = new Map(); this.notes = [];
    if (this.nameBy === "sample" && list.length) {
      this.busy = loadScript("m:conv-names.js").then(() => /** @type {any} */ (window).CONVNAMES.ask(this, list)).catch(() => null).finally(() => { this.busy = null; });      // never rejects (a second caller awaits it): null = conv-names.js did not load
      const ok = await /** @type {Promise<any>} */ (this.busy);
      if (ok === null) this.notes = [I18N.t("conv.nameby.load")]; if (!ok) this.sig = "";      // no names: the next save asks again
    }
    await this.paintNotes();
  },
  // the notes under the choice: conv-names.js paints them; when it could not be loaded the note is written here (nothing shown and nothing to clear: no-op)
  async paintNotes() {
    if (/** @type {any} */ (window).CONVNAMES) { /** @type {any} */ (window).CONVNAMES.paint(this); return; }
    const u = document.getElementById("cvnotes"); if (!u || (!this.notes.length && u.hidden !== false)) return;
    u.replaceChildren(...this.notes.map(t => { const li = document.createElement("li"); li.textContent = t; return li; })); u.hidden = !this.notes.length;
  },
  async setNameBy(/** @type {string} */ v) {
    this.nameBy = v === "sample" ? "sample" : "file"; this.sig = "";
    const s = /** @type {HTMLSelectElement | null} */ (document.getElementById("cvnameby")); if (s) s.value = this.nameBy;
    await this.syncNames();
  },
  // saves one: the system dialog in the desktop app, a normal download in the browser; resolves to false if the user cancelled or could not save
  async download(/** @type {string} */ name) {
    const off = typeof LAVORI !== "undefined" ? LAVORI.hold("convert") : () => {};      // leaving the page before the file is saved loses it: written, checked, named
    try { return await this.fetchOne(name); } finally { off(); }
  },
  async fetchOne(/** @type {string} */ name) {
    let blob = this.held(name);
    if (!blob && this.writes(name)) blob = await this.make(name);
    if (!blob) return false;
    if (!window.MZLAB_DESKTOP && !await this.valid(blob, name)) return false;
    await this.syncNames();
    const out = this.nameOf(name);
    if (window.MZLAB_DESKTOP) {
      if (blob.mzlabId == null) return false;
      const save = /** @type {any} */ (window).MZLAB_SAVE_MZML;
      if (save) {
        try { return !!(await save(blob.mzlabId, out)); }
        catch { /* Keep native errors, which may contain paths, out of the notice. */ }
      }
      const panel = document.getElementById("up");
      if (panel) {
        const note = document.createElement("div");
        note.className = "note"; note.setAttribute("role", "alert");
        note.textContent = save ? I18N.t("conv.dl.saveFailed") : I18N.t("conv.dl.needsApp");
        panel.appendChild(note); setTimeout(() => note.remove(), 12000);
      }
      return false;
    }
    saveBlob(blob, out, 60000);
    return true;
  },
  // the check of `mzlab-cli file convert` (the app makes it natively): an mzML the validator calls INVALID is not saved; each Blob is checked once
  checked: new WeakSet(),
  async valid(/** @type {Blob} */ blob, /** @type {string} */ name) {
    const M = window.LETTORI_MOD;
    if (this.checked.has(blob) || !M || !M.valida) return true;
    const j = JSON.parse(await M.valida(blob, name)).files[0], p = (j.problems || []).find((/** @type {Bag} */ x) => x.severity === "error");
    if (j.valid) { this.checked.add(blob); return true; }
    const n = document.getElementById("up"), d = document.createElement("div");
    d.className = "note"; d.setAttribute("role", "alert");
    d.textContent = I18N.err({ error_key: "err.file.mzmlInvalid", params: { detail: p ? `${p.code} at ${p.path}: ${p.message}` : "" } }).message;
    if (n) n.appendChild(d);
    return false;
  },
  // all of them, one after the other (a pause between browser downloads, a dialog each in the desktop app)
  // the icon of the download buttons (the label is the aria-label)
  ICON: '<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false"><path d="M8 2v8M4.5 7 8 10.5 11.5 7M3 13.5h10"/></svg>',
  // the small menu of the download icons: the formats the program writes (plain mzML, mzML with MS-Numpress, MGF, mzPeak); the compression of the advanced options follows an mzML pick. `name` null = all the files
  menu(/** @type {HTMLElement} */ anchor, /** @type {string | null} */ name) {
    document.querySelector(".dlmenu")?.remove();
    const m = document.createElement("div"); m.className = "dlmenu"; m.setAttribute("role", "menu"); m.setAttribute("aria-label", I18N.t(name == null ? "conv.dlall" : "conv.dl"));
    const close = (/** @type {boolean} */ back) => { m.remove(); document.removeEventListener("pointerdown", away, true); anchor.setAttribute("aria-expanded", "false"); if (back) anchor.focus(); };
    const away = (/** @type {Event} */ e) => { if (!m.contains(/** @type {Node} */ (e.target)) && !anchor.contains(/** @type {Node} */ (e.target))) close(false); };
    for (const [k, key] of [["standard", "conv.fmt.mzml"], ["smallest", "conv.fmt.numpress"], ["mgf", "conv.fmt.mgf"], ["mzpeak", "conv.fmt.mzpeak"]]) {
      const b = document.createElement("button"); b.type = "button"; b.className = "sec sm"; b.dataset.dlfmt = k; b.setAttribute("role", "menuitem"); b.textContent = I18N.t(key); if (k === "mzpeak" || k === "mgf") b.title = I18N.t(key + ".title");
      b.onclick = () => { close(true); this.saveAs(k, name); }; m.append(b);
    }
    m.onkeydown = (/** @type {KeyboardEvent} */ e) => {
      const it = [.../** @type {NodeListOf<HTMLElement>} */ (m.querySelectorAll("button"))], i = it.indexOf(/** @type {HTMLElement} */ (document.activeElement));
      if (e.key === "Escape") { e.preventDefault(); close(true); return; }
      if (e.key === "Tab") { close(true); return; }  // Let the browser continue from the trigger in either direction.
      const next = e.key === "Home" ? 0 : e.key === "End" ? it.length - 1 :
        e.key === "ArrowDown" ? (i + 1) % it.length : e.key === "ArrowUp" ? (i + it.length - 1) % it.length : -1;
      if (next >= 0) { e.preventDefault(); it[next].focus(); }
    };
    document.body.append(m); window.CLOSABLE?.add(m, () => close(true), anchor, { x: false }); anchor.setAttribute("aria-expanded", "true"); document.addEventListener("pointerdown", away, true);
    const r = anchor.getBoundingClientRect();
    PLACE.at(m, r.left, r.bottom + 4, r.top - 4, 8);
    /** @type {HTMLElement} */ (m.firstElementChild).focus();
  },
  // saves in the format picked in the menu (the advanced select and the estimate follow)
  async saveAs(/** @type {string} */ fmt, /** @type {string | null} */ name) {
    if (fmt === "mzpeak" || fmt === "mgf") { await loadScript("m:save-mzpeak.js"); return /** @type {any} */ (window).MZPEAK.save(name == null ? this.listed() : [name], fmt); }
    this.compression = fmt; const s = /** @type {HTMLSelectElement | null} */ (document.getElementById("cvcomp")); if (s) s.value = fmt;
    this.paintSizes(); const e = document.getElementById("cvest"); if (e) e.textContent = this.estimate();
    if (name == null) await this.downloadAll(); else await this.download(name);
  },
  async downloadAll() { await this.syncNames(); for (const n of this.listed()) { await this.download(n); if (!window.MZLAB_DESKTOP) await new Promise(r => setTimeout(r, 400)); } },
};

// desktop app: the mzML files the background queue (conv_queue.rs) makes of the maker's files of the list. State of each file: queued | run | done | failed | cancelled.
const CONVQ = {
  st: /** @type {Map<string, { state: string, error: string }>} */ (new Map()),
  timer: /** @type {any} */ (0),
  noted: false, stops: 0,
  on() { return typeof window !== "undefined" && !!window.MZLAB_DESKTOP && !!window.MZLAB_RUST && !!window.MZLAB_RUST.convQueue; },
  /** @param {string} op @param {string} [name] */ async call(op, name) {
    let j = null; try { j = await window.MZLAB_RUST.convQueue(op, name); } catch (_) { /* the queue is optional: the file loads without it */ }
    if (!j) return;
    // the memory budget runs fewer conversions at once than the default: said once, calmly (the same text mzlab-cli file convert prints)
    if (j.notice && !this.noted) { this.noted = true; const box = document.getElementById("up"); if (box) { const d = document.createElement("div"); d.className = "note"; d.setAttribute("role", "status"); d.textContent = I18N.t(j.notice.key, j.notice.params); box.appendChild(d); setTimeout(() => d.remove(), 12000); } }
    const prev = [...this.st];
    this.st = new Map(j.jobs.map((/** @type {Bag} */ x) => [x.name, { state: x.state, error: x.error }]));
    const next = [...this.st];
    if (next.length !== prev.length || next.some(([n, v], i) => n !== prev[i][0] || v.state !== prev[i][1].state || v.error !== prev[i][1].error)) CONVROWS.paint();
  },
  // a maker's file was loaded: its mzML is made in the background, once every file is read and open (the conversions read the same disk)
  add(/** @type {string} */ name) {
    if (!this.on() || !window.MZLAB_RUST.isNative(name)) return;
    const n = this.stops; idle().then(() => OPENNOW.idle()).then(() => { if (n === this.stops) this.call("conv_add", name).then(() => this.poll()); });      // «Cancel» meanwhile: not asked
  },
  poll() {
    if (this.timer) return;
    this.timer = setInterval(async () => {
      await this.call("conv_list");
      if (![...this.st.values()].some(x => x.state === "queued" || x.state === "run")) { clearInterval(this.timer); this.timer = 0; }
    }, 1500);
  },
  stop() { this.stops++; return this.call("conv_cancel"); },
  ready() { return [...this.st.values()].some(x => x.state === "done"); },
  // the text beside a file of the list; "" while nothing is known
  label(/** @type {string} */ name) {
    const s = this.st.get(name); if (!s) return "";
    return s.state === "done" ? I18N.t("conv.q.done") : s.state === "failed" ? I18N.t("conv.q.fail", { msg: DIAG.pulisci(s.error, 160) }) : s.state === "cancelled" ? "" : I18N.t(s.state === "run" ? "conv.q.run" : "conv.q.wait");
  },
  // one folder, one click: every ready mzML goes there (the body is conversione-carta.js)
  async saveAll() { await loadScript("m:conversione-carta.js"); await /** @type {any} */ (window).CONVSAVEALL(); },
};

// the files being read, converted and indexed (the samples of a maker's file, the files a module converts), as rows of the list of the files (index.html renderFiles) from the moment
// they are known until the user closes them (the running ones in the table, the ended ones in a list under it): { name, state, pc, sub, t0, seen, ... }. Running states: "open" (pair found, reading its .wiff), "wait" (queued), "run" (converting, pc),
// "conv" (converted, waits for the index), "index" / "nread" / "nopen" / "nscan" / "nchrom" (indexing, pc; sub = {done, total} scans). Final states, which stay: "done" (scans, secs),
// "fail" (msg, diag: DIAG with the trace of the loading, «Details» and «Copy diagnosis»), "cancel". A change of state draws the list again; a new percentage only moves the bar of its
// row. The rows are drawn in the side list
// (upload-rows.js); the work area has no heading nor row of the loading.
const CONV_FINAL = ["done", "fail", "cancel"];
/** the notices of a file read whole: shown on its row though no scan is missing */
const CONV_NOTES = ["conv.row.arrayWidth", "conv.row.headerRebuilt", "conv.row.recalibration", "conv.row.massCal", "conv.row.watersCalibration", "conv.row.settingsCut", "conv.row.trailerLost", "conv.row.noIndex", "conv.row.checksum", "conv.row.memberMissing", "conv.row.textCopy", "conv.row.cutEnd", "conv.row.profileReduced"];
// what the summary counts apart, in this order: the kinds of file (`kind` of the file entry, "mixed" for a file of more parts), then the rows that did not load
const CONV_SUM = /** @type {Record<string, string>} */ ({ full: "conv.sum.full", ms2: "conv.sum.ms2", mrm: "conv.sum.mrm", infusion: "conv.sum.infusion", mixed: "conv.sum.mixed", other: "conv.sum.other", fail: "conv.sum.fail", cancel: "conv.sum.cancel" });
const CONVROWS = {
  /** @type {ConvRow[]} */
  rows: [],
  /** @type {null | (() => void)} */
  onCancel: null,
  // files removed with × while they loaded: upload() and upload0() (shell.js) leave them out
  skip: /** @type {Set<string>} */ (new Set()),
  liveN: "",
  pq: false,
  // order of arrival of the files (name -> number), the order of the rows of the loading table until the user edits a value (thaw)
  pos: /** @type {Map<string, number>} */ (new Map()),
  dirty: /** @type {Set<any>} */ (new Set()),
  tq: /** @type {any} */ (0),
  rank(/** @type {string} */ name) { const k = this.pos.get(name); return k == null ? -1 : k; },
  thaw() { this.pos.clear(); },
  find(/** @type {string} */ name) { return this.rows.find(r => r.name === name); },
  running() { return this.rows.filter(r => !CONV_FINAL.includes(r.state)); },
  // a row; `mem` describes the members without their names (".wiff 1.2 MB + .wiff.scan 57.0 MB", for the diagnosis)
  add(/** @type {string} */ name, /** @type {string} */ state, /** @type {string | undefined} */ mem) {
    const r = this.find(name), now = Date.now();
    if (r && !CONV_FINAL.includes(r.state) || this.skip.has(name)) return;
    if (r) this.rows.splice(this.rows.indexOf(r), 1);
    if (!this.pos.has(name)) this.pos.set(name, this.pos.size);
    this.rows.push({ name, state, pc: null, sub: null, t0: now, seen: now, tr: [`0.0 s ${state}`], last: "", mem: mem || "" });
    this.paint();
  },
  // `det` = bytes { done, total } of a download or a copy; `sub` = scans { done, total }. A row of a loading (`base`) never goes back; `pc` null (queued) shows no percent and the bar keeps `bar`, the last one
  set(/** @type {string} */ name, /** @type {string} */ state, /** @type {number | null | undefined} */ pc, /** @type {{ done: number, total: number } | null | undefined} */ sub, /** @type {{ done: number, total: number } | null | undefined} */ det) {
    const r = this.find(name); if (!r || CONV_FINAL.includes(r.state)) return;
    if (r.mono && pc != null) pc = Math.max(pc, r.pc || 0, r.floor || 0);
    const was = r.state, was_pc = r.pc, was_sub = r.sub ? r.sub.done : -1, now = Date.now();
    r.state = state; if (was === "choose" && state !== "choose") r.t0 = now; r.pc = pc == null ? null : pc; if (r.pc != null) r.bar = r.pc; if (sub !== undefined) r.sub = sub && sub.total ? sub : null; if (det !== undefined) r.det = det && det.total ? det : null;
    if (was !== state || was_pc !== r.pc || (r.sub ? r.sub.done : -1) !== was_sub || det) r.seen = now;
    if (was !== state) { (r.tr = r.tr || []).push(`${((now - (r.t0 || now)) / 1000).toFixed(1)} s ${state}${r.pc == null ? "" : " " + r.pc + "%"}`); this.fill(r); } else if (r.seen === now) this.queue(r);
  },
  // at most one repaint of the bars every 100 ms: the first change goes at once, the others of the window together at its end
  queue(/** @type {ConvRow} */ r) {
    this.dirty.add(r);
    if (this.tq) return;
    const go = () => { const d = [...this.dirty]; this.dirty.clear(); for (const x of d) this.fill(x); };
    // every window that ends with changes flushes them and opens the next one, so a change is never left waiting for the clock tick
    const arm = () => { this.tq = setTimeout(() => { this.tq = 0; if (this.dirty.size) { go(); arm(); } }, 100); };
    go(); arm();
  },
  // the part of the bar already done (the download of an example file): the next phase starts from here
  base(/** @type {string} */ name, /** @type {number} */ pc) { const r = this.find(name); if (r) { r.floor = Math.max(pc, r.floor || 0); r.mono = true; } },   // never lower: the loading starts base(0) after the download set 40
  // the last message of the worker, for the diagnosis
  note(/** @type {string} */ name, /** @type {string | number} */ text) { const r = this.find(name); if (r) r.last = String(text).slice(0, 200); },
  // the end of a row: "done" ({ scans }), "fail" ({ msg, diag }) or "cancel"; it stays until «Close», the next loading or the removal of its file
  finish(/** @type {string} */ name, /** @type {string} */ state, /** @type {Bag | undefined} */ extra) {
    const r = this.find(name); if (!r || CONV_FINAL.includes(r.state)) return;
    const now = Date.now(); r.secs = (now - (r.t0 || now)) / 1000; Object.assign(r, extra || {});
    if (state === "done" && typeof window !== "undefined") r.short = /** @type {any} */ (window).MZLAB_LR?.short?.get(name) || 0;      // listed scans that are not whole
    (r.tr = r.tr || []).push(`${r.secs.toFixed(1)} s ${state}`); r.state = state; r.seen = now;
    if (state === "done") CONVQ.add(name);
    // A row can finish without repainting the workspace. Retire its pending scans before the next reply.
    else if ((state === "cancel" || state === "fail") && typeof window !== "undefined") /** @type {any} */ (window).TICPROV?.sync();
    if (r.diag) r.diag.dettagli.trace = this.trace([r]);
    if (this.liveN) this.ready();   // the head is drawn only while something runs: the end of the last file is announced from here
    if (this.running().length) this.fill(r); else this.paint();
  },
  drop(/** @type {string} */ name) { const i = this.rows.findIndex(r => r.name === name); if (i >= 0) { const [r] = this.rows.splice(i, 1); if (this.liveN && !CONV_FINAL.includes(r.state)) this.ready(); this.paint(); } },
  // the rows that ended go away (a new loading, «Close», «Remove all files»)
  clearDone() { const n = this.rows.length; this.rows = this.running(); if (n !== this.rows.length) this.paint(); },
  // the ended row of a removed file goes with it: the summary keeps no line for a file no longer in the list
  dropEnded(/** @type {string} */ name) { const r = this.find(name); if (r && CONV_FINAL.includes(r.state)) this.drop(name); },
  // the table is drawn again at most once per task, however many rows change together (a whole batch is added in one loop); the rows themselves change in place (fill)
  paint() {
    if (this.pq) return;
    this.pq = true;
    Promise.resolve().then(() => { this.pq = false; this.draw(); });
  },
  draw() { if (typeof renderFiles === "function") renderFiles(); },
  label(/** @type {ConvRow} */ r) {
    const whole = (r.scans || 0) - (r.note === "conv.row.noEvent" ? 0 : r.short || 0);      // the scans listed but not whole are among the `missing`
    if (r.state === "done") return (r.cached ? I18N.t("conv.row.cached", { scans: I18N.fix(r.scans || 0, 0) }) : I18N.t("conv.row.done", { scans: I18N.fix(r.scans || 0, 0), secs: I18N.fix(r.secs || 0, 1) })) + (CONV_NOTES.includes(r.note || "") && !r.missing ? " · " + I18N.t(r.note, { read: I18N.fix(r.scans || 0, 0), declared: I18N.fix(r.scans || 0, 0) }) : "") + (r.missing ? " · " + I18N.t(r.note || "conv.row.missing", { read: I18N.fix(whole, 0), declared: I18N.fix(whole + r.missing, 0), n: I18N.fix(r.missing, 0) }) + (r.note === "conv.row.detectorLost" ? "" : " · " + I18N.t("conv.row.readpct", { percent: I18N.fix(Math.round(whole * 1000 / (whole + r.missing)) / 10, 1) })) : "");
    if (r.state === "fail") return r.msg || "";
    const T = (/** @type {string} */ k, /** @type {any} */ p) => I18N.t(k, p), mb = (/** @type {number} */ v) => I18N.fix(v / 1e6, 1);
    if ((r.state === "get" || r.state === "load") && r.det) return T(r.state === "get" ? "conv.row.getmb" : "conv.row.loadmb", { done: mb(r.det.done), total: mb(r.det.total) });
    if (r.sub && (r.state === "nscan" || r.state === "index")) return T("conv.row.readn", { done: I18N.fix(r.sub.done, 0), total: I18N.fix(r.sub.total, 0) });
    const lab = T(convRowKey(r.state), { pc: r.pc == null ? 0 : r.pc });
    return r.sub ? `${lab} · ${T("conv.row.scans", { done: I18N.fix(r.sub.done, 0), total: I18N.fix(r.sub.total, 0) })}` : lab;
  },
  // the short state of a row, always the same size: a word for the phase, the percent (or the scans of a finished file). The long text (MB, scans, «no news for…») is the title and the aria-label
  short(/** @type {ConvRow} */ r) {
    const T = (/** @type {string} */ k) => I18N.t(k);
    if (r.state === "done") return { txt: T(r.cached ? "conv.st.cached" : "conv.st.done"), num: I18N.fix(r.scans || 0, 0) };
    if (r.state === "fail") return { txt: r.msg || T("conv.st.fail"), num: "" };
    if (r.state === "cancel") return { txt: T("conv.st.cancel"), num: "" };
    return { txt: T(convStKey(r.state)), num: r.pc == null ? "" : r.pc + "%" };
  },
  // a new percent of `r`: the side list redraws its row (upload-rows.js wraps this), here only the count and the buttons
  fill(/** @type {ConvRow} */ r) { void r; this.head(); },
  // the count of the side list (upload-rows.js) and the buttons that appear while the loading goes on: they only change what they show, the space is always there
  head() {
    if (typeof document === "undefined") return;
    const h = document.querySelector("#fl-up [data-cvhead]"); if (h && this.running().length) { const t = this.ready(); if (h.textContent !== t) h.textContent = t; }
    const st = this.toolState();
    for (const k of Object.keys(st)) { const e = document.querySelector(`#flist [data-cvtool=${k}]`); if (e) this.show(e, st[k]); }
  },
  show(/** @type {Element} */ e, /** @type {boolean} */ on) { if (on) { e.removeAttribute("data-off"); e.removeAttribute("inert"); } else { e.setAttribute("data-off", ""); e.setAttribute("inert", ""); } },
  toolState() { return /** @type {Record<string, boolean>} */ ({ adv: CONV.native().length > 0, save: CONVQ.ready(), dl: !CONVQ.ready() && CONV.size > 1 }); },
  // the trace of the loading for the diagnosis: no file names (the rows are numbered), the members by extension and size, the phases with their times, the last message of the worker
  trace(/** @type {ConvRow[]} */ rows) {
    const nav = typeof navigator !== "undefined" ? /** @type {any} */ (navigator) : {}, now = Date.now();
    const L = [`device: ${nav.deviceMemory || "?"} GB, ${nav.hardwareConcurrency || "?"} cores${typeof window !== "undefined" && window.MZLAB_STIMA ? ", storage " + window.MZLAB_STIMA : ""}`];
    rows.forEach((/** @type {ConvRow} */ r) => {
      const k = this.rows.indexOf(r) + 1;
      const end = CONV_FINAL.includes(r.state), secs = end ? r.secs || 0 : (now - (r.t0 || now)) / 1000;
      L.push(`#${k || "?"} ${r.state}${r.pc == null ? "" : " " + r.pc + "%"}${r.sub ? ` scans ${r.sub.done}/${r.sub.total}` : ""}${r.scans ? ` scans ${r.scans}` : ""} · ${secs.toFixed(1)} s${end ? "" : ` · quiet ${((now - (r.seen || now)) / 1000).toFixed(1)} s`}${r.mem ? " · " + r.mem : ""}`);
      L.push(`  phases: ${(r.tr || []).join(", ")}`);
      if (r.last) L.push(`  last: ${r.last}`);
    });
    return L.join("\n");
  },
  // Announce changed file counts, not every percent.
  ready() {
    const n = this.rows.length, done = n - this.running().length, going = this.rows.some(r => r.state !== "choose");
    if (typeof document !== "undefined" && this.liveN !== done + "/" + n) {
      this.liveN = done + "/" + n;
      let el = document.getElementById("cvlive");
      if (!el) { el = document.createElement("div"); el.id = "cvlive"; el.className = "sr-only"; el.setAttribute("role", "status"); el.setAttribute("aria-live", "polite"); document.body.appendChild(el); }
      el.textContent = n ? I18N.t("load.prog.count", { done, n }) : "";
    }
    return !going ? I18N.t("conv.row.choosing") : n > 1 ? I18N.t("load.prog.count", { done, n }) : "";
  },
  // the bar over the table: the buttons of the converted files and the options. It is always there while a table is, so nothing appears or goes away at the phases; what is not
  // needed is invisible (data-off) and cannot be reached
  tools() {
    /** @param {string} k @param {Bag} [p] */ const T = (k, p) => I18N.t(k, p);
    const st = this.toolState(), off = (/** @type {boolean} */ on) => (on ? "" : " data-off inert");
    return `<div class="cvtool"><div class="cvr2"><details class="muted sm" id="advconv" data-cvtool="adv"${off(st.adv)}><summary>${T("conv.adv")}</summary><label>${T("conv.comp")} <select id="cvcomp">${[["standard", T("conv.comp.standard")], ["smallest", T("conv.comp.smallest")], ["none", T("conv.comp.none")]].map(([k, t]) => `<option value="${k}"${CONV.compression === k ? " selected" : ""}>${t}</option>`).join("")}</select></label> <button type="button" class="hq" data-help="compressione" title="${I18N.t("common.help")}" aria-label="${I18N.t("common.help")}">?</button> <span id="cvest" class="muted" aria-live="polite">${CONV.estimate()}</span>` +
      `<br><label>${T("conv.nameby")} <select id="cvnameby" title="${T("conv.nameby.title")}">${[["file", T("conv.nameby.file")], ["sample", T("conv.nameby.sample")]].map(([k, t]) => `<option value="${k}"${CONV.nameBy === k ? " selected" : ""}>${t}</option>`).join("")}</select></label><span id="cvdad" hidden></span></details>` +
      `<button type="button" class="sec sm" id="saveall" data-cvtool="save"${off(st.save)} title="${T("conv.q.saveTitle")}">${T("conv.q.save")}</button><button type="button" class="sec sm dlic" id="dlall" data-cvtool="dl"${off(st.dl)} aria-haspopup="menu" aria-label="${T("conv.dlall")}" title="${T("conv.dlall")}">${CONV.ICON}</button><button type="button" class="sec sm" id="rmall">${T("load.table.removeAll")}</button></div><div role="status" aria-live="polite"><ul class="muted sm" id="cvnotes" hidden></ul></div></div>`;
  },
  // the table of the loading: the columns have a fixed width from the first row, so no phase moves them; `head` = the row of headings, `body` = the rows, `conc` = the concentration column is there
  table(/** @type {string} */ head, /** @type {string} */ body, conc = true, extra = 0, time = true, order = false) {
    // the narrowest table: 140 px for the file names (the one column without a width) plus the widths of app-dialogs.css (.ldtab col); in less room the box scrolls
    const min = 140 + 64 + 128 + 128 + (time ? 148 : 0) + (conc ? 130 : 0) + 76 + 120 * extra + 114 + (order ? 76 : 0);
    return `<div class="ldwrap"><table class="ldtab" style="--ldmin:${min}px"><colgroup><col class="c-use"><col>${order ? '<col class="c-ord">' : ""}<col class="c-exp"><col class="c-typ">${time ? '<col class="c-tim">' : ""}${conc ? '<col class="c-con">' : ""}<col class="c-siz">${'<col class="c-x">'.repeat(extra)}<col class="c-act"></colgroup><thead>${head}</thead><tbody>${body}</tbody></table></div>`;
  },
  // the count of the ended rows by kind of file (full scan, MS2, MRM, infusion, mixed, other), the failed, cancelled and truncated ones, and the time from the first start to the last end
  /** @param {ConvRow[]} end */
  totals(end) {
    /** @param {string} k @param {Bag} [p] */ const T = (k, p) => I18N.t(k, p), by = new Map();
    const add = (/** @type {string} */ k) => by.set(k, (by.get(k) || 0) + 1);
    for (const r of end) add(r.state !== "done" ? r.state : /** @type {string} */ (r.kind) in CONV_SUM && r.kind !== "fail" && r.kind !== "cancel" ? /** @type {string} */ (r.kind) : "other");
    const parts = Object.keys(CONV_SUM).filter(k => by.has(k)).map(k => T(CONV_SUM[k], { n: I18N.fix(by.get(k), 0) }));
    const hit = end.filter((/** @type {ConvRow} */ r) => r.cached).length; if (hit) parts.push(T("conv.sum.cached", { n: I18N.fix(hit, 0) }));
    const miss = end.filter((/** @type {ConvRow} */ r) => r.missing).length; if (miss) parts.push(T("conv.sum.missing", { n: I18N.fix(miss, 0) }));
    const t0 = minOf(end.map((/** @type {ConvRow} */ r) => r.t0 || 0)), t1 = maxOf(end.map((/** @type {ConvRow} */ r) => (r.t0 || 0) + 1000 * (r.secs || 0)));
    return T("conv.sum.head", { n: I18N.fix(end.length, 0), parts: parts.join(", "), time: convElapsed(t1 - t0) });
  },
  // under the table only what needs attention: the error with «Details» and «Copy diagnosis», «Cancelled», a partial read (both with «Donate this file»); a loading that went well shows nothing; «Close» once nothing runs
  summary() {
    if (this.running().length) return "";
    const all = this.rows.filter(r => CONV_FINAL.includes(r.state)), end = all.filter(r => r.state !== "done" || r.missing || CONV_NOTES.includes(r.note || "")); if (!end.length) return "";
    /** @param {string} k @param {Bag} [p] */ const T = (k, p) => I18N.t(k, p);
    const li = end.map(r => {
      const lab = r.state === "cancel" ? T("conv.row.cancel") : this.label(r);
      return `<li data-cvrow="${esc(r.name)}" data-cvend="${r.state}"${r.missing ? ` data-cvmiss="${r.missing}"` : ""}>${esc(r.name)}: ${r.state === "fail" ? `<span class="fail" data-cvtxt>${esc(lab)}</span>${r.diag && typeof DIAG !== "undefined" ? DIAG.html(r.diag, esc, T) : ""}` : `<span data-cvtxt>${esc(lab)}</span>${r.missing && typeof DIAG !== "undefined" ? " " + DIAG.offertaHtml({ codice: "", causa: "partial", dettagli: { format: (/\.([A-Za-z0-9]{1,6})\b/.exec(r.name) || ["", "?"])[1].toLowerCase() } }, esc, T, "partial") : ""}`}</li>`;
    }).join("");
    return `<div class="cvsum" role="group" aria-label="${esc(T("conv.sum.aria"))}"><p class="sm" data-cvtot>${esc(this.totals(all))} <button type="button" class="sec sm" data-cvact="close">${T("common.close")}</button></p><ul class="sm">${li}</ul></div>`;
  },
  // the buttons of the summary, after renderFiles has drawn it in `el`
  wire(/** @type {HTMLElement} */ el) {
    /** @param {string} k @param {Bag} [p] */ const T = (k, p) => I18N.t(k, p), v = typeof window !== "undefined" ? window.MZLAB_VERSION : "";
    const x = el.querySelector("[data-cvact=close]"); if (x) x.onclick = () => this.clearDone();
    this.rows.forEach(r => { if (r.state !== "fail" || !r.diag) return; const li = [...el.querySelectorAll("[data-cvend=fail]")].find(x => /** @type {HTMLElement} */ (x).dataset.cvrow === r.name), dg = li && li.querySelector(".diag"); if (dg) DIAG.cabla(dg, r.diag, v, T); });
  },
};

// the stops of the conversions (CONVROWS rows, × on a side row cancels one file). The panel of a conversion asked from the table («Download .mzML» of a maker's
// sample, CONV.make) is conversione-carta.js, loaded on first use; the conversions of a loading (moduloToMzml) draw nothing here: their progress is the side list's.
const ConvUI = {
  /** @type {Map<string, AbortController>} */
  stops: new Map(),
  /** stops the conversion of `name` if one runs (× on its row of the side list); true if there was one */
  stop(/** @type {string} */ name) { const c = this.stops.get(name); if (c) c.abort(); return !!c; },
  /** one stop for the whole loading and one for each file, with nothing drawn; `signal`: the «Cancel» of the loading (shell.js cancelLoads) */
  group(/** @type {AbortSignal | undefined} */ signal) {
    const ctl = new AbortController(), stops = this.stops;
    if (signal) { if (signal.aborted) ctl.abort(); else signal.addEventListener("abort", () => ctl.abort(), { once: true }); }
    return {
      signal: ctl.signal,
      start(/** @type {number} */ i, /** @type {string} */ name) {
        void i; const c = new AbortController(), off = () => { if (stops.get(name) === c) stops.delete(name); };
        ctl.signal.addEventListener("abort", () => c.abort()); stops.set(name, c);
        return { signal: c.signal, update(/** @type {Bag} */ p) { void p; }, done: off, fail: off };
      },
      // the indexing of a converted file (shell.js upload) and the end of the loading: nothing to draw
      index(/** @type {string} */ name, /** @type {number} */ pc) { void name; void pc; },
      end() {},
    };
  },
  /** the panel of one conversion inside `box` (conversione-carta.js) */
  async card(/** @type {HTMLElement} */ box, /** @type {number[]} */ sizes) { await loadScript("m:conversione-carta.js"); return /** @type {any} */ (window).CONVCARD(box, sizes, this.stops); },
};

const convMB = (/** @type {number} */ b) => (b / 1048576).toFixed(b >= 1.048576e7 ? 0 : 1);

// progress message { scans, scansTotal } (scans converted / scans in the .raw, from its scan index; scansTotal is 0 or null while the container is being
// opened) plus { total, read, written } (bytes, for the numbers) or, while the desktop app hands the mzML over, { copied, size }.
// Phases of one file: reading (1/3: the container and its index), converting (2/3: scan by scan), indexing (3/3: the page builds the .mzidx, see index.html upload)
function convPhase(/** @type {Bag | null | undefined} */ p) {
  if (!p || p.copied == null && !p.scansTotal) return "reading";
  return "converting";
}
// fraction 0..1 of the conversion of one file (scans converted / scans); 0 while reading
function convFraction(/** @type {Bag | null | undefined} */ p) {
  if (!p) return 0;
  if (p.copied != null) return 1;
  if (p.pc != null) return p.pc / 100;
  return p.scansTotal ? Math.max(0, Math.min(1, p.scans / p.scansTotal)) : 0;
}
// whole percent 0..100 of the phase "converting" (scans converted / scans; bytes handed over while the desktop app passes the mzML); null while reading
function convPercent(/** @type {Bag | null | undefined} */ p) {
  if (!p) return null;
  if (p.copied != null) return p.size ? Math.min(100, Math.floor(100 * p.copied / p.size)) : null;
  return p.scansTotal || p.pc != null ? Math.floor(100 * convFraction(p)) : null;
}
// whole percent 0..100 of all the .raw files: the ones done count for their size, the one running for its fraction; `sizes` are the bytes of the .raw files
function convTotalPercent(/** @type {number[]} */ sizes, /** @type {number} */ i, /** @type {number} */ frac) {
  const all = sizes.reduce((/** @type {number} */ a, /** @type {number} */ b) => a + b, 0);
  if (!all) return null;
  const before = sizes.slice(0, i).reduce((/** @type {number} */ a, /** @type {number} */ b) => a + b, 0);
  return Math.min(100, Math.floor(100 * (before + sizes[i] * frac) / all));
}
// name of the mzML made from a .raw: "x.raw" -> "x.mzML"; when that name is taken (a real x.mzML in the same loading or already open) the extension
// stays in the key, "x.raw.mzML", so both files are listed. `taken`: names (any case) that are already in use.
function convName(/** @type {string} */ rawName, /** @type {Iterable<string> | null | undefined} */ taken) {
  const base = String(rawName).replace(/\.raw$/i, "");
  return freeMzml(base, ".raw", new Set([...(taken || [])].map(n => String(n).toLowerCase())));
}
// The name of a file as the list can hold it: "#" separates a file from its items ("x.mzML#MS1", lr.rs), the engine takes no `< > : " | ? *`, path sign or control
// character (`safeName`, lr.js); macOS and Linux allow them all in a file name. Spaces at the ends go too.
function plainName(/** @type {string} */ name) { return String(name).trim().replace(/[\x00-\x1f<>:"|?*\\/#]/g, "_"); }
// the name a file with such a sign enters under, null when it stays as it is. Both files of a .wiff pair get the same name (the list name of their samples is made
// later); another file takes a free name ("x_1_2.mzML"), `taken` = names in use (any case).
function signFree(/** @type {string} */ name, /** @type {Iterable<string> | null | undefined} */ taken) {
  const n = plainName(name);
  if (n === String(name)) return null;
  if (/\.wiff(\.scan)?$/i.test(n)) return n;
  const used = new Set([...(taken || [])].map(x => String(x).toLowerCase())), m = /^(.*?)((?:\.[A-Za-z0-9]+)?(?:\.gz)?)$/.exec(n) || [n, n, ""];
  let out = n;
  for (let i = 2; used.has(out.toLowerCase()); i++) out = m[1] + "_" + i + m[2];
  return out;
}
// "base.mzML", else "base<ext>.mzML", else "base_2<ext>.mzML", "base_3<ext>.mzML"...: a third file with the same name never takes the name of the second
function freeMzml(/** @type {string} */ base, /** @type {string} */ ext, /** @type {Set<string>} */ used) {
  if (!used.has((base + ".mzML").toLowerCase())) return base + ".mzML";
  for (let i = 1; ; i++) {
    const name = (i === 1 ? base : base + "_" + i) + ext + ".mzML";
    if (!used.has(name.toLowerCase())) return name;
  }
}
// name of the mzML of a sample of a SCIEX .wiff: its DATA name, else "x.mzML" or "x_s3.mzML" (sample number, for a sample without a name in a .wiff with several);
// a name taken by ANOTHER kind of file goes through the counter of freeMzml ("S.wiff.mzML"), as a .raw; `label` (the engine's `sample_labels`, the column of `features --sample`) replaces the cleaning for a file with several: the mzML is the label without its extension, "#" as "_" (`plainName`)
function wiffName(/** @type {string} */ stem, /** @type {number | string} */ sample, /** @type {boolean} */ several, /** @type {Iterable<string> | null | undefined} */ taken, /** @type {string | null | undefined} */ sampleName, /** @type {string | null | undefined} */ label) {
  if (label) return freeMzml(label.replace(/\.[^.]*$/, "").replace(/#/g, "_"), ".wiff", new Set([...(taken || [])].map(n => String(n).toLowerCase())));  const nm = sampleName == null ? null : String(sampleName);
  // the reader names a lone sample without a DATA name "<file> #<number>" (names.rs): the extension as the file has it, the number of the container
  const given = nm != null && !(nm.startsWith(stem) && /^\.wiff #\d+$/i.test(nm.slice(stem.length)));
  const clean = given ? String(nm).trim().replace(/[/\\:*?"<>|#]/g, "_").slice(0, 120) : "";
  const used = new Set([...(taken || [])].map(n => String(n).toLowerCase()));
  const base = clean || (several ? stem + "_s" + sample : String(stem));
  return freeMzml(base, ".wiff", used);
}
// the short word of the state of a row (CONVROWS.short): the phase without numbers
function convStKey(/** @type {string} */ state) { return /** @type {Record<string, string>} */ ({ choose: "conv.st.choose", open: "conv.st.open", nopen: "conv.st.open", get: "conv.st.get", load: "conv.st.load", idx: "conv.st.index", index: "conv.st.index", wait: "conv.st.wait", engine: "conv.st.engine", run: "conv.st.run", conv: "conv.st.conv", nread: "conv.st.read", nscan: "conv.st.scans", nchrom: "conv.st.chrom" })[state] || "conv.st.wait"; }
// the text key of the state of a row of the files being converted (CONVROWS)
function convRowKey(/** @type {string} */ state) { return /** @type {Record<string, string>} */ ({ choose: "conv.row.choose", open: "conv.row.open", get: "conv.row.get", load: "conv.row.loadn", idx: "conv.row.idx", wait: "conv.row.wait", engine: "conv.row.engine", run: "conv.row.run", conv: "conv.row.conv", index: "conv.row.index", nread: "conv.row.nread", nopen: "conv.row.nopen", nscan: "conv.row.nscan", nchrom: "conv.row.nchrom", cancel: "conv.row.cancel" })[state] || "conv.row.wait"; }
// "m:ss" or "h:mm:ss" from milliseconds
function convElapsed(/** @type {number} */ ms) {
  const s = Math.max(0, Math.floor(ms / 1000)), h = Math.floor(s / 3600), m = Math.floor(s % 3600 / 60), r = s % 60;
  return (h ? h + ":" + String(m).padStart(2, "0") : String(m)) + ":" + String(r).padStart(2, "0");
}

if (typeof module !== "undefined") module.exports = { CONV, CONVROWS, ConvUI, convName, wiffName, plainName, signFree, convRowKey, convStKey, convPhase, convFraction, convPercent, convTotalPercent, convElapsed, convMB };
