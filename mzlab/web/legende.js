// @ts-strict
// Legend of a graph: never on top of the data. Of the four corners of the plot area it takes the one with the least ink under it
// (peaks, lines, labels are read from the canvas); if none is free the intensity axis gets headroom (p._legPad) and the graph is drawn again once.
const LEGENDE_INK = 3;                                  // dots of ink tolerated under the legend box
// the box is copied here: the graph canvas itself is never read back
/** @type {CanvasRenderingContext2D | null} */ let legScratch = null;
/** Dots of ink (not transparent) of the canvas in the box x, y, w, h (CSS pixels of the canvas). */
function legInk(/** @type {any} */ p, x, y, w, h) {
  const cv = p.cv, s = cv.width / (cv.offsetWidth || 1), bw = Math.max(1, Math.round(w * s)), bh = Math.max(1, Math.round(h * s));
  try {
    if (!legScratch) legScratch = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
    const g = legScratch; if (!g) return 0;
    g.canvas.width = bw; g.canvas.height = bh;
    g.drawImage(cv, Math.max(0, Math.round(x * s)), Math.max(0, Math.round(y * s)), bw, bh, 0, 0, bw, bh);
    const d = g.getImageData(0, 0, bw, bh).data;
    let n = 0; for (let i = 3; i < d.length; i += 4) if (d[i] > 40) n++;
    return n / (s * s);
  } catch (e) { return 0; }
}
/** Places the legend element `el` of panel `p` (corner order: top right, top left, bottom right, bottom left); returns true when it had to ask for headroom. */
function legPlace(/** @type {any} */ p, /** @type {HTMLElement} */ el) {
  const cv = p.cv, W = cv.offsetWidth, H = cv.offsetHeight, w = el.offsetWidth, h = el.offsetHeight, m = 6;
  const set = (/** @type {boolean} */ right, /** @type {boolean} */ top) => {
    if (right) { el.style.right = p.el.clientWidth - cv.offsetLeft - W + M.r + m + "px"; el.style.left = "auto"; }
    else { el.style.left = cv.offsetLeft + M.l + m + "px"; el.style.right = "auto"; }
    el.style.top = cv.offsetTop + (top ? M.t + 5 : H - M.b - h - 5) + "px";
  };
  set(true, true);
  if (!p._a || !w || !h || p.type === "map") return false;
  const key = JSON.stringify([p.zoom, p.zoomY, W, H, w, h, p.type, p._a.x0, p._a.x1]);
  if (p._legKey !== key) { p._legKey = key; p._legPad = 0; }
  const xr = W - M.r - m - w, xl = M.l + m, yt = M.t + 5, yb = H - M.b - h - 5;
  /** @type {[boolean, boolean, number][]} */
  const cand = [[true, true, legInk(p, xr, yt, w, h)], [false, true, legInk(p, xl, yt, w, h)], [true, false, legInk(p, xr, yb, w, h)], [false, false, legInk(p, xl, yb, w, h)]];
  let best = cand[0];
  for (const c of cand) if (c[2] < best[2]) best = c;
  set(best[0], best[1]);
  if (ESP.mrm(p)) scheduleLegendPlacement();
  if (best[2] <= LEGENDE_INK || p._legPad) return false;
  // no free corner: room above the data, once per view
  p._legPad = Math.min(0.4, (h + 12) / Math.max(60, H - M.t - M.b));
  return true;
}
// A manual integration keeps the panel header and toolbars pinned while the plot scrolls.
function legClearBars(/** @type {any} */ p) {
  const el = p.leg, cv = p.cv;
  if (!el?.offsetHeight || !cv) return;
  const rect = cv.getBoundingClientRect();
  if (rect.bottom <= 0 || rect.top >= innerHeight) return;
  const top = el.offsetTop - cv.offsetTop;
  const hd = p.el.querySelector(".hd"), bar = document.getElementById("pbar");
  // The manual results card can make the header sticky just after the plot is painted.
  const edge = Math.max(hd?.getBoundingClientRect().bottom || 0,
    (bar?.getBoundingClientRect().bottom || 0) + (hd?.offsetHeight || 0));
  const y = Math.ceil(edge - rect.top + 5), h = el.offsetHeight, w = el.offsetWidth;
  const move = y > top && y + h <= cv.offsetHeight - M.b - 5 &&
    legInk(p, el.offsetLeft - cv.offsetLeft, y, w, h) <= LEGENDE_INK;
  el.style.translate = move ? "0 " + (y - top) + "px" : "";
}
function clearStickyBars() {
  for (const p of E.panels) if (ESP.mrm(p)) legClearBars(p);
}
let legScrollPending = false;
function scheduleLegendPlacement() {
  if (legScrollPending || !E.panels.some(ESP.mrm)) return;
  legScrollPending = true;
  FRAME.next(() => {
    legScrollPending = false;
    clearStickyBars();
  });
}
// Scroll already runs before paint. Waiting another frame leaves controls behind the sticky header.
document.addEventListener("scroll", clearStickyBars, { passive: true });
// The results card schedules its own scroll on reveal. Queue after that callback,
// even if a plot redraw already queued placement earlier in the same frame.
const manualResults = document.getElementById("manint");
if (manualResults) new MutationObserver(() => {
  if (!manualResults.hidden) FRAME.next(clearStickyBars);
}).observe(manualResults, { attributes: true, attributeFilter: ["hidden"] });

