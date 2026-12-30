// @ts-check
// The suspect lists of the Identify step (`flow batch --suspects`, the step screen.suspects) and what they say of each row (sus.json). The search is by mass: a suspect is listed in the
// page of the compound, with its evidence, and is never the name of the signal.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node, button, save } = U;
  /** A list to fill in: one row by structure, one by formula, one polymer. */
  const EXAMPLE = "name,smiles,formula,mass,rt,n\nCaffeine,Cn1cnc2c1c(=O)n(C)c(=O)n2C,,,,\nParacetamol,CC(=O)Nc1ccc(O)cc1,C8H9NO2,,,\nPEG,*CCO*,,,,3-12\n";
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.suspects.${key}`, params);

  /** A list as the request of a batch takes it: a CSV is its text, a .mzsus is "b64:" and its bytes, as flow-web-suspects.js reads them. @param {File} file */
  async function read(file) {
    const bytes = new Uint8Array(await file.arrayBuffer()), hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
    const binary = String.fromCharCode(...bytes.subarray(0, 4)) === "MZSU";
    const text = binary ? "b64:" + btoa(Array.from(bytes, c => String.fromCharCode(c)).join("")) : new TextDecoder().decode(bytes);
    return { name: file.name, bytes: file.size, sha256: Array.from(hash, b => b.toString(16).padStart(2, "0")).join(""), text, kind: "suspects" };
  }

  /** The box of the lists; the settings hear a new choice as any other edit. @param {Map<string, string>} sets the settings of the plan */
  function suspects(sets) {
    const box = node("fieldset"), pick = document.createElement("input"), names = node("small"), bar = node("div");
    box.className = "flow-suspects";
    pick.type = "file";
    pick.multiple = true;
    pick.accept = ".csv,.mzsus";
    pick.hidden = true;
    pick.setAttribute("aria-label", t("files"));
    const add = button(t("add"), () => pick.click());
    add.title = I18N.t("flow.suspects.add.tip");
    bar.style.cssText = "display:flex;flex-wrap:wrap;gap:.5rem";
    bar.append(add, button(t("example"), () => save("suspects-example.csv", EXAMPLE)));
    const listed = () => { names.textContent = Array.from(pick.files || [], f => f.name).join(", "); };
    pick.addEventListener("input", listed);
    box.append(node("legend", t("legend")), bar, pick, names);
    return {
      box,
      ask() {
        // without a list the step is not in the plan, and its settings would stop it
        if (!pick.files?.length) for (const k of [...sets.keys()]) if (k.startsWith("sus.")) sets.delete(k);
        return Promise.all(Array.from(pick.files || [], read));
      },
      /** @param {any} doc flowbatch/1 */
      show(doc) {
        const able = doc.groups.some(U.rows.accurate);
        add.disabled = pick.disabled = !able && !pick.files?.length;
        box.title = able ? "" : I18N.t("flow.formulas.none");
      },
      keep: () => [...pick.files || []],
      restore(/** @type {File[]} */ files) {
        const list = new DataTransfer();
        for (const f of files) list.items.add(f);
        pick.files = list.files;
        listed();
      },
      reset() { pick.value = ""; listed(); },
    };
  }

  /** The suspects of a row, found by m/z and RT as its formulas are. @param {any[]} files of the group @returns {(row: any) => any[]} */
  function found(files) {
    const list = files.find(f => f.name === "sus.json"), { hits = [], series = [] } = list ? JSON.parse(list.text) : {}, seen = new Map();
    for (const h of hits) h.series = series.find((/** @type {any} */ s) => s.adduct === h.adduct && s.members.some((/** @type {any} */ m) => m.feature === h.feature && h.candidates.some((/** @type {any} */ c) => c.name.startsWith(`${s.polymer} n=${m.n} (`))));
    return row => {
      if (!seen.has(row)) seen.set(row, hits.filter((/** @type {any} */ h) => U.rows.same(h, row)));
      return seen.get(row);
    };
  }
  const many = (/** @type {any[]} */ hits) => hits.reduce((n, h) => n + h.candidates.length, 0);
  /** The line under the name of a row. @param {any[]} hits */
  const line = hits => node("small", many(hits) === 1 ? I18N.t("flow.suspects.fits.one") : t("fits", { n: many(hits) }));
  /** What the blanks say of a hit: how many times its best sample is above them, or that they have none of it; nothing without a blank that measured the row. @param {any} h */
  function blank({ presence }) {
    if (!presence) return "";
    const { files, not_measured: unread } = presence.blanks, fold = presence.blank_fold;
    if (fold != null) return t("blank", { fold: fold < 10 ? fold.toFixed(1) : Math.round(fold) });
    return files > unread ? I18N.t("flow.suspects.blank.none") : "";
  }
  /** The chain lengths of a polymer found in the order of elution. @param {any} h */
  const series = ({ series: s }) => s && t(`series.${s.rt}`, { list: s.members.map((/** @type {any} */ m) => m.n).join(", ") });
  /** One formula: its suspects, then what supports them. @param {any} h */
  function one(h) {
    const names = h.candidates.map((/** @type {any} */ c) => c.name || c.inchikey || c.smiles || "—"), best = h.candidates.reduce((/** @type {any} */ a, /** @type {any} */ b) => (b.fragments_matched > a.fragments_matched ? b : a));
    const rt = h.candidates.length === 1 && best.rt_diff_min != null && t("rt", { min: Math.abs(best.rt_diff_min).toFixed(2) });
    const fragments = best.fragments_listed > 0 && t("fragments", { n: best.fragments_matched, all: best.fragments_listed });
    const text = [names.slice(0, 5).join(" / ") + (names.length > 5 ? " " + t("more", { n: names.length - 5 }) : ""), h.formula, h.adduct, (h.delta_ppm < 0 ? "\u2212" : "+") + Math.abs(h.delta_ppm).toFixed(1) + "\u00a0ppm", rt, fragments, h.level === 4 && t("formula"), series(h), blank(h)];
    return U.chem(node("span"), text.filter(Boolean).join(", "), { ions: [h.adduct], formulas: [h.formula].filter(Boolean) });
  }
  U.suspects = { picker: suspects, found, line, one };
})();
