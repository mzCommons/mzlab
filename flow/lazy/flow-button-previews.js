// @ts-check
// A thumbnail is a shortcut to the existing evidence page, never a new assignment.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  /** @param {HTMLButtonElement} link @param {HTMLElement} large @param {SVGElement} svg @param {string} label */
  function enlarge(link, large, svg, label) {
    large.hidden = true;
    large.setAttribute("aria-hidden", "true");
    large.append(svg.cloneNode(true), label);
    const hide = () => { large.hidden = true; };
    const open = () => {
      large.hidden = false;
      const rect = link.getBoundingClientRect();
      large.style.left = Math.max(0, Math.min(innerWidth - large.offsetWidth, rect.right + 4)) + "px";
      large.style.top = Math.max(0, Math.min(innerHeight - large.offsetHeight, rect.top)) + "px";
    };
    link.addEventListener("focus", open);
    link.addEventListener("mouseenter", open);
    for (const event of ["blur", "mouseleave", "click"]) link.addEventListener(event, hide);
    link.addEventListener("keydown", (/** @type {KeyboardEvent} */ e) => { if (e.key === "Escape") hide(); });
  }
  /** @param {WeakMap<Element, () => Promise<void>>} pending */
  function observePreviews(pending) {
    let queue = Promise.resolve();
    return new IntersectionObserver((entries, observer) => {
      for (const { target, isIntersecting } of entries) {
        if (!isIntersecting) continue;
        queue = queue.then(() => {
          if (!target.isConnected || !pending.has(target)) return;
          const rect = target.getBoundingClientRect();
          if (!rect.width || rect.bottom <= 0 || rect.top >= innerHeight || rect.right <= 0 || rect.left >= innerWidth) return;
          observer.unobserve(target);
          const paint = pending.get(target);
          pending.delete(target);
          return paint?.().finally(() => target.removeAttribute("aria-busy"));
        }).catch(() => { /* The signal link still opens detail if the drawing is unavailable. */ });
      }
    });
  }
  /** @param {HTMLButtonElement} show @param {string} reason */
  function explain(show, reason, ion = "") {
    show.title = I18N.t(reason, { ion });
    show.setAttribute("aria-description", show.title);
  }
  /** @param {string | undefined} why */
  function unavailable(why) {
    return why && ["ion", "ms2", "peaks", "unit", "change", "site"].includes(why)
      ? `flow.tps.why.${why}` : "flow.preview.unsupported";
  }
  function productPreviews() {
    // Scope the cache to one result, including redraws of its sorted and filtered rows.
    const cache = new Map(), pending = new WeakMap();
    /** @type {Promise<any> | undefined} */ let parentTrace;
    /** The parent with the marks of `where`; the zone alone at unit resolution, where the engine places nothing else.
     * @param {any} r @param {any} d */
    async function render(r, d) {
      const parent = r.tp === "parent";
      await G.TPLAZY.load("flow-button-structures.js", "flow-button-traces.js");
      /** @type {any} */ let where = null;
      if (!parent) {
        const { doc, away } = await U.traces.read(d.F, d.o, r);
        if (away?.length) return "flow.preview.missingFiles";
        if (!doc?.ms2) return "flow.preview.noScan";
        if (doc.ms2.own === false) return "flow.preview.unassigned";
        parentTrace ??= U.traces.read(d.F, d.o, d.parent).catch(() => null);
        const found = await U.structures.answer(r, d, doc, (await parentTrace)?.doc);
        const placed = found?.said?.where;
        where = placed && (placed.stays?.length || placed.changes?.length) ? placed : found?.zone?.atoms.length ? { changes: found.zone.atoms } : null;
        if (!where) return unavailable(found?.why);
      }
      const drawing = await U.structures.marked(d.sites.parent, where);
      return { svg: drawing.svg, label: I18N.t(parent ? "flow.tps.parent" : "draw.props.structure") };
    }
    const observer = observePreviews(pending);
    /** The drawing of a structure, or a dash with the reason in its tooltip.
     * @param {HTMLTableCellElement} td @param {any} r @param {any} d @param {HTMLButtonElement} show */
    function cell(td, r, d, show) {
      td.className = "tp-preview";
      const parent = r.tp === "parent";
      /** The signed change of the neutral formula, when the engine states one for a formula that is not tentative: a net change, neither a reaction nor a site. */
      const net = !parent && d.parent && r.proposal?.formula && !r.proposal.tentative ? r.proposal.net : "";
      /** No drawing: the net change of formula, or a dash, with the reason in the tooltip of the cell and of the name. @param {string} why */
      const none = why => {
        td.replaceChildren();
        if (net === "\u2014") td.append(I18N.t("flow.preview.same"));
        else if (net) td.append(U.chem(U.node("span", ""), net, { formulas: net.split(/(?=[+\u2212])/).map((/** @type {string} */ x) => x.slice(1).trim()) }));
        else td.textContent = "—";
        explain(show, why, r.adduct);
        // the other formulas that fit the row, on hover and focus of the name: a net change says one, and the alternatives stay one step away
        const others = net ? [...new Set((r.proposal.others || []).map((/** @type {string} */ o) => o.split(" ")[0]))].filter(f => f && f !== r.proposal.formula).slice(0, 3) : [];
        if (others.length) { show.title += " " + I18N.t("flow.preview.others", { list: others.join(", ") }); show.setAttribute("aria-description", show.title); }
        td.title = show.title;
      };
      if (!parent && !d.parent) return none("flow.preview.noParent");
      if (!parent && !r.proposal?.formula) return none("flow.preview.noFormula");
      if (!parent && r.proposal.possible) return none("flow.preview.possible");
      if (!parent && !r.ms2) return none("flow.preview.noScan");
      td.setAttribute("aria-busy", "true");
      pending.set(td, async () => {
        if (!cache.has(r)) cache.set(r, render(r, d).catch(() => "flow.preview.failed"));
        const result = await cache.get(r);
        if (!td.isConnected) return;
        if (typeof result === "string") return none(r.proposal?.tentative && result === "flow.preview.unassigned" ? "flow.preview.tentative" : result);
        const { svg, label } = result;
        const link = U.button("", () => show.click()), large = document.createElement("div");
        link.setAttribute("aria-label", [show.textContent, label].join(", "));
        link.append(svg.cloneNode(true));
        large.className = "tp-enlarged";
        enlarge(link, large, svg, label);
        td.append(link, large);
      });
      observer.observe(td);
    }
    return {
      /** Starts the drawings of one table; null when it has none. @param {boolean} wanted */
      begin(wanted) {
        observer.disconnect();
        return wanted ? cell : null;
      }
    };
  }
  /** The head of the structure column with its key: the light area is what stays, the outline is where the change can be. */
  function heading() {
    const mark = (/** @type {string} */ kind, /** @type {string} */ text) => { const swatch = U.node("i", ""); swatch.className = "tp-key-" + kind; return [swatch, text]; };
    const small = U.node("small", "");
    small.className = "tp-key";
    small.append(...mark("kept", I18N.t("flow.grid.kept")), ...mark("site", I18N.t("flow.grid.site")));
    const head = U.node("span", I18N.t("draw.props.structure"));
    head.append(small);
    return head;
  }
  U.productPreviews = productPreviews;
  U.productPreviews.heading = heading;
})();
