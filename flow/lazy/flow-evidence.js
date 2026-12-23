// @ts-check
// Shared by every Flow report: open the evidence of a result, the XIC, the spectrum or the QC trace of one injection, in the Data view. The app's own
// panels draw it; nothing is recomputed here. A file that is not open, or open twice, is said so, never guessed.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  /** @typedef {"xic" | "spectrum" | "qc"} Kind */
  /** @type {Kind[]} */
  const KINDS = ["xic", "spectrum", "qc"];
  const wait = (/** @type {() => unknown} */ ok, /** @type {number} */ ms) => new Promise(done => {
    const t0 = performance.now(), tick = () => (ok() || performance.now() - t0 > ms ? done(undefined) : setTimeout(tick, 50));
    tick();
  });

  /** The open file with this name: `{file}` when there is exactly one, else why not. @param {string} name */
  function find(name) {
    const open = (G.E?.files || []).filter((/** @type {any} */ f) => !f.gone && f.file === name);
    return open.length === 1 ? { file: open[0] } : { why: open.length ? "ambiguous" : "closed" };
  }

  /** What can be opened for this cell: the XIC and the spectrum need the m/z of the row, the QC trace needs only the injection.
   *  @param {{ file: string, mz?: number | null }} at @returns {Kind[]} */
  function kinds(at) {
    if (!find(at.file).file) return [];
    return KINDS.filter(k => k === "qc" || Number.isFinite(at.mz));
  }

  /** Opens one piece of evidence; resolves true when it is on screen. @param {{ kind: Kind, file: string, mz?: number | null, rt?: number | null }} at */
  async function open(at) {
    const hit = find(at.file), f = hit.file;
    if (!f || !KINDS.includes(at.kind) || (at.kind !== "qc" && !Number.isFinite(at.mz))) return false;
    G.setView("data");
    G.goToFileTab(f);
    if (at.kind === "qc") { G.soloFile(f); return true; }
    const before = new Set(G.E.panels);
    await G.openXic(null, { mz: at.mz, diretto: true, file: f.k });
    const panel = G.E.panels.find((/** @type {any} */ q) => !before.has(q));
    if (!panel) return false;
    await wait(() => panel._a, 4000);
    if (!panel._a) return false;
    if (at.kind === "spectrum") await G.apexSpectrum(panel, G.newSpec(panel, null, null, f.k));
    if (Number.isFinite(at.rt)) G.ricGoRt(at.rt, panel);
    return true;
  }

  U.evidence = { kinds, open, find };
})();