/** The list `lst` of the chip of legend `L` opens on the side that has room inside the PLOT AREA of the canvas (never over the header, the axis labels or the readout), is as tall and as wide as that room and scrolls. */
function legFit(/** @type {any} */ p, /** @type {HTMLElement} */ L, /** @type {HTMLElement} */ lst) {
  const C = p.cv.getBoundingClientRect(), B = L.getBoundingClientRect(), g = 4;
  const P = { left: C.left + M.l, right: C.right - M.r, top: C.top + M.t, bottom: C.bottom - M.b };
  lst.style.maxWidth = Math.max(100, Math.min(480, P.right - P.left - 2 * g)) + "px";
  // scrollHeight includes off-screen rows. Removing maxHeight here would reset
  // scrollTop on pointer entry, moving a different trace under the pointer.
  const need = Math.min(260, lst.scrollHeight + 2 || 260), below = P.bottom - B.bottom - g, above = B.top - P.top - g, up = below < need && above > below;
  lst.style.top = lst.style.bottom = "";
  if (Math.max(above, below) < 40) {
    // a plot too short for a list under or over the chip (a phone, the header on three rows): the list goes beside the chip, as tall as the plot, and scrolls
    const left = B.left - P.left >= P.right - B.right, room = (left ? B.left - P.left : P.right - B.right) - 2 * g;
    lst.classList.remove("up"); lst.style.maxWidth = Math.max(60, room) + "px"; lst.style.maxHeight = Math.max(24, P.bottom - P.top - 2 * g) + "px";
    lst.style.top = P.top + g - B.top - L.clientTop + "px"; lst.style.bottom = "auto";
    lst.style.right = "auto"; lst.style.left = (left ? -g - lst.offsetWidth : B.width + g) - L.clientLeft + "px";
    return;
  }
  lst.classList.toggle("up", up); lst.style.maxHeight = Math.max(40, Math.min(260, up ? above : below)) + "px";
  const w = lst.offsetWidth, x = Math.min(Math.max(B.right - w, P.left + g), Math.max(P.left + g, P.right - g - w));
  lst.style.right = "auto"; lst.style.left = x - B.left - L.clientLeft + "px";
}
function traceToggleKey(/** @type {KeyboardEvent} */ e) {
  if ((e.key !== "Enter" && e.key !== " ") || e.altKey || e.ctrlKey || e.metaKey) return;
  e.preventDefault();
  e.stopPropagation(); // Space also controls playback in the panel.
  if (!e.repeat) /** @type {HTMLElement} */ (e.currentTarget).click();
}

