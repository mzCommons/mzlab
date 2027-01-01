// @ts-check
// Guided Flow. The engine owns the plan, file groups and every scientific decision.
(() => {
  "use strict";
  const T = /** @type {any} */ (window).QTOOLS;
  /** @param {string} tag @param {string} [text] */
  function node(tag, text = "") {
    const el = document.createElement(tag);
    el.textContent = text;
    return el;
  }
  /** `el` with a text whose formulas and ions are written as in print, with subscripts and the charge as a superscript.
   * @param {HTMLElement} el @param {string} text @param {{ formulas?: string[], ions?: string[] }} known the ones in the text */
  function chem(el, text, { formulas = [], ions = [] }) {
    const { fmtFormula, fmtAdduct } = /** @type {any} */ (window);
    let parts = /** @type {(string | Node)[]} */ ([text]);
    for (const [words, write] of /** @type {[string[], ((word: string) => string) | undefined][]} */ ([[formulas, fmtFormula], [ions, fmtAdduct]])) for (const word of write ? new Set(words.filter(Boolean)) : []) {
      parts = parts.flatMap(part => typeof part !== "string" ? [part] : part.split(word).flatMap((/** @type {string} */ piece, /** @type {number} */ i) => {
        const span = document.createElement("span");
        if (i) span.innerHTML = /** @type {any} */ (write)(word);   // the two functions escape what they write
        return i ? [span, piece] : [piece];
      }));
    }
    el.replaceChildren(...parts);
    return el;
  }
  /** @param {string} title @param {() => void} fn */
  function button(title, fn) {
    const b = document.createElement("button");
    b.type = "button";
    b.textContent = title;
    b.onclick = fn;
    return b;
  }
  /** @param {string} name @param {BlobPart} content */
  function save(name, content) {
    const a = document.createElement("a");
    a.download = name;
    a.href = URL.createObjectURL(new Blob([content], { type: "application/octet-stream" }));
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 30000);
  }
  /** An error in words. A full disk comes as the text of the browser, wherever the write was; a .wasm module throws its key and params as JSON text.
   * @param {any} error an error, or the key of one @param {any} [params] */
  function reason(error, params) {
    const raw = String(error?.message || error);
    if (raw.startsWith('{"error_key"')) try { const e = JSON.parse(raw); return reason({ key: e.error_key, params: e.params }); } catch { /* not the text of a module */ }
    const key = error?.key || raw;
    if (!error?.key && error instanceof Error && /^(Type|Reference|Range|Syntax|Runtime)Error$/.test(error.name) && !/fetch|network|load failed/i.test(raw)) { console.error(error); return I18N.t("flow.page.broken"); }      // a fault of the program: its text says nothing to the user
    if (/quota|no space/i.test(error?.name + " " + raw) && !/^err(or)?\./.test(key)) return I18N.t("flow.start.no.space") + (/** @type {any} */ (window).MZLAB_DESKTOP ? "" : " " + I18N.t("warn.flow.handoff.app"));
    return I18N.t(key, error?.params || params || {}).replace(/ \(\{\w+\}\)/g, "").replace(/\{\w+\}/g, "…");      // the record of a run leaves out values of this computer (a path): no empty «(…)»
  }
  T.guided = { node, chem, button, save, reason };

  /** The box of one visit: a dialog that is never modal. The settings and the results read its `open`, `close()` and "close" event.
   * A closed dialog shows nothing: every wait before the first content goes through `until`, so a visit that is cancelled ends at once and the next one can start.
   * @param {any} guide @param {string} heading */
  function visit(guide, heading) {
    const d = document.createElement("dialog");
    d.id = "flow-review";
    d.dataset.keep = d.dataset.page = "1"; // Part of the page: no corner X, no Escape or click outside that closes it (dialog-comune.js, closable.js).
    d.setAttribute("aria-labelledby", "flow-review-title");
    const title = node("h2", I18N.t(heading));
    title.id = "flow-review-title";
    title.tabIndex = -1;
    title.setAttribute("aria-level", "1");      // the title of the page while it is open
    const body = node("div", I18N.t("flow.start.reading.the.selected.files"));
    const again = button(I18N.t("flow.page.again"), () => { T.guided.first = "files"; d.close(); });
    d.append(title, body);
    guide.host.replaceChildren(d);
    const closed = new Promise(resolve => d.onclose = resolve);
    guide.cancel = () => {
      const at = /** @type {HTMLElement | null} */ (document.activeElement);
      if (d.querySelector(".flow-goal")?.contains(at)) { at?.blur(); T.guided.first = "molecule"; }      // the next settings start where the user was typing
      T.guided.leave?.();      // now: the next settings can start before a listener of "close" runs
      d.close();
    };
    d.open = true; // Not show(): the page must not take the focus from the menu.
    guide.headed(d);
    const until = (/** @type {any} */ work) => Promise.race([work, closed]);
    return { d, title, body, again, closed, until };
  }

  /** The tables of another program as a saved result; null when the visit ended before. @param {HTMLDialogElement} d @param {HTMLElement} title @param {HTMLElement} body @param {File[]} files */
  async function imported(d, title, body, files) {
    await /** @type {any} */ (window).TPLAZY.load("flow-button-import.js");
    title.textContent = I18N.t("flow.import.title");
    const made = await T.guided.table.ask(d, body, files);
    title.textContent = I18N.t("flow.start.flow.results");
    return made;
  }

  /** Says above the results that the sample table no longer gives the files of the run what it gave them at this call: call it before the run, then give the function the results.
   * @param {any} F @param {string[]} names the files of the run @returns {(d: HTMLDialogElement, body: HTMLElement) => void} */
  function sheet(F, names) {
    const run = new Set(names.map(name => F.inData?.(name) ?? name));
    const rows = () => new Map((typeof E !== "undefined" && typeof SAMPLES_DOC !== "undefined" ? /** @type {any[]} */ (E.files) : []).filter(f => !f._pre && !f.gone && run.has(String(f.file).split("#")[0]))
      .map(f => [f.file, JSON.stringify([SAMPLES_DOC.kindOf(f), f.time ?? null, f.conc ?? null, f.cunit || "", f.rep || ""])]));
    const was = rows();
    return (d, body) => {
      const line = node("p");
      line.setAttribute("role", "status");      // on the page before its words, so that they are read out
      body.prepend(line);
      const check = () => {
        const changed = [...rows()].some(([file, row]) => was.has(file) && was.get(file) !== row), text = changed ? I18N.t("flow.roles.stale") : "";
        if (line.textContent !== text) line.textContent = text;
        line.className = changed ? "flow-problem" : "";
        line.style.margin = changed ? "" : "0";      // an empty line takes no room
      };
      document.addEventListener("samples", check);
      d.addEventListener("close", () => document.removeEventListener("samples", check), { once: true });
      check();      // the table can have changed while the run was going
    };
  }

  /** The comparison and the queue of before leave their place to new results. What cannot be deleted stays: it never holds back a result. @param {any} F */
  T.guided.clearCompared = async F => {
    try {
      for (const { run } of await F.batch.runs()) if (/^(compare|queue)-\d+$/.test(run)) await F.batch.forget(run);
    } catch (_) { /* the results are there all the same */ }
  };

  /** Whether the last results are a queue of studies: then its list is on the page. @param {HTMLElement} title @param {HTMLElement} body @param {any} F */
  async function queued(title, body, F) {
    const jobs = await T.guided.queue.last(F);
    if (!jobs) return false;
    title.textContent = I18N.t("flow.start.flow.results");
    body.replaceChildren();
    await T.guided.queue.results(body, jobs, F);
    return true;
  }

  /** Whether the last results are the comparison of several runs: then it is on the page. @param {HTMLElement} title @param {HTMLElement} body @param {any} F */
  async function compared(title, body, F) {
    await /** @type {any} */ (window).TPLAZY.load("flow-button-sweep.js");
    const made = await T.guided.sweep.last(F);
    if (made) await comparison(title, body, made, F);
    return !!made;
  }
  /** @param {HTMLElement} title @param {HTMLElement} body @param {any} made @param {any} F */
  function comparison(title, body, made, F) {
    title.textContent = I18N.t("flow.sweep.title");
    body.replaceChildren();
    return T.guided.sweep.results(body, made, F);
  }

  /** A result that already exists: a saved file, the tables of another program, or the last batch in the storage of the browser. @param {any} guide @param {File | File[] | "last"} source */
  T.guidedOpen = async (guide, source) => {
    const { d, title, body, again, closed, until } = visit(guide, "flow.start.flow.results");
    body.textContent = I18N.t("flow.package.opening");
    const table = Array.isArray(source);
    if (!table) body.before(again);
    try {
      await until(guide.ensure());
      if (!d.open) return;
      const boot = await until(T.flowBoot(T.ctx));
      if (!d.open) return;
      const { F, lists } = boot;
      F.goLate();
      await until(F.whenLate);
      if (!d.open) return;
      F.registry(lists); // the names of the steps
      if (Array.isArray(source)) {
        const made = await imported(d, title, body, source);
        if (!made) return;
        body.before(again);
        source = made;
      }
      if (source !== "last" || !(await queued(title, body, F) || await compared(title, body, F))) {
        const { result, plans, note, away } = source === "last" ? await T.guided.package.last(F) : await T.guided.package.open(F, source);
        if (!d.open) return;
        if (source !== "last") title.append(": " + (table ? source.name.replace(/\.flowpkg$/, "") : source.name));
        body.replaceChildren();
        const watch = source === "last" ? sheet(F, result.doc.groups.flatMap((/** @type {any} */ g) => g.files.map((/** @type {any} */ f) => f.file))) : null;
        await T.guided.results(body, result, F, plans);
        watch?.(d, body);
        if (note) {
          const line = node("p", note);
          body.prepend(line);
          if (away?.length) T.guided.package.follow(F, away, line);
        }
      }
    } catch (error) {
      body.replaceChildren(node("p", I18N.t(table ? "flow.import.failed" : "flow.package.cannot.open") + reason(error)));
      body.before(again);
    }
    // Moving the toolbar into the review can blur Open, and «Last results» hides itself: a hidden button still holds the focus for a moment. Keep any focus chosen during loading.
    const at = document.activeElement;
    if (d.open && guide.visible() && (!at || at === document.body || !at.getClientRects().length)) title.focus();
    if (d.open) await closed;
  };

  /** The settings on the page until Start (the choice) or the end of the visit (null).
   * @param {any} guide @param {HTMLElement} title @param {HTMLElement} body @param {Promise<any>} closed @param {any} F @param {any} q @param {Promise<any>} chosen */
  function settings(guide, title, body, closed, F, q, chosen) {
    const named = () => { if (F.batch.roles(q.files)) body.dispatchEvent(new Event("input")); };      // a role changed in the sample table, beside the page
    const keys = (/** @type {KeyboardEvent} */ e) => { if (guide.visible()) T.guided.undoKeys?.(e); };
    document.addEventListener("samples", named);
    document.addEventListener("keydown", keys);
    closed.then(() => { document.removeEventListener("samples", named); document.removeEventListener("keydown", keys); });
    const more = node("span");
    more.setAttribute("role", "status");
    title.after(more);      // the free place of the title row: Start does not move
    guide.more = (/** @type {number} */ n) => { const text = n > 0 ? I18N.t(n === 1 ? "flow.files.more.one" : "flow.files.more", { n }) : ""; if (more.textContent !== text) more.textContent = text; };
    return Promise.race([chosen, closed.then(() => null)]);
  }

  /** One visit of the page: the settings, then the run, then the results. It ends when the settings are cancelled or the results are closed.
   * @param {any} guide the page (tpmine-loader.js) @param {string[]} names */
  T.guidedFlow = async (guide, names) => {
    const { d, title, body, again, closed, until } = visit(guide, "flow.page.settings");
    try {
      await until(guide.ensure());
      if (!d.open) return;
      const boot = await until(T.flowBoot(T.ctx));
      if (!d.open) return;
      const { F, lists } = boot;
      F.goLate();
      await until(F.whenLate);
      if (!d.open) return;
      await until(/** @type {any} */ (window).TPLAZY.load("flow-button-canvas.js"));
      if (!d.open) return;
      const q = await until(F.batch.fromData(names));      // long with many large files
      if (!d.open) return;
      const choice = await settings(guide, title, body, closed, F, q, T.guided.configure(d, body, F, lists, q));
      if (!choice) return;
      d.close();
      await closed; // Drain this close event before reusing the dialog for a cached result.
      body.oninput = null;
      for (;;) {
        const stopped = await run(guide, d, title, body, again, F, lists, choice);
        let retry = false;
        const omitted = body.querySelectorAll(".flow-omitted");
        if (omitted.length || stopped) {
          const restart = button(I18N.t("flow.page.retry"), () => { retry = true; d.close(); });
          if (omitted.length) omitted[omitted.length - 1].after(restart);
          else body.prepend(restart);
        }
        body.prepend(...F.refusedNotes?.() || []);      // added after the retry button: running again does not read a file Data refused
        await new Promise(resolve => d.onclose = resolve);
        if (!retry) return;
      }
    } catch (error) {
      const message = node("p", T.guided.reason(error));
      message.id = "flow-review-error";
      title.textContent = I18N.t("flow.start.flow.could.not.finish").trim();
      title.setAttribute("aria-describedby", message.id);
      body.replaceChildren(message);
      body.before(again);
      d.open = true;
      guide.phase("results");
      // The running bar went away while its destination was still closed.
      if (guide.visible()) title.focus();
    }
    if (d.open) await new Promise(resolve => d.onclose = resolve);
  };

  /** @param {any} guide @param {HTMLDialogElement} d @param {HTMLElement} title @param {HTMLElement} body @param {HTMLElement} again @param {any} F @param {any} lists @param {any} choice */
  async function run(guide, d, title, body, again, F, lists, choice) {
    guide.phase("run");
    const watch = sheet(F, choice.request.files.map((/** @type {any} */ f) => f.name));      // what the run reads, before it starts
    if (choice.sweep) return runs(guide, d, title, body, again, F, choice, watch);
    const queue = T.guided.queue(guide, F, choice, { d, title, body, lists });
    let done = "flow.page.failed.run";
    try {
      const { jobs, stopped } = await queue.run();
      title.textContent = I18N.t("flow.start.flow.results");
      body.replaceChildren();
      body.before(again);
      d.open = true;
      guide.phase("results");
      done = stopped ? "flow.wait.cancelled" : "flow.page.done";
      if (jobs.length > 1) {
        await T.guided.queue.results(body, jobs, F);
        watch(d, body);
        return false;
      }
      const { result } = jobs[0];
      await T.guided.results(body, { ...result, libraries: choice.request.libraries.filter((/** @type {any} */ l) => !l.kind) }, F, choice.plans);
      watch(d, body);
      const cut = result.doc.groups.some((/** @type {any} */ group) => group.state === "stopped");
      if (cut) done = "flow.wait.cancelled";
      return cut;
    } finally {
      queue.end(title, I18N.t(done));
    }
  }

  /** The same for a comparison: a run for each value, then one table.
   * @param {any} guide @param {HTMLDialogElement} d @param {HTMLElement} title @param {HTMLElement} body @param {HTMLElement} again @param {any} F @param {any} choice @param {ReturnType<typeof sheet>} watch */
  async function runs(guide, d, title, body, again, F, choice, watch) {
    const { made, wait, stopped } = await T.guided.sweep.run(guide, F, choice);
    body.before(again);
    d.open = true;
    guide.phase("results");
    await comparison(title, body, made, F);
    watch(d, body);
    wait.end(title, I18N.t(stopped ? "flow.wait.cancelled" : "flow.page.done"));
    return stopped;
  }
})();
