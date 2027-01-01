// @ts-strict
// The two points where an integrated area meets its baseline (the ends of the window on the line) as 24 px handles over the chart: drag with mouse, finger
// or pen, or ← → one point (Shift: five). Where the end goes (onto a point of the trace, never past the other end or a neighbouring integration) is the
// engine's (QUALITA.windowEnd, mzlab_core::intwin, the bytes of `mzlab-cli peak window`); this file only asks, moves the end and redraws. Loaded by barre-maniglie.js.
// On SIM/MRM panels the ends are the two anchors of the integration (`it.snap`): each on the trace, at zero or where the user put it (manual: ↑ ↓ or a drag
// off the line); S or the menu (context menu, Shift+F10) sets the mode. picchi.js (snapBase) turns the two modes into the baseline.
/** @typedef {Record<string, any>} Bag */
const EPS = 1e-6;
const lo = (/** @type {Bag} */ it) => (it.a <= it.b ? "a" : "b");
// the time an end is drawn at (the manual window keeps its exact bar times) and the baseline there, in counts of the trace
const shown = (/** @type {Bag} */ s, /** @type {Bag} */ it, /** @type {string} */ e) => (it.zero && typeof INTZERO !== "undefined" ? INTZERO.clamp(s, it[e]) : s.x[nearIdx(s.x, it[e])]);
const endY = (/** @type {Bag} */ s, /** @type {number} */ t) => (typeof INTBASE !== "undefined" ? INTBASE.endAt(s, t) : null) ?? 0;   // the engine's end mean (0 until it answers)
function baseY(/** @type {Bag} */ s, /** @type {Bag} */ it, /** @type {number} */ t) {
  const q = it.snap && (Math.abs(t - shown(s, it, "a")) < EPS ? it.snap.a : Math.abs(t - shown(s, it, "b")) < EPS ? it.snap.b : null);   // an anchor: its own mode, even before the next drawing
  if (q) return q === "zero" ? 0 : q === "man" ? Math.max(0, +((it.my || {})[t === shown(s, it, "a") ? "a" : "b"] || 0)) : endY(s, t);
  if (it.zero || it.bm === "zero") return 0;
  if (it.bm === "line" && it.bl && typeof INTBASE !== "undefined") return INTBASE.lineAt(it, t, s);
  return it.base ? INTBASE.edgeAt(s, it, t) : endY(s, t);
}
// the borders of the other integrations on the trace this end may touch but not cross: [lo, hi] (null: none)
function limits(/** @type {Bag} */ p, /** @type {Bag} */ it, /** @type {string} */ e) {
  const cur = it[e], first = e === lo(it); let l = null, h = null;
  for (const o of p.ints) if (o !== it && o.key === it.key) {
    if (first && iHi(o) <= cur + EPS) l = l == null ? iHi(o) : Math.max(l, iHi(o));
    if (!first && iLo(o) >= cur - EPS) h = h == null ? iLo(o) : Math.min(h, iLo(o));
  }
  return [l, h];
}
const SNAPS = ["curve", "zero", "man"];
const label = (/** @type {Bag} */ it, /** @type {string} */ e, /** @type {number} */ t, /** @type {number} */ y) => it.snap
  ? I18N.t(e === lo(it) ? "int.anchor.a" : "int.anchor.b", { rt: t.toFixed(3), y: I18N.sciE(y), m: I18N.t(`int.snap.${it.snap[e]}`) })
  : I18N.t(e === lo(it) ? "int.end.a" : "int.end.b", { rt: t.toFixed(3) });
