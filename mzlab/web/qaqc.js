// @ts-strict
"use strict";
// QA/QC panel of the drawer («QA/QC»): measures of the series, never verdicts (NORMAN guide, Hollender et al. 2023; BP4NTA).
//   - type of each file (sample, blank, QC, standard, dark): guessed from the name (project.py + QC / dark words), corrected by hand
//   - control ions chosen by the user (internal standards; in HR also known ions): RT found and RT shift, area, area relative to the
//     median, observed m/z and error in ppm (HR only), drift along the order of the files, CV of the areas, mass accuracy
//   - sample / blank ratio of a chosen ion (3:1 or 10:1) and, in HR, of the features of an mzFinder table
// Low resolution: only RT and area of the standards the user chose and the blanks; no list of ions of the sample (principle 1).
// This file is what start-up needs: the state, the type of each file, the part of the workflow file. The measures and the drawing of the panel are
// qaqc-corpo.js, read the first time one of them is called.
// The numbers come from /api/qaqc (mzlab/qaqc.py); the state (roles, ions, threshold) is saved in localStorage qqq.qaqc and in the workflow file.
const QAQC = (() => {
  const KEY = NOMI.KEY("qaqc");
  const ROLES = ["sample", "blank", "qc", "standard", "dark"];
  const t = (k, p) => I18N.t(k, p);
  /** @returns {{ roles: Record<string, any>, ions: any[], thr: number, win: number, ratio: Record<string, any>, seq: number }} */
  const blankState = () => ({ roles: {}, ions: [], thr: 3, win: 0.5, ratio: { text: "", rt: "" }, seq: 1 });
  let st = blankState();
  /** @type {{ ions: any[], ratio: any, feat: any, at: string | null }} */
  let res = { ions: [], ratio: null, feat: null, at: null };      // last results, read by the study report
  Object.assign(st, lsObj(KEY));
  // the roles are not stored here any more: they belong to the sample table (samples.js, notebook NB.session)
  const save = () => { try { localStorage.setItem(KEY, JSON.stringify({ ...st, roles: {} })); } catch (_) { /* no storage */ } };

  // ---------------------------------------------------------------- the series and the type of each file
  const series = () => (typeof E !== "undefined" && E.files ? E.files : []).filter(f => !f.gone && (f.lv || 1) === 1 && f.kind !== "mrm" && f.kind !== "empty");
  function guessRole(f) {
    const n = String(f.file || "") + " " + String(f.label || "");
    if (/(^|[_\-\s.])(qc|pool|pooled)([_\-\s.\d]|$)/i.test(n)) return "qc";
    if (/(^|[_\-\s.])(dark|buio)([_\-\s.\d]|$)/i.test(n)) return "dark";
    return f.type === "blank" ? "blank" : f.type === "standard" ? "standard" : "sample";
  }
  // role of samples/1 -> role of the QA/QC
  const FROM_SAMPLES = { sample: "sample", t0: "sample", infusion: "sample", blank: "blank", dark: "dark", qc: "qc", std: "standard", calibration: "standard" };
  // st.roles only holds the old roles read at loading (migration of the notebook v1)
  const roleOf = f => (f.role && FROM_SAMPLES[f.role]) || (ROLES.includes(st.roles[f.file]) ? st.roles[f.file] : guessRole(f));
  const roleName = r => (r === "blank" ? t("qaqc.role.blank") : r === "qc" ? t("qaqc.role.qc") : r === "standard" ? t("qaqc.role.standard") : r === "dark" ? t("qaqc.role.dark") : t("qaqc.role.sample"));

  // ---------------------------------------------------------------- workflow file and report
  const exportState = () => ({ roles: Object.fromEntries(series().map(f => [f.file, roleOf(f)])), ions: st.ions.map(i => ({ ...i })), threshold: st.thr, rt_window: st.win, ratio: { ...st.ratio } });
  function importState(s) {
    if (!s || typeof s !== "object") return;
    st = { ...blankState(), roles: { ...(s.roles || {}) }, ions: (s.ions || []).map(i => ({ ...i })), thr: s.threshold === 10 ? 10 : 3, win: +s.rt_window > 0 ? +s.rt_window : 0.5, ratio: { text: "", rt: "", ...(s.ratio || {}) } };
    st.seq = 1 + maxOf(st.ions.map(i => i.id || 0), 0);
    res = { ions: [], ratio: null, feat: null, at: null };
    save();
  }

  // the measures and the panel, from qaqc-corpo.js: a direct call once it has been read, so that a panel painted again does not blink
  const body = (/** @type {string} */ f) => (/** @type {any[]} */ ...a) => {
    const W = /** @type {any} */ (window);
    return W.QAQC_CORPO ? W.QAQC_CORPO[f](...a) : loadScript("qaqc-corpo.js").then(() => W.QAQC_CORPO[f](...a));
  };
  return { mount: body("mount"), run: body("run"), runRatio: body("runRatio"), runFeatures: body("runFeatures"), addIon: body("addIon"), exportState, importState, series, roleOf, roleName, guessRole, save,
    get state() { return st; }, get results() { return res; }, ROLES };
})();
window.QAQC = QAQC;
