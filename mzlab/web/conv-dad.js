// @ts-check
// The UV spectra (`conv.dad`) and the UV detector delay of «Download .mzML» (Advanced block of the table bar), loaded when that block opens on a list with a sample that has a UV trace (CONV.dad of
// conversione.js). The choice goes as it is to the writer (`to_mzml_with` of the `sciex` module, `nat2mzml` of the site engine and of the app): the `--dad-delay auto|MIN`
// of `mzlab-cli file convert`, the delay decided by `dad_delay.rs`. After each file the evidence the engine wrote (`mzLab dad delay`) is shown as it is.

/** @type {{ mode: string, min: string, log: string[] }} */
const DADST = { mode: "", min: "", log: [] };      // mode "" off (the default) | "auto" | "min"; log: the evidence of the files written, newest last

/** @param {string} k @param {Record<string, any>} [p] */
const DT = (k, p) => I18N.t(k, p);

/** the choice under «Name files by», shown only when a listed sample has a UV trace */
function mount(/** @type {any} */ conv) {
  const box = document.getElementById("cvdad"); if (!box) return;
  const on = conv.listed().some(uv);
  box.hidden = !on;
  if (!on) { box.replaceChildren(); return; }
  const opts = [["", "conv.dad.off"], ["auto", "conv.dad.auto"], ["min", "conv.dad.min"]].map(([k, t]) => h`<option value="${k}"${raw(DADST.mode === k ? " selected" : "")}>${DT(t)}</option>`).join("");
  box.innerHTML = h`<br><label title="${DT("conv.uv.title")}"><input type="checkbox" id="cvuv"${raw(conv.uvSpectra ? " checked" : "")}> ${DT("conv.uv")}</label><br><label>${DT("conv.dad")} <select id="cvdadk" title="${DT("conv.dad.title")}">${raw(opts)}</select></label> <label id="cvdadminl"${raw(DADST.mode === "min" ? "" : " hidden")}><input id="cvdadmin" type="number" step="0.01" inputmode="decimal" size="6" aria-label="${DT("conv.dad.minLabel")}"> min</label><div role="status" aria-live="polite"><ul class="muted sm" id="cvdadlog"></ul></div>`;
  const sel = /** @type {HTMLSelectElement} */ (box.querySelector("#cvdadk")), inp = /** @type {HTMLInputElement} */ (box.querySelector("#cvdadmin"));
  inp.value = DADST.min;
  const set = () => {
    DADST.mode = sel.value; DADST.min = inp.value.trim();
    /** @type {HTMLElement} */ (box.querySelector("#cvdadminl")).hidden = DADST.mode !== "min";
    const bad = DADST.mode === "min" && DADST.min === "";      // no minutes typed yet: off until they are
    inp.setAttribute("aria-invalid", bad ? "true" : "false");
    conv.dad = DADST.mode === "auto" ? "auto" : DADST.mode === "min" && !bad ? DADST.min : "";
    conv.paintSizes(); const e = document.getElementById("cvest"); if (e) e.textContent = conv.estimate();
  };
  sel.onchange = () => { set(); if (DADST.mode === "min") inp.focus(); };
  inp.oninput = set;
  const all = /** @type {HTMLInputElement} */ (box.querySelector("#cvuv"));
  all.onchange = () => { conv.uvSpectra = all.checked; conv.paintSizes(); };
  paint();
}

function paint() {
  const u = document.getElementById("cvdadlog"); if (!u) return;
  u.replaceChildren(...DADST.log.map(t => { const li = document.createElement("li"); li.textContent = t; return li; }));
}

/** the evidence of a written file: the app hands it with the file (`mzlabDad`), on the site it is the run's userParam of the mzML, after the method document (up to 2 MB) */
async function evidence(/** @type {any} */ blob) {
  if (blob.mzlabDad !== undefined) return blob.mzlabDad || null;
  if (!blob.size) return null;
  const m = /name="mzLab dad delay" value="([^"]*)"/.exec(await blob.slice(0, 3 << 20).text());
  return m ? JSON.parse(m[1].replace(/&#x([0-9A-F]+);/g, (_, x) => String.fromCodePoint(parseInt(x, 16))).replace(/&quot;/g, '"').replace(/&amp;/g, "&")) : null;
}

/** after a file with a delay asked: one line of evidence (or that this writer did not apply it), under the choice and as a note of the loading box */
async function note(/** @type {string} */ name, /** @type {Blob} */ blob) {
  let ev = null; try { ev = await evidence(blob); } catch (_) { ev = null; }
  const text = ev
    ? DT("conv.dad.done", { name, min: I18N.fix(ev.min, 3), source: I18N.t(`conv.dad.src.${ev.source}`), peaks: ev.peaks, corr: I18N.fix(ev.corr, 2) }) + (ev.warnings || []).map((/** @type {string} */ w) => " " + I18N.t(`conv.dad.w.${w}`)).join("")
    : DT("conv.dad.none", { name });
  DADST.log = [...DADST.log, text].slice(-20); paint();
  const box = document.getElementById("up");
  if (box) { const d = document.createElement("div"); d.className = "note"; d.dataset.dad = ""; d.setAttribute("role", "status"); d.textContent = text; box.appendChild(d); setTimeout(() => d.remove(), 20000); }
}

/** whether the listed file `n` has a UV trace (an open sample whose engine entry says `pda`) */
const uv = (/** @type {string} */ n) => E.files.some((/** @type {any} */ f) => f && !f.gone && f.pda && String(f.file).split("#")[0] === n);
/** the delay passed for `n`: the choice, but for an open sample with no UV trace, which keeps its bytes (one set aside or not opened yet can have a trace: the engine decides) */
const delayOf = (/** @type {any} */ conv, /** @type {string} */ n) => conv.dad && (uv(n) || !E.files.some((/** @type {any} */ f) => f && !f.gone && String(f.file).split("#")[0] === n)) ? conv.dad : "";

/** @type {any} */ (window).CONVDAD = { mount, note, uv, delayOf };
