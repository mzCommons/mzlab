// @ts-check
// The MSn spectra of the parent from its infusion files (parentmsn/1, docs/agenti/interp.md) on the page of the parent compound: one spectrum for each level and collision energy,
// read from the meta of the table `tp.link` wrote. It shows what the files hold; nothing here is a score.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.one.msn.${key}`, params);
  const NB = "\u00a0";

  /** `parent.msn` of the meta of a `.mzfeat` (only its header is read); an empty list without infusion files or for any other bytes @param {Uint8Array | ArrayBuffer | null | undefined} bytes @returns {any[]} */
  function read(bytes) {
    try {
      if (!bytes) return [];
      const b = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
      if (b.length < 16 || String.fromCharCode(...b.subarray(0, 8)) !== "MZFEAT01") return [];
      const n = Number(new DataView(b.buffer, b.byteOffset, b.length).getBigUint64(8, true));
      const list = JSON.parse(new TextDecoder().decode(b.subarray(16, 16 + n))).interp?.parent?.msn;
      return Array.isArray(list) ? list.filter((/** @type {any} */ s) => s && Array.isArray(s.peaks) && s.peaks.length) : [];
    } catch (_) { return []; }
  }

  /** The line above a spectrum: level, precursor, activation and energy, scans. @param {any} s */
  const title = s => t("spectrum", { level: s.level, mz: Number(s.precursor_mz).toFixed(4), how: `${s.activation} ${s.collision_energy}`.trim(), n: s.scans });

  /** The section of the page: one figure for each spectrum, from the lowest level and energy. @param {any[]} list as `read` gives it @param {(title: string, ...body: HTMLElement[]) => HTMLElement} part the page's own section */
  function section(list, part) {
    const files = [...list].sort((a, b) => a.level - b.level || a.collision_energy - b.collision_energy || a.precursor_mz - b.precursor_mz);
    const box = document.createElement("div");
    box.className = "flow-msn";
    for (const s of files) {
      const own = { mz: s.peaks.map((/** @type {number[]} */ p) => p[0]), y: s.peaks.map((/** @type {number[]} */ p) => p[1]) };
      const figure = U.figures.fluid((/** @type {number} */ w) => U.figures.spectrum(w, 200, own, null, null, 4, [title(s)]));
      const one = document.createElement("figure"), caption = document.createElement("figcaption");
      one.className = "flow-msn-one";
      one.dataset.msn = s.id;
      caption.textContent = title(s);
      one.append(caption, figure);
      box.append(one);
    }
    return part(t("title") + NB + "(" + files.length + ")", box);
  }
  U.msn = { read, section };
})();