// y on the canvas -> counts of the trace (U is linear: s.off + v / s.sc)
const raw = (/** @type {Bag} */ p, /** @type {Bag} */ s, /** @type {number} */ py) => (p._a.yinv(py) - s.off) * s.sc;
// the mode of one anchor; a manual one keeps the level it has now, the stamp makes it the mode a new integration inherits
function setMode(/** @type {Bag} */ p, /** @type {Bag} */ n, /** @type {string} */ q, /** @type {number | null} */ y) {
  const it = n._it, e = n._e, s = n._s;
  if (q === "man") it.my = { ...(it.my || {}), [e]: Math.max(0, y == null ? baseY(s, it, shown(s, it, e)) : y) };   // never below the zero line
  if (it.snap[e] !== q) { it.snap = { ...it.snap, [e]: q }; it.st = E.seq++; }
}
// moved in time, an end the engine set keeps the engine's level but never stands above the trace: past the peak it goes down with the tail (`_lv`: that level, for this gesture)
const hold = (/** @type {Bag} */ n) => { n._lv = autoEnd(n._it, n._e) ? n._it.my[n._e] : null; n._ln = onBase(n._it) ? { base: [...n._it.base], t: n._it[n._e] } : null; };
// the same for the engine's own line of a high-resolution peak (`base`): inside its window the line as it is, outside its level at that end, never above the trace
const onBase = (/** @type {Bag} */ it) => !it.zero && !!it.base && (!it.bm || it.bm === "edges");
async function lineTo(/** @type {Bag} */ n, /** @type {number} */ t) {
  const { base, t: from } = n._ln, first = n._e === lo(n._it), out = first ? t < from : t > from, txt = out ? await QUALITA.peakArea(n._s.x, n._s.y, t, t, 3, []) : null;
  const at = (/** @type {number} */ x) => INTBASE.edgeAt(n._s, { base }, x), y = txt ? Math.min(at(from), JSON.parse(txt).line[1]) : at(t), o = n._it[n._e === "a" ? "b" : "a"];
  return first ? [t, y, o, at(o)] : [o, at(o), t, y];
}
// the first change of a gesture opens the pending edit (integra-confronto.js: prior baseline, before/after, Apply or Esc); without that module an edit is applied at once
const pend = (/** @type {Bag} */ p, /** @type {Bag} */ n) => { const W = /** @type {any} */ (window); return W.INTCMP ? W.INTCMP.begin(p, n._it, n._snap ?? intSnap(p)) : true; };
// a pending edit of this record: its own undo entry comes from Apply; any other record keeps the immediate one
const own = (/** @type {Bag} */ p, /** @type {Bag} */ n) => !!p._cmp && p._cmp.id === n._it.id;
// one move of an end: the engine's point, then the record, the chart and the live text; the last answer wins
async function move(/** @type {Bag} */ p, /** @type {Bag} */ n, /** @type {number | null} */ at, /** @type {number} */ step, dirty = false) {
  const it = n._it, e = n._e, s = n._s, o = e === "a" ? "b" : "a", [l, h] = limits(p, it, e), tok = (n._tok = (n._tok || 0) + 1), ep = p._cmpEpoch || 0;
  const txt = window.QUALITA ? await QUALITA.windowEnd(s.x, it[e], it[o], at, step, l, h) : null;
  if (!txt || tok !== n._tok || ep !== (p._cmpEpoch || 0)) return;   // a later move, or Esc / Apply meanwhile, drops this answer
  const t = JSON.parse(txt).t; if (t === it[e]) { if (dirty) draw(p); return; }
  const line = n._ln ? await lineTo(n, t) : null; if (tok !== n._tok || ep !== (p._cmpEpoch || 0)) return;
  if (!pend(p, n)) return; if (line) it.base = line; if (n._lv != null) setMode(p, n, s.y[nearIdx(s.x, t)] < n._lv ? "curve" : "man", n._lv); it[e] = t; p._iepSay = { it, e }; draw(p);
}
function button(/** @type {Bag} */ p) {
  const n = /** @type {HTMLButtonElement & Bag} */ (document.createElement("button")); n.type = "button"; n.className = "iep"; n.setAttribute("role", "slider"); p.el.appendChild(n);
  const at = (/** @type {PointerEvent} */ ev) => xOf(p, ev.clientX - p.cv.getBoundingClientRect().left);
  const done = () => { if (!own(p, n) && intSnap(p) !== n._snap) pushIh(p, n._snap); uiSave(); };
  // an anchor: a manual one follows the pointer up and down; one on the trace or at zero dragged 16 px off its line becomes manual
  const lift = (/** @type {PointerEvent} */ ev) => {
    const it = n._it; if (!it.snap) return false;
    const py = ev.clientY - p.cv.getBoundingClientRect().top, y = raw(p, n._s, py);
    if ((it.snap[n._e] !== "man" || n._lv != null) && Math.abs(py - (parseFloat(n.style.top) - p.cv.offsetTop)) < 16) return false;
    if (!pend(p, n)) return false; n._lv = null; setMode(p, n, "man", y); return true;
  };
  n.addEventListener("pointerdown", ev => {
    if (ev.button > 0) return; ev.preventDefault(); ev.stopPropagation(); try { n.setPointerCapture(ev.pointerId); } catch (_) { /* events still arrive */ }
    setActive(p); n._snap = intSnap(p); hold(n); n.classList.add("on"); n.focus({ preventScroll: true }); if (p.isel !== n._it.id) { p.isel = n._it.id; draw(p); }
  });
  n.addEventListener("pointermove", ev => { if (n.classList.contains("on")) move(p, n, at(ev), 0, lift(ev)); });
  const end = async (/** @type {PointerEvent} */ ev) => { if (!n.classList.contains("on")) return; n.classList.remove("on"); if (ev.type === "pointerup") await move(p, n, at(ev), 0, lift(ev)); done(); };
  n.addEventListener("pointerup", end); n.addEventListener("pointercancel", end);
  n.addEventListener("contextmenu", ev => { if (!n._it.snap) return; ev.preventDefault(); menu(p, n); });
  n.addEventListener("keydown", async ev => {
    const it = n._it, W = /** @type {any} */ (window);
    if (p._cmp && (ev.key === "Enter" || ev.key === "Escape") && !ev.ctrlKey && !ev.metaKey && !ev.altKey) { ev.preventDefault(); ev.stopPropagation(); if (ev.key === "Enter") W.INTCMP.apply(p); else W.INTCMP.cancel(p); return; }
    if (it.snap && (ev.key === "ContextMenu" || (ev.key === "F10" && ev.shiftKey))) { ev.preventDefault(); ev.stopPropagation(); menu(p, n); return; }
    if (it.snap && (ev.key === "s" || ev.key === "S") && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
      if (p._cmp) { ev.preventDefault(); ev.stopPropagation(); p.el.querySelector(".icmp-ok")?.focus(); return; }   // a mode change waits for Apply or Cancel of the open edit
      ev.preventDefault(); ev.stopPropagation(); setActive(p); n._snap = intSnap(p);
      setMode(p, n, SNAPS[(SNAPS.indexOf(it.snap[n._e]) + 1) % 3], null); draw(p); done(); return;
    }
    const v = it.snap && (ev.key === "ArrowUp" ? 1 : ev.key === "ArrowDown" ? -1 : 0);
    const d = v ? 0 : ev.key === "ArrowLeft" || ev.key === "ArrowDown" ? -1 : ev.key === "ArrowRight" || ev.key === "ArrowUp" ? 1 : 0;
    if ((!d && !v) || ev.ctrlKey || ev.metaKey || ev.altKey) return;
    ev.preventDefault(); ev.stopPropagation(); setActive(p); n._snap = intSnap(p);
    if (v) { if (!pend(p, n)) return; const s = n._s, y = baseY(s, it, shown(s, it, n._e)) + v * (ev.shiftKey ? 0.05 : 0.01) * (p._a.ymax - p._a.ymin) * s.sc; setMode(p, n, "man", y); draw(p); }   // ↑ ↓: the level of a manual anchor, 1 % of the axis (Shift 5 %)
    else { hold(n); await move(p, n, null, d * (ev.shiftKey ? 5 : 1)); }
    done();
  });
  return n;
}
// the small menu of an anchor: the three modes as radio items; arrows, Enter, Esc; a click outside closes it
function menu(/** @type {Bag} */ p, /** @type {Bag} */ n) {
  document.querySelectorAll(".iep-menu").forEach(m => m.remove());
  const m = document.createElement("div"), it = n._it; m.className = "iep-menu"; m.setAttribute("role", "menu"); m.setAttribute("aria-label", I18N.t("int.snap.menu"));
  const close = () => { m.remove(); document.removeEventListener("pointerdown", out, true); n.focus(); };
  const out = (/** @type {Event} */ ev) => { if (!m.contains(/** @type {Node} */ (ev.target))) close(); };
  for (const q of SNAPS) {
    const b = document.createElement("button"); b.type = "button"; b.setAttribute("role", "menuitemradio"); b.dataset.m = q; b.textContent = I18N.t(`int.snap.${q}`);
    b.setAttribute("aria-checked", String(it.snap[n._e] === q)); b.tabIndex = -1;
    b.addEventListener("click", () => { if (p._cmp) { close(); p.el.querySelector(".icmp-ok")?.focus(); return; } n._snap = intSnap(p); setMode(p, n, q, null); draw(p); if (intSnap(p) !== n._snap) pushIh(p, n._snap); uiSave(); close(); });
    m.appendChild(b);
  }
  m.addEventListener("keydown", ev => {
    const k = /** @type {HTMLElement[]} */ ([...m.children]), i = k.indexOf(/** @type {HTMLElement} */ (document.activeElement));
    if (ev.key === "Escape" || ev.key === "Tab") { ev.preventDefault(); ev.stopPropagation(); close(); }
    else if (ev.key === "ArrowDown" || ev.key === "ArrowUp") { ev.preventDefault(); ev.stopPropagation(); k[(i + (ev.key === "ArrowDown" ? 1 : 2)) % 3].focus(); }
  });
  // The panel clips its contents at the baseline. Let the shared placer flip above the handle.
  document.body.appendChild(m);
  const r = n.getBoundingClientRect();
  PLACE.at(m, r.left, r.bottom + 2, r.top - 2);
  document.addEventListener("pointerdown", out, true); window.CLOSABLE?.add(m, close, n, { x: false });
  /** @type {HTMLElement} */ (m.querySelector("[aria-checked=true]") || m.firstChild).focus();
}
// the live text of the panel: the end that moved and the area it gives, once the area is known
function say(/** @type {Bag} */ p) {
  const w = p._iepSay, s = w && p._a && p._a.sr && p._a.sr.find((/** @type {Bag} */ q) => q.key === w.it.key); if (!w || !s || !Number.isFinite(w.it.area)) return;
  const own = typeof INTBASE !== "undefined" && INTBASE.own(s, w.it) ? INTBASE.area(p, s, w.it) : null; if (own && own.wait) return;          // the engine's area of the new window is not there yet
  let r = p.el.querySelector(".iep-live");
  if (!r) { r = document.createElement("div"); r.className = "iep-live sr-only"; r.setAttribute("role", "status"); r.setAttribute("aria-live", "polite"); p.el.appendChild(r); }
  const v = I18N.t(w.e === lo(w.it) ? "int.end.liveA" : "int.end.liveB", { rt: w.it[w.e].toFixed(3), area: I18N.sciE(own ? own.area : w.it.area) });
  if (r.textContent !== v) r.textContent = v;
  p._iepSay = null;
}
function sync(/** @type {Bag} */ p) {
  const a = p._a, old = /** @type {Bag[]} */ (p._ep || []); p._ep = [];
  const list = a && a.sr && !a.cas && a.X && a.Y && a.U && !p._exp && p.type !== "spec" && p.type !== "map" ? p.ints : [];
  const pts = (p._bp || []).filter((/** @type {HTMLElement} */ b) => !b.hidden).map((/** @type {HTMLElement} */ b) => [parseFloat(b.style.left), parseFloat(b.style.top)]);
  const left = p.cv.offsetLeft, top = p.cv.offsetTop;               // read once, before the writes: one layout for all the handles
  // the two ends of a window narrower than a handle move apart just enough not to overlap (each stays over its point); where handles meet (the same window
  // on two traces, two windows that touch) the first stands for both; the one in hand stays. pts: the centres shown (a point of a custom line too)
  for (const it of list) {
    const s = a.sr.find((/** @type {Bag} */ q) => q.key === it.key); if (!s) continue;
    const at = (/** @type {string} */ e) => { const t = shown(s, it, e); return [t, a.X(t), a.Y(a.U(s, baseY(s, it, t)))]; };
    const L = at(lo(it)), H = at(lo(it) === "a" ? "b" : "a"), d = Math.abs(L[2] - H[2]) < 24 ? Math.max(0, (24 - (H[1] - L[1])) / 2) : 0;
    for (const e of ["a", "b"]) {
      const b = old.shift() || button(p), first = e === lo(it), [t, px, py] = first ? L : H; b._it = it; b._e = e; b._s = s; b.dataset.e = first ? "0" : "1"; p._ep.push(b);
      const x = left + px + (first ? -d : d), y = top + py;
      const out = px < M.l - 2 || px > a.W - M.r + 2 || py < M.t - 2 || py > a.H - M.b + 2;
      // 23.9, not 24: the spread above puts the two ends of a narrow window exactly 24 px apart, and float noise must not hide the second one
      const held = b.classList.contains("on") || document.activeElement === b;
      b.hidden = out || (!held && pts.some(q => Math.abs(q[0] - x) < 23.9 && Math.abs(q[1] - y) < 23.9));
      if (!b.hidden) pts.push([x, y]);
      b.style.left = x + "px"; b.style.top = y + "px";
      const v = label(it, e, t, baseY(s, it, t)); b.setAttribute("aria-label", v); b.title = v;
      b.classList.toggle("sel", it.id === p.isel); b.classList.toggle("anc", !!it.snap); if (it.snap) b.dataset.m = it.snap[e]; else delete b.dataset.m;
      b.setAttribute("aria-valuenow", t.toFixed(3)); b.setAttribute("aria-valuetext", it.snap ? v : I18N.t("cursor.handle.value", { rt: t.toFixed(3) }));
      if (a.full) { b.setAttribute("aria-valuemin", a.full[0].toFixed(3)); b.setAttribute("aria-valuemax", a.full[1].toFixed(3)); }
    }
  }
  old.forEach(n => n.remove()); say(p); /** @type {any} */ (window).INTCMP?.sync(p);
  const W = /** @type {any} */ (window);                          // the drop lines and the proposal of «Split at valleys» (integra-valli.js)
  if (W.INTVALLI) W.INTVALLI.sync(p); else if (p._split || p.ints.some((/** @type {Bag} */ i) => i.splits)) loadScript("m:integra-valli.js").then(() => draw(p));
}
{                                                                  // the look of the handles: a ring on the baseline (colours from the CSS variables)
  const st = document.createElement("style");
  st.textContent = ".iep{position:absolute;z-index:3;width:24px;height:24px;margin:-12px 0 0 -12px;padding:0;border:0;border-radius:50%;background:transparent;touch-action:none;cursor:ew-resize;transition:background-color .12s}" +
    ".iep::after{content:\"\";position:absolute;left:7px;top:7px;width:10px;height:10px;box-sizing:border-box;border-radius:50%;border:2px solid var(--ink);background:var(--panel)}" +
    ".iep:focus-visible{outline:2px solid var(--accent);outline-offset:1px}.iep.on{background:color-mix(in srgb,var(--accent) 25%,transparent)}" +
    ".iep.anc{cursor:grab}.iep[data-m=man]::after{border-style:dashed}.iep.sel::after{left:5px;top:5px;width:14px;height:14px;border-width:3px}" +
    ".iep-menu{position:fixed;z-index:10005;box-sizing:border-box;width:max-content;max-width:calc(100vw - 12px);display:flex;flex-direction:column;padding:3px;background:var(--panel);border:1px solid var(--line);border-radius:6px}" +
    ".iep-menu button{flex:none;min-height:var(--menu-row,28px);text-align:left;border:0;border-radius:4px;background:transparent;color:var(--ink);padding:3px 10px;overflow-wrap:anywhere}.iep-menu button:hover{background:var(--soft)}@media(pointer:coarse){.iep-menu{--menu-row:44px}}.iep-menu button[aria-checked=true]{font-weight:bold}" +
    ".iep-menu button[aria-checked=true]::before{content:\"✓ \"}.iep-menu button:focus-visible{outline:2px solid var(--accent)}" +
    "@media (prefers-reduced-motion:reduce){.iep{transition:none}}@media (forced-colors:active){.iep::after{border-color:CanvasText;background:Canvas}.iep:focus-visible{outline-color:Highlight}.iep.on{background:Highlight}}";
  document.head.appendChild(st);
}
// «Split at valleys» of a window drawn on a SIM/MRM trace (key V): registered here, loaded with the first integration of a panel; drop lines proposed
// by the engine, moved and confirmed in integra-valli.js
const splittable = (/** @type {Bag} */ c) => { const l = AREACOPY.target(c.p, c.x, c.px, c.py), it = l && l.int; return it && !it.fol && /^m\|/.test(it.key || "") && it.bm ? it : null; };
AZIONI.register({ id: "int.split", group: "tools", order: 0, views: ["mrm"], shortcut: { key: "v", where: "chart", label: "int.split.menu" },
  visible: (/** @type {Bag} */ c) => !!splittable(c), name: () => I18N.t("int.split.menu"), tip: () => I18N.t("int.split.tip"),
  run: (/** @type {Bag} */ c) => { const it = splittable(c); if (it) loadScript("m:integra-valli.js").then(() => /** @type {any} */ (window).INTVALLI.start(c.p, it)); } });
AZIONI.register({ id: "int.split.hand", group: "tools", order: 1, views: ["mrm"], shortcut: { key: "m", where: "chart", label: "int.split.hand.menu" },
  visible: (/** @type {Bag} */ c) => !!splittable(c), name: () => I18N.t("int.split.hand.menu"), tip: () => I18N.t("int.split.hand.tip"),
  run: (/** @type {Bag} */ c) => { const it = splittable(c); if (it) loadScript("m:integra-valli.js").then(() => /** @type {any} */ (window).INTVALLI.startManual(c.p, it)); } });
loadScript("m:integra-confronto.js");                                // compare bar and «Restore auto»
window.INTEND = { sync, baseY, shown };
