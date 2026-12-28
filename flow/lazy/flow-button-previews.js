// @ts-check
// A thumbnail is a shortcut to the existing evidence page, never a new assignment.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  /** @param {any} drawing @param {number[]} atoms */
  function bracket({ svg, at, unit }, atoms) {
    const xs = atoms.map(i => at[i][0]), ys = atoms.map(i => at[i][1]);
    const pad = unit * .55, x = Math.min(...xs) - pad, y = Math.min(...ys) - pad;
    const right = Math.max(...xs) + pad, bottom = Math.max(...ys) + pad;
    const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
    path.setAttribute("d", `M${x + pad} ${y}H${x}V${bottom}h${pad} M${right - pad} ${y}H${right}V${bottom}h${-pad}`);
    path.setAttribute("fill", "none");
    path.setAttribute("stroke", "#924400");
    path.setAttribute("stroke-width", String(unit * .1));
    svg.append(path);
  }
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
  /** @param {HTMLTableCellElement} td @param {any} p @param {HTMLButtonElement} show */
  function showChange(td, p, show) {
    // Only the engine's neutral difference, never an observed ion shift.
    if (p.tentative || !p.net) return;
    const net = p.net === "—" ? "0" : p.net;
    const link = U.button("", () => show.click());
    link.setAttribute("aria-label", [show.textContent, I18N.t("flow.card.pil.col.change"), net].join(", "));
    link.append(U.chem(U.node("span"), net, { formulas: net.split(/(?=[+−])/).map(x => x.slice(1).trim()) }));
    td.append(link);
  }
  function productPreviews() {
    // Scope the cache to one result, including redraws of its sorted and filtered rows.
    const cache = new Map(), pending = new WeakMap();
    /** @type {Promise<any> | undefined} */ let parentTrace;
    /** @param {any} r @param {any} d */
    async function render(r, d) {
      const parent = r.tp === "parent";
      await G.TPLAZY.load("flow-button-structures.js", "flow-button-traces.js");
      let smiles = d.sites.parent, change = [], region = false, count = 0;
      if (!parent) {
        const { doc, away } = await U.traces.read(d.F, d.o, r);
        if (away?.length) return "missing-files";
        if (!doc?.ms2 || doc.ms2.own === false) return;
        parentTrace ??= U.traces.read(d.F, d.o, d.parent).catch(() => null);
        const found = await U.structures.answer(r, d, doc, (await parentTrace)?.doc);
        const said = found?.said, zone = said?.answer === "zone" ? said.zone : found?.zone;
        count = said?.structures.length || 0;
        if (said?.answer === "structure" && said.structures[0]?.explains) {
          smiles = said.structures[0].smiles;
          change = said.structures[0].change || [];
        } else if (zone?.atoms.length) {
          region = true;
          change = zone.atoms;
        } else return;
      }
      const drawing = await U.productPicture(smiles, change);
      if (region) bracket(drawing, change);
      const label = I18N.t(parent ? "flow.tps.parent" : region ? "flow.one.zone" : "flow.tps.title");
      return { svg: drawing.svg, label, count, region };
    }
    const observer = observePreviews(pending);
    /** @param {HTMLTableCellElement} td @param {any} r @param {any} d @param {HTMLButtonElement} show */
    function cell(td, r, d, show) {
      td.className = "tp-preview";
      const parent = r.tp === "parent";
      if (!parent && (!d.parent || !r.proposal?.formula || r.proposal.possible)) return;
      td.setAttribute("aria-busy", "true");
      pending.set(td, async () => {
        if (!cache.has(r)) {
          const preview = parent || r.ms2 ? render(r, d).catch(() => null) : null;
          cache.set(r, preview);
        }
        const result = await cache.get(r);
        if (!td.isConnected) return;
        if (!result) {
          if (!parent && d.parent.proposal?.formula) showChange(td, r.proposal, show);
          return;
        }
        if (result === "missing-files") {
          td.textContent = I18N.t("flow.preview.missingFiles");
          return;
        }
        const { svg, label, count, region } = result;
        const link = U.button("", () => show.click()), large = document.createElement("div");
        link.setAttribute("aria-label", [show.textContent, label, count || "", parent ? "" : I18N.t("msngrafo.v.hyp")].filter(Boolean).join(", "));
        link.append(svg.cloneNode(true));
        if (!parent) link.append(U.node("span", count > 1 ? "? ×" + count : "?"));
        large.className = "tp-enlarged";
        enlarge(link, large, svg, region && r.proposal.name ? label + " · " + r.proposal.name : label);
        td.append(link, large);
      });
      observer.observe(td);
    }
    return {
      /** @param {HTMLTableRowElement | false} head */
      begin(head) {
        observer.disconnect();
        if (!head) return;
        const h = U.node("th", I18N.t("draw.props.structure"));
        h.className = "tp-preview";
        h.scope = "col";
        head.cells[0].after(h);
        return cell;
      }
    };
  }
  U.productPreviews = productPreviews;
})();
