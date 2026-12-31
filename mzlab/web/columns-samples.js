// @ts-check
// Extra columns of the loading table (renderFiles in shell.js): a «Columns» button opens a dialog with the preset columns (dilution factor, injection volume, batch, vial, matrix, operator, acquisition,
// instrument, polarity, comment, replicate), and the custom ones (name, text or number, optional unit; renamed, moved, removed there). The definitions live in `NB.sampleCols`
// ({on: [ids in order], custom: [{id, name, type, unit}]}), the values in `NB.sampleEx` ({file: {id: value}}): the notebook keeps both, so a reload finds them and the TSV export of the sample table gets them.
// The «Acquisition date/time» column (`acq`) shows the date the file states (`method/1.origin.acquired`) until the user types another; its header sorts the rows (oldest or newest first, files without a date last).
// Lazy (loadScript("columns-samples.js")): shell.js asks `window.COLS` for the header, the cells and the wiring of the table.
window.COLS = (() => {
  const t = (/** @type {string} */ k, /** @type {any} */ p) => I18N.t(k, p);
  /** @type {[string, string, string][]} id, type, unit of the preset columns */
  const PRESETS = [["dil", "number", ""], ["vol", "number", "µL"], ["rep", "text", ""], ["batch", "text", ""], ["vial", "text", ""], ["matrix", "text", ""], ["operator", "text", ""], ["acq", "text", ""], ["instr", "text", ""], ["pol", "text", ""], ["note", "text", ""]];
  // literal keys (the i18n check follows them)
  const pname = (/** @type {string} */ id) => ({ dil: t("load.cols.p.dil"), vol: t("load.cols.p.vol"), rep: t("load.cols.p.rep"), batch: t("load.cols.p.batch"), vial: t("load.cols.p.vial"), matrix: t("load.cols.p.matrix"), operator: t("load.cols.p.operator"), acq: t("load.cols.p.acq"), instr: t("load.cols.p.instr"), pol: t("load.cols.p.pol"), note: t("load.cols.p.note") })[id] || id;
  const tname = (/** @type {string} */ ty) => ty === "number" ? t("load.cols.type.number") : t("load.cols.type.text");
  /** @typedef {{ id: string, name: string, type: string, unit: string }} Col */
  const st = () => { const s = NB.sampleCols; return { on: Array.isArray(s && s.on) ? s.on : [], custom: Array.isArray(s && s.custom) ? s.custom : [], time: s && typeof s.time === "boolean" ? s.time : null, dis: Array.isArray(s && s.dis) ? s.dis : [], src: s && s.src && typeof s.src === "object" ? s.src : {}, pat: s && typeof s.pat === "string" ? s.pat : "" }; };
  const save = (/** @type {{ on: string[], custom: Col[], time?: boolean | null, dis?: string[], src?: Record<string, string[]>, pat?: string }} */ s) => { NB.sampleCols = s; if (typeof nbSave === "function") nbSave(); };
  const values = () => (NB.sampleEx && typeof NB.sampleEx === "object" ? NB.sampleEx : {});
  // acquisition time the open files state ("" = none): read once per file from method/1 (api/metodo), never saved in the notebook. Kept by content, not by name: another file may take the same name
  const dates = /** @type {Map<string | MzFile, string>} */ (new Map()), flying = /** @type {Map<string | MzFile, Promise<void>>} */ (new Map());
  // the time that gives the order of injection: a file without its start time has the one it was made at, as `file info` says it
  const begun = /** @type {Map<string | MzFile, string>} */ (new Map());
  const idOf = (/** @type {MzFile} */ f) => f.sha256 ? `${f.file}|${f.sha256}` : f;
  const entry = (/** @type {string} */ name, gone = false) => E.files.find((/** @type {MzFile} */ x) => !!x.gone === gone && fileBase(x.file) === name), live = (/** @type {string} */ name) => entry(name);
  const fromFile = (/** @type {string} */ name) => { const f = live(name) || entry(name, true); return f && dates.get(idOf(f)) || ""; };      // a file just taken out keeps its date while its row is there
  const shown = (/** @type {string} */ a) => a.replace("T", " ");
  /** what the cell holds: the typed text, else the date of the file @param {string} name */
  const acqOf = name => { const m = values()[name], v = m && m.acq; return v != null && v !== "" ? String(v) : fromFile(name); };
  // sort state: the rows are sorted when the order the sort produced is still the order of the table (a drag or another sort puts the arrow out)
  const sorted = /** @type {{ id: string, dir: "ascending" | "descending", sig: string }} */ ({ id: "", dir: "ascending", sig: "" });
  const sortOn = (/** @type {string} */ id) => sorted.id === id && sorted.sig === JSON.stringify(ST.order || null);
  /** @returns {Col | null} */
  const def = (/** @type {string} */ id) => {
    const p = PRESETS.find(x => x[0] === id);
    if (p) return { id, name: pname(id), type: p[1], unit: p[2] };
    return st().custom.find((/** @type {Col} */ c) => c.id === id) || null;
  };
  const active = () => /** @type {Col[]} */ (st().on.map(def).filter(Boolean));
  const label = (/** @type {Col} */ c) => c.unit ? `${c.name} (${c.unit})` : c.name;
  const widest = 120;

  const n = () => active().length;
  // the «Order» column (columns-order.js): after the file name, filled from a sequence or from the acquisition times
  const orderCol = () => /** @type {any} */ (window).ORDER;
  const ordered = () => !!orderCol() && orderCol().shown();
  /** `h` with `add` put after its `nth` closing tag `end` */
  const after = (/** @type {string} */ h, /** @type {string} */ end, /** @type {number} */ nth, /** @type {string} */ add) => {
    let at = 0;
    for (let i = 0; i < nth; i++) { const x = h.indexOf(end, at); if (x < 0) return h; at = x + end.length; }
    return h.slice(0, at) + add + h.slice(at);
  };
  const orderHead = () => `<th scope="col" class="num"${sortOn("order") ? ` aria-sort="${sorted.dir}"` : ""}>${sortButton("order", t("seq.col"))}</th>`;
  // the Time column is there when a file carries a time (read from its name or typed) or the user asked for it in the Columns dialog; a choice made there wins either way
  const evidence = () => typeof ST !== "undefined" && ST.files.some((/** @type {{ time?: number | null }} */ f) => f.time != null);
  const timeShown = (/** @type {boolean} */ ev) => { const c = st().time; return c === null ? ev : c; };
  const sortButton = (/** @type {string} */ id, /** @type {string} */ text) => `<button type="button" class="colsort" data-colsort="${EH(id)}" aria-description="${EH(t("load.cols.sortable"))}" title="${EH(t("load.cols.sort", { name: text }))}">${EH(text)}<svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true" focusable="false"><path d="M2 6.5L5 3.5L8 6.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg></button>`;
  const timeHead = (/** @type {string} */ units) => `<th scope="col" class="num"${sortOn("time") ? ` aria-sort="${sorted.dir}"` : ""}>${sortButton("time", t("load.table.time.col"))} ${units}</th>`;

  // The default view follows CONVROWS.rank (arrival). Sorting only the view keeps edit indices intact.
  // While the focus is in a row the rows do not move, or a value typed down the column would land on another sample; they are sorted again when the focus leaves the table.
  let waiting = false, pressed = false;
  const inRow = () => !!document.activeElement?.closest("#flist tbody");
  document.addEventListener("pointerdown", e => { pressed = !!(/** @type {Element} */ (e.target)).closest("#flist table"); }, true);
  document.addEventListener("keydown", () => { pressed = false; }, true);
  document.addEventListener("focusout", e => {
    if (!(/** @type {Element} */ (e.target)).closest("#flist table")) return;
    setTimeout(() => {
      // a press in the table is left alone (drawing it under the pointer would lose the click), and so is a menu a row opened
      if (!waiting || pressed || document.activeElement?.closest("#flist table, [role=menu], dialog")) return;
      waiting = false; redraw();
    });
  });
  /** the rows stay where they are on screen @param {{ f: { name: string } }[]} entries */
  function hold(entries) {
    const at = new Map([...document.querySelectorAll("#flist tbody .ldname")].map((e, i) => [e.getAttribute("title"), i]));
    entries.sort((a, b) => (at.get(a.f.name) ?? at.size) - (at.get(b.f.name) ?? at.size));
    waiting = true;
  }

  /** @param {{ f: { name: string, time?: number | null, ugrp?: string, role?: string } }[]} entries @param {boolean} timed the Time column is there */
  function orderTimes(entries, timed = true) {
    if (inRow()) return hold(entries);
    waiting = false;
    if (!timed || !sortOn("time")) return;
    const direction = sorted.dir === "ascending" ? 1 : -1;
    // Keep first-seen order at each level, using the channel that supplies the displayed time.
    const samples = openRows(), ranks = new Map(), groups = new Map();
    function member(/** @type {Map<string, any>} */ siblings, /** @type {string} */ key) {
      if (!siblings.has(key)) siblings.set(key, { rank: siblings.size, children: new Map() });
      return siblings.get(key);
    }
    for (const { f } of entries) {
      const group = member(groups, f.ugrp || ""), x = samples.get(f.name)?.cx;
      const experiment = member(group.children, x?.experiment_id ? "id:" + x.experiment_id : "series:" + (x?.series || ""));
      const info = x?.phaseInfo;
      const phase = x?.phase_id ? "id:" + x.phase_id : info?.phase_confirmed ? "phase:" + info.phase : "";
      ranks.set(f, [group.rank, experiment.rank, member(experiment.children, phase).rank, !phase && f.role === "dark" ? 0 : 1]);
    }
    entries.sort(({ f: a }, { f: b }) => {
      const left = ranks.get(a), right = ranks.get(b);
      for (let i = 0; i < left.length; i++) if (left[i] !== right[i]) return left[i] - right[i];
      if (a.time == null || b.time == null) return Number(a.time == null) - Number(b.time == null);
      return direction * (a.time - b.time);
    });
  }
  /** the header cells, put before the last (empty) one @param {string} plain */
  const head = plain => {
    const head = ordered() ? after(plain, "</th>", 2, orderHead()) : plain;
    const cols = active(), at = head.lastIndexOf("<th></th></tr>");
    if (at < 0) return head;
    // the last header cell holds «+» (the same chooser as «Columns…»), sticky at the right edge while the table scrolls sideways
    const plus = `<th class="colplus"><button type="button" class="sec sm" id="colsplus" aria-haspopup="dialog" aria-label="${EH(t("load.cols.plus"))}" title="${EH(t("load.cols.plus"))}">+</button></th></tr>`;
    // a sortable header keeps its name in a button (aria-sort on the th, the state is also told by one message per sort); the others stay plain text
    const name = (/** @type {Col} */ c) => c.id !== "acq" ? EH(label(c)) : sortButton(c.id, label(c));
    return head.slice(0, at) + cols.map(c => `<th scope="col"${c.type === "number" ? ' class="num"' : ""}${c.id === "acq" && sortOn(c.id) ? ` aria-sort="${sorted.dir}"` : ""} style="white-space:normal">${name(c)} <button type="button" class="sec sm colhide" style="min-width:28px;min-height:28px;padding:0 4px;margin-left:2px;border-color:transparent;background:none" data-colhide="${EH(c.id)}" aria-label="${EH(t("load.cols.hide", { name: c.name }))}" title="${EH(t("load.cols.hide", { name: c.name }))}">&times;</button></th>`).join("") + plus + head.slice(at + "<th></th></tr>".length);
  };
  /** the cells of a row, put before its last (buttons) one @param {{ name: string }} f @param {string} h */
  const row = (f, h) => cells(f, ordered() ? after(h, "</td>", 2, orderCol().cell(f.name)) : h);
  /** @param {{ name: string }} f @param {string} h */
  const cells = (f, h) => {
    const cols = active();
    if (!cols.length) return h;
    const at = h.lastIndexOf('<td style="white-space:nowrap">'), mine = values()[f.name] || {}, src = st().src;
    if (at < 0) return h;
    return h.slice(0, at) + cols.map(c => {
      const own = mine[c.id] ?? "", auto = c.id === "acq" && own === "" ? fromFile(f.name) : "", read = (src[c.id] || []).includes(f.name);
      return `<td${c.type === "number" ? ' class="num"' : ""}><input type="text" ${c.type === "number" ? 'inputmode="decimal" ' : ""}autocomplete="off" size="${c.id === "acq" ? 19 : 9}" data-xk="${EH(c.id)}" data-xf="${EH(f.name)}" value="${EH(auto ? shown(auto) : own)}"${auto ? ` class="fromfile" title="${EH(t("load.cols.fromfile"))}"` : read ? ` class="guess" title="${EH(t("load.cols.n.from"))}"` : ""} aria-label="${EH(`${c.name} · ${f.name}`)}"></td>`;
    }).join("") + h.slice(at);
  };
  const setValue = (/** @type {string} */ file, /** @type {string} */ id, /** @type {string | number | null} */ v) => {
    const all = { ...values() }, mine = { ...(all[file] || {}) };
    if (v === null || v === "") delete mine[id]; else mine[id] = v;
    const s = st(); if ((s.src[id] || []).includes(file)) save({ ...s, src: { ...s.src, [id]: s.src[id].filter((/** @type {string} */ x) => x !== file) } });
    if (Object.keys(mine).length) all[file] = mine; else delete all[file];
    NB.sampleEx = all; if (typeof nbSave === "function") nbSave();
  };

  // ---------------------------------------------------------------- the dialog
  const redraw = () => { if (typeof renderFiles === "function") renderFiles(); };
  // the fold «From file names» (columns-names.js, lazy, `CNAMES`): the open state survives the dialog's repaints
  let namesOpen = false;
  const namesBody = (/** @type {HTMLElement} */ dlg) => /** @type {HTMLElement} */ (dlg.querySelector("#colsnames-body"));
  const namesLoad = (/** @type {HTMLElement} */ dlg) => (window.CNAMES ? Promise.resolve() : loadScript("m:columns-names.js")).then(() => window.CNAMES.ask(namesBody(dlg)));
  // Keep the active checkbox and any unfinished input intact when visibility changes.
  function updateMoves(/** @type {HTMLElement} */ dlg, /** @type {string[]} */ on) {
    for (const button of dlg.querySelectorAll("button[data-cup], button[data-cdown]")) {
      if (!(button instanceof HTMLButtonElement)) continue;
      const { cup, cdown } = button.dataset;
      const i = on.indexOf(cup || cdown || "");
      button.disabled = i < 0 || i === (cup ? 0 : on.length - 1);
    }
  }
  /** @param {string} focusId the control that takes the focus after the dialog is drawn again */
  function drawDialog(dlg, focusId = "") {
    const s = st(), box = /** @type {HTMLElement} */ (dlg.querySelector(".colsbody"));
    const on = new Set(s.on);
    const check = (/** @type {string} */ id, /** @type {string} */ name, /** @type {boolean} */ checked, /** @type {boolean} */ off = false) =>
      `<label class="colsrow"><input type="checkbox" data-cc="${EH(id)}"${checked ? " checked" : ""}${off ? " disabled" : ""}> <span>${EH(name)}</span></label>`;
    const custom = s.custom.map((/** @type {Col} */ c) => {
      return `<li class="colsrow" data-cid="${EH(c.id)}"><input type="checkbox" data-cc="${EH(c.id)}"${on.has(c.id) ? " checked" : ""} aria-label="${EH(t("load.cols.shown", { name: c.name }))}">
<input type="text" data-cname="${EH(c.id)}" value="${EH(c.name)}" aria-label="${EH(t("load.cols.rename", { name: c.name }))}" size="14">
<span class="muted sm">${EH(tname(c.type))}${c.unit ? " · " + EH(c.unit) : ""}</span>
<button type="button" class="sec sm" data-cup="${EH(c.id)}" aria-label="${EH(t("load.cols.up", { name: c.name }))}">↑</button>
<button type="button" class="sec sm" data-cdown="${EH(c.id)}" aria-label="${EH(t("load.cols.down", { name: c.name }))}">↓</button>
<button type="button" class="sec sm" data-cdel="${EH(c.id)}" aria-label="${EH(t("load.cols.remove", { name: c.name }))}">&times;</button></li>`;
    }).join("");
    const html = `<fieldset class="colsset"><legend>${EH(t("load.cols.preset"))}</legend>
<label class="colsrow"><input type="checkbox" data-ctime${timeShown(evidence()) ? " checked" : ""}> <span>${EH(t("load.cols.p.time"))}</span></label>
${PRESETS.map(p => check(p[0], pname(p[0]), on.has(p[0]))).join("")}</fieldset>
<details class="colsnamesfold" id="colsnames"${namesOpen ? " open" : ""}><summary>${EH(t("load.cols.n.head"))}</summary><div id="colsnames-body">${namesOpen && window.CNAMES ? CNAMES.html() : ""}</div></details>
${s.custom.length ? `<fieldset class="colsset"><legend>${EH(t("load.cols.custom"))}</legend><ul class="colslist">${custom}</ul></fieldset>` : ""}
<fieldset class="colsset"><legend>${EH(t("load.cols.add.h"))}</legend><div class="colsadd">
<label>${EH(t("load.cols.name"))} <input type="text" id="colsnew" size="16"></label>
<label>${EH(t("load.cols.type"))} <select id="colstype"><option value="text">${EH(t("load.cols.type.text"))}</option><option value="number">${EH(t("load.cols.type.number"))}</option></select></label>
<label>${EH(t("load.cols.unit"))} <input type="text" id="colsunit" size="6"></label>
<button type="button" id="colsadd">${EH(t("load.cols.add"))}</button></div></fieldset>`;
    box.innerHTML = h`${raw(html)}`;      // every piece above is escaped with EH
    updateMoves(box, s.on);
    if (focusId) /** @type {HTMLElement | null} */ (box.querySelector(focusId))?.focus();
    if (namesOpen) { if (window.CNAMES) namesBody(dlg).innerHTML = CNAMES.html(); namesLoad(dlg); }      // drawn open: asked again, the names or the cells may have changed
  }
  function open() {
    document.getElementById("colsdlg")?.remove();
    const dlg = /** @type {HTMLDialogElement} */ (document.createElement("dialog"));
    dlg.id = "colsdlg"; dlg.className = "colsdlg"; dlg.setAttribute("aria-labelledby", "colshead"); dlg.dataset.track = "";      // a typed column not yet added asks before Esc, X or a click outside (dialog-comune.js)
    const shell = `<h2 id="colshead">${EH(t("load.cols.head"))}</h2><div class="colsbody"></div><div class="colsfoot">${window.SAMPLES?.files().length ? `<button type="button" class="sec" id="colsphases" aria-haspopup="dialog">${EH(t("load.phases.assign"))}</button>` : ""}<button type="button" id="colsclose">${EH(t("load.cols.close"))}</button></div>`;
    dlg.innerHTML = h`${raw(shell)}`;
    document.body.append(dlg); drawDialog(dlg);
    dlg.addEventListener("close", () => { dlg.remove(); (document.getElementById("colsplus") || document.getElementById("colsbtn"))?.focus(); });
    dlg.addEventListener("toggle", ev => { const d = /** @type {HTMLDetailsElement} */ (ev.target); if (d.id !== "colsnames") return; const was = namesOpen; namesOpen = d.open; if (d.open && !was) namesLoad(dlg); }, true);
    dlg.addEventListener("click", ev => {
      if (window.CNAMES && /** @type {HTMLElement} */ (ev.target).closest("#colsnames-body") && CNAMES.click(namesBody(dlg), /** @type {HTMLElement} */ (ev.target))) return;
      const b = /** @type {HTMLElement | null} */ (/** @type {HTMLElement} */ (ev.target).closest("button"));
      if (!b) return;
      const s = st();
      if (b.id === "colsclose") { dlg.close(); return; }
      if (b.id === "colsphases") { dlg.close(); loadScript("m:samples-phase.js").then(() => /** @type {any} */ (window).reviewSamplePhases()); return; }
      if (b.id === "colsadd") {
        const name = /** @type {HTMLInputElement} */ (dlg.querySelector("#colsnew")).value.trim();
        if (!name) { dlg.querySelector("#colsnew")?.setAttribute("aria-invalid", "true"); /** @type {HTMLElement} */ (dlg.querySelector("#colsnew")).focus(); return; }
        const id = "c" + Date.now().toString(36), type = /** @type {HTMLSelectElement} */ (dlg.querySelector("#colstype")).value, unit = /** @type {HTMLInputElement} */ (dlg.querySelector("#colsunit")).value.trim();
        save({ ...s, custom: [...s.custom, { id, name, type, unit }], on: [...s.on, id] }); delete dlg.dataset.dirty; drawDialog(dlg, "#colsnew"); redraw(); return;
      }
      const move = (/** @type {string} */ id, /** @type {number} */ d) => {
        const on = [...s.on], i = on.indexOf(id), j = i + d;
        if (i < 0 || j < 0 || j >= on.length) return;
        [on[i], on[j]] = [on[j], on[i]]; save({ ...s, on }); drawDialog(dlg, `[data-${d < 0 ? "cup" : "cdown"}="${id}"]`); redraw();
      };
      if (b.dataset.cup) move(b.dataset.cup, -1);
      else if (b.dataset.cdown) move(b.dataset.cdown, 1);
      else if (b.dataset.cdel) {
        const id = b.dataset.cdel, all = { ...values() };
        Object.keys(all).forEach(f => { const m = { ...all[f] }; delete m[id]; if (Object.keys(m).length) all[f] = m; else delete all[f]; });
        NB.sampleEx = all; const src = { ...s.src }; delete src[id];
        save({ ...s, src, custom: s.custom.filter((/** @type {Col} */ c) => c.id !== id), on: s.on.filter((/** @type {string} */ x) => x !== id) }); drawDialog(dlg, "#colsnew"); redraw();
      }
    });
    dlg.addEventListener("change", ev => {
      const el = /** @type {HTMLInputElement} */ (ev.target), s = st();
      if (el.dataset.ctime !== undefined) { save({ ...s, time: el.checked }); redraw(); return; }
      if (el.dataset.cc) {
        const id = el.dataset.cc;
        save({ ...s, on: el.checked ? [...s.on.filter((/** @type {string} */ x) => x !== id), id] : s.on.filter((/** @type {string} */ x) => x !== id) });
        updateMoves(dlg, st().on);
        redraw();
      } else if (el.dataset.cname) {
        const name = el.value.trim();
        if (!name) { el.value = (def(el.dataset.cname) || { name: "" }).name; return; }
        save({ ...s, custom: s.custom.map((/** @type {Col} */ c) => c.id === el.dataset.cname ? { ...c, name } : c) }); redraw();
      }
    });
    dlg.showModal();
  }

  // ---------------------------------------------------------------- the date of the file
  /** the acquisition time of one open file, read once; the cell of the table is filled in place. A failed read is not kept: the next drawing of the table asks again @param {string} n @returns {Promise<void>} */
  function readOne(n) {
    const f = live(n), id = f && idOf(f);
    if (!f || !id || dates.has(id)) return Promise.resolve();
    const go = flying.get(id) || ask(n, f, id).finally(() => flying.delete(id));
    flying.set(id, go);
    return go;
  }
  /** @param {string} n @param {MzFile} f @param {string | MzFile} id */
  async function ask(n, f, id) {
    const k = f.k, r = await J(`api/metodo?k=${k}`).catch(() => null), now = live(n);
    if (!r || !now || now.k !== k || idOf(now) !== id) return;      // asked by index: the file may have left, or moved, in the meantime
    const o = (r.method || {}).origin || {}, a = typeof o.acquired === "string" ? o.acquired : "";
    dates.set(id, a); begun.set(id, a || (typeof o.file_created === "string" ? o.file_created : ""));
    const c = /** @type {HTMLInputElement | undefined} */ ([...document.querySelectorAll("#flist input[data-xk=acq]")].find(x => /** @type {HTMLElement} */ (x).dataset.xf === n));
    if (!c || document.activeElement === c || (c.value !== "" && !c.classList.contains("fromfile"))) return;
    c.value = shown(a); c.classList.toggle("fromfile", !!a);
    if (a) c.title = t("load.cols.fromfile"); else c.removeAttribute("title");
  }
  /** when the run of an open file started, for the order of injection (ISO 8601; the typed text wins), null when nobody says it @param {string} n @returns {Promise<string | null>} */
  async function started(n) {
    await readOne(n);
    const typed = (values()[n] || {}).acq, f = live(n);
    return String(typed ?? "").trim() || f && begun.get(idOf(f)) || null;
  }
  let queue = /** @type {string[]} */ ([]), readers = 0;
  /** asks the open files of the table for their acquisition time, two at a time */
  function readFiles() {
    if (!st().on.includes("acq")) return;
    queue = ST.files.map((/** @type {{ name: string }} */ f) => f.name);
    const next = async () => { readers++; for (let n; (n = queue.shift()) !== undefined;) await readOne(n); readers--; };
    while (readers < 2 && queue.length) next();
  }
  /** the rows of the table by a column: the first click oldest first, the next ones turn it round; a row with no value goes last either way @param {string} id */
  async function sortBy(id) {
    if (id === "time") {
      const on = sortOn(id);
      sorted.id = on && sorted.dir === "descending" ? "" : id;
      sorted.dir = on && sorted.dir === "ascending" ? "descending" : "ascending";
      sorted.sig = JSON.stringify(ST.order || null);
      renderFiles();
      document.querySelector('[data-colsort="time"]')?.focus();
      return;
    }
    await Promise.all(ST.files.map((/** @type {{ name: string }} */ x) => readOne(x.name)));      // a file still unread would go last
    if (id === "order") await orderCol().refresh();
    const dir = sortOn(id) && sorted.dir === "ascending" ? "descending" : "ascending", f = dir === "ascending" ? 1 : -1;
    const col = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" }), rows = ST.files.map((/** @type {{ name: string }} */ x) => ({ n: x.name, v: id === "order" ? orderCol().value(x.name) : acqOf(x.name) }));
    rows.sort((a, b) => (a.v === "") !== (b.v === "") ? (a.v === "" ? 1 : -1) : f * col.compare(a.v, b.v));
    const order = rows.map(x => x.n);
    fileViewDo(() => {
      ST.order = order;
      // the open files take the same order in E.files (the list on the left, the legends and the exports follow it)
      let prev = null;
      for (const n of order) for (const x of E.files.filter((/** @type {any} */ y) => !y.gone && fileBase(y.file) === n)) { if (prev) reorderFilesRaw(x.k, prev.k, false); prev = x; }
    });
    sorted.id = id; sorted.dir = dir; sorted.sig = JSON.stringify(ST.order);
    CONVROWS.thaw(); sortFiles(); renderFiles(); renderFileList(); uiSave();
    document.querySelector(`[data-colsort="${id}"]`)?.focus();
    announce(t(dir === "ascending" ? "load.cols.sorted.asc" : "load.cols.sorted.desc", { name: id === "order" ? t("seq.col") : (def(id) || { name: id }).name, n: rows.length }));
  }
  // one polite message per sort, in an element that stays in the page while the table is drawn again
  function announce(/** @type {string} */ msg) {
    let el = document.getElementById("colsort-status");
    if (!el) { el = document.createElement("div"); el.id = "colsort-status"; el.className = "sr-only"; el.setAttribute("role", "status"); document.body.append(el); }
    el.textContent = msg;
  }

  // Tab can leave a control behind the pinned actions: the browser sees the entire scroll box.
  // Leave pointer presses alone so the target cannot move before the click.
  function revealControl(/** @type {Event} */ event) {
    if (pressed || !(event.target instanceof HTMLElement)) return;
    const target = event.target, box = target.closest(".ldwrap"), actions = target.closest("tr")?.lastElementChild;
    if (!box || !actions || actions.contains(target) || box.scrollWidth <= box.clientWidth) return;
    const viewport = box.getBoundingClientRect();
    const right = Math.min(viewport.right, actions.getBoundingClientRect().left);
    const field = (target.closest(".ldname") || target).getBoundingClientRect();
    if (field.right > right - 4) box.scrollLeft += Math.ceil(field.right - right + 4);
    else if (field.left < viewport.left + 4) box.scrollLeft -= Math.ceil(viewport.left + 4 - field.left);
  }

  /** «Import CSV/TSV» over the table: the same preview and undo step as in Sample metadata */
  function wireImport() {
    const pick = /** @type {HTMLInputElement | null} */ (document.getElementById("sample-import-file"));
    document.getElementById("sample-import")?.addEventListener("click", () => pick?.click());
    pick?.addEventListener("change", async () => {
      const file = pick.files?.[0];
      if (!file) return;
      pick.value = "";
      await loadScript("m:samples-panel.js");
      /** @type {any} */ (window).SAMPLES.importFile(file, (/** @type {string} */ text) => window.toast?.(text), () => true, () => { redraw(); document.getElementById("sample-import")?.focus(); });
    });
  }
  /** the handlers of the table just drawn @param {HTMLElement} el */
  function wire(el) {
    el.querySelector(".ldwrap")?.addEventListener("focusin", revealControl);
    document.getElementById("colsbtn")?.addEventListener("click", open);
    wireImport();
    document.getElementById("sample-phases")?.addEventListener("click", async () => {
      await loadScript("m:samples-phase.js");
      /** @type {any} */ (window).reviewSamplePhases();
    });
    document.getElementById("colsplus")?.addEventListener("click", open);
    // the × of a column header takes the column out of the view only: its definition and every value stay, «+» (the Columns dialog) shows it again
    el.querySelectorAll("[data-colhide]").forEach((/** @type {any} */ b) => b.addEventListener("click", () => {
      const id = b.dataset.colhide, s = st(), c = def(id);
      save({ ...s, on: s.on.filter((/** @type {string} */ x) => x !== id) });
      redraw();
      if (window.toast) toast(t("load.cols.hidden", { name: c ? c.name : id }));
      // the focus goes to «+», the next stop of the row (the header it was in is gone)
      document.getElementById("colsplus")?.focus();
    }));
    // the table has a fixed layout: the date column gets the width of "2026-03-03 10:00:00Z" (the other extra columns keep 120 px)
    active().forEach((c, i) => { const col = /** @type {HTMLElement | undefined} */ (el.querySelectorAll("col.c-x")[i]); if (col && c.id === "acq") col.style.width = "216px"; });
    el.querySelectorAll("[data-colsort]").forEach((/** @type {any} */ b) => b.addEventListener("click", () => sortBy(b.dataset.colsort)));
    readFiles();
    if (orderCol()) orderCol().refresh();
    else if (ST.files.length > 1 || window.SEQUENCES?.held.size) loadScript("m:columns-order.js").then(redraw);
    if (window.CMATCH) CMATCH.paint();
    el.querySelectorAll("[data-xk]").forEach((/** @type {any} */ x, index) => {
      let /** @type {HTMLDivElement | undefined} */ error;
      x.onchange = () => {
        const c = def(x.dataset.xk);
        let v = x.value.trim();
        if (c && c.type === "number" && v !== "") {
          const num = Number(v.replace(",", "."));
          if (!Number.isFinite(num)) {
            if (error) return;
            error = document.createElement("div");
            error.id = "sample-column-error-" + index;
            error.setAttribute("role", "alert");
            error.textContent = t("load.cols.bad");
            x.after(error);
            x.setAttribute("aria-describedby", error.id);
            x.setAttribute("aria-invalid", "true");
            x.title = error.textContent;
            return;
          }
          v = num;
        }
        error?.remove();
        error = undefined;
        x.removeAttribute("aria-describedby");
        x.removeAttribute("aria-invalid"); x.removeAttribute("title"); x.classList.remove("fromfile", "guess");      // a typed value is the user's own: no longer marked as read from the file or its name
        setValue(x.dataset.xf, x.dataset.xk, v);
        (window.CMATCH ? Promise.resolve() : loadScript("m:columns-match.js")).then(() => window.CMATCH.offer(x.dataset.xk, x.dataset.xf, v));      // files with a name of the same shape are offered the value
      };
    });
  }
  /** the button over the table @returns {string} */
  const button = () => `<button type="button" class="sec sm" id="colsbtn" aria-haspopup="dialog">${EH(t("load.cols.btn"))}</button>` +
    (window.SAMPLES?.files().length ? ` <button type="button" class="sec sm" id="sample-import" aria-haspopup="dialog">${EH(t("meta.import"))}</button><input type="file" id="sample-import-file" accept=".tsv,.csv,.txt" hidden>` : "") +
    (window.SAMPLES?.files().some((/** @type {any} */ f) => f.cx?.phaseInfo) ?
      ` <button type="button" class="sec sm" id="sample-phases" aria-haspopup="dialog">${EH(t("load.phases.review"))}</button>` : "");

  /** the TSV of the sample table with the columns at the end (the first column is the file name) @param {string} text */
  function tsv(text) {
    const cols = [...ordered() ? [{ id: "order", name: t("seq.col"), type: "number", unit: "" }] : [], ...active()];
    if (!cols.length) return text;
    const clean = (/** @type {unknown} */ v) => String(v == null ? "" : v).replace(/[\t\r\n]+/g, " "), all = values();
    const lines = text.split("\n");
    return lines.map((l, i) => {
      if (!l || l.startsWith("#")) return l;
      const name = l.split("\t")[0];
      return l + cols.map(c => "\t" + clean(i === 0 || l.startsWith("filename\t") ? label(c) : c.id === "order" ? orderCol().value(name) : c.id === "acq" ? acqOf(name) : (all[name] || {})[c.id])).join("");
    }).join("\n");
  }
  const api = { st, save, values, redraw, def };
  return { n, ordered, timeShown, timeHead, orderTimes, evidence, head, row, wire, button, tsv, widest, open, started, api };
})();
