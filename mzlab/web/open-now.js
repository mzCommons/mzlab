// @ts-check
// Files open as soon as they are read: upload0 (shell.js) calls OPENNOW.add(name) when a file is in the loading table. The first file of a session starts it (api/explore),
// the others are appended (api/explore append) in the order of the drop (a file read early waits for the ones dropped before it), with one bootSession at most every 500 ms; a new file starts hidden (bootSession0):
// the first file read of an upload (a blank only when no sample comes) is then shown by showFirst (starting layout, once per session); the others open on the student's click (area-lavoro.js). The world of the session (low or high resolution) is the world of the first file read: the other world stays unticked and #hrmix
// offers the switch. Also the write-through of the sample table to the open files (roles, times, concentrations: SAMPLES.apply). Used by shell.js and ruoli-carica.js.
"use strict";

// nothing waits in E.pending any more (the progress rows are UPROWS): the waits of the page and of the tests read an empty list
E.pending = [];
const OPENNOW = /** @type {any} */ ((() => {
  /** @type {string[]} */ const q = [];
  const held = new Set();      // «Choose» of a large folder: these files stay unticked until the student ticks them
  const sent = new Set();      // files whose roles and times went to the open files once
  const landed = new Set();      // files the engine has and E.files not yet: the next boot brings them in (`late`)
  const opening = new Set();      // files on their way to E.files with the role and time they had when they were asked: until `commit` the row is the newer one
  const tally = { n: 0, m: 0 };      // files opened and set aside since the last note of the side list
  let busy = 0, last = 0, late = false, again = 0, autoShown = false, hush = false, batchShown = false, cur = "", t0 = 0;      // cur = the file being opened now, since t0; hush = the next first file must not show itself (the tour)
  /** @type {(() => void)[]} */ let calm = [];
  const src = (/** @type {string} */ n) => String(n).split("#")[0];
  const openNames = () => { const s = new Set(); for (let i = 0; i < E.files.length; i++) { const x = E.files[i]; if (!x.gone && !x._pre) s.add(src(x.file)); } return s; };
  const openOf = (/** @type {string} */ name) => E.files.filter((/** @type {FileAperto} */ x) => !x.gone && !x._pre && src(x.file) === name);
  const isOpen = (/** @type {string} */ name) => openOf(name).length > 0;
  /** the file is queued or being opened right now: not open yet, but not set aside either */
  const coming = (/** @type {string} */ name) => q.includes(name) || cur === name || landed.has(name);
  const rowOf = (/** @type {string} */ name) => ST.files.find((/** @type {FileRiga} */ f) => f.name === name);
  let seen = /** @type {boolean | null} */ (null);      // the last world that had an open file
  /** the world of the open files: true = high resolution, null = no file open, or only files of detector traces, that go with both */
  const world = () => { const op = openNames(), r = ST.files.find((/** @type {FileRiga} */ f) => ofWorld(f) && op.has(f.name)); return r ? (seen = !!r.hr) : null; };
  /** the concentration of a row with its unit: the one of the table, or its own when the table cannot say it */
  const concOf = (/** @type {FileRiga} */ f) => f.conc == null && f.alt ? { conc: f.alt[0], cunit: f.alt[1] } : { conc: f.conc ?? null, cunit: CU[ST.unit][0] };
  // the time of a dark is negative whatever way it got here (name, table, old project)
  const sample = (/** @type {FileRiga} */ f) => { if (RUOLI.roleOf(f) === "dark") f.time = darkTime(f.time); return { file: f.name, time: f.time, type: f.type, ...(isCal(f) ? concOf(f) : { conc: null, cunit: CU[ST.unit][0] }), label: null }; };
  /** the row of the table as an entry of SAMPLES.apply */
  function entry(/** @type {FileRiga} */ f) {
    const r = RUOLI.roleOf(f), e = /** @type {any} */ ({ file: f.name, role: r });
    if (RUOLI.TIMED.has(r)) { e.time = f.time ?? null; e.tconf = true; }
    if (isCal(f)) Object.assign(e, concOf(f));
    if (/** @type {any} */ (f).sed) Object.assign(e, { series: /** @type {any} */ (f).ser, sed: true });
    return e;
  }
  async function boot() {
    last = Date.now(); late = false; landed.clear();
    await bootSession();
    const op = openNames(), fresh = ST.files.filter((/** @type {FileRiga} */ f) => !sent.has(f.name) && op.has(f.name));
    fresh.forEach((/** @type {FileRiga} */ f) => sent.add(f.name));
    if (fresh.length) RUOLI.commit(fresh);
    op.forEach(n => opening.delete(n));
    showFirst();
    /** @type {any} */ (window).TICPROV?.settle();      // the provisional TIC not taken over by the first layout (an MS2 or MRM file, another file first) goes
    applyView(); FILETAB.soon(); uiSave();
  }
  /** the first file read of an upload opens by itself (its starting layout, as the first click on the list would); once the student has a file or a panel, or after the first show, nothing opens by itself */
  function showFirst() {
    if (!E.files.some((/** @type {FileAperto} */ f) => !f.gone)) autoShown = false;
    if (E.panels.some((/** @type {Pannello} */ p) => !p._pre) || E.files.some((/** @type {FileAperto} */ f) => f.vis && !f.gone)) autoShown = true;
    if (autoShown) return;
    const f = E.files[firstOpenK(S.sess)];
    // a blank leaves the place to a sample that is still coming; alone, or with other blanks only, it is shown (note asks again at the end of the batch)
    if (!f || f.gone || (isBlankFile(f) && (q.length || (UPBUSY > 0 && CONVROWS.running().some((/** @type {ConvRow} */ r) => !isOpen(r.name)))))) return;
    autoShown = batchShown = true;
    const last = HISTORY?.stack.v.at(-1); soloFile(f);
    const own = HISTORY?.stack.v.at(-1); if (own && own !== last) { HISTORY.stack.drop(own); HISTORY.sync(); }      // nobody asked for it: not a step to undo
    // until the student acts, the files that arrive do not move the view to their tab (bootSession0)
    const done = () => { batchShown = false; ["pointerdown", "keydown"].forEach(t => document.removeEventListener(t, done, true)); };
    ["pointerdown", "keydown"].forEach(t => document.addEventListener(t, done, true));
  }
  const rank = (/** @type {string} */ n) => CONVROWS.rank(n);
  /** a file dropped before `name` is still being read: the session keeps the order of the drop (k), whatever file is read first; with no loading running nothing is still coming */
  const ahead = (/** @type {string} */ name) => UPBUSY > 0 && CONVROWS.running().some((/** @type {ConvRow} */ r) => r.name !== name && rank(r.name) >= 0 && rank(r.name) < rank(name));
  // one file at a time, in the order of the drop
  async function drain() {
    if (busy) return;
    busy = 1;
    try {
      while (q.length) {
        q.sort((a, b) => rank(a) - rank(b));
        if (ahead(q[0])) break;
        const name = /** @type {string} */ (q.shift()), f = rowOf(name);
        if (!f || !(f.kind in GORD) || landed.has(name) || isOpen(name)) continue;
        if (held.has(name)) { f.use = false; continue; }
        const w = world(), first = !openNames().size, own = ofWorld(f);
        if (own && w !== null && !!f.hr !== w) { f.use = false; tally.m++; continue; }
        if (first) { if (!hush) autoShown = false; hush = false; }      // the session was emptied: its next file shows itself, as the first one did
        // and a file of the other world is a switch: the files set aside for their resolution come in with it
        if (own && w === null && seen === !f.hr) ST.files.forEach((/** @type {FileRiga} */ r) => { if (r !== f && ofWorld(r) && !!r.hr === !!f.hr && !q.includes(r.name)) q.push(r.name); });
        f.use = true; cur = name; t0 = Date.now(); opening.add(name);
        try {
          if (first) { await post("api/explore", { samples: [sample(f)] }); await boot(); if (q.length) uiSave(true); }      // the others may leave no pause for a save before the page is stopped
          else { await post("api/explore", { samples: [sample(f)], append: true }); landed.add(name); if (Date.now() - last >= 500 || (!q.length && !UPBUSY)) await boot(); else late = true; }
          tally.n++;
        } catch (e_) { f.use = false; opening.delete(name); fail(e_); } finally { cur = ""; }
      }
      // files still being read bring more: the boot of the last ones waits its turn, in the timer below, so two never run together
      if (late && (!UPBUSY || Date.now() - last >= 500)) try { await boot(); } catch (e_) { fail(e_); }
    // stopped behind a file dropped earlier that is still read: try again soon (its end may come with no other call to drain)
    } finally {
      busy = 0; FILETAB.soon();
      if (!q.length && !late) calm.splice(0).forEach(ok => ok());
      else if (!again) again = window.setTimeout(() => { again = 0; drain(); }, q.length ? 150 : Math.max(50, 500 - (Date.now() - last)));
    }
  }
  /** the file `name` (a row of ST.files) is read: open it, unless the student set it aside */
  function add(/** @type {string} */ name) { q.push(name); drain(); }
  /** a large folder answered «Choose», or × on a progress row: these files come in (or stay) unticked; a file already being opened still opens */
  function hold(/** @type {string[]} */ names) { names.forEach(n => { held.add(n); const f = rowOf(n); if (f && n !== cur && !landed.has(n) && !isOpen(n)) f.use = false; }); }
  /** files the student gives now: a hold whose row is gone (removed, cancelled) would leave them out without a word. While others load, a hold can also wait for its row: only the names given now @param {string[]} names */
  function given(names) {
    const ss = names.map(n => n.replace(/(\.wiff)?\.[^.]+$/i, "")), mine = (/** @type {string} */ h) => ss.some(s => h.startsWith(s) && !/^[A-Za-z0-9]/.test(h.slice(s.length)));
    for (const h of [...held]) if (!rowOf(h) && (!UPBUSY || mine(h))) held.delete(h);
  }
  /** resolves when nothing is waiting to be opened and E.files holds every file opened */
  const idle = () => busy || q.length || late ? new Promise(ok => calm.push(() => ok(undefined))) : Promise.resolve();
  /** the tick of the sample table: unticked = removed from the session (undo as usual), ticked = opened */
  function tick(/** @type {FileRiga} */ f, /** @type {boolean} */ on) {
    held.delete(f.name);
    if (!on) { f.use = false; openOf(f.name).forEach((/** @type {FileAperto} */ g) => removeFile(g)); return; }
    const w = world();
    if (ofWorld(f) && w !== null && !!f.hr !== w) { f.use = false; const b = /** @type {HTMLElement | null} */ (document.querySelector("#hrmix button:not([hidden])")); if (b) b.focus(); return; }
    f.use = true;
    const gone = E.files.filter((/** @type {FileAperto} */ g) => g.gone && src(g.file) === f.name);
    if (gone.some((/** @type {any} */ g) => g.freeing)) { f.use = false; return; }      // its copy is going away now, and the row with it
    if (gone.length) { gone.forEach((/** @type {FileAperto} */ g) => fileRemoval(g).back()); if (!E.files.some((/** @type {FileAperto} */ g) => g.vis && !g.gone)) soloFile(openOf(f.name)[0]); return; }      // nothing else on screen: it shows itself
    if (w === null) seen = null;      // one box ticked in an empty list opens that file only
    add(f.name);
  }
  /** a student edit of the sample table on an open file: one undoable step (the writer of Sample metadata) */
  function edit(/** @type {FileRiga} */ f) { if (isOpen(f.name)) samplesEdit([entry(f), ...inUnit().filter(e => e.file !== f.name)]); }
  /** the open files whose concentration is in another unit than the table: one series, one unit */
  const inUnit = () => ST.files.filter((/** @type {FileRiga} */ f) => isCal(f) && f.conc != null && openOf(f.name).some((/** @type {any} */ x) => x.conc != null && x.cunit !== CU[ST.unit][0]))
    .map((/** @type {FileRiga} */ f) => ({ file: f.name, conc: f.conc, cunit: CU[ST.unit][0] }));
  function unit() { const es = inUnit(); if (es.length) samplesEdit(es); }
  /** proposals that landed after the files opened: quietly, for the cells the student did not touch */
  function sync() {
    const op = openNames(), fs = ST.files.filter((/** @type {FileRiga} */ f) => f.use && !f.ed && (f.gR || f.gT) && op.has(f.name));
    const series = ST.files.filter((/** @type {any} */ f) => f.use && (f.ser || f.mtx || f.nrep) && op.has(f.name)).map((/** @type {any} */ f) => ({ file: f.name, series: f.ser, sed: f.sed, matrix: f.mtx, nrep: f.nrep }));
    if (fs.length || series.length) SAMPLES.apply([...fs.map(entry), ...series], true);
  }
  // Edits made around the table (an import, later its undo) reach the open files only: the rows take the new values, also while the focus is on one of the
  // table's buttons. A row that changed counts as set by the student, so no late proposal from the name writes over it.
  let imported = false;
  const cells = (/** @type {any} */ f) => JSON.stringify([RUOLI.roleOf(f), f.time ?? null, f.conc ?? null, f.ser ?? null]);
  /** the rows take the values of the open files; true when one of them changed from what `was` saw */
  function take(/** @type {string[]} */ was) {
    pullOpen();
    let changed = false;
    ST.files.forEach((/** @type {any} */ f, /** @type {number} */ i) => {
      const [g] = openOf(f.name);
      if (isCal(f) && g && g.conc == null) { f.conc = f.alt = null; f.gC = false; }      // pullOpen takes a value, not its removal
      if (cells(f) !== was[i]) { changed = true; f.ed = 1; f.gR = f.gT = false; f.tc = 1; }
    });
    return changed;
  }
  /** runs `write`, an import into the open files, then the rows follow; returns what `write` returns */
  function follow(/** @type {() => unknown} */ write) {
    const was = ST.files.map(cells);
    imported = true;
    const out = write();
    take(was);
    renderFiles();
    return out;
  }
  // its undo is a plain edit of the files: after the step has run, and only while no field of the page is being typed in
  document.addEventListener("samples", () => queueMicrotask(() => {
    if (imported && !document.activeElement?.matches("input,select,textarea") && take(ST.files.map(cells))) renderFiles();
  }));
  // the rare paths (the switch of world, the question of a large folder) load on first use: open-now-raro.js
  const rare = async () => { await loadScript("m:open-now-raro.js"); return /** @type {any} */ (window).OPENRARO; };
  /** «Switch to …»: closes the files of the open world and opens the other one (one «Removed · Undo» entry); «LR only», «HR only» of an empty list: their files open */
  const toWorld = async (/** @type {boolean} */ hr) => (await rare()).toWorld(hr, { sent, q, drain, tick: world() === null ? tick : null });
  /** a batch has ended: the side list says what was set aside */
  async function note() {
    drain();      // a file held back by one dropped before it that then failed or never ended
    await idle();
    const { m } = tally; tally.n = tally.m = 0;
    // a veil raised for this loading (the example of the tour) drops with it
    if (UPBUSY === 0 && !(/** @type {HTMLElement} */ (document.querySelector("#loading")).hidden)) loading(false);
    if (S.sess) showFirst();      // only blanks were opened, or the sample they waited for failed
    // one drop can come in several batches (folders, pairs, single files): the number is the one of the sample table, not the last batch
    if (m) { const c = hrMixCount(); directNote("files.drop.mixed", { m: (world() ? c.lr : c.hr) || m }); }
    renderNav();
  }
  /** a folder of more than 50 data files asks once: true = open all, false = choose (all unticked) */
  const many = async (/** @type {number} */ n) => (await rare()).many(n);
  /** a removed file is asked for again while its undo is still open: it comes back. False when there is nothing to bring back @param {string} name */
  const regive = name => { const f = rowOf(name); if (!f || isOpen(name) || coming(name) || !E.files.some((/** @type {FileAperto} */ g) => g.gone && src(g.file) === name)) return false; tick(f, true); return true; };
  return { add, hold, given, regive, held: (/** @type {string} */ n) => held.has(n), opening: (/** @type {string} */ n) => opening.has(n), release: (/** @type {string} */ n) => { held.delete(n); return coming(n); },      // true: still on its way in, nothing to add
    /** the files on their way in (renderNav keeps their place) */
    incoming: () => [...new Set([...CONVROWS.running().filter((/** @type {ConvRow} */ r) => r.state !== "choose").map((/** @type {ConvRow} */ r) => r.name), ...q, ...landed, ...(cur ? [cur] : [])])].filter(n => !isOpen(n) && !held.has(n)),
    idle, tick, edit, unit, sync, follow, toWorld, note, many, isOpen, coming, world, busy: () => busy + q.length + (late ? 1 : 0), batchShown: () => batchShown, noAuto: () => { autoShown = hush = true; },
    /** what the queue waits on (the message of a test that timed out) */
    state: () => ({ busy, q: q.slice(), cur, ms: cur ? Date.now() - t0 : 0, ahead: q.filter(ahead) }) };
})());
