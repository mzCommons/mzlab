// @ts-check
// Conflicts between the open files, marked in the cell of the loading table (#flist) they concern: another instrument, method, m/z range or concentration unit than the other files of the
// experiment, the same sample twice, two polarities of a sample that disagree. The findings are those of the engine (`api/samples/check`, `mzlab-cli sample check`); nothing is changed or refused.
// Lazy (loadScript("samples-conflicts.js")): wireFiles of shell.js asks `window.SAMPCONF` once the table has two files.
window.SAMPCONF = (() => {
  const t = (/** @type {string} */ k) => I18N.t(k);
  /** what a finding says and the cell it is about (the words stay as literal keys for the i18n check) */
  const SAID = /** @type {Record<string, { at: string, say: () => string }>} */ ({
    instrumentMixed: { at: "exp", say: () => t("load.conflict.instrument") },
    methodMixed: { at: "exp", say: () => t("load.conflict.method") },
    rangeMixed: { at: "exp", say: () => t("load.conflict.range") },
    concUnitMixed: { at: "conc", say: () => t("load.conflict.unit") },
    duplicateKey: { at: "file", say: () => t("load.conflict.twice") },
    pairMismatch: { at: "file", say: () => t("load.conflict.pair") },
  });
  const POL = /** @type {Record<string, number[]>} */ ({ positive: [1], negative: [-1], mixed: [1, -1] });
  const base = (/** @type {any} */ f) => String(f.file).split("#")[0];
  /** what the header of an open file says, as `from_file` reads it @param {any} f */
  const facts = f => ({ name: f.file, sha256: f.sha256 || "", polarity: POL[f.polarity] || [], rt_min: f.rt_min ?? null, rt_max: f.rt_max ?? null, mz_min: f.mz_min ?? null, mz_max: f.mz_max ?? null, instrument: f.instrument || "", method: f.method || "" });
  /** the question answered last, and the codes of each file by its name in the table */
  let asked = "", found = /** @type {Map<string, Set<string>>} */ (new Map());
  /** the cell of a field: the extra columns move the places @param {Element} row @param {string} field */
  const cell = (row, field) => row.querySelector(field)?.closest("td");
  /** @param {HTMLElement} el the table @param {any[]} rows its files */
  function paint(el, rows) {
    el.querySelectorAll(".samp-conflict").forEach(x => x.remove());
    for (const box of /** @type {NodeListOf<HTMLElement>} */ (el.querySelectorAll('input[data-k="use"]'))) {
      const row = box.closest("tr"), codes = found.get(rows[Number(box.dataset.i)]?.name);
      if (!row || !codes) continue;
      const cells = { file: cell(row, ".ldname"), exp: cell(row, "[data-exp]"), conc: cell(row, '[data-k="conc"]') }, by = new Map();
      for (const code of codes) { const at = cells[/** @type {"file" | "exp" | "conc"} */ (SAID[code].at)] || row.cells[1]; by.set(at, [...by.get(at) || [], SAID[code].say()]); }
      for (const [at, words] of by) {
        const mark = document.createElement("span"), text = words.join(" ");
        mark.className = "samp-conflict"; mark.textContent = "⚠"; mark.title = text; mark.tabIndex = 0;
        mark.setAttribute("role", "img"); mark.setAttribute("aria-label", text);
        at.append(" ", mark);
      }
    }
  }
  /** Asks the engine when the samples or the files changed, and marks the table. @param {HTMLElement} el @param {any[]} rows */
  async function wire(el, rows) {
    const open = SAMPLES.files(), body = open.length > 1 ? { samples: SAMPLES_DOC.doc(open), file: open.map(facts) } : null, key = JSON.stringify(body);
    if (key !== asked) {
      asked = key;
      const r = body && await SAMPLES_DOC.post("check", body).catch(() => null);
      if (key !== asked) return;      // a later table asked again
      found = new Map();
      for (const w of r?.check?.warnings || []) {
        const f = w.file != null && SAID[w.code] ? open[w.file] : null;
        if (f) found.set(base(f), (found.get(base(f)) || new Set()).add(w.code));
      }
    }
    paint(el, rows);
  }
  return { wire };
})();
