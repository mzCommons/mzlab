// @ts-check
// The «My lab» section of the Contaminants window (liste.js mounts it): the laboratory's own background list, kept in this browser. Rows can be edited in place, added,
// removed, imported from a CSV and exported as a CSV. The window itself and the stored rows belong to liste.js, which passes them in; nothing is stored here.

const G = /** @type {any} */ (globalThis);
const t = (/** @type {string} */ k, /** @type {Record<string, unknown>} */ p = {}) => G.I18N.t(k, p);
const say = (/** @type {string} */ m) => { if (typeof toast === "function") toast(m); };

/**
 * @typedef {{ mz: number, name: string, formula: string, polarity: number, note: string }} LabRow
 * @typedef {{ rows: () => LabRow[], save: (rows: LabRow[]) => boolean, add: (mz: number, o?: Record<string, unknown>) => boolean, csv: (rows: LabRow[]) => string, readCsv: (text: string) => Promise<any>, max: number }} Lab
 */

/** Draws the section into `box` and wires it; every change is saved at once. A write the browser refuses is said, and the table keeps showing the saved rows. */
export function mount(/** @type {HTMLElement} */ box, /** @type {Lab} */ lab) {
  /** focuses the first of these that the drawn table holds */
  const focus = (/** @type {string[]} */ ...sel) => { for (const s of sel) { const el = /** @type {HTMLElement | null} */ (box.querySelector(s)); if (el) { el.focus(); return; } } };
  const failed = () => say(t("lst.lab.saveFailed"));
  const draw = () => {
    const rows = lab.rows();
    const row = (/** @type {LabRow} */ r, /** @type {number} */ i) => h`<tr><td><input data-i="${i}" data-c="mz" data-num=">0" value="${r.mz}" style="width:84px" aria-label="m/z"></td><td><input data-i="${i}" data-c="name" value="${r.name}" aria-label="${t("lst.col.name")}"></td><td><input data-i="${i}" data-c="formula" value="${r.formula}" style="width:110px" aria-label="${t("lst.col.formula")}"></td>
        <td><select data-i="${i}" data-c="polarity" aria-label="${t("lst.col.polarity")}"><option value="0"${raw(!r.polarity ? " selected" : "")}>${t("lst.pol.both")}</option><option value="1"${raw(r.polarity === 1 ? " selected" : "")}>${t("lst.pol.pos")}</option><option value="-1"${raw(r.polarity === -1 ? " selected" : "")}>${t("lst.pol.neg")}</option></select></td>
        <td><input data-i="${i}" data-c="note" value="${r.note}" aria-label="${t("lst.col.note")}"></td><td><button data-del="${i}" type="button" title="${t("lst.lab.removeRow")}" aria-label="${t("lst.lab.removeRow")}">×</button></td></tr>`;
    box.innerHTML = h`<div class="muted sm" style="margin-bottom:6px">${t("lst.lab.intro")}</div>
      <div class="bar"><button id="lab-xl" type="button">${t("lst.lab.export")}</button><button id="lab-im" type="button">${t("lst.lab.import")}</button><button id="lab-add" type="button" class="go">${t("lst.lab.add")}</button><input type="file" id="lab-f" accept=".csv,.txt" hidden aria-label="${t("lst.lab.import")}"></div>
      <div style="overflow:auto"><table class="lct"><tr><th class="num"><i>m/z</i></th><th>${t("lst.col.name")}</th><th>${t("lst.col.formula")}</th><th>${t("lst.col.polarity")}</th><th>${t("lst.col.note")}</th><th></th></tr>
      ${raw(rows.map(row).join("") || h`<tr><td colspan="6" class="muted">${t("lst.lab.empty")}</td></tr>`)}</table></div>`;
    box.querySelectorAll("[data-c]").forEach(el => { const inp = /** @type {HTMLInputElement} */ (el); inp.onchange = () => {
      const r = lab.rows(), x = /** @type {Record<string, any>} */ (r[+/** @type {string} */ (inp.dataset.i)]); if (!x) return;
      const c = /** @type {string} */ (inp.dataset.c), old = String(c === "polarity" ? x.polarity || 0 : x[c] ?? "");
      x[c] = c === "mz" ? numIt(inp.value) || x.mz : c === "polarity" ? +inp.value : inp.value;
      if (!lab.save(r)) { inp.value = old; failed(); }
    }; });
    box.querySelectorAll("[data-del]").forEach(el => { /** @type {HTMLElement} */ (el).onclick = () => {
      const r = lab.rows(), i = +/** @type {string} */ (/** @type {HTMLElement} */ (el).dataset.del); r.splice(i, 1); if (!lab.save(r)) { failed(); return; } draw();
      // the keyboard stays in the list: the row that took this place, the one above, or «Add»
      focus(`[data-del="${i}"]`, `[data-del="${i - 1}"]`, "#lab-add");
    }; });
    /** @type {HTMLElement} */ (box.querySelector("#lab-add")).onclick = () => {
      const n = lab.rows().length;
      if (!lab.add(100.0, { name: t("lst.lab.newName") })) { failed(); return; }
      draw();
      const i = /** @type {HTMLInputElement | null} */ (box.querySelector(`[data-c="mz"][data-i="${n}"]`));
      if (i) { i.focus(); i.select(); } else focus("#lab-add");
    };
    /** @type {HTMLElement} */ (box.querySelector("#lab-xl")).onclick = () => { if (typeof dl === "function") dl("lab_contaminants.csv", lab.csv(lab.rows()), "text/csv", { table: "lab-contaminants" }); };
    const bIm = /** @type {HTMLElement} */ (box.querySelector("#lab-im")), fIm = /** @type {HTMLInputElement} */ (box.querySelector("#lab-f"));
    bIm.onclick = () => fIm.click();
    fIm.onchange = async () => {
      const f = fIm.files && fIm.files[0]; if (!f) return;
      fIm.value = "";
      let all, nErr = 0;
      try {
        const j = await lab.readCsv(await FILESICURI.readText(f)); nErr = j.errors.length;
        all = j.items.map((/** @type {Record<string, any>} */ r) => ({ mz: r.mz, name: r.name, formula: r.formula, polarity: r.pol, note: r.note }));
      } catch (e_) { const e = /** @type {{ key?: string, params?: Record<string, unknown> }} */ (e_); say(t(e.key || "workflow.err.invalidFormat", e.params)); return; }
      const n = all.slice(0, lab.max);
      if (!lab.save([...lab.rows(), ...n])) { say(t("lst.lab.importFailed")); return; }
      draw(); focus("#lab-im");
      say(nErr ? t("lst.user.skipped", { n: nErr }) : all.length > lab.max ? t("lst.lab.importedCut", { max: lab.max, m: all.length, rest: all.length - lab.max }) : t("lst.lab.imported", { n: n.length }));
    };
  };
  draw();
}
