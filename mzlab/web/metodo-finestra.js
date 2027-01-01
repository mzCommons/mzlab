// @ts-check
// The Method window (acquisition method of the open file, read from the mzML or the raw file). Read at the first use by `showMethod` of eventi.js, with metodo-m.js, metodo-incl.js and
// metodo-doc.js, or when the pointer or the focus reaches the button «Method». ES module.

let turn = 0;       // the last time the window was asked for
async function showMethod(/** @type {number | undefined} */ sel = undefined) {
  const f = E.files[E.cur], held = METODO_M.any();      // the Agilent *.m method folders loaded outside any run (metodo-m.js) show here too
  if (!f) return held ? showHeldMethods("") : info(I18N.t("method.none"));
  // the window opens at once with a placeholder; the contents (several reads of the file) replace it when ready
  const dlg = Q("#bigdlg");
  if (!dlg.open) big(I18N.t("method.dialog.title"), `<div class="muted sm" role="status" data-mfile="loading">${EH(I18N.t("method.loading"))}</div>`);
  // late = the window was closed, asked for another file or taken by another dialog (they share #bigdlg) while this file was read: its answer is dropped
  const mine = ++turn, title = Q("#bigtt").textContent, late = () => mine !== turn || !dlg.open || Q("#bigtt").textContent !== title;
  let m; try { m = await J("api/method?k=" + f.k); } catch (e_) { const e = /** @type {Lanciato} */ (e_); if (late()) return; dlg.close(); return held ? showHeldMethods(I18N.t("method.error", { message: EH(e.message) })) : info(I18N.t("method.error", { message: EH(e.message) })); }
  if (late()) return;
  const row = (a, b) => b == null || b === "" ? "" : `<tr><td class="muted">${EH(a)}</td><td>${EH(String(b))}</td></tr>`;   // values come from the file: always escaped here
  const src = f.source && { positive: "+", negative: "-", mixed: "\u00b1" }[m.polarity];   // the source the file names, never assumed
  const pol = ["positive", "negative", "mixed", "unknown"].includes(m.polarity) ? I18N.t(`method.pol.${m.polarity}`) + (src ? ` (${f.source}${src})` : "") : m.polarity;
  const labs = m.lab || [], li = labs.length ? Math.min(Math.max(sel ?? m.lab_pick ?? 0, 0), labs.length - 1) : -1, lab = labs[li];
  const sp = m.scan_params && !m.scan_params.error ? m.scan_params : null;       // high resolution / DDA file: the parameters stored in the scans themselves
  let h = "";
  const sec = (title, body, extra = "") => `<section class="msec"><h4>${title}${extra}</h4>${body}</section>`;

  /** The energies of the MS2: each one, or the ends of an energy that follows the m/z of the precursor (hundreds of values). @param {any} s */
  const ces = s => { const v = s.ce.map(N); return v.length ? (v.length > 12 ? `${v[0]}–${v[v.length - 1]}` : v.join(", ")) + (s.nce ? "" : " eV") : ""; };
  const N = (/** @type {any} */ v) => METODO_DOC.shown(v);       // every number of this window: two decimals (the rule of crates/mzlab-core/src/methodview.rs)
  const scanLike = m.kind === ESP.full || m.kind === ESP.ms2;
  const expTbl = `<table>${row(I18N.t("method.row.polarity"), pol)}${scanLike ? row(I18N.t("method.row.massRange"), m.scan_window ? `m/z ${N(m.scan_window[0])}-${N(m.scan_window[1])}` : "") : ""}${row(I18N.t("method.row.duration"), m.rt_max > 0 ? `${N(m.rt_min)}-${N(m.rt_max)} min` : "")}${scanLike ? row(I18N.t("method.row.scans"), m.scans || "") + row(I18N.t("method.row.cycle"), m.cycle_s ? N(m.cycle_s) + " s" : "") : ""}${m.kind === ESP.ms2 ? row(I18N.t("method.row.precursors"), m.precursors.map(N).join(", ")) + row(I18N.t("method.row.ce"), m.ce.length ? m.ce.map(N).join(", ") + " eV" : "") : ""}</table>`;
  const labName = x => x.sample ? I18N.t("method.name", { n: x.sample }) : x.name;       // «Metodo 1»: the .dam holds several methods, one per sample
  const trTbl = (window.SIMUI && SIMUI.methodTable(m.transitions)) ?? (m.transitions.length ? `<table><tr><th>${I18N.t("method.tr.name")}</th><th class="num">Q1 (m/z)</th><th class="num">Q3 (m/z)</th><th class="num">CE (eV)</th><th class="num">Dwell (ms)</th></tr>${m.transitions.map(t => `<tr><td>${EH(t.name || "")}</td><td class="num">${EH(t.q1 == null ? "—" : N(t.q1))}</td><td class="num">${EH(t.q3 == null ? "—" : N(t.q3))}</td><td class="num">${EH(t.ce == null ? "" : N(t.ce))}</td><td class="num">${t.dwell != null ? Math.round(t.dwell * 1000) : ""}</td></tr>`).join("")}</table>` : "");
  const who = [m.instrument, m.serial && `(${m.serial})`].filter(Boolean).join(" ");       // a file may name neither
  h += `<div class="msub"><span class="tag">${kindOf(f)}</span> <b>${EH(f.label)}</b> ${who ? `<span class="muted">· ${EH(who)}</span>` : ""}${labs.length || sp ? "" : ` <button type="button" class="go" id="m-load">${I18N.t("method.load")}</button>`} <button type="button" id="m-load-m">${I18N.t("method.load.dir")}</button></div><div class="mgrid">`;
  h += sec(I18N.t("method.sec.experiment"), `${expTbl}${trTbl}`);
  if (window.HR && HR.isHr(f, f.lv)) {       // high resolution: what the file says about itself and its instrument (the same body as the Flow Explore «File and instrument» tab)
    const fi = await J(`api/fileinfo?k=${f.k}`).catch(() => null);
    if (fi && !fi.error) { await loadScript("m:banco-file.js"); h += sec(I18N.t("cmd.fil.name"), `<div class="hri-body">${BFIL.fileHtml(fi)}</div>`); }
  }
  if (sp && !lab) {
    const n1 = sp.ms1, n2 = sp.ms2, nf = (v, d = 0) => v == null ? "" : (+v).toFixed(d), join = a => a.join(", ");
    const t1 = `<table>${row(I18N.t("method.row.analyzer"), n1.an)}${row(I18N.t("method.row.massRange"), n1.window ? `m/z ${N(n1.window[0])}-${N(n1.window[1])}` : "")}${row(I18N.t("method.row.resolution"), n1.res ? nf(n1.res) : "")}${row(I18N.t("method.row.inject"), n1.inject != null ? N(n1.inject) + " ms" : "")}${row(I18N.t("method.row.scansN"), nf(n1.n))}</table>`;
    const t2 = n2 ? `<table>${row(I18N.t("method.row.activation"), join(n2.act))}${row(I18N.t(n2.nce ? "method.row.ceNce" : "method.row.ce"), ces(n2))}${row(I18N.t("method.row.isolation"), n2.iso.length ? "±" + n2.iso.map(N).join(", ") + " m/z" : "")}${row(I18N.t("method.row.analyzer"), n2.an)}${row(I18N.t("method.row.resolution"), n2.res ? nf(n2.res) : "")}${row(I18N.t("method.row.inject"), n2.inject != null ? N(n2.inject) + " ms" : "")}${row("MS2", I18N.t("method.row.ms2n", { n: nf(n2.n), per: n2.per_cycle }))}</table>` : "";
    h += sec(I18N.t("method.sec.scanParams"), `<div class="sm hw"><b>Full Scan (MS1)</b></div>${t1}${n2 ? `<div class="sm hw" style="margin-top:8px"><b>MS2</b></div>${t2}` : ""}`);
  }
  if (lab && lab.check && lab.check.length) {
    const ic = { ok: `<span style="color:var(--ok)">${I18N.t("method.check.ok")}</span>`, diff: `<span style="color:var(--bad)">${I18N.t("method.check.diff")}</span>`, na: `<span class="muted">${I18N.t("method.check.na")}</span>` }, mtx = x => x && x.key ? I18N.t(x.key, x.params) : String(x ?? "");
    const bad = lab.check.filter(r => r.status === "diff").length;
    h += sec(I18N.t("method.check.title"), `<table><tr><th>${I18N.t("method.check.what")}</th><th>${I18N.t("method.check.method")}</th><th>${I18N.t("method.check.file")}</th><th></th></tr>${lab.check.map(r => `<tr><td>${EH(mtx(r.what))}</td><td>${EH(mtx(r.method))}</td><td>${EH(mtx(r.data))}</td><td>${ic[r.status] || ""}</td></tr>`).join("")}</table>
      ${bad ? `<div class="sm" style="margin-top:4px;color:var(--bad)">${I18N.t("method.check.bad", { n: bad, another: labs.length > 1 ? I18N.t("method.check.another") : "" })}</div>` : ""}`);
  }
  if (lab) {
    const pr = a => a.map(s => `<tr><td class="muted">${EH(s.label)}</td><td>${s.id === "ihe" ? I18N.t(s.value ? "method.source.on" : "method.source.off") : s.value + " " + s.unit}</td></tr>`).join("");
    const pick = labs.length > 1 ? `<div class="sm" style="margin:2px 0 6px">${I18N.t("method.source.pick", { select: `<select id="m-sel">${labs.map((x, i) => `<option value="${i}" ${i === li ? "selected" : ""}>${EH(labName(x))}</option>`).join("")}</select>` })}</div>` : `<div class="muted sm" style="margin:2px 0 6px">${I18N.t("method.source.from", { name: EH(labName(lab)) })}</div>`;
    h += sec(I18N.t("method.source.title"), pick + (lab.error ? `<div class="fail">${EH(lab.error_key ? I18N.t(lab.error_key, lab.params) : lab.error)}</div>` : lab.source.length || lab.compound.length ? `<table>${pr(lab.source)}${pr(lab.compound)}</table>` : ""));
  }
  h += "</div>";
  // one fetch of file_method/1 (lazy): the LC program and the diode array come from the .dam when it has a gradient, else from the file's own method; both say where each value comes from
  const fm = await loadScript("m:metodo-file.js").then(async () => { const d = await METODO_FILE.load(f); return METODO_FILE.parts(d, lab && lab.lc ? lab.lc.view : null); }, () => ({ seg: "", lc: "", dad: "", gc: "" }));
  h += fm.gc + fm.lc + fm.dad;
  if (held) h += await METODO_M.html(await J("api/metodo?k=" + f.k).then(r => (r || {}).method, () => null));       // the run's own method/1: the folders are checked against it
  h += await METODO_DOC.html(f, fm.seg);       // what the file itself says (method/1)
  h = h.replace(/m\/z/g, "<i>m/z</i>");   // m/z is always in italics
  if (late()) return;
  Q("#bigtt").textContent = I18N.t("method.dialog.title"); Q("#bigbody").innerHTML = h;
  {
    const sl = Q("#m-sel"); if (sl) sl.onchange = () => showMethod(+sl.value);
    const ld = Q("#m-load"); if (ld) ld.onclick = loadMethod;
    METODO_M.bind(showMethod);
    METODO_DOC.bind(f);
  }
}
// only the Agilent *.m method folders (no data file selected, or the method of the file could not be read): `note` is already escaped HTML
async function showHeldMethods(note) {
  const d = Q("#bigdlg"); if (d.open) d.close();
  big(I18N.t("method.dialog.title"), `<div class="msub"><button type="button" id="m-load-m">${I18N.t("method.load.dir")}</button></div>` + (note ? `<div class="sm">${note}</div>` : "") + (await METODO_M.html()).replace(/m\/z/g, "<i>m/z</i>"));
  METODO_M.bind(showMethod);
}
// a method can also be loaded here, without going back to the start screen; the picker takes the formats the program reads (METHOD_FORMATS, shell.js) and a Thermo .meth, which a drop on the page opens as data
function loadMethod() {
  const inp = document.createElement("input"); inp.type = "file";
  inp.accept = [...(typeof METHOD_FORMATS !== "undefined" ? METHOD_FORMATS.map(x => x.ext) : [".dam"]), ".meth"].flatMap(x => [x, x.toUpperCase()]).join(",");
  inp.onchange = async () => {
    const fl = /** @type {FileList} */ (inp.files)[0]; if (!fl) return;
    try {
      const j = await (await fetch("api/upload?as=method&name=" + encodeURIComponent(fl.name), { method: "POST", body: fl })).json();
      if (j.error) throw I18N.err(j);
      if (typeof ST !== "undefined") { ST.methods = j.methods || ST.methods; renderMethods(); }
      await methodWarn(await methodMismatch(fl.name)); showMethod();
    } catch (e_) { const e = /** @type {Lanciato} */ (e_); info(I18N.t("method.error", { message: EH(e.message) })); }
  };
  inp.click();
}
// the method just loaded against the open sample: the engine's check rows (instrument, type, mass range, transitions...) that differ, as the text of a notice (methodWarn shows it); the load is never blocked
async function methodMismatch(/** @type {string} */ name) {
  const f = E.files[E.cur]; if (!f) return null;
  try {
    const m = await J("api/method?k=" + f.k), labs = m.lab || [], lab = labs.findLast((/** @type {any} */ x) => x.name === name) || labs[m.lab_pick ?? 0];       // the method just uploaded, not the one preselected for the file
    const mtx = (/** @type {any} */ x) => x && x.key ? I18N.t(x.key, x.params) : String(x ?? "");
    const diffs = lab && lab.check ? lab.check.filter((/** @type {any} */ r) => r.status === "diff") : [];
    if (!diffs.length) return null;
    const what = [...new Set(diffs.map((/** @type {any} */ r) => mtx(r.what)))].slice(0, 4).join(", ") + (diffs.length > 4 ? "…" : "");
    return { method: lab.name, note: I18N.t("method.load.mismatch", { method: EH(lab.name), file: EH(f.label), what: EH(what) }), typeOnly: diffs.every((/** @type {any} */ r) => r.what && r.what.key === "chk.type") };
  } catch (_) { return null; /* no method answer: the Method window says why */ }
}

export {};
/** @type {any} */ (window).METHODWIN = { show: showMethod };
