// @ts-check
// The card of a row beside the table of the results: the table and the card share the width, and the bar between them is dragged or moved with the arrows.
// The card itself is `U.compound.page` (flow-button-card.js); on a narrow window it sits under the table.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, button } = U;
  const MIN = 340, MAX = 640, STEP = 20;
  let width = 410;

  /** The bar between the table and the card. @param {HTMLElement} box */
  function handle(box) {
    const bar = node("div");
    bar.className = "flow-resize";
    bar.tabIndex = 0;
    bar.setAttribute("role", "separator");
    bar.setAttribute("aria-orientation", "vertical");
    bar.setAttribute("aria-label", I18N.t("flow.one.cardWidth"));
    bar.setAttribute("aria-valuemin", String(MIN));
    bar.setAttribute("aria-valuemax", String(MAX));
    const set = (/** @type {number} */ to) => {
      width = Math.min(MAX, Math.max(MIN, Math.round(to)));
      box.style.setProperty("--card", width + "px");
      bar.setAttribute("aria-valuenow", String(width));
    };
    bar.onkeydown = e => {
      const to = { ArrowLeft: width + STEP, ArrowRight: width - STEP, Home: MAX, End: MIN }[e.key];
      if (to === undefined) return;
      e.preventDefault();
      set(to);
    };
    bar.onpointerdown = e => {
      if (e.button) return;
      e.preventDefault();
      bar.setPointerCapture(e.pointerId);
      const from = e.clientX, start = width;
      bar.onpointermove = move => set(start + from - move.clientX);
      bar.onpointerup = bar.onpointercancel = () => { bar.onpointermove = null; };
    };
    set(width);
    return bar;
  }

  /** The table and, once a row is opened, its card. `known` is what the table knows of a row.
   * @param {HTMLElement} view the box of the table @param {(r: any) => any} known */
  function wrap(view, known) {
    const box = node("div"), aside = node("aside");
    box.className = "flow-split";
    aside.className = "flow-inspector";
    aside.hidden = true;
    const bar = handle(box);
    bar.hidden = true;
    const left = node("div");
    left.className = "flow-grid";
    left.append(view);
    box.append(left, bar, aside);
    /** @type {HTMLElement | null} */ let opener = null;
    const mark = (/** @type {any} */ r) => {
      for (const tr of view.querySelectorAll("tr[data-uid]")) tr.classList.toggle("is-open", /** @type {HTMLElement} */ (tr).dataset.uid === String(r?.row_uid));
    };
    function close() {
      aside.replaceChildren();
      aside.hidden = bar.hidden = true;
      mark(null);
      (opener?.isConnected ? opener : view).focus();
    }
    /** @param {HTMLElement} from @param {any[]} rows as the table shows them @param {number} at */
    async function show(from, rows, at) {
      // The Structure button forwards its click to the row name. Return to the actual invoker.
      const active = document.activeElement;
      if (active instanceof HTMLButtonElement && active.matches(".tp-preview button") && from.closest("tr")?.contains(active)) from = active;
      // Keyboard users need Escape and Tab inside the card, even on a long table.
      const entering = from.matches(":focus-visible");
      await G.TPLAZY.load("flow-button-compound.js");
      opener = from;
      // the card stays clear of the bar fixed at the top of the window
      box.style.setProperty("--head", (document.querySelector("header")?.offsetHeight || 0) + "px");
      const r = rows[at];
      const card = U.compound.page(r, known(r), { back: close, step: (/** @type {number} */ by) => show(from, rows, at + by), n: at, of: rows.length, details: () => { close(); U.compound.open(from, rows, at, known); } });
      aside.setAttribute("aria-label", I18N.t("flow.one.cardPanel"));
      // Keep the same navigation button through a step, or the heading at either end.
      const nav = ".flow-nav button";
      const focused = Array.from(aside.querySelectorAll(nav)).findIndex(b => b === document.activeElement);
      aside.replaceChildren(card);
      aside.hidden = bar.hidden = false;
      mark(r);
      if (entering || focused >= 0) {
        // The lazy card inserts its heading and controls together after the module loads.
        const ready = new MutationObserver(() => {
          ready.disconnect();
          if (!card.isConnected || document.activeElement !== (entering ? from : document.body)) return;
          const move = card.querySelectorAll(nav)[focused];
          (move && !move.disabled ? move : card.querySelector("h2"))?.focus({ preventScroll: !entering });
        });
        ready.observe(card, { childList: true });
      }
      if (getComputedStyle(box).flexDirection === "column") aside.scrollIntoView({ block: "nearest" });
    }
    return { box, show };
  }
  U.split = { wrap };
})();
