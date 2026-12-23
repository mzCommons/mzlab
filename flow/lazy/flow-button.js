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
    return I18N.t(key, error?.params || params || {}).replace(/\{\w+\}/g, "…");
  }
  T.guided = { node, chem, button, save, reason };

  /** The box of one visit: a dialog that is never modal. The settings and the results read its `open`, `close()` and "close" event.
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
    const again = button(I18N.t("flow.page.again"), () => d.close());
    d.append(title, body);
    guide.host.replaceChildren(d);
    const closed = new Promise(resolve => d.onclose = resolve);
    guide.cancel = () => {
      const at = /** @type {HTMLElement | null} */ (document.activeElement);
      if (d.querySelector(".flow-goal")?.contains(at)) { at?.blur(); T.guided.first = "molecule"; }      // the next settings start where the user was typing
      T.guided.leave?.();      // now: the next settings can start before a listener of "close" runs
      T.guided.leave = null;
      d.close();
    };
    d.open = true; // Not show(): the page must not take the focus from the menu.
    guide.headed(d);
    return { d, title, body, again, closed };
  }

  /** The tables of another program as a saved result; null when the visit ended before. @param {HTMLDialogElement} d @param {HTMLElement} title @param {HTMLElement} body @param {File[]} files */
  async function imported(d, title, body, files) {
    await /** @type {any} */ (window).TPLAZY.load("flow-button-import.js");
    title.textContent = I18N.t("flow.import.title");
    const made = await T.guided.table.ask(d, body, files);
    title.textContent = I18N.t("flow.start.flow.results");
    return made;
  }

  /** A result that already exists: a saved file, the tables of another program, or the last batch in the storage of the browser. @param {any} guide @param {File | File[] | "last"} source */
  T.guidedOpen = async (guide, source) => {
    const { d, title, body, again, closed } = visit(guide, "flow.start.flow.results");
    body.textContent = I18N.t("flow.package.opening");
    const table = Array.isArray(source);
    if (!table) body.before(again);
    try {
      await guide.ensure();
      const { F, lists } = await T.flowBoot(T.ctx);
      F.goLate();
      await F.whenLate;
      F.registry(lists); // the names of the steps
      if (Array.isArray(source)) {
        const made = await imported(d, title, body, source);
        if (!made) return;
        body.before(again);
        source = made;
      }
      const { result, plans, note } = source === "last" ? await T.guided.package.last(F) : await T.guided.package.open(F, source);
      if (!d.open) return;
      if (source !== "last") title.append(": " + (table ? source.name.replace(/\.flowpkg$/, "") : source.name));
      body.replaceChildren();
      await T.guided.results(body, result, F, plans);
      if (note) body.prepend(node("p", note));
      if (guide.visible()) title.focus();
    } catch (error) {
      body.replaceChildren(node("p", I18N.t(table ? "flow.import.failed" : "flow.package.cannot.open") + reason(error)));
      body.before(again);
    }
    if (d.open) await closed;
  };

  /** One visit of the page: the settings, then the run, then the results. It ends when the settings are cancelled or the results are closed.
   * @param {any} guide the page (tpmine-loader.js) @param {string[]} names */
  T.guidedFlow = async (guide, names) => {
    const { d, title, body, again, closed } = visit(guide, "flow.page.settings");
    try {
      await guide.ensure();
      if (!d.open) return;
      const { F, lists } = await T.flowBoot(T.ctx);
      F.goLate();
      await F.whenLate;
      if (!d.open) return;
      await /** @type {any} */ (window).TPLAZY.load("flow-button-canvas.js");
      const q = await F.batch.fromData(names);
      if (!d.open) return;
      const named = () => { if (F.batch.roles(q.files)) body.dispatchEvent(new Event("input")); };      // a role changed in the sample table, beside the page
      document.addEventListener("samples", named);
      closed.then(() => document.removeEventListener("samples", named));
      const chosen = T.guided.configure(d, body, F, lists, q), more = node("span");
      more.setAttribute("role", "status");
      title.after(more);      // the free place of the title row: Start does not move
      guide.more = (/** @type {number} */ n) => { const text = n > 0 ? I18N.t(n === 1 ? "flow.files.more.one" : "flow.files.more", { n }) : ""; if (more.textContent !== text) more.textContent = text; };
      const choice = await Promise.race([chosen, closed.then(() => null)]);
      if (!choice) return;
      d.close();
      await closed; // Drain this close event before reusing the dialog for a cached result.
      body.oninput = null;
      for (;;) {
        await run(guide, d, title, body, again, F, choice);
        let retry = false;
        const omitted = body.querySelectorAll(".flow-omitted");
        omitted[omitted.length - 1]?.after(button(I18N.t("flow.page.retry"), () => { retry = true; d.close(); }));
        await new Promise(resolve => d.onclose = resolve);
        if (!retry) return;
      }
    } catch (error) {
      body.replaceChildren(node("p", I18N.t("flow.start.flow.could.not.finish") + T.guided.reason(error)));
      body.before(again);
      d.open = true;
      guide.phase("results");
    }
    if (d.open) await new Promise(resolve => d.onclose = resolve);
  };

  /** @param {any} guide @param {HTMLDialogElement} d @param {HTMLElement} title @param {HTMLElement} body @param {HTMLElement} again @param {any} F @param {any} choice */
  async function run(guide, d, title, body, again, F, choice) {
    guide.phase("run");
    const wait = node("div"), steps = T.guided.steps.progress(F, choice.plans, choice.request.files.length);
    wait.className = "flow-wait";
    wait.append(node("p", I18N.t("flow.page.running")), steps.box);
    guide.host.append(wait);
    const bar = node("aside");
    bar.id = "flow-running";
    const progress = document.createElement("progress");
    progress.setAttribute("aria-label", "Flow");
    const live = node("span", I18N.t("flow.start.starting.flow"));
    live.setAttribute("aria-live", "polite");
    const stop = button(I18N.t("flow.start.cancel"), () => {
      stop.disabled = true;
      live.textContent = I18N.t("flow.start.stopping.flow");
      F.batch.cancel();
    });
    bar.append(progress, live, stop);
    document.body.append(bar);
    stop.focus();
    let done = "flow.page.failed.run";
    try {
      const result = await F.batch.start(choice.request, {
        /** @param {any} ev */
        onEvent(ev) {
          steps.event(ev);
          if (stop.disabled) return;
          const plan = choice.plans.find((/** @type {any} */ p) => p.id === ev.group);
          const step = plan?.plan.steps.find((/** @type {any} */ s) => s.id === ev.passo);
          live.textContent = [choice.plans.length > 1 ? T.guided.words.group({ group: ev.group }, choice.plans) : "", step ? F.nameOf(step.step.split("@")[0])[0] : ev.passo].filter(Boolean).join(": ");
        }
      });
      title.textContent = I18N.t("flow.start.flow.results");
      body.replaceChildren();
      body.before(again);
      d.open = true;
      guide.phase("results");
      await T.guided.results(body, { ...result, libraries: choice.request.libraries }, F, choice.plans);
      done = "flow.page.done";
    } finally {
      wait.remove();
      tell(guide, bar, title, I18N.t(done));
    }
  }

  /** The end of a run: the focus goes to the results if the page is in view, else the bar says so and takes the user there.
   * @param {any} guide @param {HTMLElement} bar @param {HTMLElement} title @param {string} text */
  function tell(guide, bar, title, text) {
    const inView = guide.visible();
    if (inView) { bar.remove(); title.focus(); return; }
    const live = node("span", text);
    live.setAttribute("role", "status");
    const show = () => {
      if (!guide.visible()) return;
      bar.remove();
      document.removeEventListener("tpview", show);
    };
    document.addEventListener("tpview", show);
    bar.replaceChildren(live, button(I18N.t("flow.page.show"), () => { guide.show(); show(); title.focus(); }));
  }
})();
