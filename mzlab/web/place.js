// @ts-check
"use strict";
// ONE placement for every menu, submenu and popover: the element ends entirely inside the visible window (page width: clientWidth, as a zoomed iPad shrinks innerWidth).
// at: fixed element at a point or under an anchor (above it when there is no room below); sub: beside its row (right, else left, else over its parent); fit: any positioned
// element is nudged in. Taller than the window: max-height + scroll.
const PLACE_H = (/** @type {HTMLElement} */ el, M = 6) => { el.style.maxHeight = ""; el.style.overflowY = ""; const h = el.offsetHeight, a = innerHeight - 2 * M; if (h <= a) return h; el.style.maxHeight = a + "px"; el.style.overflowY = "auto"; return a; };   // its height, limited to the window
window.PLACE = {
  /** @param {HTMLElement} el fixed, in the page @param {number} x @param {number} y point, or bottom of the anchor @param {number} [top] top of the anchor: the flip goes above it */
  at(el, x, y, top, M = 6) {
    const h = PLACE_H(el, M), vw = document.documentElement.clientWidth, vh = innerHeight;
    el.style.left = Math.max(M, Math.min(x, vw - el.offsetWidth - M)) + "px";
    el.style.top = Math.max(M, Math.min(top != null && y + h > vh - M && top - h >= M ? top - h : y, vh - h - M)) + "px";
  },
  /** A menu at the pointer of `ev` (moved by `off`); Enter or Space on a button gives a click with no point, so it goes under that button. @param {HTMLElement} el @param {any} ev @param {number} off */
  event(el, ev, off) {
    const b = ev instanceof MouseEvent && ev.type === "click" && !ev.detail && ev.target instanceof Element ? (ev.target.closest("button") || ev.target).getBoundingClientRect() : null;
    if (b && b.width) window.PLACE.at(el, b.left, b.bottom + 2, b.top);
    else window.PLACE.at(el, ev.clientX + off, ev.clientY + off, ev.clientY);
  },
  /** @param {HTMLElement} sm absolute submenu (left:100%) @param {HTMLElement} row its entry */
  sub(sm, row, M = 4) {
    const h = PLACE_H(sm, M), vw = document.documentElement.clientWidth, r = row.getBoundingClientRect(), w = sm.offsetWidth;
    const L = r.right + w <= vw - M ? r.right : r.left - w >= M ? r.left - w : Math.max(M, vw - M - w);
    sm.style.right = "auto"; sm.style.left = L - r.left + "px"; sm.style.top = Math.max(M, Math.min(r.top - 4, innerHeight - M - h)) - r.top + "px";
  },
  /** @param {HTMLElement} el shown, placed by its CSS */
  fit(el, M = 6) {
    el.style.translate = ""; PLACE_H(el, M);
    const r = el.getBoundingClientRect(), vw = document.documentElement.clientWidth, vh = innerHeight;
    const dx = r.left < M ? M - r.left : r.right > vw - M ? vw - M - r.right : 0, dy = r.top < M ? M - r.top : r.bottom > vh - M ? vh - M - r.bottom : 0;
    if (dx || dy) el.style.translate = dx + "px " + dy + "px";
  },
};
