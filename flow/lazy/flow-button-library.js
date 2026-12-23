// @ts-check
// A saved Flow run and a new version of its library: the file is chosen here, the engine searches the saved spectra again and says what changed (`library-revision/1`,
// docs/agenti/flow-library-revision.md). Nothing of the run changes. The lines stand on the table of flow-report-tables.js.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided, { node, button, save } = U, { table, signal, why } = U.reportKit;
  const say = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.report.revision.${key}`, params);
  const enc = new TextEncoder();
  /** @typedef {[string, Uint8Array]} Part */

  /** @param {any} data the group of the report picker @param {File[]} news @param {File[]} olds @param {string} step the search, "" for the only one
   * @returns {Promise<{ text?: string, steps: string[] }>} without a text the user must choose one of the searches */
  async function revise(data, news, olds, step) {
    const { info, files } = await U.package.members(await data.saved()), prov = files.get("prov.json");
    const run = [...files].map(([path, bytes]) => /** @type {Part} */ (["run/" + path, bytes]));
    const { searches } = JSON.parse(await U.package.library("needs", [["prov.json", prov], ...run])), steps = searches.map((/** @type {any} */ s) => s.instance);
    const one = searches.length > 1 ? searches.find((/** @type {any} */ s) => s.instance === step) : searches[0];
    if (!one && searches.length > 1) return { steps };
    const rows = one?.rows ? await data.F.batch.libraryRows(one, files) : "";
    const named = (/** @type {string} */ dir, /** @type {File[]} */ list) => Promise.all(list.map(async f => /** @type {Part} */ ([dir + f.name, new Uint8Array(await f.arrayBuffer())])));
    /** @type {Part[]} */
    const parts = [["prov.json", prov], ["attrib.json", files.get(one?.attrib) || files.get(info.shown)], ...run, ...await named("new/", news), ...await named("old/", olds)];
    if (one) parts.push(["step", enc.encode(one.instance)]);
    if (rows) parts.push(["rows.mgf", enc.encode(rows)]);
    return { text: await U.package.library("revise", parts), steps };
  }

  /** both sides of a value, or the one they share @param {any} a @param {any} b */
  const sides = (a, b) => a === b ? a : `${a ?? "—"}\u00a0→\u00a0${b ?? "—"}`;
  const score = (/** @type {any} */ side) => side ? Number(side.score.toPrecision(4)) : null;

  /** @param {HTMLElement} host @param {any} revision @param {any} c the names, files and places of flow-report-tables.js */
  function show(host, revision, c) {
    const changed = [], same = [], left = [], count = /** @type {Record<string, number>} */ ({ gained: 0, lost: 0, rank_changed: 0, stable: 0 });
    let ties = 0;
    for (const { row_uid: row, comparison: d } of revision.rows) {
      const place = c.place.get(row), name = place ? say("at", { mz: I18N.fix(place.mz, c.digits), rt: I18N.fix(place.rt, 2) }) : signal(c, row);
      if (d.status !== "compared") { left.push({ row, cells: [name, d.reason === "missing_source_spectrum" ? say("noMs2") : why(d.reason)] }); continue; }
      ties += d.newly_ambiguous ? 1 : 0;
      for (const [k, m] of d.candidates.entries()) {
        count[m.membership]++;
        const news = m.membership !== "stable" || m.score_changed || m.evidence_changed;
        const notes = [m.evidence_changed && say("spectrum"), !k && d.newly_ambiguous && say("tie"), !k && d.review_invalidated && say("review")];
        const line = { row, cells: [name, m.name, say(m.membership), sides(m.before?.rank, m.after?.rank), sides(score(m.before), score(m.after)), sides(d.level_before, d.level_after), notes.filter(Boolean).join("; ")] };
        (news || notes.some(Boolean) || d.level_changed ? changed : same).push(line);
      }
    }
    const words = Object.keys(count).filter(k => count[k]).map(k => `${count[k]} ${say(k).toLowerCase()}`);
    if (ties) words.push(say("ties", { n: ties }));
    host.append(node("p", words.join(", ") || say("none")));
    const head = ["signalName", "revision.candidate", "revision.change", "revision.rank", "revision.score", "revision.level", "note"];
    if (changed.length) table(host, { id: "revision.changed", c, lines: changed, head }).open = true;
    if (same.length) table(host, { id: "revision.same", c, lines: same, head });
    if (left.length) table(host, { id: "revision.left", c, lines: left, head: ["signalName", "note"] });
  }

  /** The files to choose and the answer below. @param {HTMLElement} host @param {any} inputs the `inputs` of flow-reports/1 @param {any} data `saved`, `F`, `doc`, `prefix`, `digits` of an m/z */
  U.library = (host, inputs, data) => {
    const status = node("p"), out = node("div"), which = document.createElement("select"), whichLabel = node("label", say("search"));
    const c = { digits: data.digits ?? 4, files: new Map(inputs.files.map((/** @type {any} */ f) => [f.file_uid, f])), names: new Map(inputs.rows.map((/** @type {any} */ r) => [r.row_uid, r.name || r.row_uid])),
      place: new Map((data.doc?.rows || []).map((/** @type {any} */ r) => [r.row_uid, r])) };
    let turn = 0;
    const pick = (/** @type {string} */ key) => {
      const label = node("label", say(key)), file = document.createElement("input");
      file.type = "file";
      file.multiple = true;
      file.accept = ".msp,.mgf";
      file.onchange = start;
      label.append(file);
      return { label, file };
    };
    const news = pick("new"), olds = pick("old");
    status.setAttribute("role", "status");
    whichLabel.append(which);
    whichLabel.hidden = olds.label.hidden = true;
    which.onchange = start;
    out.style.overflowWrap = "break-word";   // a narrow table breaks at spaces, not inside "3a" or a heading
    host.append(node("p", say("help")), news.label, olds.label, whichLabel, status, out);

    async function start() {
      const mine = ++turn, list = [...news.file.files || []];
      out.replaceChildren();
      if (!list.length) { status.textContent = ""; return; }
      status.textContent = say("running");
      try {
        await G.TPLAZY.load("flow-button-package.js");
        const { text, steps } = await revise(data, list, [...olds.file.files || []], which.value);
        if (mine !== turn) return;
        if (steps.length > 1 && !which.options.length) { which.append(new Option("—", ""), ...steps.map(s => new Option(s, s))); whichLabel.hidden = false; }
        if (!text) { status.textContent = say("choose"); return; }
        const revision = JSON.parse(text);
        status.textContent = revision.rows ? "" : why(revision.reason);
        if (["baseline_not_verified", "not_the_library_of_the_run"].includes(revision.reason)) olds.label.hidden = false;
        if (!revision.rows) return;
        show(out, revision, c);
        out.append(button(say("save"), () => save((data.prefix || "") + "library-revision.json", text)));
      } catch (error) { if (mine === turn) status.textContent = U.reason(error); }
    }
  };
})();
