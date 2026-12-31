// @ts-check
// Flow (administrator mode): the page. Loads the four lists of descriptors, keeps the plan (an mzflow/2 object), draws the palette, the inputs and the chain,
// validates after every change and exports / imports the plan. Running the chain is not here: the plan is run by the native runner (mzlab-cli, example `flow`).
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const LISTS = ["steps-1.json", "steps-attributio-1.json", "steps-tabui-1.json", "steps-cli-1.json"];

  /** the plan with the facets of the files (`F.fileFacets`) on each scan input that does not write them, as `flow run` fills them (`mzlab_feat::nature::fill_facets`) */
  F.withFileFacets = (/** @type {any} */ plan) => {
    const got = F.fileFacets, scan = (/** @type {any} */ f) => ["raw", "mzml", "mzidx"].includes(f.type);
    return got ? { ...plan, inputs: (plan.inputs || []).map((/** @type {any} */ f) => (scan(f) ? { ...f, facets: { ...got, ...(f.facets || {}) } } : f)) } : plan;
  };

  /** the facets of the indexes of OPFS (op `series_facets` of feat-worker.js: `series_estimates` of the proofs .wasm asked for `?facets`, the Rust rule of `flow run`) into `F.fileFacets`; `changed` runs when they differ @param {() => void} changed */
  F.learnFacets = async changed => {
    const kit = F.runners && F.runners.web && F.runners.web.kit;
    // the runner of the web comes with the late modules: ask again until it is there
    if (!kit) { if ((F.facetTries = (F.facetTries || 0) + 1) < 120) setTimeout(() => F.learnFacets(changed), 1000); return; }
    try {
      const files = await kit.listIdx(), key = files.map((/** @type {any} */ f) => f.name + f.key).join();
      if (key === F.facetKey) return;
      F.facetKey = key;
      const got = files.length ? JSON.parse(await (await kit.getPool()).ident("proofs", "series_facets", { paths: files.map((/** @type {any} */ f) => f.path) })) : null;
      if (JSON.stringify(got) !== JSON.stringify(F.fileFacets || null)) { F.fileFacets = got; changed(); }
    } catch (_) { F.facetKey = ""; }
  };

  /** every problem of the plan as the Rust checker would report it (F.validateExtra adds the checks of what the checker does not know yet) @param {any} plan @param {any} reg */
  F.validate = (plan, reg) => {
    try { return [...F.check(F.normalize(F.cleanRefs(F.withoutCompare ? F.withoutCompare(F.withFileFacets(plan)) : F.withFileFacets(plan))), reg, "native"), ...(F.validateExtra ? F.validateExtra(plan, reg) : [])]; }
    catch (e) { const x = /** @type {any} */ (e); return [{ instance: "", port: "", key: x.key || "err.flow.json", params: x.params || {} }]; }
  };

  /** A plan changed by hand and not saved lives only in the page: the registry of unsaved work (dirty-registry.js) asks before a reload or a quit loses it.
   * `S.saved` is the plan as the page or a file gave it, `S.kept` says that the settings of the page hold changes made here. */
  /** @type {Promise<any> | null} */ let guard = null;
  F.unsaved = async (/** @type {any} */ S) => {
    const lost = () => !!S.kept || (S.snap !== S.saved && S.plan.steps.length > 0);
    if (!guard && !lost()) return;
    try {
      guard ||= import(new URL("dirty-registry.js", /** @type {any} */ (window).QTOOLS.ctx.base).href).then(R => {
        R.register({ id: "flow", label: I18N.t("quit.area.flow"), refresh: async () => lost(), save: async () => { S.download(); return true; } });
        R.mountQuit(/** @type {any} */ (window).__TAURI__);
        return R;
      });
      (await guard).setDirty("flow", lost());
    } catch (_) { /* the page without the registry: no question */ }
  };
  /** the plan of the canvas is safe as it is now @param {any} S */
  F.planSafe = S => { S.saved = S.snap; F.unsaved(S); };

  /** the page in `sec`; `lists` are the three parsed descriptor files @param {HTMLElement} sec @param {any[][]} lists */
  F.mount = (sec, lists, start) => {
    const { el, btn } = F, reg = F.registry(lists);
    /** @type {any} */ const S = { plan: start || F.newPlan(), reg, problems: [], history: [], future: [], snap: "", cli: false, note: "" };
    F.current = S;
    const pal = F.palette(reg, stepId => { F.addStep(S.plan, reg, stepId); refresh(`fl-card-${S.plan.steps[S.plan.steps.length - 1].id}`); });
    const top = el("div", { class: "fl-top" }), inputs = el("div", { class: "fl-inputs" }), chain = el("div"), goal = el("div", { class: "fl-goal", role: "status" });
    const cli = el("div"), main = el("div", { class: "fl-main" }, inputs, goal, chain, cli);
    const root = el("div", { class: "flw", id: "fl-root" }, top, pal.root, main);
    sec.textContent = ""; sec.append(root);

    // the saved plan names the files open in Data, not the placeholder input, and what they decide: `flow run` finds them and runs what the page runs
    const download = () => {
      const a = el("a", { href: URL.createObjectURL(new Blob([F.exportText(F.runPlanFromData ? F.runPlanFromData(S).plan : S.plan)], { type: "application/json" })), download: "flow.mzflow.json" });
      document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 1000);
      S.kept = false; F.planSafe(S);
    };
    let selection = 0;
    const fileInput = el("input", { type: "file", accept: ".json,application/json", hidden: true, id: "fl-file", onchange: async (/** @type {any} */ e) => {
      const f = e.target.files[0]; e.target.value = "";
      if (!f) return;
      const mine = ++selection;
      let text;
      try { text = await f.text(); }
      catch {
        if (mine === selection) { S.note = f.name + ": " + I18N.t("flow.plan.unreadable"); drawTop(); }
        return;
      }
      if (mine !== selection) return;
      const r = await F.migrated(F.importText(text), S.reg);
      if (mine !== selection) return;
      if (r.error) { S.note = F.message({ key: r.error.key, params: r.error.params }); refresh(); return; }
      S.plan = r.plan; S.note = `Opened ${f.name}.`; refresh(); F.planSafe(S);
    } });
    const doUndo = () => { const prev = S.history.pop(); if (prev) { S.future.push(S.snap); S.plan = JSON.parse(prev); S.snap = prev; refresh(null, true); } };
    const doRedo = () => { const next = S.future.pop(); if (next) { S.history.push(S.snap); S.plan = JSON.parse(next); S.snap = next; refresh(null, true); } };
    const undo = btn("undo", "Undo", doUndo);
    const status = el("span", { class: "fl-st", role: "status", id: "fl-status" });

    /** the inputs strip: one chip per file with its type, a resolution choice for scan data, and a choice to add one */
    const drawInputs = () => {
      inputs.textContent = "";
      inputs.append(el("strong", { text: "Inputs" }));
      for (const f of S.plan.inputs) {
        const res = ["raw", "mzml", "mzidx"].includes(f.type) ? el("select", { "aria-label": `Resolution of ${f.name}`, onchange: (/** @type {any} */ e) => { if (e.target.value) f.facets = { ...(f.facets || {}), resolution: [e.target.value] }; else delete f.facets; refresh(); } },
          ...[["", "resolution: from the files"], ["hr", "high resolution"], ["lr", "unit resolution"]].map(([v, t]) => el("option", { value: v, text: t, selected: (f.facets && f.facets.resolution && f.facets.resolution[0] || "") === v }))) : null;
        inputs.append(el("span", { class: "fl-chip" }, F.mark(f.type), el("span", { text: f.name }), res, btn("x", `Remove input ${f.name}`, () => { F.removeInput(S.plan, f.name); refresh(); })));
      }
      inputs.append(el("select", { id: "fl-add-input", "aria-label": "Add an input file", onchange: (/** @type {any} */ e) => { if (e.target.value) { F.addInput(S.plan, e.target.value); refresh(); } } },
        el("option", { value: "", text: "+ input file…" }), ...[...F.INPUT_TYPES, "transform"].map((/** @type {string} */ t) => el("option", { value: t, text: t }))));
    };
    const drawGoal = () => {
      const g = F.goal(S.plan, reg);
      goal.classList.toggle("ok", g.reached);
      const names = (/** @type {string[]} */ ids) => ids.map(i => reg.byId.get(i).title).join(", ");
      goal.textContent = g.reached ? "The chain reaches the identification level."
        : g.canReach ? `The chain does not reach the identification level yet.${g.next.length ? " Next: " + names(g.next) + "." : ""}`
          : `The chain cannot reach the identification level from these inputs. Add an input of type ${g.missing.join(" and ") || "…"}.`;
    };
    let cliSeq = 0;
    const drawCli = () => {
      cli.textContent = "";
      if (!S.cli) return;
      const mine = ++cliSeq, code = el("code", { text: "…" });
      F.cliCommand(S.plan).catch((/** @type {Error} */ e) => "The command could not be built: " + e.message).then((/** @type {string} */ t) => { if (mine === cliSeq) code.textContent = t; });
      cli.append(el("div", { class: "fl-cli" }, el("strong", { text: "Run with the command line" }),
        el("p", { text: "Flow does not run the chain. Download the plan, put it in a folder with the input files, and run it with the native runner:" }), code,
        el("div", { class: "fl-meta" }, btn("export", "Download plan", download, "Download plan"), btn("copy", "Copy command", () => navigator.clipboard && navigator.clipboard.writeText(code.textContent || ""), "Copy command")),
        S.problems.length ? el("p", { class: "fl-note", text: `The plan has ${S.problems.length} problem(s); the runner refuses it until they are solved.` }) : null));
    };
    const note = el("span", { class: "fl-note", role: "status", id: "fl-msg" });
    // the bar is built once: a click is never lost to a redraw caused by the field that just lost focus
    top.append(el("h2", { text: "Flow" }), undo, btn("import", "Open plan (mzflow/2)", () => fileInput.click(), "Open"), fileInput, btn("export", "Export plan as mzflow/2 JSON", download, "Export"),
      btn("run", "Export and run with command line", () => { S.cli = !S.cli; refresh(); }, "Run with CLI"),
      btn("reset", "Start new plan", () => { S.plan = F.newPlan(); S.note = ""; refresh(); }, "New"), status, note);
    const drawTop = () => {
      const bad = S.problems.length;
      status.className = "fl-st " + (bad ? "bad" : "ok");
      status.replaceChildren(F.icon(bad ? "warn" : "ok"), `${S.plan.steps.length} step${S.plan.steps.length === 1 ? "" : "s"} · ${bad ? bad + " problem" + (bad === 1 ? "" : "s") : "valid"}`);
      note.textContent = S.note;
      undo.disabled = !S.history.length;
    };
    /** the elements above `n` that scroll, the page itself included @param {HTMLElement} n */
    const scrollers = n => { const out = [/** @type {HTMLElement} */ (document.scrollingElement || document.documentElement)]; for (let p = n.parentElement; p; p = p.parentElement) if (p.scrollHeight > p.clientHeight) out.push(p); return out; };
    const CTL = "button:not(:disabled),select,input,textarea";
    /** Where the keyboard was in the inputs or the chain, before they are drawn again; the answer finds the same button there, else the one that took its place, else the nearest one. */
    const place = () => {
      const a = /** @type {HTMLElement | null} */ (document.activeElement), host = [inputs, chain].find(h => h.contains(a));
      if (!a || !host) return () => {};
      const name = a.getAttribute("aria-label"), at = [...host.querySelectorAll(CTL)].indexOf(a);
      return () => {
        if (inputs.contains(document.activeElement) || chain.contains(document.activeElement)) return;
        const all = /** @type {HTMLElement[]} */ ([...host.querySelectorAll(CTL)]);
        (all.find(e => name && e.getAttribute("aria-label") === name) || all[Math.min(Math.max(at, 0), all.length - 1)])?.focus({ preventScroll: true });
      };
    };
    /** validates, remembers the step for undo and draws everything again; focus returns to the element it was on @param {string | null} [focus] @param {boolean} [fromUndo] */
    function refresh(focus, fromUndo) {
      const active = /** @type {HTMLElement | null} */ (document.activeElement), key = focus === undefined ? active && active.dataset && active.dataset.fk : focus;
      const now = JSON.stringify(S.plan);
      if (!fromUndo && S.snap && now !== S.snap) { S.history.push(S.snap); S.future = []; if (S.history.length > 50) S.history.shift(); }
      S.snap = now;
      // the chain is drawn again from nothing: the page keeps its place, or a click that caused the redraw would land elsewhere
      const held = /** @type {[HTMLElement, number][]} */ (scrollers(root).map(n => [n, n.scrollTop]));
      S.problems = F.validate(S.plan, reg);
      const back = place();
      drawInputs(); drawGoal(); pal.update(S.plan);
      chain.replaceChildren(F.chain(S, refresh)); drawCli(); drawTop();
      for (const [n, y] of held) n.scrollTop = y;
      if (key) { const t = root.querySelector(`[data-fk="${CSS.escape(key)}"], #${CSS.escape(key)}`); if (t instanceof HTMLElement) t.focus({ preventScroll: !key.startsWith("fl-card-") }); }
      back();
      sec.dispatchEvent(new CustomEvent("flow:changed", { bubbles: true }));
      F.unsaved(S);
      F.learnFacets(() => { const safe = S.saved === S.snap; refresh(null, true); if (safe) F.planSafe(S); });
    }
    S.refresh = refresh; S.undo = doUndo; S.redo = doRedo; S.download = download; S.open = () => fileInput.click();
    /** @type {any} */ (sec).__flow = S;
    refresh(null); F.planSafe(S);
  };
})();
