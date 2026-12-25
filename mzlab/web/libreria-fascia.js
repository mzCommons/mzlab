// @ts-check
// Stable readout under the mirror: hover shows a peak, a click or Enter pins it, arrows step, Escape clears.
// It only reads the geometry LIB.mirror leaves in `cv._mg`; it never changes a search, a score or an identification.
const t = (/** @type {string} */ k, /** @type {any} */ a) => I18N.t(k, a);

const sub = (/** @type {string} */ f) => f.replace(/\d+/g, n => [...n].map(c => "₀₁₂₃₄₅₆₇₈₉"[+c]).join(""));
/** Up to three formulas for a precursor-minus-fragment difference (within 3 mDa, the simplest first), each with its error in mDa; null when the engine finds none. Candidates, never an identity. */
const candCache = /** @type {Map<number, Promise<string | null>>} */ (new Map());
export const lossCands = (/** @type {number} */ d) => {
  const k = Math.round(d * 1e4);
  if (!candCache.has(k)) candCache.set(k, (async () => {
    try {
      const j = await J(`api/composition?mz=${d - 0.000548579909}&ion=${encodeURIComponent("M+.")}&tol=3&unit=mda&max=30&elements=${encodeURIComponent("C:0-12,H:0-24,N:0-4,O:0-6,S:0-2")}`);
      const atoms = (/** @type {string} */ f) => [...f.matchAll(/([A-Z][a-z]?)(\d*)/g)].reduce((n, m) => n + (+m[2] || 1), 0);
      const top = j.results.slice().sort((/** @type {any} */ a, /** @type {any} */ b) => atoms(a.formula) - atoms(b.formula)).slice(0, 3);
      return top.length ? top.map((/** @type {any} */ r) => `${sub(r.formula)} (${r.delta_mda >= 0 ? "+" : "−"}${Math.abs(r.delta_mda).toFixed(1)} mDa)`).join(", ") : null;
    } catch (_) { return null; }
  })());
  return /** @type {Promise<string | null>} */ (candCache.get(k));
};

/** Text of the readout for peak `i` of the upper (experimental) or lower (library) half. Pure, for tests. */
export function stripText(/** @type {boolean} */ up, /** @type {number} */ mz, /** @type {number} */ it, /** @type {number | null} */ prec, /** @type {string | null} */ pair) {
  const head = t(up ? "lw.hover.exp" : "lw.hover.lib", { mz: mz.toFixed(4), it: Math.round(it * 100) });
  // precursor minus fragment: a plain difference of two m/z values, not an assigned neutral loss
  const loss = prec != null && prec - mz > 0.5 ? t("lw.strip.pf", { d: (prec - mz).toFixed(4) }) : null;
  return [head, loss, pair].filter(Boolean).join(" · ");
}

/** Short label beside the pinned peak: the peak on one line, the precursor difference and its first formula on the second. Pure, for tests. */
export function tagText(/** @type {boolean} */ up, /** @type {number} */ mz, /** @type {number} */ it, /** @type {number | null} */ prec, /** @type {string | null} */ formula) {
  const head = t(up ? "lw.hover.exp" : "lw.hover.lib", { mz: mz.toFixed(4), it: Math.round(it * 100) });
  const d = prec != null ? prec - mz : 0;
  if (!(d > 0.5)) return head;
  return head + "\n" + (formula ? t("lw.tag.lossf", { d: d.toFixed(4), f: formula }) : t("lw.tag.loss", { d: d.toFixed(4) }));
}

