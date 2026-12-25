// @ts-strict
"use strict";
// Steps of the tour of the Drawing view (chapter 3 of tour.js). Texts: lang/en/tour.js, keys tour.<id>.title|text. Classic script, loaded on first use.
const TOURDRAW = (() => {
  // Disegno: elements of the Ketcher iframe have no rectangle in the page, so a target can be a stand-in that adds the offset of the iframe
  const frameBox = sels => {
    const fr = document.getElementById("kframe"), doc = fr instanceof HTMLIFrameElement ? fr.contentDocument : null;
    const els = doc ? sels.map(q => doc.querySelector(q)).filter(Boolean) : [];
    if (!fr || !els.length) return null;
    return {
      offsetParent: fr.offsetParent,
      scrollIntoView: () => {},
      getBoundingClientRect: () => {
        const o = fr.getBoundingClientRect(), r = els.map(e => e.getBoundingClientRect());
        const l = Math.min(...r.map(x => x.left)), t = Math.min(...r.map(x => x.top)), rr = Math.max(...r.map(x => x.right)), b = Math.max(...r.map(x => x.bottom));
        return new DOMRect(o.left + l, o.top + t, rr - l, b - t);
      }
    };
  };
  const card = (/** @type {string} */ sel) => document.querySelector(sel)?.closest(".card") || null;
  // the right-hand panels may be hidden by the student and a card folded (disegno-riquadri.js): the step shows them and puts them back when it ends
  const openCard = (/** @type {string} */ sel) => () => {
    const v = document.getElementById("v-draw"), b = document.getElementById("side-toggle"), hid = !!(v && b && v.classList.contains("noside") && (b.click(), true)), c = card(sel), shut = !!(c && c.querySelector(".rq-tg[aria-expanded=false]")); if (shut) document.dispatchEvent(new CustomEvent("mzlab-card-open", { detail: c }));
    return () => { if (shut) document.dispatchEvent(new CustomEvent("mzlab-card-fold", { detail: c })); if (hid && v && b && !v.classList.contains("noside")) b.click(); };
  };
  const steps = [
    { id: "d_canvas", target: () => document.getElementById("kframe") },
    { id: "d_zoom", target: () => frameBox(['[data-testid="zoom-in-tp"]', '[data-testid="zoom-out-tp"]', '[data-testid="zoom-reset-tp"]']) },
    { id: "d_boxes", target: () => document.getElementById("sb-toggle") },
    { id: "d_labels", prep: openCard("#lb-f"), target: () => card("#lb-f") },
    { id: "d_properties", prep: openCard("#prop-body"), target: () => document.getElementById("prop-card") },
    { id: "d_partial", target: () => document.getElementById("kframe") },
    { id: "d_export", prep: openCard("#ex-open"), target: () => card("#ex-open") }
  ];
  return { steps };
})();
window.TOURDRAW = TOURDRAW;
