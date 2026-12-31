// @ts-strict
// @ts-check
// Formula -> m/z calculator: the drop-down under its button, the keypad, the tape and the field.
// Split from eventi.js: classic script, loaded right after it.
// ------------------------------------------------------------------ formula -> m/z calculator (like «mass from formula» of Xcalibur)
// the calculator is a drop-down under its button (no dark backdrop): the graphs stay visible and usable; it closes with the button, Esc or the ×
const calcBox = Q("#calcdlg");
Object.defineProperty(calcBox, "open", {
  get: () => {
    if (window.BARRA && BARRA.isDataView() && calcBox.classList.contains("sb-docked")) return BARRA.isOpen("calc");
    return !calcBox.hidden;
  }
});
calcBox.close = () => {
  // the drop-down shown on the loading screen is not docked: the side panel has nothing to close
  if (window.BARRA && BARRA.isDataView() && calcBox.classList.contains("sb-docked")) return BARRA.close(true);
  const had = calcBox.contains(document.activeElement), b = Q("#np-calc2");   // a hidden field cannot keep the focus: back to the button that opens the calculator
  calcBox.hidden = true;
  if (had && b && b.offsetParent) b.focus();
};
function calcPlace() {
  const r = Q("#np-calc2").getBoundingClientRect(), w = Math.min(560, innerWidth - 16);
  calcBox.style.top = Math.round(r.bottom + 6) + "px"; calcBox.style.left = Math.max(8, Math.min(innerWidth - w - 8, r.left)) + "px";
}
// outside the Dati view the calculator is a drop-down under its toolbar button (in the Dati view it is the "Calcolatrice" panel of the drawer)
window.calcToggleFloat = () => {
  if (window.BARRA && BARRA.isDataView()) { BARRA.setTab("calc"); return; }           // where the side panel exists the calculator is part of its Adducts & losses page
  // before the Dati view is shown the dialog can still sit docked in the (invisible) side panel: take it out first, or the toggle would only "close" it
  if (calcBox.classList.contains("sb-docked") || calcBox.parentElement !== document.body) { document.body.appendChild(calcBox); calcBox.classList.remove("sb-docked"); calcBox.hidden = true; }
  if (!calcBox.hidden) return calcBox.close();
  calcBox.hidden = false; window.CLOSABLE?.add(calcBox, () => calcBox.close(), Q("#np-calc2"));
  calcPlace();
  Q("#calcin").focus();
  calcRun();
};
Q("#calcx").onclick = () => calcBox.close();
addEventListener("resize", () => { if (!calcBox.hidden && !calcBox.classList.contains("sb-docked")) calcPlace(); });
document.addEventListener("keydown", e => {
  if (e.key !== "Escape") return;
  if (window.BARRA && BARRA.isDataView()) {
    const i = Q("#calcin");
    if (document.activeElement === i && i.value) {
      i.value = ""; CALC.fresh = false; calcRun();
    }
    return;                                                  // the drawer itself closes with Esc (barra.js)
  }
  if (calcBox.hidden) return;
  const i = Q("#calcin"); if (i.value) { i.value = ""; CALC.fresh = false; calcRun(); } else calcBox.close();      // Esc: first clear the field, then close
});
const CALC = { ans: 0, tape: /** @type {{ e: any, r: any }[]} */ ([]), fresh: false, expr: true };       // fresh: the field holds a result; a digit typed now starts a new calculation; expr: the last reading of the field was a calculation (or nothing yet)
// the field holds a CALCULATION (digits and + - x / ( )) -> big result, keypad and tape; or a chemical FORMULA -> table of the adducts
function calcTape() {
  const tp = Q("#calctape"); tp.hidden = !CALC.tape.length || !Q("#calcpad") || Q("#calcpad").hidden;
  tp.innerHTML = CALC.tape.map((r, i) => `<button type="button" data-i="${i}" title="${I18N.t("calc.tape.title")}">${EH(r.e)} = <b>${EH(r.r)}</b></button>`).join("");
  tp.querySelectorAll("button").forEach(d => d.onclick = () => { const r = CALC.tape[+d.dataset.i]; Q("#calcin").value = r.r; CALC.ans = parseFloat(r.r); CALC.fresh = true; calcRun(); Q("#calcin").focus(); });
}
async function calcEquals() {
  const t = Q("#calcin").value.trim(), r = await CALCQUI.read(t, CALC.ans);
  if (r.kind !== "num" || Q("#calcin").value.trim() !== t) return;                      // not a calculation, or typed on meanwhile
  const f = calcFmt(r.v); CALC.tape.unshift({ e: calcPretty(t.replace(/ans/gi, "Ans")), r: f }); CALC.tape.length = Math.min(CALC.tape.length, 10);
  CALC.ans = r.v; Q("#calcin").value = f; CALC.fresh = true; calcTape(); calcRun();      // the tape shows the new line at once; the rest waits for the reader
}
function calcKey(k) {
  const i = Q("#calcin");
  if (k === "=") return calcEquals();
  if (CALC.fresh && /[0-9(,.]/.test(k)) i.value = "";
  CALC.fresh = false;
  i.value = k === "C" ? "" : k === "\u2190" ? i.value.slice(0, -1) : i.value + k;
  i.focus(); calcRun();
}
Q("#calcpad").querySelectorAll("button").forEach(b => { b.onmousedown = ev => ev.preventDefault(); b.onclick = () => calcKey(b.dataset.k); });      // the field keeps the focus
Q("#calcin").onkeydown = ev => {
  if ((ev.key === "Enter" && CALC.expr) || ev.key === "=") { ev.preventDefault(); calcEquals(); return; }          // "=" typed is the = key of the keypad
  if (CALC.fresh && /^[0-9(,.]$/.test(ev.key)) ev.target.value = "";
  if ((ev.key || "").length === 1 || ev.key === "Backspace") CALC.fresh = false;
};
// the groups under the floating calculator («what can this number be?», calc-qui*.js) follow the field; docked in the Adducts & losses page the field is the page's,
// and «Cerca» only picks the tab: a difference goes to the Neutral losses, a formula to the Adducts
async function calcRun() {
  const t = Q("#calcin").value.trim(), sum = Q("#calcsum"), res = Q("#calcres"), pad = Q("#calcpad"), nlBtn = Q("#calc-nl");
  const r = await CALCQUI.read(t, CALC.ans);                                       // the one reader says whether the field holds a calculation or a formula
  if (Q("#calcin").value.trim() !== t) return;                                     // typed on meanwhile: the newer run draws
  const ex = r.kind !== "formula", docked = calcBox.classList.contains("sb-docked");
  CALC.expr = ex; pad.hidden = !ex; res.hidden = !ex;                    // the result well stays (empty) while the field is empty or only unfinished
  if (nlBtn) nlBtn.hidden = true; calcTape();
  if (CALCQUI.calc) CALCQUI.later(CALCQUI.calc);
  if (CALCQUI.refreshPage) CALCQUI.refreshPage();
  if (!t) { sum.innerHTML = ""; res.textContent = ""; return; }
  if (!ex) {
    if (docked && nlBtn) calcSearch(nlBtn, t, "adducts");
    return;
  }
  const num = r.kind === "num";
  res.textContent = num ? calcFmt(r.v) : "";
  // a difference picks Neutral losses, also after «=» when the field holds the result of the last line of the tape
  const diff = (/** @type {string} */ e) => /[0-9.,)]\s*[-−–]/.test(e);
  const isDiff = diff(t) || (CALC.fresh && CALC.tape.length > 0 && CALC.tape[0].r === t && diff(CALC.tape[0].e));
  if (nlBtn && num && Math.abs(r.v) > 0.0001) calcSearch(nlBtn, calcFmt(Math.abs(r.v)), isDiff ? "losses" : null);
  sum.innerHTML = r.err ? EH(r.err) : "";
}
/** The «Cerca» button of the calculator for value `v`, toward the tab `sub` of the Adducts & losses page (null: the tab shown). */
function calcSearch(/** @type {HTMLElement} */ b, /** @type {string} */ v, /** @type {string | null} */ sub) {
  b.hidden = false;
  b.title = I18N.t("calc.toLosses", { v });
  b.onclick = () => {
    if (window.BARRA && BARRA.isDataView()) { CALCQUI.search(null, sub); return; }
    calcBox.close();
    CALCQUI.search(v, sub || "losses");
  };
}
Q("#calcin").oninput = calcRun;