/** Wires the strip `box`, the pin marker `pin` and the label `tag` beside the pinned peak to the mirror `cv`; `pairOf(up, i)` returns the existing pair text or null. */
export function wireStrip(/** @type {HTMLCanvasElement} */ cv, /** @type {HTMLElement} */ box, /** @type {HTMLElement} */ pin,
    /** @type {(up: boolean, i: number) => string | null} */ pairOf, /** @type {((d: number) => Promise<string | null>) | undefined} */ lossOf,
    /** @type {HTMLElement | undefined} */ tag) {
  /** @type {{ up: boolean, i: number } | null} */ let pinned = null;
  const geo = () => /** @type {any} */ (cv)._mg;
  /** The label sits beside the peak it describes, inside the plot: above it in the upper half, below it in the lower one. */
  const place = (/** @type {any} */ g, /** @type {any} */ s, /** @type {number} */ i, /** @type {boolean} */ up) => {
    if (!tag) return;
    const b = cv.getBoundingClientRect(), k = b.width / (g.W || b.width), x = g.X(s.mz[i]) * k, y = (g.mid - (up ? 1 : -1) * s.it[i] * g.half) * k;
    tag.hidden = false;
    tag.style.left = Math.max(2, Math.min(x + 8, b.width - tag.offsetWidth - 4)) + "px";
    // beside the top of the bar, on the side away from its m/z label, so it covers neither
    tag.style.top = Math.max(2, Math.min(up ? y + 4 : y - tag.offsetHeight - 4, b.height - tag.offsetHeight - 4)) + "px";
  };
  const show = (/** @type {{ up: boolean, i: number } | null} */ p, /** @type {boolean} */ fixed) => {
    const g = geo();
    if (tag) tag.hidden = true;
    if (!p || !g) { box.textContent = ""; box.dataset.k = ""; pin.hidden = true; return; }   // no key: the formulas still on their way for the old peak are dropped
    // how to use the plot is in its aria-label and its tooltip, not on screen
    const s = p.up ? g.q : g.r, prec = (p.up ? g.q.prec : g.r.prec) ?? null;
    const full = (fixed ? t("lw.strip.pinned") + " · " : "") + stripText(p.up, s.mz[p.i], s.it[p.i], prec, pairOf(p.up, p.i));
    const vis = s.mz[p.i] >= g.lo && s.mz[p.i] <= g.hi;   // zoomed in, the pinned peak can fall outside the view
    const onTag = !!tag && fixed && vis;   // pinned: the peak is read beside it, the line below keeps only what the label leaves out
    box.textContent = onTag ? "" : full;
    const d = prec != null ? prec - s.mz[p.i] : 0, tok = box.dataset.k = String(p.up) + p.i + fixed;
    if (onTag) { tag.textContent = tagText(p.up, s.mz[p.i], s.it[p.i], prec, null); place(g, s, p.i, p.up); }
    if (lossOf && d > 0.5) lossOf(d).then(x => {
      if (box.dataset.k !== tok) return;
      const more = x ? t("lw.strip.cands", { list: x }) : t("lw.strip.nocands");
      box.textContent = onTag ? more : full + " · " + more;
      // the label keeps only the first formula: the rest is in the line under the plot
      if (onTag) { tag.textContent = tagText(p.up, s.mz[p.i], s.it[p.i], prec, x ? String(x).split(", ")[0] : null); place(g, s, p.i, p.up); }
    });
    pin.hidden = !fixed || !vis;
    if (fixed && vis) { pin.style.left = Math.round(g.X(s.mz[p.i]) * (cv.getBoundingClientRect().width / (g.W || 1))) + "px"; pin.style.height = cv.offsetHeight + "px"; }
  };
  const nearest = (/** @type {PointerEvent} */ e) => {
    const g = geo(); if (!g) return null;
    const b = cv.getBoundingClientRect(), x = e.clientX - b.left, up = e.clientY - b.top < g.mid, s = up ? g.q : g.r;
    let best = -1, bd = 9;
    s.mz.forEach((/** @type {number} */ m, /** @type {number} */ i) => { const d = Math.abs(g.X(m) - x); if (d < bd) { bd = d; best = i; } });
    return best < 0 ? null : { up, i: best };
  };
  cv.tabIndex = 0;
  cv.addEventListener("pointermove", e => { if (!pinned) show(nearest(e), false); });
  cv.addEventListener("pointerleave", () => { if (!pinned) show(null, false); });
  // a tap has no hover: it pins the nearest peak; a second tap on empty space keeps the pin
  cv.addEventListener("click", e => { const p = nearest(/** @type {PointerEvent} */ (e)); if (p) { pinned = p; show(p, true); } });
  cv.addEventListener("keydown", e => {
    const g = geo(); if (!g) return;
    if (e.key === "Escape" && pinned) { pinned = null; show(null, false); e.stopPropagation(); e.preventDefault(); return; }
    const order = (/** @type {boolean} */ up) => Array.from((up ? g.q : g.r).mz.keys()).sort((a, b) => (up ? g.q : g.r).mz[a] - (up ? g.q : g.r).mz[b]);
    const cur = pinned ?? { up: true, i: -1 };
    if (e.shiftKey && (e.key === "ArrowLeft" || e.key === "ArrowRight")) return;   // Shift with the arrows pans the zoom (libreria-zoom.js)
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      const o = order(cur.up); if (!o.length) return;
      const at = o.indexOf(cur.i), k = e.key === "ArrowRight" ? at + 1 : at < 0 ? o.length - 1 : at - 1;
      pinned = { up: cur.up, i: o[Math.max(0, Math.min(o.length - 1, k))] };
    } else if (e.key === "ArrowUp" || e.key === "ArrowDown") {
      const up = e.key === "ArrowUp", s = up ? g.q : g.r;
      if (!pinned || up === cur.up || !s.mz.length) return;
      const m = (cur.up ? g.q : g.r).mz[cur.i];
      pinned = { up, i: Array.from(s.mz.keys()).reduce((a, b) => Math.abs(s.mz[b] - m) < Math.abs(s.mz[a] - m) ? b : a) };
    } else if (e.key === "Enter" || e.key === " ") {
      if (!pinned) return;
    } else return;
    e.preventDefault(); show(pinned, true);
  });
  show(null, false);
  return { refresh: () => { if (pinned) show(pinned, true); } };   // after a zoom the pin and its label are placed again
}
