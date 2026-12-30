// @ts-check
// The ticks of the file list beside the page of Flow choose the files of the run; in Data the same ticks show a file in the charts. The two choices are apart: Data shows one file at the
// start, a run takes them all. The rows are the ones of Data (lista-file.js): while Flow is in view their boxes are painted and read here, and Data draws its own again.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  /** the files without a tick, by their name in Data @type {Set<string>} */ const out = new Set();
  /** @type {Set<() => boolean>} */ const followers = new Set();
  /** @type {string | null} */ let last = null;      // the box a click with Shift starts from
  let painted = false;
  const inFlow = () => document.documentElement.classList.contains("in-flow");
  const inData = (/** @type {string} */ name) => /** @type {any} */ (globalThis).FLOW?.inData?.(name) ?? name;
  const boxes = (/** @type {ParentNode | null | undefined} */ host) => /** @type {HTMLInputElement[]} */ ([...host?.querySelectorAll(".fl:not(.pr) > input[data-k]") || []]);
  const list = () => document.getElementById("flst");
  const nameOf = (/** @type {HTMLInputElement} */ box) => String(/** @type {any} */ (E.files[Number(box.dataset.k)])?.file || "").split("#")[0];

  /** A file as Data has it, its first level when it has two; undefined when Data does not have it @param {string} name @returns {any} */
  const dataFile = name => typeof E === "undefined" ? undefined : E.files.find((/** @type {any} */ f) => !f.gone && String(f.file).split("#")[0] === inData(name));

  function paint() {
    if (!inFlow() || typeof E === "undefined") return;
    painted = true;
    for (const box of boxes(list())) {
      const name = nameOf(box), text = I18N.t("flow.files.tick", { name });
      box.checked = !out.has(name);
      box.setAttribute("aria-label", text);
      box.dataset.tip = text;
      box.onchange = () => choose([name], box.checked);
      box.onclick = e => {
        const all = boxes(list()).map(nameOf), i = all.indexOf(name), j = last === null ? -1 : all.indexOf(last);
        last = name;
        if (e.shiftKey && j >= 0) choose(all.slice(Math.min(i, j), Math.max(i, j) + 1), box.checked);
      };
    }
    for (const all of /** @type {NodeListOf<HTMLInputElement>} */ (document.querySelectorAll("#flst .gall"))) {
      const names = boxes(all.closest(".fgh")?.nextElementSibling).map(nameOf), on = names.filter(n => !out.has(n)).length, text = I18N.t("flow.files.tick.group");
      all.checked = on > 0 && on === names.length;
      all.indeterminate = on > 0 && on < names.length;
      all.title = text;
      all.setAttribute("aria-label", text);
      all.onchange = () => choose(names, all.checked);
    }
  }
  /** @param {string[]} names @param {boolean} on */
  function choose(names, on) { write(on ? names : [], on ? [] : names); }
  /** @param {string[]} yes @param {string[]} no */
  function write(yes, no) {
    for (const n of yes) out.delete(n);
    for (const n of no) out.add(n);
    paint();
    for (const f of followers) if (!f()) followers.delete(f);
  }
  U.ticks = {
    /** Whether a file goes into the run @param {string} name */
    has: name => !out.has(inData(name)),
    colour: name => dataFile(name)?.color || "",
    file: dataFile,
    /** @param {string[]} yes the files of the run @param {string[]} no the others */
    set(yes, no) { write(yes.map(inData), no.map(inData)); },
    /** Runs `f` after each change, until it answers false. @param {() => boolean} f */
    follow(f) { followers.add(f); },
  };
  document.addEventListener("filelist", paint);
  document.addEventListener("tpview", () => {
    if (inFlow()) paint();
    else if (painted) { painted = false; last = null; if (typeof renderFileList === "function") renderFileList(); }
  });
  // Ctrl or Cmd + click on a row turns its tick, as in Data
  document.addEventListener("click", e => {
    if (!(e.ctrlKey || e.metaKey) || !inFlow()) return;
    const at = /** @type {Element} */ (e.target), row = at.closest?.("#flst .fl:not(.pr)"), box = boxes(row?.parentElement).find(b => b.parentElement === row);
    if (!box || at.closest("input,button")) return;
    e.preventDefault(); e.stopPropagation();
    choose([nameOf(box)], !box.checked);
  }, true);
  paint();
})();
