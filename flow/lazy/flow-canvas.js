// @ts-check
// Flow (administrator mode): the canvas. The five columns of the page of Flow with a card for every step of the plan, joined by lines, and "Add step" under each column. It scrolls
// like any page: no zoom. Draws a model made by F.canvasModel; knows nothing about the plan.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const CH = 90;

  /** the name of the molecule of a structure input @param {any} S @param {any} file */
  const parentName = (S, file) => { try { return file.type === "structure" ? JSON.parse(F.parentText(S, file.name)).name || "" : ""; } catch (_) { return ""; } };
  /** the one-line summary of a card: what differs from the default, or nothing @param {any} S @param {any} node */
  F.summary = (S, node) => {
    if (node.kind === "files") { const n = F.dataFiles().length, k = F.runFiles(S).length; return n ? `${k < n ? k + " of " : ""}${n} file${n > 1 ? "s" : ""}` : "No file open"; }
    if (node.kind === "input") return parentName(S, node.file) || node.file.name;
    const parts = [];
    for (const id of node.ids) {
      const inst = F.instanceOf(S.plan, id), step = inst && S.reg.byId.get(inst.step.split("@")[0]);
      if (!inst || !step) continue;
      if (inst.algorithm) parts.push(inst.algorithm);
      for (const [k, v] of Object.entries(inst.params || {})) {
        const d = F.declared(step, F.effective(inst, step).algorithm), p = [...d].find(([n]) => n === k), unit = p && p[1]["x-unit"] ? " " + p[1]["x-unit"] : "";
        parts.push(`${p && p[1].title ? p[1].title.toLowerCase() : k} ${Array.isArray(v) ? v.join("–") : F.wordOf(k, v)}${unit}`);
      }
    }
    return parts.slice(0, 2).join(", ");
  };

  /** the line from the card `p` to the card `q`: down to the next card of the column, along the side of the column past other cards, across to another column @param {any} p @param {any} q */
  const line = (p, q) => {
    if (p.col === q.col) {
      if (q.row === p.row + 1) return `M${p.x + p.w / 2} ${p.y + CH}V${q.y}`;
      const x = p.x + p.w, y1 = p.y + CH / 2, y2 = q.y + CH / 2;
      return `M${x} ${y1}C${x + 20} ${y1} ${x + 20} ${y2} ${x} ${y2}`;
    }
    const left = p.x < q.x, x1 = left ? p.x + p.w : p.x, x2 = left ? q.x : q.x + q.w, y1 = p.y + CH / 2, y2 = q.y + CH / 2, d = (x2 - x1) / 2;
    return `M${x1} ${y1}C${x1 + d} ${y1} ${x2 - d} ${y2} ${x2} ${y2}`;
  };

  /** whether the plan also leads from `a` to `b` through other steps @param {[string, string][]} edges @param {string} a @param {string} b */
  const again = (edges, a, b) => {
    const seen = new Set(), walk = (/** @type {string} */ k) => { for (const [x, y] of edges) if (x === k && !(x === a && y === b) && !seen.has(y)) { seen.add(y); walk(y); } };
    walk(a);
    return seen.has(b);
  };

  /** the canvas: {root, view, draw(model), reveal(key)} @param {any} S
   * @param {{select: (key: string) => void, remove: (node: any) => void, add: (column: string, anchor: HTMLElement) => void, next: (node: any, anchor: HTMLElement) => void, selected: () => string}} ui */
  F.canvas = (S, ui) => {
    const { el, icon } = F, ns = "http://www.w3.org/2000/svg";
    const stage = el("div", { class: "fl-stage" }), svg = document.createElementNS(ns, "svg");
    svg.setAttribute("class", "fl-lines"); svg.setAttribute("aria-hidden", "true");
    const view = el("div", { class: "fl-view", role: "region", tabindex: 0, "aria-label": "Steps of the plan", id: "fl-canvas" }, stage), root = el("div", { class: "fl-cv" }, view);
    /** @type {any} */ let last = null; let wide = 0;

    // keys already drawn: only a card that is new plays the entrance animation
    const seen = new Set(); let drawn = false;     // the cards of the first draw do not slide in: only a step added later does
    const place = (/** @type {any} */ n) => `left:${n.x}px;top:${n.y}px;width:${n.w}px;height:${CH}px`;
    /** a view card: not a step of the plan, off until the step that feeds it has a result of its type; then it opens the view @param {any} node */
    const viewCard = node => {
      const items = (S.results && S.results[node.of]) || [], item = items.find((/** @type {any} */ r) => r.type === node.result), on = !!item;
      const open = () => { if (item) F.openResult(item); };
      return el("div", { class: "fln" + (on ? "" : " off"), tabindex: 0, role: "group", "data-key": node.key, "aria-disabled": on ? null : "true", "aria-label": `${node.title}. ${on ? "Ready" : "No result yet"}`,
        style: place(node), onclick: open, onkeydown: (/** @type {KeyboardEvent} */ e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); open(); } } },
      el("span", { class: "fln-t", text: node.title }), el("span", { class: "fln-s fln-chip" + (on ? " ok" : ""), text: on ? "Ready" : "No result yet" }));
    };
    /** @param {any} node */
    const card = node => {
      if (node.kind === "view") return viewCard(node);
      const fresh = drawn && !seen.has(node.key), step = node.kind === "step";
      const probs = F.nodeProblems(S, node), sel = ui.selected() === node.key, st = F.nodeState(S, node), said = F.summary(S, node);
      // a group, not a button: the card holds a button of its own (axe nested-interactive)
      const c = el("div", { class: "fln" + (sel ? " sel" : "") + (st.ok ? "" : " bad") + (fresh ? " fl-new" : ""), tabindex: 0, role: "group", "data-key": node.key, "aria-current": sel ? "true" : null,
        "aria-label": [node.title, said, probs.length ? probs[0].text : st.word].filter(Boolean).join(". "), style: place(node),
        onclick: () => ui.select(node.key),
        onkeydown: (/** @type {KeyboardEvent} */ e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); ui.select(node.key); } else if ((e.key === "Delete" || e.key === "Backspace") && !node.locked && step) { e.preventDefault(); ui.remove(node); } } },
      el("span", { class: "fln-t", text: node.title }),
      st.ok ? said ? el("span", { class: "fln-s", text: said }) : null : el("span", { class: "fln-s fln-chip warn" }, icon("warn", 12), el("span", { text: st.word })), step && F.liveCard ? F.liveCard.build(node) : null);
      c.dataset.lbl = c.getAttribute("aria-label") || "";
      if (step) c.append(el("button", { type: "button", class: "fln-next", "aria-label": `Add step after ${node.title}`, title: "Add a step after this one", onclick: (/** @type {Event} */ e) => { e.stopPropagation(); ui.next(node, /** @type {HTMLElement} */ (e.currentTarget)); } }, icon("plus", 14)));
      return c;
    };
    /** @param {{nodes: any[], edges: [string, string][]}} model */
    const draw = model => {
      const at = root.contains(document.activeElement) && document.activeElement instanceof HTMLElement ? document.activeElement.dataset : null, back = at && (at.key ? `[data-key="${CSS.escape(at.key)}"]` : at.add ? `[data-add="${at.add}"]` : "");
      last = model; wide = view.clientWidth;
      const size = F.layout(model.nodes, model.edges, wide);
      stage.style.width = size.width + "px"; stage.style.height = size.height + "px"; svg.setAttribute("width", String(size.width)); svg.setAttribute("height", String(size.height)); svg.replaceChildren();
      const by = new Map(model.nodes.map(n => [n.key, n])), sel = ui.selected(), column = new Map(size.columns.map((/** @type {any} */ c, /** @type {number} */ i) => [c.key, i]));
      for (const [a, b] of model.edges) {
        const p = by.get(a), q = by.get(b), hot = a === sel || b === sel, path = document.createElementNS(ns, "path");
        // a list read by many steps, a line over other columns and one that repeats a longer way show with their card only: all together they hide the way of the data
        const far = p.kind === "input" || Math.abs(column.get(p.col) - column.get(q.col)) > 1 || again(model.edges, a, b);
        path.setAttribute("d", line(p, q)); path.setAttribute("class", "fle" + (hot ? " hot" : far ? " far" : "")); svg.append(path);
      }
      const parts = /** @type {Node[]} */ ([svg]);
      for (const c of size.columns) {
        const name = I18N.t(c.label), mine = model.nodes.filter(n => n.col === c.key).sort((m, n) => m.row - n.row);
        parts.push(el("h2", { class: "fl-col", style: `left:${c.x}px;width:${c.w}px` }, el("span", { text: name })), ...mine.map(card),
          el("button", { type: "button", class: "fl-add", "data-add": c.key, "aria-label": F.ariaName(`${c.key === "files" ? "Add input" : "Add step"}: ${name}`, c.key === "files" ? "Add input" : "Add step"), style: `left:${c.x + 10}px;top:${size.foot(c)}px;width:${c.w - 20}px`,
            onclick: (/** @type {Event} */ e) => ui.add(c.key, /** @type {HTMLElement} */ (e.currentTarget)) }, icon("plus", 14), el("span", { text: c.key === "files" ? "Add input" : "Add step" })));
      }
      stage.replaceChildren(...parts);
      seen.clear(); for (const n of model.nodes) seen.add(n.key); drawn = true;
      if (F.liveCard) F.liveCard.paint();
      if (back) { const t = stage.querySelector(back); if (t instanceof HTMLElement) t.focus({ preventScroll: true }); }
    };
    new ResizeObserver(() => { if (last && view.clientWidth && view.clientWidth !== wide) draw(last); }).observe(view);
    /** brings a card in view and gives it the focus @param {string} key */
    const reveal = key => {
      const n = stage.querySelector(`[data-key="${CSS.escape(key)}"]`);
      if (n instanceof HTMLElement) { n.scrollIntoView({ block: "nearest", inline: "nearest" }); n.focus({ preventScroll: true }); }
    };
    return { root, draw, view, reveal };
  };
})();
