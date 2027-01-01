// @ts-strict
"use strict";
// The place of the «Sample metadata» section of the «Statistica» panel (first section): the table of SAMPLES (samples.js), one row per file. The table itself
// is samples-panel.js, read when the section is first shown.
// Every edit goes through SAMPLES.apply, the only writer of roles, subtypes, times and their confirmation.
// the metadata of the files (type, time, concentration, replicate) are one undoable action (commands.js): the snapshot is the table of all the open files
COMMANDS.handler("samples.meta", {
  read: () => JSON.stringify([SAMPLES.files().map(f => [f.file, SAMPLES.kindOf(f), f.time ?? null, f.tconf !== false, f.conc ?? null, f.cunit ?? null, f.rep ?? null, f.cx ?? null, f.kept ?? null]), NB.sampleCols ?? null, NB.sampleEx ?? null]),
  apply: (_p, snap) => {
    const [files, cols, ex] = JSON.parse(snap);
    NB.sampleCols = cols ?? undefined; NB.sampleEx = ex ?? undefined; if (typeof nbSave === "function") nbSave();
    SAMPLES.apply(files.map(([file, role, time, tconf, conc, cunit, rep, cx, kept]) => ({ file, role, time, tconf, conc, cunit, rep, kept, cx: cx ?? undefined })));
    if (typeof renderFiles === "function") renderFiles();
  },
});
/** Edits the metadata of the files (SAMPLES.apply) as one undo step. @param {any[]} entries */
function samplesEdit(entries) { return COMMANDS.run("samples.meta", COMMANDS.GLOBAL, () => SAMPLES.apply(entries)); }
SAMPLES.mount = (/** @type {any} */ box) => loadScript("m:samples-panel.js").then(() => SAMPLES.mount(box)).catch(console.error);          // the module puts the real one here
if (typeof STAT !== "undefined") STAT.add({ id: "meta", title: "meta.title", visible: () => true, mount: box => SAMPLES.mount(box) });
