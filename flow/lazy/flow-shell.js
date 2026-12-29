// @ts-check
// Flow (administrator mode): the shell around the canvas. One-row top bar (undo, redo, open, save, more, status, Auto-run, Run),
// the views (the columns; List and Plan from the menu «More») over ONE plan, the inspector, the template cards and small menus. The List view is the editor of F.mount (also the accessible alternative to
// the canvas); both draw the same plan and redraw on `flow:changed`. Running goes through F.runners: the command line, and «This computer» in the desktop app (flow-desktop.js).
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  /** where a plan can run: each runner has a name and a function; the desktop and web runners plug in here later */
  F.runners = { cli: { name: "Command line", run: async (/** @type {any} */ S) => ({ title: "Run with the command line", text: await F.cliCommand(F.runPlanFromData ? F.runPlanFromData(S).plan : S.plan).catch((/** @type {Error} */ e) => "The command could not be built: " + e.message), plan: S }) } };

  /** a small menu under `anchor`; items {label, line, on?, run}. Closes on Escape, on a click outside and after a choice @param {HTMLElement} anchor @param {any[]} items @param {HTMLElement} host */
  F.menu = (anchor, items, host) => {
    host.querySelectorAll(".flx-pop,.flx-pick").forEach(n => n.remove());
    const pop = F.el("div", { class: "flx-pop", role: "menu" });
    const shut = () => { pop.remove(); document.removeEventListener("pointerdown", out, true); anchor.setAttribute("aria-expanded", "false"); };
    const close = () => { shut(); anchor.focus({ preventScroll: true }); };
    const out = (/** @type {Event} */ e) => { if (!pop.contains(/** @type {Node} */ (e.target)) && e.target !== anchor) shut(); };
    anchor.setAttribute("aria-haspopup", "menu"); anchor.setAttribute("aria-expanded", "true");
    for (const it of items) pop.append(F.el("button", { type: "button", role: "menuitem", class: it.on ? "on" : "", onclick: () => { shut(); it.run(); } },
      F.el("span", { text: (it.on ? "✓ " : "") + it.label }), it.line ? F.el("small", { text: it.line }) : null));
    if (!items.length) pop.append(F.el("p", { class: "fl-note", text: "Nothing to add here." }));
    pop.addEventListener("keydown", e => { if (e.key === "Escape") close(); else if (e.key === "ArrowDown" || e.key === "ArrowUp") { const b = [...pop.querySelectorAll("button")], i = b.indexOf(/** @type {any} */ (document.activeElement)); b[(i + (e.key === "ArrowDown" ? 1 : -1) + b.length) % b.length].focus(); e.preventDefault(); } });
    host.append(pop);
    // under its button, or over it where the window ends first
    const r = anchor.getBoundingClientRect(), h = (pop.offsetParent || host).getBoundingClientRect(), tall = pop.offsetHeight + 4;
    const top = r.bottom + tall <= innerHeight ? r.bottom + 4 : Math.max(4, r.top - tall);
    pop.style.left = Math.max(0, Math.min(r.left - h.left, h.width - 280)) + "px"; pop.style.top = top - h.top + "px";
    document.addEventListener("pointerdown", out, true);
    const first = pop.querySelector("button"); if (first) /** @type {HTMLElement} */ (first).focus();
  };

  // the texts of the empty column «Feature tables»: here, not in flow-tables.js (a late module), because the shell draws the twin that holds its place
  F.TABLES_TEXT = { title: "Feature tables", empty: "No feature table yet. Run the plan to make one, or open a .mzfeat file.", open: "Open .mzfeat…" };

  /** the page: {S} is the shared state of F.mount @param {HTMLElement} sec @param {any[][]} lists */
  F.shell = (sec, lists) => {
    const { el, btn, icon } = F;
    F.injectShellCss();
    const listHost = el("div", { class: "flx-list", hidden: true }), reg0 = F.registry(lists);
    F.mount(listHost, lists, F.basePlan(reg0));
    const S = /** @type {any} */ (listHost).__flow;
    let tab = "canvas", selected = "";
    const live = el("div", { class: "flx-toast", role: "status", id: "flx-live" });
    const toast = (/** @type {string} */ msg) => { say(msg, null); setTimeout(() => { if (live.textContent === msg) live.replaceChildren(); }, 2500); };
    const say = (/** @type {string} */ msg, /** @type {(() => void) | null} */ undo) => { live.replaceChildren(...[el("span", { text: msg }), undo ? btn("undo", "Undo", () => { undo(); }, "Undo") : null].filter(Boolean)); };
    /** a change made by the canvas: edit, then let the shared refresh redraw everything @param {() => void} fn @param {string} [focus] */
    const go = (fn, focus) => { fn(); S.refresh(focus === undefined ? null : focus); };
    const cvUi = {
      select: (/** @type {string} */ k) => { selected = k; redraw(); const t = el0(k); if (t) t.focus({ preventScroll: true }); },
      remove: (/** @type {any} */ n) => { go(() => { for (const id of n.ids) F.removeStep(S.plan, id); if (n.kind === "input") F.removeInput(S.plan, n.file.name); }, ""); selected = ""; redraw(); say(`Removed ${n.title}.`, S.undo); },
      next: (/** @type {any} */ n, /** @type {HTMLElement} */ anchor) => {
        const inst = F.instanceOf(S.plan, F.lastOf(n.ids));
        const items = F.nextSteps(S, inst).filter((/** @type {any} */ x) => !F.findStep(S.plan, x.step.id)).slice(0, 7).map((/** @type {any} */ x) => ({ label: F.nameOf(x.step.id)[0], line: F.nameOf(x.step.id)[2], run: () => { let made = /** @type {any} */ (null); go(() => { made = F.addNext(S, inst, x); }); shows(made.id); } }));
        F.menu(anchor, items, root);
      },
      selected: () => selected,
      add: (/** @type {string} */ col, /** @type {HTMLElement} */ anchor) => (col === "files" ? F.menu(anchor, inputs(), root) : F.pick(S, col, anchor, root, { go, shows, say })),
    };
    /** what can be added to the first column: a file of each kind */
    const inputs = () => F.INPUT_TYPES.filter((/** @type {string} */ t) => F.INPUT_NAMES[t]).map((/** @type {string} */ t) => ({ label: F.INPUT_NAMES[t], on: S.plan.inputs.some((/** @type {any} */ f) => f.type === t),
      run: () => { let made = /** @type {any} */ (null); go(() => { made = F.addInput(S.plan, t); }); shows(F.canvasModel(S).nodes.find((/** @type {any} */ n) => n.key === "file:" + made.name) ? "file:" + made.name : "import"); } }));
    /** selects a card and brings it in view @param {string} key */
    const shows = key => { selected = key; redraw(); cv.reveal(key); };
    const el0 = (/** @type {string} */ k) => cv.view.querySelector(`[data-key="${CSS.escape(k)}"]`);
    const cv = F.canvas(S, cvUi);
    const inspHost = el("aside", { class: "flx-insp", "aria-label": "Settings of the selected step" });
    const tplBox = el("div", { class: "flx-tpl", role: "dialog", "aria-label": "Start from template" });
    // every way out of the card (Esc, a template, «Start from scratch») hides the focused button: the focus goes back to the menu that opened it
    const closeTpl = () => { tplBox.classList.remove("show"); moreBtn.focus(); };
    tplBox.addEventListener("keydown", e => { if (e.key === "Escape") closeTpl(); });
    cv.root.append(tplBox);
    const planView = el("pre", { class: "flx-plan", tabindex: 0, "aria-label": "The plan as mzflow/2" });
    const status = el("span", { class: "fl-st", role: "status", id: "flx-status" });

    const model = () => F.canvasModel(S);
    const nodeOfStep = (/** @type {string} */ id) => model().nodes.find((/** @type {any} */ n) => n.ids.includes(id));
    // The settings panel is not drawn again under the hands of the user: while a field holds a text not yet entered, or the pointer is down, the panel of the same node waits (a redraw that comes
    // from outside, a file that ends loading or a late module, would throw the text or the click away). It is drawn when the field is left or the pointer goes up.
    /** @type {any} */ let typed = null; let held = false, late = false, shown = "";
    const inUse = () => held || (!!typed && typed.isConnected && document.activeElement === typed);
    const settle = () => window.setTimeout(() => { if (late && !inUse() && root.isConnected) redraw(); }, 0);
    inspHost.addEventListener("input", e => { const t = /** @type {any} */ (e.target); typed = t.matches("textarea,input:not([type=checkbox],[type=radio],[type=range],[type=file])") ? t : null; });
    inspHost.addEventListener("change", () => { typed = null; settle(); }, true);      // before the handler of the field, which draws the panel with the new value
    for (const n of ["focusin", "focusout"]) inspHost.addEventListener(n, settle);
    inspHost.addEventListener("pointerdown", () => {
      held = true; const up = new AbortController(), free = () => { up.abort(); window.setTimeout(() => { held = false; settle(); }, 0); };      // after the click that follows
      for (const n of ["pointerup", "pointercancel"]) window.addEventListener(n, free, { signal: up.signal, capture: true });
    });
    const drawInspector = (/** @type {any} */ node, /** @type {any} */ m) => {
      const key = node ? node.key : "";
      late = key === shown && inUse();
      if (late) return;
      shown = key;
      // an editor or a file explored that comes back as it was (F.metaGrid, F.rawFiles) keeps its place and the focus
      const at = /** @type {HTMLElement | null} */ (document.activeElement), inside = !!at && inspHost.contains(at);
      const places = [...inspHost.querySelectorAll(".mg-sc,.fl-rf-body")].map(n => /** @type {[Element, number, number]} */ ([n, n.scrollTop, n.scrollLeft]));
      inspHost.replaceChildren(F.inspector(S, node, { done: (/** @type {string | undefined} */ f) => S.refresh(f), select: cvUi.select, remove: cvUi.remove, model: m }));
      for (const [n, y, x] of places) if (n.isConnected) { n.scrollTop = y; n.scrollLeft = x; }
      if (at && inside && at.isConnected && document.activeElement !== at) at.focus({ preventScroll: true });
      else if (at && inside && !at.isConnected && at.dataset.fk) field(at.dataset.fk)?.focus({ preventScroll: true });
    };
    /** a field of the settings by its id (or the first box of a pair), with «More» open when it is there @param {string} id @returns {HTMLElement | null} */
    const field = id => {
      const at = inspHost.querySelector(`[data-fk="${CSS.escape(id)}"], [data-fk="${CSS.escape(id)}0"]`), more = at?.closest("details");
      if (more) more.open = true;
      return /** @type {HTMLElement | null} */ (at);
    };
    /** selects the step of an instance and puts the focus on one of its settings, or on the card when it has no such field @param {string} id @param {string} param */
    S.reveal = (id, param) => {
      const node = nodeOfStep(id);
      if (!node) return;
      setTab("canvas"); shows(node.key);
      const at = field(`fl-p-${id}-${param}`) || field(`fl-m-${id}-${param}`) || el0(node.key);
      if (at) { at.scrollIntoView({ block: "nearest" }); at.focus({ preventScroll: true }); }
    };
    function redraw() {
      const m = model();
      if (selected && !m.nodes.some((/** @type {any} */ n) => n.key === selected)) selected = tableKey();
      cv.draw(m);
      const node = m.nodes.find((/** @type {any} */ n) => n.key === selected) || null;
      drawInspector(node, m);
      issuesHost.replaceChildren(F.issuesPanel(S, nodeOfStep, (/** @type {any} */ n) => cvUi.select(n.key), () => S.refresh()));
      const bad = S.problems.length;
      status.className = "fl-st " + (bad ? "bad" : "ok");
      check.replaceChildren(icon("warn"), el("span", { text: `${bad} to fix` }));
      check.setAttribute("aria-label", `${bad} to fix: show what needs attention`);
      status.replaceChildren(...(bad ? [check] : []));
      run.title = bad ? "The plan has things to fix first. The runner refuses it until they are solved." : "Export the plan and run it";
      planView.textContent = F.exportText(S.plan);
      syncSplit();
    }
    // the node of the feature table: open from the first drawing, so its settings are at hand without choosing a template
    const tableKey = () => { const i = F.findStep(S.plan, "features.detect"), n = i && nodeOfStep(i.id); return n ? n.key : ""; };
    const tplCard = (/** @type {any} */ t) => el("button", { type: "button", class: "flx-tc", "data-tpl": t.id, onclick: () => applyTemplate(t) },
      el("span", { class: "flx-pre", "aria-hidden": "true", style: "--cc:" + F.CATS.input.color }, el("i"), el("b"), el("i", { style: "--cc:" + F.CATS.process.color }), ...t.addons.flatMap((/** @type {string} */ _) => [el("b"), el("i", { style: "--cc:" + F.CATS.search.color })])),
      el("strong", { text: t.name }), el("small", { text: t.good }), ...(t.help ? [el("small", { class: "flx-help", text: t.help })] : []), ...(t.note ? [el("small", { class: "flx-help", text: F.UNIT_NOTE })] : []));
    const tplCards = () => {
      tplBox.replaceChildren(el("h3", { text: "Start from template" }), el("p", { class: "fl-note", text: "A template replaces the plan. Undo brings it back." }),
        el("div", { class: "flx-tpls" }, ...F.TEMPLATES.filter((/** @type {any} */ t) => !t.more).map(tplCard)),
        el("details", { class: "flx-more" }, el("summary", { text: "More templates" }), el("div", { class: "flx-tpls" }, ...F.TEMPLATES.filter((/** @type {any} */ t) => t.more).map(tplCard))),
        el("div", { class: "fl-meta" }, btn("x", "Keep current plan", closeTpl, "Close")));
    };
    const applyTemplate = (/** @type {any} */ t) => { go(() => { S.plan = F.templatePlan(reg0, t); }); selected = tableKey(); redraw(); closeTpl(); };

    const undoBtn = btn("undo", "Undo last change", () => S.undo());
    const redoBtn = btn("redo", "Redo undone change", () => S.redo());
    const openBtn = btn("import", "Open saved plan (.json)", () => S.open(), "Open plan");
    const saveBtn = btn("export", "Save plan as file (.json)", () => S.download(), "Save plan");
    openBtn.id = "flx-open"; saveBtn.id = "flx-save";
    const check = btn("warn", "Show what needs attention", (/** @type {Event} */ e) => {
      const items = S.problems.map((/** @type {any} */ p) => { const f = F.friendly(S, p), n = nodeOfStep(p.instance); return { label: `${n ? n.title : p.instance}: ${f.text}`, line: "Show me", run: () => { if (n) shows(n.key); } }; });
      F.menu(/** @type {HTMLElement} */ (e.currentTarget), items, root);
    });
    const run = btn("run", "Start run", () => start(), "Run");
    run.classList.add("flx-run"); run.id = "flx-run";
    // the run buttons live in flow-run-ui.js, a late module: wait here, with a small mark on the button that was pressed
    /** @type {any} */ let acts = null;
    const actions = async (/** @type {HTMLElement} */ b) => {
      if (F.whenLate) { b.setAttribute("aria-busy", "true"); try { await F.whenLate; } catch (_) { return null; } finally { b.removeAttribute("aria-busy"); } }
      return acts || (acts = F.runActions(S, { place: (/** @type {HTMLElement} */ n) => bar.after(n), root, say: toast }));
    };
    const start = async () => { const a = await actions(run); if (a) a.start(); };
    const moreBtn = btn("more", "Templates, list, plan as text, terminal", (/** @type {Event} */ e) => F.menu(/** @type {HTMLElement} */ (e.currentTarget), [
      { label: "Start from template", run: () => { setTab("canvas"); tplBox.classList.add("show"); const f = tplBox.querySelector("button"); if (f) /** @type {HTMLElement} */ (f).focus(); } },
      { label: "List of steps", on: tab === "list", run: () => setTab("list") }, { label: "Plan (JSON)", on: tab === "plan", run: () => setTab("plan") },
      // the terminal panel comes from flow-run-ui.js
      { label: "Terminal command", run: async () => { const a = await actions(moreBtn); if (a) a.toggle(moreBtn); } }], root), "More");
    moreBtn.id = "flx-more";
    /** from the list or the text back to the columns */
    const stepsBtn = btn("flow", "Show steps in columns", () => { setTab("canvas"); moreBtn.focus(); }, "Back to steps");
    stepsBtn.id = "flx-steps"; stepsBtn.hidden = true;
    const bar = el("div", { class: "flx-bar" }, stepsBtn, undoBtn, redoBtn, openBtn, saveBtn, moreBtn, live, status, run);
    // the live controls (Auto-run, and Pause once a job runs) arrive with a late module: invisible twins hold their place, so Run does not jump when they land
    const slot = el("span", { class: "flx-live-slot", "aria-hidden": "true" }, el("button", { type: "button", class: "fl-b", tabindex: "-1" }, el("span", { text: "Auto-run" })), btn("stop", "", () => {}, "Pause"));
    slot.setAttribute("inert", ""); bar.insertBefore(slot, run);
    // the assistant button lands after its modules load: an invisible twin holds its place (flow-llm.js swaps it for the real one)
    if (F.research() && F.llmOn()) {
      const aslot = el("span", { class: "flx-live-slot flx-asst-slot", "aria-hidden": "true" }, btn("chat", "", () => {}, "Assistant"));
      aslot.setAttribute("inert", ""); bar.insertBefore(aslot, slot);
    }
    const issuesHost = el("div", { class: "flx-issues-host" });
    // the divider between the canvas and the settings: drag, or the arrow keys (the width is kept for the session of the page)
    const split = el("div", { class: "flx-split", role: "separator", "aria-orientation": "vertical", "aria-label": "Width of the settings panel", tabindex: 0, "aria-valuemin": 240, "aria-valuemax": 900, "aria-valuenow": 500 });
    // the right column: the settings of the step, and under them the feature tables (flow-tables.js, one of the late modules)
    // the column «Feature tables» lands with the late modules, under the settings: an invisible twin of its empty state holds its place
    const tablesSlot = el("section", { class: "flx-tabs-slot", "aria-hidden": "true" }, el("h3", { text: F.TABLES_TEXT.title }), el("ul", { class: "flx-tabs-list" }), el("p", { class: "fl-note", text: F.TABLES_TEXT.empty }), btn("import", "", () => {}, F.TABLES_TEXT.open));
    tablesSlot.setAttribute("inert", "");
    const tablesHost = el("div", { class: "flx-tabs-host" }, tablesSlot), right = el("div", { class: "flx-right" }, inspHost, tablesHost);
    const body = el("div", { class: "flx-body" }, cv.root, split, right);
    Promise.resolve(F.whenLate).then(() => { if (F.tablesPanel && tablesSlot.isConnected) tablesSlot.replaceWith(F.tablesPanel(S).root); }).catch(() => {});
    // starts at about a quarter of the body, at most 70 %; the width chosen stays for the session of the page
    const setWidth = (/** @type {number} */ w) => { const v = Math.max(240, Math.min(Math.max(240, Math.round(body.getBoundingClientRect().width * 0.7)), Math.round(w))); F.inspWidth = v; body.style.setProperty("--insp", v + "px"); syncSplit(); };
    function syncSplit() {
      const bw = body.getBoundingClientRect().width, w = Math.round(inspHost.getBoundingClientRect().width);
      if (!bw || !w) return;
      split.setAttribute("aria-valuenow", String(w)); split.setAttribute("aria-valuemax", String(Math.max(240, Math.round(bw * 0.7))));
    }
    if (F.inspWidth) body.style.setProperty("--insp", F.inspWidth + "px");
    split.addEventListener("pointerdown", e => { split.setPointerCapture(e.pointerId); split.classList.add("drag"); });
    split.addEventListener("pointermove", e => { if (split.classList.contains("drag")) setWidth(body.getBoundingClientRect().right - e.clientX); });
    split.addEventListener("pointerup", () => { split.classList.remove("drag"); });
    split.addEventListener("keydown", e => { const d = e.key === "ArrowLeft" ? 40 : e.key === "ArrowRight" ? -40 : 0; if (d) { e.preventDefault(); setWidth(inspHost.getBoundingClientRect().width + d); } });
    const factsHost = el("div", { class: "flx-facts-host" });
    const root = el("div", { class: "flw flx", id: "flx-root" }, bar, body, issuesHost, factsHost, planView, listHost);
    function setTab(/** @type {string} */ t) {
      tab = t; stepsBtn.hidden = t === "canvas"; tplBox.classList.remove("show");
      body.hidden = t !== "canvas"; issuesHost.hidden = t !== "canvas"; factsHost.hidden = t !== "canvas"; planView.hidden = t !== "plan"; listHost.hidden = t !== "list"; redraw();
    }
    // Ctrl+Z / Ctrl+Y (or Ctrl+Shift+Z) outside text fields
    root.addEventListener("keydown", e => {
      const t = /** @type {HTMLElement} */ (e.target);
      // text entry keeps the undo of the browser; a select, checkbox, radio or range does not (the key must reach the plan)
      const typing = t.tagName === "TEXTAREA" || (t.tagName === "INPUT" && !/^(checkbox|radio|range|button|submit|reset|color|file|image)$/.test(/** @type {HTMLInputElement} */ (t).type));
      if (!(e.ctrlKey || e.metaKey) || e.altKey || typing || t.isContentEditable) return;
      const k = e.key.toLowerCase();
      if (k === "z" && !e.shiftKey) { e.preventDefault(); S.undo(); } else if (k === "y" || (k === "z" && e.shiftKey)) { e.preventDefault(); S.redo(); }
    });
    sec.textContent = ""; sec.append(root);
    // the facts of the files (no model, nothing leaves the site) in the profile «research»; the assistant only if it is switched on (settings) with a consent
    if (F.research()) {
      const L = /** @type {any} */ (window).TPLAZY;
      const facts = L.load("flow-llm-errors.js", "flow-llm-facts.js").then(() => F.llmFacts.mount({ S, host: factsHost, root, redraw })).catch(() => { /* the facts are optional */ });
      if (F.llmOn()) facts.then(() => L.load("flow-llm-chart.js", "flow-llm-chart-ui.js", "flow-llm-tools.js", "flow-llm-quality.js", "flow-llm-evidence.js", "flow-llm-libraries.js", "flow-llm-results.js", "flow-llm-show.js", "flow-llm-ui.js", "flow-llm-readers.js", "flow-llm.js")).then(() => F.llmMount({ S, bar, body, root, redraw, select: cvUi.select, setTab })).catch(() => { /* the assistant is optional */ });
    } else if (F.demo()) {
      // the public demo: one button, and nothing of the assistant is downloaded before it is pressed (then the facts, the panel, the consent)
      const L = /** @type {any} */ (window).TPLAZY;
      const tryIt = F.btn("chat", "Try assistant (public demo: what you ask leaves this computer only after your consent)", () => {
        tryIt.disabled = true;
        L.load("flow-llm-errors.js", "flow-llm-facts.js").then(() => F.llmFacts.mount({ S, host: factsHost, root, redraw }))
          .then(() => L.load("flow-llm-chart.js", "flow-llm-chart-ui.js", "flow-llm-tools.js", "flow-llm-quality.js", "flow-llm-evidence.js", "flow-llm-libraries.js", "flow-llm-results.js", "flow-llm-show.js", "flow-llm-ui.js", "flow-llm-readers.js", "flow-llm.js"))
          .then(() => F.llmMount({ S, bar, body, root, redraw, select: cvUi.select, setTab, demo: true, opener: tryIt }))
          .then((/** @type {any} */ m) => { if (m) { tryIt.remove(); m.open(); } else tryIt.disabled = false; })
          .catch(() => { tryIt.disabled = false; say("The assistant could not be loaded. Reload the page.", null); });
      }, "Try assistant");
      tryIt.id = "flx-assistant-try"; bar.insertBefore(tryIt, bar.querySelector(".flx-run"));
    }
    listHost.addEventListener("flow:changed", () => { undoBtn.disabled = !S.history.length; redoBtn.disabled = !S.future.length; redraw(); });
    tplCards(); planView.hidden = true; undoBtn.disabled = true; redoBtn.disabled = true;
    selected = tableKey(); redraw();
    // the late modules (results, review, runners) arrive after the first draw: draw again so the inspector gets its result cards
    // the live controls of the bar (Live, Pause, Run now) come with the late modules
    const mountLive = () => { if (F.liveBar && root.isConnected) F.liveBar.mount(bar, run, { say: (/** @type {string} */ m) => say(m, null), titleOf: (/** @type {string} */ id) => { const i = F.instanceOf(S.plan, id); return i ? F.nameOf(String(i.step).split("@")[0])[0] : id; } }); };
    mountLive();
    if (F.whenLate) F.whenLate.then(() => { if (root.isConnected) { mountLive(); redraw(); } }, () => say("Some parts of Flow could not be loaded. Reload the page.", null));
    S.redraw = redraw; /** @type {any} */ (sec).__flow = S; /** @type {any} */ (sec).__shell = { select: cvUi.select, model };
  };
})();
