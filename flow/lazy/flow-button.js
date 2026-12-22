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
  /** @param {string} title @param {() => void} fn */
  function button(title, fn) {
    const b = document.createElement("button");
    b.type = "button";
    b.textContent = title;
    b.onclick = fn;
    return b;
  }
  /** @param {string} name @param {string} text */
  function save(name, text) {
    const a = document.createElement("a");
    a.download = name;
    a.href = URL.createObjectURL(new Blob([text], { type: "application/octet-stream" }));
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 30000);
  }
  T.guided = { node, button, save };

  /** @param {HTMLElement} trigger @param {string[]} names @param {() => Promise<void>} ensure */
  T.guidedFlow = async (trigger, names, ensure) => {
    const d = document.createElement("dialog");
    d.id = "flow-review";
    d.setAttribute("aria-labelledby", "flow-review-title");
    const title = node("h2", "Flow");
    title.id = "flow-review-title";
    const body = node("div", I18N.t("flow.start.reading.the.selected.files"));
    const close = button(I18N.t("flow.start.cancel"), () => d.close());
    d.append(title, body, close);
    document.body.append(d);
    const closed = new Promise(resolve => d.onclose = resolve);
    let started = false;
    d.showModal();
    try {
      await ensure();
      if (!d.open) return;
      const { F, lists } = await T.flowBoot(T.ctx);
      F.goLate();
      await F.whenLate;
      if (!d.open) return;
      const q = await F.batch.fromData(names);
      if (!d.open) return;
      const choice = await Promise.race([T.guided.configure(d, body, close, F, lists, q), closed.then(() => null)]);
      if (!choice) return;
      started = true;
      d.close();
      await closed; // Drain this close event before reusing the dialog for a cached result.
      body.oninput = null;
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
      try {
        const result = await F.batch.start(choice.request, {
          /** @param {any} ev */
          onEvent(ev) {
            if (stop.disabled) return;
            const plan = choice.plans.find((/** @type {any} */ p) => p.id === ev.group);
            const step = plan?.plan.steps.find((/** @type {any} */ s) => s.id === ev.passo);
            live.textContent = [ev.group, step?.step || ev.passo, ev.stato].join(" · ");
          }
        });
        title.textContent = I18N.t("flow.start.flow.results");
        close.textContent = I18N.t("flow.start.close");
        body.replaceChildren();
        d.showModal();
        await T.guided.results(body, result, F, choice.plans);
      } finally { bar.remove(); }
    } catch (error) {
      if (!d.open && !started) return;
      body.replaceChildren(node("p", I18N.t("flow.start.flow.could.not.finish") + String(error)));
      close.textContent = I18N.t("flow.start.close");
      if (!d.open) d.showModal();
    } finally {
      if (d.open) await new Promise(resolve => d.onclose = resolve);
      d.remove();
      trigger.removeAttribute("aria-busy");
    }
  };
})();
