// @ts-check
// Shared by every Flow report: open the evidence of a result, the XIC, the spectrum or the QC trace of one injection, in the Data view. The app's own
// panels draw it; nothing is recomputed here. A file that is not open, or open twice, is said so, never guessed.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  // `const` names of the page's scripts: they are not properties of window
  /** @type {() => { files: any[], panels: any[] }} */
  const app = () => (typeof E === "undefined" ? { files: [], panels: [] } : /** @type {any} */ (E));
  /** @typedef {"xic" | "spectrum" | "qc"} Kind */
  /** @typedef {{ file: string, mz?: number | null, q3?: number | null, rt?: number | null, adduct?: string | null, with?: string[] }} At `with`: the injections whose XIC goes in the same panel */
  /** @type {Kind[]} */
  const KINDS = ["xic", "spectrum", "qc"];
  /** a transition is the row's when both its masses agree within this, in Da: a unit-resolution method states them with one decimal */
  const TRANSITION = 0.06;
  /** the panels this file opened, by kind, file and signal: a second click goes back to the panel, it does not add another @type {Map<string, any>} */
  const opened = new Map();
  const wait = (/** @type {() => unknown} */ ok, /** @type {number} */ ms) => new Promise(done => {
    const t0 = performance.now(), tick = () => (ok() || performance.now() - t0 > ms ? done(undefined) : setTimeout(tick, 50));
    tick();
  });

  /** The open file with this name: `{file}` when there is exactly one, else why not. A file with full scan and MS2 is open as parts, "name#MS1" and "name#MS2":
   *  its evidence is in the MS1 part, of the polarity of the adduct when the file has both. @param {string} name @param {string | null} [adduct] */
  function find(name, adduct) {
    const open = app().files.filter((/** @type {any} */ f) => !f.gone);
    name = /** @type {any} */ (globalThis).FLOW.inData(name);
    let hits = open.filter((/** @type {any} */ f) => f.file === name);
    if (!hits.length) {
      const parts = open.filter((/** @type {any} */ f) => String(f.file).split("#")[0] === name), full = parts.filter((/** @type {any} */ f) => f.kind === "full");
      hits = full.length ? full : parts;
      const sign = /[+-]$/.exec(adduct || "")?.[0];
      if (hits.length > 1 && sign) hits = hits.filter((/** @type {any} */ f) => f.polarity === (sign === "+" ? "positive" : "negative"));
    }
    return hits.length === 1 ? { file: hits[0] } : { why: hits.length ? "ambiguous" : "closed" };
  }

  /** the cursor of a panel to the RT of the row, with its spectrum; the search that owns the move loads at its first use @param {any} rt @param {any} panel */
  async function goRt(rt, panel) {
    if (!Number.isFinite(rt) || !panel?._a) return;
    if (!G.ricGoRt) await G.loadScript("ricerca.js");
    G.ricGoRt(rt, panel);
  }

  /** What can be opened for this cell: the XIC needs the m/z of the row, the spectrum also a scan (a transition has none), the QC trace only the injection.
   *  @param {At} at @returns {Kind[]} */
  function kinds(at) {
    const f = find(at.file, at.adduct).file;
    if (!f) return [];
    return KINDS.filter(k => k === "qc" || (Number.isFinite(at.mz) && (k === "xic" || f.kind !== "mrm")));
  }

  /** the channel of the row in a file of transitions, the one nearest to its RT when the method repeats it @param {any} f @param {At} at */
  async function channel(f, at) {
    const near = (/** @type {number | null | undefined} */ a, /** @type {number | null | undefined} */ b) => (a == null || b == null ? a == b : Math.abs(a - b) <= TRANSITION);
    const far = (/** @type {any} */ tr) => at.rt == null || !tr.rt?.length ? 0 : Math.max(tr.rt[0] - at.rt, at.rt - tr.rt[tr.rt.length - 1], 0);
    const all = (await getMrm(f.k)).filter((/** @type {any} */ tr) => near(tr.q1, at.mz) && near(tr.q3, at.q3));
    return all.sort((/** @type {any} */ a, /** @type {any} */ b) => far(a) - far(b))[0];
  }

  /** a new panel with the trace of the row @param {any} f @param {At} at */
  async function trace(f, at) {
    if (f.kind === "mrm") {
      const tr = await channel(f, at);
      if (!tr) return null;
      const key = trKey(tr), panel = G.openWithUndo(G.addPanel("mrm", { tab: "mrm", tr: [key], imode: "man", intf: "all", intfFixed: true }));
      // the other files shown keep their panels; in this one they start hidden, as in an XIC of one file
      const others = app().files.filter((/** @type {any} */ o) => o !== f && o.vis && !o.gone && o.kind === "mrm");
      await Promise.all(others.map(async (/** @type {any} */ o) => { for (const c of await getMrm(o.k)) if (trKey(c) === key) panel.hid[`m|${o.k}|${c.id}`] = true; }));
      G.draw(panel);
      return panel;
    }
    const before = new Set(app().panels);
    await G.openXic(null, { mz: at.mz, diretto: true, ...(at.with ? {} : { file: f.k }) });
    return app().panels.find((/** @type {any} */ q) => !before.has(q)) || null;
  }

  /** Opens one piece of evidence; resolves true when it is on screen. @param {{ kind: Kind } & At} at */
  async function open(at) {
    const f = find(at.file, at.adduct).file;
    if (!f || !kinds(at).includes(at.kind)) return false;
    G.setView("data");
    G.goToFileTab(f, at.kind !== "qc");
    if (at.kind === "qc") {
      G.soloFile(f);
      if (Number.isFinite(at.rt)) {
        const chrom = () => app().panels.find((/** @type {any} */ q) => q.type === "chrom" && q.tab === f.kind);
        await wait(() => chrom()?._a, 4000);
        await goRt(at.rt, chrom());
      }
      return true;
    }
    const hidden = [f, ...(at.with || []).map(name => find(name, at.adduct).file)].filter(x => x && !x.vis);
    if (hidden.length) setVisOf(hidden, true);
    const key = JSON.stringify([at.with ? "" : f.file, at.mz, at.q3 ?? null]), kept = opened.get(key);
    const panel = kept && app().panels.includes(kept) ? kept : await trace(f, at);
    if (!panel) return false;
    opened.set(key, panel);
    await wait(() => panel._a, 4000);
    if (!panel._a) return false;
    if (at.kind === "spectrum" && !app().panels.some((/** @type {any} */ q) => q.type === "spec" && q.link === panel.id)) {
      const sp = G.newSpec(panel, null, null, f.k);
      // without the RT of the row, the highest point of the trace
      if (!Number.isFinite(at.rt)) await G.apexSpectrum(panel, sp);
    }
    await goRt(at.rt, panel);
    G.reveal(panel);
    return true;
  }

  /** the injection `file` at the place of a row of the attribution table @param {string} file @param {any} [row] @returns {At} */
  const at = (file, row) => ({ file, mz: row?.mz, q3: row?.q3, rt: row?.rt, adduct: row?.adduct });

  U.evidence = { kinds, open, find, at };
})();
