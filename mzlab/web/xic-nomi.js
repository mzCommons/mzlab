// @ts-strict
"use strict";
// Names of contaminants/compounds in the ion field of «Extract ions» (lazy, loadScript("xic-nomi.js")): suggestions under the field and the reading of a name (with its shift)
// by the engine over the lists and the catalogue (liste-nomi.js). A name only fills the formula: a candidate input, never an identification. If the lists do not load, formulas and m/z work as before.
const XICNOMI = (() => {
  let /** @type {any} */ sug = null, /** @type {HTMLInputElement | null} */ on = null;
  const load = () => Promise.all([loadScript("combobox.js"), loadScript("liste-nomi.js")]).then(() => LISTENOMI.ready());
  const CALM = new Set(["err.formula.offset", "err.formula.mzLow", "ctx.ask.many"]);   // errors of the engine shown as they are (not a name to look up, not «invalid formula»)
  /** The answer of api/formula for a text the engine refused: a name (adduct of the row, else the one of the name) with its shift; else the first error stands. */
  async function ask(/** @type {string} */ t, /** @type {string} */ ad) {
    try { return await getFormula(t, ad); } catch (e_) {
      const e = /** @type {Bag} */ (e_); if (CALM.has(e.key)) throw e;
      const n = await load().then(() => LISTENOMI.one(t)).catch((/** @type {Bag} */ x) => { if (CALM.has(x.key)) throw x; return null; });
      if (!n) throw e;
      return getFormula(n.formula + LISTENOMI.shift(n), ad === "none" && n.adduct ? n.adduct : ad);
    }
  }
  /** What a row of «Extract ions» takes from the text: label, unit window, exact m/z and the note under the field. A signed shift closing the text (+16, -18) was added by the
   *  engine to the m/z after the adduct as literal Da; the result is a candidate to extract, never an identification. */
  async function row(/** @type {string} */ t, /** @type {string} */ ad, /** @type {unknown} */ hr) {
    const f = await ask(t, ad).catch((/** @type {Bag} */ e) => { throw CALM.has(e.key) ? e : new Error(I18N.t("xic.badFormula")); });
    if (f.range) {  // «250.8-251.5»: a range of m/z written by the student, extracted as it is (not a unit window, not a shift)
      const d = hr ? 4 : 1, [lo, hi] = f.range.map((/** @type {number} */ v) => rh(v, d));
      if (!(hi > lo)) throw new Error(I18N.t("xic.rangeBad"));
      return { label: "", range: true, win: [lo, hi], ex: null, note: I18N.t("xic.range") + " " };
    }
    const off = f.offset_da ?? null, sh = off == null ? "" : (off < 0 ? "-" : "+") + String(Math.abs(off));
    const interp = f.formula && off == null && t.replace(/\s+/g, "") !== f.formula ? I18N.t("xic.interpreted", { formula: fmtFormula(f.formula) }) + " " : "";
    const shown = off == null ? "" : I18N.t("xic.shifted", { base: String(rh(f.mz - off, 4)), shift: sh, mz: String(rh(f.mz, 4)) }) + " ";
    const polarity = f.adduct?.endsWith("+") ? "positive" : f.adduct?.endsWith("-") ? "negative" : undefined;
    return { polarity, label: !f.formula ? t.replace(/\s+/g, "") : (f.adduct ? `${f.formula} ${f.adduct}` : `${f.formula} ion`) + sh, win: xicWin(f.mz, false), ex: hr ? f.mz5 ?? f.mz : null, note: interp + shown };
  }
  const wired = new WeakSet();
  let pressed = false;
  addEventListener("mousedown", () => { pressed = true; }, true); addEventListener("mouseup", () => { pressed = false; }, true);
  /** On the focus of a row's field: the list's keys come before the field's own, the list goes away on blur, the suggestions are attached. */
  function wire(/** @type {HTMLInputElement} */ inp) {
    if (!wired.has(inp)) {
      wired.add(inp);
      // a press on a button blurs the field: the list goes after the release, or the button would move away from under the pointer and the click would be lost
      const off = () => { if (document.activeElement !== inp) blur(inp); };
      inp.addEventListener("blur", () => { if (pressed) addEventListener("mouseup", () => setTimeout(off), { once: true, capture: true }); else off(); });
    }
    return focus(inp);
  }
  async function focus(/** @type {HTMLInputElement} */ inp) {
    try { await load(); } catch (_) { return; }
    if (document.activeElement !== inp) return;
    blur(on); on = inp;
    sug = COMBO.attach(inp, {
      id: "asksug", cls: "asksug", min: 2, kind: "list-name", label: I18N.t("ctx.ask.sug.label"), count: (/** @type {number} */ n) => I18N.t("ctx.ask.sug.n", { n }),
      query: (/** @type {string} */ t) => (/^[\d.,\s]+$/.test(t) ? [] : LISTENOMI.read(t)),      // an m/z is not part of a name («100.6» and «Triton X-100»)
      text: (/** @type {Bag} */ r) => { setTimeout(() => inp.dispatchEvent(new Event("input", { bubbles: true }))); return r.formula + LISTENOMI.shift(r); },
      ready: LISTENOMI.ready
    });
    const ul = sug.list, row = inp.closest(".xrw");   // the list sits under the row, across its grid
    if (ul && row) { ul.style.gridColumn = "1 / -1"; row.insertBefore(ul, row.querySelector(".xr-sum")); }
  }
  function blur(/** @type {HTMLInputElement | null} */ inp) { if (sug && inp === on) { sug.detach(); sug = null; on = null; } }
  return { row, wire };
})();
