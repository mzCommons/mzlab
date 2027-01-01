// @ts-strict
"use strict";
// Open data: files for MassBank (record, text format 2.x) and SIRIUS 6 (.ms) from ONE high-resolution MS2 spectrum. No server gets anything: the files are downloaded and the user
// decides if and where to upload them (NORMAN 2023 guidance, FAIR data). Never in low resolution (Principle 1: no record with annotations there).
// The compound fields (name, SMILES, InChIKey) are typed by the user (SMILES may come from «Disegno»); instrument, ionisation, collision energy, precursor and peaks come from the mzML.
// The files are written by the engine (`spectrum-export/1`, WORKFLOW.engineExport: the library .wasm on the site, the app's `specexport` op, `mzlab-cli spectrum export`); this page keeps no format, no exact mass and no adduct shift:
// it collects the fields, shows the notices of the document through `lang/` keys and downloads the text. The menu entries are in fair-azioni.js (start-up); this file loads on their first use. The adducts and the instrument type it offers are the engine's (`spectrum-export-options/1`).
/** Hands a `.ms` text to the SIRIUS open on this computer (app only: SIRIUS refuses web pages); `sirius-send/1`. It starts no computation there. */
const toSirius = text => WORKFLOW.engineCall("", "sirius", { ms: text });
/** What the SIRIUS open on this computer found for the features it was sent (app only): `{ project, files }`, the texts of its result tables. */
const fromSirius = () => WORKFLOW.engineCall("", "sirius_results", {});
/** The button of the dialog `d`: sends what `msText` writes, then closes; an error stays in the dialog. */
async function sendFrom(d, msText, what) {
  const b = d.querySelector("#fa-send"); b.disabled = true;
  try {
    const text = await msText(); if (text == null) return;
    const r = await toSirius(text);
    WORKFLOW.logOp("send_sirius", what);
    d.close(); if (typeof nearMsg === "function") nearMsg(I18N.t("fair.si.sent", { project: r.project }));
  } catch (e) { d.querySelector("#fa-msg").textContent = I18N.why(e); } finally { b.disabled = false; }
}
const FAIR = (() => {
  // the licences MassBank accepts for contributed records
  const LICENSES = ["CC BY", "CC0", "CC BY-SA", "CC BY-NC", "CC BY-NC-SA"];
  const one = s => String(s == null ? "" : s).replace(/[\r\n]+/g, " ").trim();
  const num = (v, d) => (Number.isFinite(+v) ? (+v).toFixed(d) : "");

  /** The date of a record as the page's user reads it, `YYYY.MM.DD` (local time). */
  const today = () => { const d = new Date(); return `${d.getFullYear()}.${String(d.getMonth() + 1).padStart(2, "0")}.${String(d.getDate()).padStart(2, "0")}`; };

  /** The document of the engine for one spectrum of the panel (`specOf`); `extra` joins the spectrum data (ms1, name, formula, adduct). */
  const engine = (format, params, spec, extra = {}) => WORKFLOW.engineExport(format, params, { mz: spec.mz, it: spec.y, prec: spec.prec, rt: spec.rt, sid: spec.sid, file: spec.file, polarity: spec.polarity, ce: spec.ce, nce: spec.nce, act: spec.act, ...extra });

  // ------------------------------------------------------------------ dialog (browser only)
  const T = (k, p) => I18N.t(k, p);
  const EHt = s => EH(s == null ? "" : s);
  const mem = { get: () => { return lsObj(NOMI.KEY("fair")); }, set: v => { try { localStorage.setItem(NOMI.KEY("fair"), JSON.stringify(v)); } catch (_) { /* storage blocked */ } } };

  async function ocl() {
    if (window.OCL) return window.OCL;
    try { const mod = await import("./vendor/openchemlib.js"); window.OCL = mod.default || mod; return window.OCL; } catch (_) { return null; }
  }
  /** formula and exact mass from a SMILES (OpenChemLib); null if it cannot be read */
  async function fromSmiles(smi) {
    const O = await ocl(); if (!O || !O.Molecule || !one(smi)) return null;
    try { const mf = O.Molecule.fromSmiles(one(smi), { noCoordinates: true }).getMolecularFormula(); return { formula: mf.formula, mass: mf.absoluteWeight }; } catch (_) { return null; }
  }

  /** the data of the MS2 spectrum of a panel: from workflow.js plus what the scan says about activation and collision energy; null in low resolution */
  function specOf(p) {
    const x = window.WORKFLOW && WORKFLOW.extractSpecData(p); if (!x || x.isLr) return null;
    const d0 = p._a.data[0].d, d = { ...d0, ...(d0.scan || {}) }, s = x.spec;
    return { mz: s.peaks.map(a => a[0]), y: s.peaks.map(a => a[1]), prec: s.prec, rt: s.rt, sid: x.sid, file: x.fn, polarity: s.polarity, ce: d.ce != null ? d.ce : null, nce: !!d.nce, act: d.act || "", parent: d.parent, k: (p._a.data[0].f || {}).k };
  }
  // the entries of the menu exist only for high-resolution MS2 spectra
  const available = p => { try { return !!specOf(p); } catch (_) { return false; } };
  const safe = s => String(s || "spectrum").replace(/\.[^.]+$/, "").replace(/[^\w.-]+/g, "_").slice(0, 60);

  /** MS1 peaks (parent scan of the MS2, from the file) around the precursor for SIRIUS: the isotope pattern; {} if the file does not say which scan it was */
  async function ms1Of(spec) {
    if (spec.parent == null || spec.k == null) return null;
    try { const r = await J(`api/scan?k=${spec.k}&sid=${spec.parent}` + (window.HR ? HR.q() : "")); const lo = spec.prec - 1.5, hi = spec.prec + 7, mz = [], it = [];
      r.mz.forEach((m, i) => { if (m >= lo && m <= hi && r.y[i] > 0) { mz.push(m); it.push(r.y[i]); } }); return mz.length ? { mz, it } : null; } catch (_) { return null; }
  }

  async function openDialog(p, kind) {
    const spec = specOf(p); if (!spec) return;
    const w = await WORKFLOW.windowSpecData(p); spec.sid = w.sid; spec.rt = w.spec.rt; spec.prec = w.spec.prec;
    const mem0 = mem.get(); let info = {};
    try { if (spec.k != null) info = await J(`api/fileinfo?k=${spec.k}`); } catch (_) { /* optional */ }
    // the adducts and the instrument type the analyzers suggest come from the engine's tables (spectrum-export-options/1)
    const source = E.files[spec.k]?.source, opt = await WORKFLOW.engineExportOptions(source ? { analyzers: info.analyzers || [], source } : info.analyzers);
    const mb = kind === "massbank";
    let d = /** @type {HTMLDialogElement | null} */ (document.getElementById("fairdlg")); if (!d) { d = document.createElement("dialog"); d.id = "fairdlg"; d.dataset.track = ""; document.body.appendChild(d); }      // data-track: typed fields ask before Esc, X or a click outside lose them (dialog-comune.js)
    const f = (id, label, val, extra = "") => `<label class="fr"><span>${T(label)}</span><input id="fa-${id}" value="${EHt(val == null ? "" : val)}" ${extra}></label>`;
    const sel = (id, label, opts, val) => `<label class="fr"><span>${T(label)}</span><select id="fa-${id}">${opts.map(v => `<option${v === val ? " selected" : ""}>${EHt(v)}</option>`).join("")}</select></label>`;
    const pol = spec.polarity < 0 ? "-" : "+";
    d.innerHTML = `<div class="top" style="display:flex;align-items:center"><h3 style="margin:0;flex:1">${T(mb ? "fair.mb.title" : "fair.si.title")}</h3><button class="x" id="fa-x" aria-label="${T("common.close")}" title="${T("common.close")}">&times;</button></div>
      <div class="sm muted" style="margin:4px 0 8px">${T(mb ? "fair.mb.note" : "fair.si.note")}</div>
      <div class="sm muted">${EHt(spec.file)} · scan ${EHt(spec.sid)} · m/z ${num(spec.prec, 4)} · ${spec.ce != null ? "CE " + +(+spec.ce).toFixed(2) + (spec.nce ? " %" : " eV") : T("fair.noCe")}${spec.act ? " · " + EHt(spec.act) : ""}</div>
      <fieldset class="fa"><legend>${T("fair.compound")}</legend>${f("name", "fair.name", mem0.lastName || "")}
        <label class="fr"><span>SMILES</span><input id="fa-smiles" value="" autocomplete="off"><button type="button" id="fa-draw" ${window.TPDraw && TPDraw.ready && TPDraw.ready() ? "" : "hidden"}>${T("fair.fromDraw")}</button></label>
        ${mb ? f("ik", "fair.inchikey", "", 'placeholder="XXXXXXXXXXXXXX-YYYYYYYYYY-Z" spellcheck="false"') + f("inchi", "fair.inchi", "") : f("formula", "fair.formulaOpt", "")}
        <div class="sm muted" id="fa-calc" role="status"></div></fieldset>
      <fieldset class="fa"><legend>${T("fair.acq")}</legend>${sel("prec", "fair.precType", opt.adducts, pol === "+" ? "[M+H]+" : "[M-H]-")}
        ${mb ? f("instr", "fair.instrument", info.instrument || "") + f("itype", "fair.itype", opt.instrument_type) : ""}</fieldset>
      ${mb ? `<fieldset class="fa"><legend>${T("fair.record")}</legend>${f("contrib", "fair.contributor", mem0.contributor || "")}${f("id", "fair.recordId", "MZLAB" + String(spec.sid).replace(/\W+/g, "").padStart(5, "0"))}
        ${f("authors", "fair.authors", mem0.authors || "")}${sel("lic", "fair.license", LICENSES, mem0.license || "CC BY")}</fieldset>` : ""}
      <div id="fa-msg" class="sm" role="alert" style="margin:8px 0"></div>
      <div class="bar">${mb ? "" : `<button type="button" id="fa-send" title="${T(window.MZLAB_DESKTOP ? "fair.si.sendTip" : "fair.si.sendApp")}" ${window.MZLAB_DESKTOP ? "" : "disabled"}>${T("fair.si.send")}</button>`}<button type="button" id="fa-go" class="pri">${T("fair.download")}</button></div>`;
    const $ = id => d.querySelector("#fa-" + id), val = id => ($(id) ? $(id).value.trim() : "");
    $("x").onclick = () => { if (window.DLG) DLG.cancel(d); else d.close(); };
    if ($("draw")) $("draw").onclick = async () => { try { $("smiles").value = (await TPDraw.smiles()) || ""; $("smiles").dispatchEvent(new Event("change")); } catch (_) { /* drawing not ready */ } };
    let calc = null;
    $("smiles").onchange = async () => { calc = await fromSmiles(val("smiles")); $("calc").textContent = calc ? `${calc.formula}, ${calc.mass.toFixed(6)}` : (val("smiles") ? T("fair.err.smilesBad") : ""); if (calc && $("formula") && !val("formula")) $("formula").value = calc.formula; };
    /** the `.ms` text of the spectrum with the fields of the dialog; null when it cannot be written (the reason is in the dialog) */
    const msText = async () => {
      const m = $("msg"); m.textContent = "";
      if (!(spec.prec > 0)) { m.textContent = T("fair.err.prec"); return null; }
      const doc = await engine("sirius", {}, spec, { ms1: await ms1Of(spec), adduct: val("prec"), name: val("name") || `${safe(spec.file)}_${spec.sid}`, formula: val("formula") });
      if (doc.text == null) m.textContent = T("err.export.peaks");
      return doc.text;
    };
    if ($("send")) $("send").onclick = () => sendFrom(d, msText, { file: spec.file, sid: spec.sid });
    $("go").onclick = async () => {
      const m = $("msg"); calc = await fromSmiles(val("smiles"));
      if (mb) {
        const params = { name: val("name"), smiles: val("smiles"), inchikey: val("ik").toUpperCase(), inchi: val("inchi"), formula: calc ? calc.formula : "", contributor: val("contrib"), id: val("id"), authors: val("authors"), license: val("lic"), instrument: val("instr"), itype: val("itype"), adduct: val("prec"), date: today() };
        const doc = await engine("massbank", params, spec);
        m.innerHTML = doc.errors.map(x => ({ ...x, cls: "err" })).concat(doc.warnings.map(x => ({ ...x, cls: "muted" }))).map(x => `<div class="${x.cls}">${EHt(T(x.key, x.params))}</div>`).join("");
        if (doc.errors.length) return;
        mem.set({ ...mem.get(), contributor: params.contributor, authors: params.authors, license: params.license, lastName: params.name });
        dl(`${safe(spec.file)}_scan_${spec.sid}_massbank.txt`, doc.text, "text/plain;charset=utf-8");
        if (window.WORKFLOW) WORKFLOW.logOp("export_massbank_record", { file: spec.file, sid: spec.sid });
      } else {
        const text = await msText(); if (text == null) return;
        dl(`${safe(spec.file)}_scan_${spec.sid}.ms`, text, "text/plain;charset=utf-8");
        if (window.WORKFLOW) WORKFLOW.logOp("export_sirius_ms", { file: spec.file, sid: spec.sid });
      }
      d.close();
    };
    d.showModal();
  }

  const massbank = p => openDialog(p, "massbank"), sirius = p => openDialog(p, "sirius");
  return { LICENSES, massbank, sirius, toSirius, fromSirius, specOf, available };
})();
if (typeof window !== "undefined") window.FAIR = FAIR;
// the actions of the spectrum menu (registry actions/1): a high-resolution MS2 spectrum as a MassBank record or a SIRIUS .ms file
if (typeof module !== "undefined") module.exports = FAIR;
