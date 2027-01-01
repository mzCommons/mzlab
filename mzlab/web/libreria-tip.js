// @ts-strict
// Tooltips of the rows of the Libraries window: the description of a library is here, not in the list. Same behaviour as the example files (esempi-tip.js):
// it opens on hover, on keyboard focus of the link or button of the row and on the «i» of a touch screen, stays while the pointer is over it, and Esc closes only it
// (WCAG 1.4.13). The tooltip lives inside the dialog: the page's own #qtip would stay under it.

const INFO = '<svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" focusable="false" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"><circle cx="8" cy="8" r="6.5"/><path d="M8 7.4v3.8M8 4.8v.1"/></svg>';

/** The «i» and the hidden tooltip of a row (`[data-tiprow]`), as HTML. `id` is unique in the window; the control of the row points to it with aria-describedby. */
export function tipHtml(/** @type {string} */ id, /** @type {string} */ name, /** @type {(string | null | undefined)[]} */ lines) {
  const esc = (/** @type {string} */ s) => s.replace(/[&<>"]/g, c => `&#${c.charCodeAt(0)};`), on = lines.filter(Boolean).map(l => `<span>${esc(String(l))}</span>`);
  if (!on.length) return "";
  return ` <button type="button" class="lib-i" aria-label="${esc(/** @type {any} */ (globalThis).I18N.t("lib.about.of", { name }))}" aria-expanded="false" aria-controls="${id}">${INFO}</button><span class="lib-tip" id="${id}" role="tooltip" hidden>${on.join("")}</span>`;
}

/** What a package of the catalogue holds: its spectra by collision energies and what became of the repeats. Empty for a catalogue that does not say. */
export function contentText(/** @type {any} */ p) {
  const I = /** @type {any} */ (globalThis).I18N, n = (/** @type {number} */ v) => v.toLocaleString(), e = p?.energies || {}, out = [];
  if (e.one > 0) out.push(I.t("lib.energy.one", { n: n(e.one) }));
  if (e.several > 0) out.push(I.t("lib.energy.several", { n: n(e.several) }));
  if (e.unstated > 0) out.push(I.t("lib.energy.unstated", { n: n(e.unstated) }));
  if (p?.replicates === "kept") out.push(I.t("lib.repeats.kept"));
  else if (p?.repeats_left_out > 0) out.push(I.t("lib.repeats.out", { n: n(p.repeats_left_out) }));
  return out.join(", ");
}

/** The badge of a package with which more of the best candidates are wrong (`caution` of the catalogue): before the download and as long as it is installed. */
export function cautionBadge(/** @type {any} */ p) {
  const I = /** @type {any} */ (globalThis).I18N;
  return p?.caution === "wrong_names" ? ` <span class="sbadge st-warn" title="${I.t("lib.caution.tip")}">${I.t("lib.caution")}</span>` : "";
}

/** Move focus before disabling the active row, never after the user has had time to move on. */
export async function removeRow(/** @type {HTMLElement} */ dialog, /** @type {HTMLButtonElement} */ button,
  /** @type {(b: HTMLButtonElement) => Promise<number>} */ remove) {
  const pick = dialog.querySelector("#lib-pick");
  if (document.activeElement === button && pick instanceof HTMLElement) pick.focus();
  const status = document.createElement("div");
  status.setAttribute("role", "status"); status.className = "sm";
  dialog.querySelector("#lib-st")?.replaceChildren(status);
  try {
    const n = await remove(button);
    status.textContent = dialog.querySelector("#lib-list > .err")?.textContent || I18N.t("lib.sum", { n });
  } catch (error) {
    button.disabled = false;
    status.className = "err";
    status.textContent = error instanceof Error ? error.message : String(error);
  }
}

const bound = new WeakSet();
/** Listens once on the dialog: its rows are drawn again at every refresh. */
export function bindTips(/** @type {HTMLElement} */ d) {
  if (bound.has(d)) return; bound.add(d);
  /** @type {HTMLElement | null} */ let on = null; let timer = 0;
  const rowOf = (/** @type {EventTarget | null} */ t) => t instanceof Element ? /** @type {HTMLElement | null} */ (t.closest("[data-tiprow]")) : null;
  const set = (/** @type {HTMLElement} */ r, /** @type {boolean} */ open) => {
    const t = /** @type {HTMLElement | null} */ (r.querySelector(".lib-tip")); if (!t) return;
    t.hidden = !open; r.querySelector(".lib-i")?.setAttribute("aria-expanded", String(open));
    if (!open) return;
    // beside the name where the row has room (the names above and below stay in view), else under it, else above it; always inside the window
    const cell = t.parentElement || r, a = cell.getBoundingClientRect(), text = document.createRange(); text.setStart(cell, 0); text.setEndBefore(t);
    const x = text.getBoundingClientRect().right + 12, w = t.offsetWidth, h = t.offsetHeight, vw = document.documentElement.clientWidth, vh = document.documentElement.clientHeight;
    const beside = x + w <= a.right, y = beside ? a.top + (a.height - h) / 2 : a.bottom + h + 4 <= vh ? a.bottom : a.top - h;
    t.style.left = Math.round(Math.max(4, Math.min(beside ? x : a.left, vw - w - 4))) + "px"; t.style.top = Math.round(Math.max(4, Math.min(y, vh - h - 4))) + "px";
  };
  const hide = () => { clearTimeout(timer); if (on) set(on, false); on = null; };
  const show = (/** @type {HTMLElement} */ r) => { clearTimeout(timer); if (on === r) return; hide(); on = r; set(r, true); };
  const soon = (/** @type {() => void} */ f, /** @type {number} */ ms) => { clearTimeout(timer); timer = window.setTimeout(f, ms); };
  d.addEventListener("pointerover", e => {
    if (e.pointerType !== "mouse") return;
    const r = rowOf(e.target);
    if (!r) { if (on) soon(hide, 200); else clearTimeout(timer); }      // the pointer may cross a gap
    else if (r === on) clearTimeout(timer);
    else soon(() => { if (r.isConnected) show(r); }, 350);
  });
  d.addEventListener("pointerleave", () => soon(hide, 200));
  d.addEventListener("focusin", e => { const r = rowOf(e.target); if (r && /** @type {HTMLElement} */ (e.target).matches(":focus-visible:not(.lib-i)")) show(r); });
  d.addEventListener("focusout", e => { if (on && on.contains(/** @type {Node} */ (e.target)) && !on.contains(/** @type {Node | null} */ (e.relatedTarget))) hide(); });
  d.addEventListener("click", e => {
    const i = e.target instanceof Element && e.target.closest(".lib-i"), r = i && rowOf(i);
    if (r) { if (on === r) hide(); else show(r); }
  });
  d.addEventListener("pointerdown", e => { if (on && !on.contains(/** @type {Node} */ (e.target))) hide(); });
  // Esc puts away the tooltip and leaves the window open
  d.addEventListener("keydown", e => { if (e.key === "Escape" && on) { hide(); e.stopPropagation(); e.preventDefault(); } }, true);
  d.addEventListener("scroll", hide, true);
  addEventListener("resize", hide);      // its place is computed once: after a change of size the row has moved, and a tooltip still waiting would open pinned over the download
  d.addEventListener("close", hide);
}
