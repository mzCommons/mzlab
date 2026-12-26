// @ts-strict
"use strict";
// Registry of the experiment types of the Dati view (format esperimenti/1): the only place that names Full Scan, MS2 (Product Ion) and MRM.
// Classic script, loaded after stato.js. A new experiment type is one entry here plus its texts in modi.js (didattica = key of QMODI.M).
const ESP = (() => {
  const voci = [
    { id: "full", ordine: 1, etichetta: "Full Scan", didattica: "full", spettri: true, tempo: true, vista: "tic-spettro" },
    { id: "ms2", ordine: 2, etichetta: "MS2 (Product Ion)", didattica: "prod", spettri: true, chiuso: true, unico: true },
    { id: "mrm", ordine: 3, etichetta: "MRM", didattica: "mrm", spettri: false },
    // direct infusion: with MSn on fixed precursors the tree of infusione.js, with MS1 scans only the mean spectrum of the file
    { id: "infusion", ordine: 4, etichetta: I18N.t("inf.name"), didattica: "msn", spettri: true, vista: "tic-spettro", nodi: true },
    // no scans: the traces of a UV detector, a diode array, an FID (the engine's kinds `pda` and `analog`). Read from the file, never picked by hand
    { id: "trace", ordine: 5, etichetta: I18N.t("files.mode.analog"), vista: "trace", auto: true },
  ];
  const voce = id => voci.find(v => v.id === id);
  // What an experiment type of api/channels (kind.proposed) starts on: the kind of channel of the first trace (canali.js picks the channel of the file) and
  // whether the XIC lens is proposed. A default, not a permission: a type never switches a tool off.
  const predefiniti = {
    "lc-full": { channel: "tic", lente: true },
    "lc-ms2-targeted": { channel: "ms2", lente: true },
    "lc-dda": { channel: "ms1", lente: true },
    "lc-mrm": { channel: "srm", lente: true },
    "lc-sim": { channel: "sim", lente: true },
    "msn-infusion": { channel: "profondo", lente: false },
    "ms1-infusion": { channel: "tic", lente: false },
    "mixed": { channel: "tic", lente: true },
    "uv-only": { channel: "uv", lente: true },
  };
  /** the experiment type of a kind of the engine @param {string} k */
  const tipo = k => k === "pda" || k === "analog" ? "trace" : k;
  /** the signal the chromatogram of a file without scans starts on: the diode array, else the first detector, else the pressure @param {any} f */
  const segnale = f => { const a = f?.analog || [], d = a.find((/** @type {any} */ x) => x.kind !== "pressure"); return f?.pda ? "pda" : d ? "an:" + d.id : a.length ? "press" : "tic"; };
  /** files without scans have each their own detectors: with none of the shown ones holding the signal of the panel, it goes to the first signal of the first of them @param {any} p */
  const segui = p => {
    if (p.type !== "chrom" || p.kind === "reg" || CANALI.on(p)) return;
    const fs = shownFor(p); if (!fs.length || fs.some((/** @type {any} */ f) => p.kind === "pda" ? f.pda : isAnalog(p.kind) && analogOf(f, p.kind))) return;
    p.kind = segnale(fs[0]); ctl(p);
  };
  /** @param {string | null | undefined} tipo */
  const predefinito = tipo => predefiniti[tipo || ""] || predefiniti["lc-full"];
  /** @param {any} p */
  // the channel a type starts on among the channels `v` of a file (`quant`: tells the SRM transition the student quantifies); null = the TIC
  /** @param {string} tipo @param {any[]} v @param {(x: any) => boolean} quant */
  const scegli = (tipo, v, quant) => {
    const d = predefinito(tipo).channel, liv = n => v.find(x => x.family === "ms" && x.ms_level === n);
    return d === "ms1" ? liv(1) : d === "ms2" ? liv(2) : d === "profondo" ? v.filter(x => x.family === "ms").sort((a, b) => b.ms_level - a.ms_level)[0]
      : d === "srm" ? v.find(x => x.family === "srm" && quant(x)) || v.find(x => x.family === "srm") : d === "uv" ? v.find(x => x.family === "uv") : d === "sim" ? v.find(x => x.family === "sim") || null : null;
  };
  // The types flagged `unico` (MS2) are never overlaid: of several ticked files of such a type only one is drawn, and the list never keeps two ticked.
  /** @param {any} f */
  const unico = f => !!(voce(f.kind) || {}).unico;
  /** the files to draw: one file per `unico` type (the current one if it is ticked, else the first), with the files that share its name @param {any[]} l */
  const soloUno = l => {
    const out = [], keep = new Map();
    for (const f of l) if (unico(f) && !keep.has(f.kind)) keep.set(f.kind, l.find(g => g.kind === f.kind && g.k === E.cur) || f);
    for (const f of l) { const k = keep.get(f.kind); if (!unico(f) || f === k || (typeof sibsOf === "function" && sibsOf(k).includes(f))) out.push(f); }
    return out;
  };
  /** after a change of the ticks: of the files of an `unico` type the one ticked last stays (`had` = the ticked keys before the change) @param {Set<number>} had */
  const unici = had => {
    const on = E.files.filter((/** @type {any} */ f) => f.vis && !f.gone && unico(f));
    for (const f of on) if (!had.has(f.k)) { E.files.forEach((/** @type {any} */ g) => { if (g.kind === f.kind && g !== f && !sibsOf(f).includes(g)) g.vis = false; }); return; }
    const keep = soloUno(on); on.forEach((/** @type {any} */ f) => { if (!keep.includes(f)) f.vis = false; });
  };
  // the experiment of a panel: the MRM panel is its own, the other ones follow their tab
  const di = p => p.type === "mrm" ? "mrm" : p.tab;
  return {
    formato: "esperimenti/1", voci, voce, predefiniti, predefinito, scegli, unico, soloUno, unici, tipo, segnale, segui,
    mrm: /** @param {any} p */ p => p.type === "mrm",
    ids: voci.map(v => v.id), scelte: voci.filter(v => !v.auto).map(v => v.id),      // scelte: the types a person can pick
    // [id, label] in order: what the tab bar and the overview list
    coppie: voci.map(v => [v.id, v.etichetta]),
    etichetta: id => (voce(id) || { etichetta: id }).etichetta,
    di,
    // the id of the product-ion experiment, for the code that only has to name it
    ms2: "ms2",
    full: "full",
    /** @param {any} p */
    // a trace with scans behind (not the MRM) can open a spectrum
    spettri: p => { const v = voce(di(p)); return v ? v.spettri : true; },
    didattica: id => (voce(id) || {}).didattica,           // key of the teaching texts in modi.js
  };
})();