/** @param {HTMLElement} legend @param {string | undefined} focusedKey */
function legTraceKeys(legend, focusedKey) {
  for (const toggle of legend.querySelectorAll(".tg[data-h]:not([data-lk])")) {
    if (!(toggle instanceof HTMLElement)) continue;
    toggle.setAttribute("role", "button");
    toggle.tabIndex = 0;
    toggle.setAttribute("aria-pressed", String(!toggle.classList.contains("off")));
    toggle.onkeydown = traceToggleKey;
    // The page-wide sticky toolbar margin can exceed a short list's height.
    if (toggle.closest(".lgl")) toggle.style.scrollMarginTop = "3px";
    if (toggle.dataset.h === focusedKey) toggle.focus();
  }
}
// (called by legend in grafici.js) many traces, or a legend taller than the plot (a phone): a chip («7 tracce») instead of a legend over the graph, the list on hover; tap, Enter or Space keeps it open, Escape closes it
function legCollapse(/** @type {any} */ p) {
  const L = p.leg, n = L.querySelectorAll(".tg").length, tall = n > 1 && !!p.cv && L.offsetHeight > p.cv.offsetHeight - M.t - M.b - 10;
  if (n <= 4 && !tall) return;
  L.querySelectorAll(".tg").forEach((/** @type {any} */ t) => { const last = t.lastChild; if (last && last.nodeType === 3) { const nm = document.createElement("span"); nm.className = "nm"; nm.textContent = last.textContent; last.replaceWith(nm); } if (!t.title) t.title = (t.textContent || "").trim(); });      // long names: ellipsis, the full name in the title
  const lst = document.createElement("div"); lst.className = "lgl"; lst.append(...L.children);
  const chip = document.createElement("button"), set = (/** @type {boolean} */ on) => { p._legOpen = on; chip.classList.toggle("on", on); chip.setAttribute("aria-expanded", String(on)); if (on) LEGENDE.fit(p, L, lst); }; L.append(chip, lst); lst.addEventListener("click", () => { p._legOpen = true; }, true);      // opens inside the panel (legFit); hiding a file redraws the legend, the list stays open (Esc or a click outside close it)
  chip.onmouseenter = lst.onmouseenter = chip.onfocus = () => LEGENDE.fit(p, L, lst); chip.type = "button"; chip.className = "lgc"; chip.textContent = I18N.t("leg.traces", { n: L.querySelectorAll(".tg:not([data-hf])").length || n }); set(!!p._legOpen); if (p._legOpen) FRAME.next(() => { if (L.isConnected) LEGENDE.fit(p, L, lst); }); chip.onclick = () => set(!chip.classList.contains("on")); chip.onkeydown = lst.onkeydown = (/** @type {KeyboardEvent} */ e) => { if (e.key === "Escape" && chip.classList.contains("on")) { e.stopPropagation(); set(false); chip.focus(); } };
}
const LEGENDE = { place: legPlace, fit: legFit };
// saved kind "pda": its TWC or XWC on screen
const kindUp = (/** @type {Bag} */ p) => p.kind === "pda" ? p.mz0 != null ? "XWC" : "TWC" : String(p.kind).startsWith("an:") ? p.kind.slice(3) : (p.kind || "").toUpperCase();

// an open list of traces closes on a click outside it or on Esc (wherever the focus is: hiding a file redraws the list under the pointer)
const legShut = (/** @type {any} */ q) => { q._legOpen = false; const c = q.leg && q.leg.querySelector(".lgc"); if (c) { c.classList.remove("on"); c.setAttribute("aria-expanded", "false"); } };
document.addEventListener("pointerdown", e => { for (const q of E.panels) if (q._legOpen && q.leg && !q.leg.contains(/** @type {Node} */ (e.target))) legShut(q); }, true);
ESC.registra({ id: "legenda", prio: 24, aperto: () => E.panels.some((/** @type {any} */ q) => q._legOpen && q.el && q.el.isConnected), chiudi: () => {
  for (const q of E.panels) {
    if (!q._legOpen) continue;
    // The shared Escape handler runs before the list receives the key.
    const inside = q.leg?.querySelector(".lgl")?.contains(document.activeElement);
    legShut(q);
    if (inside) q.leg.querySelector(".lgc")?.focus();
  }
} });
