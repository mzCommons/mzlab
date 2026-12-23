// @ts-nocheck
// Compare bar of an edited integration. An end or an anchor moved with a handle stays pending: the prior baseline is drawn dashed, the bar shows the signed
// area before and after with its unit. Apply or Enter makes it one undoable edit and keeps the automatic record in peakHistory (integra-originale.js);
// Esc or Cancel puts the window back. «Restore auto» (action int.restore) puts the automatic record back, never deleting the peak first.
const MEAS = ["area", "height", "rt"];                       // the numbers drawn from the window: kept apart from KEYS, which Restore compares with the automatic result
const KEYS = ["a", "b", "base", "bl", "bm", "snap", "my", "zero", "lvl", "st", "splits"];
const G = window;
const T = (k, v = {}) => I18N.t(k, v);
const unit = p => (p.kind === "pda" ? "mAU·s" : "counts x s");
const src = it => E.files[it.k]?.sha256 || "";
const live = (p, it) => {
  const s = p._a && p._a.sr && p._a.sr.find(q => q.key === it.key); if (!s) return null;
  const r = typeof INTBASE !== "undefined" && INTBASE.own(s, it) ? INTBASE.area(p, s, it) : it;   // other windows (zero line) carry their own area
  return !r.wait && Number.isFinite(r.area) ? r.area : null;
};
const sci = v => (Number.isFinite(v) ? I18N.sciE(v) : "–");
const signed = v => (v > 0 ? "+" : "") + sci(v);

/** Start a pending edit of `it` before its first change; a second call for the same record keeps the first prior. */
export function begin(p, it, snap) {
  if (p._cmp) {                                                // one open edit per panel: settle it (Apply or Cancel) before another record is edited
    if (p._cmp.id === it.id) return !p._cmp.busy;
    p.el.querySelector(".icmp-ok")?.focus(); return false;
  }
  const prior = {}; for (const k of KEYS) if (it[k] !== undefined) prior[k] = JSON.parse(JSON.stringify(it[k]));
  const s = p._a && p._a.sr && p._a.sr.find(q => q.key === it.key), q = { ...it };
  const line = s && typeof INTBASE !== "undefined" ? s.x.map((x, j) => [x, j]).filter(([x]) => x >= Math.min(it.a, it.b) && x <= Math.max(it.a, it.b)).map(([x]) => [x, INTBASE.lineAt(q, x, s)]) : [];   // the engine's baseline as drawn now: a copy would lose its cache
  const meas = {}; for (const k of MEAS) if (it[k] !== undefined) meas[k] = it[k];
  p._cmp = { id: it.id, ref: it, prior, meas, snap, line, area: Number.isFinite(it.area) ? it.area : null, hist: it.peakHistory };
  return true;
}

const find = p => p._cmp && p.ints.find(i => i === p._cmp.ref);   // Undo or Restore replacing the record ends the comparison
/** The bar goes; a focus inside it goes to the chart, not to the page. */
function drop(p, bar) { const had = bar?.contains(document.activeElement); bar?.remove(); if (had) p.cv.focus({ preventScroll: true }); }
function close(p) { p._cmpEpoch = (p._cmpEpoch || 0) + 1; p._cmp = null; drop(p, p.el.querySelector(".icmp")); draw(p); }

/** The integrations as they stand without the open edit: its record shows the prior window and baseline. Used by undo snapshots, so a draft never enters one before Apply. */
export function committed(p) {
  const c = p._cmp; if (!c) return p.ints;
  return p.ints.map(i => { if (i !== c.ref) return i; const o = { ...i }; for (const k of KEYS) delete o[k]; return Object.assign(o, c.prior, c.meas); });
}

/** Esc / Cancel: the window and baseline as they were; no undo entry. */
export function cancel(p) {
  const it = find(p); if (!it) return close(p);
  if (intClash(p, it.key, p._cmp.prior.a, p._cmp.prior.b, it)) { nearMsg(T("int.clash")); return; }   // a neighbour took the freed interval
  for (const k of KEYS) delete it[k];
  Object.assign(it, p._cmp.prior, p._cmp.meas); close(p);                    // the prior `st` stays: a cancelled edit leaves the peak as it was
  uiSave();
}

/** Apply / Enter: one undoable edit; the record leaves the automatic state and keeps its original. */
export async function apply(p) {
  const c = p._cmp, it = find(p); if (!c || !it) return close(p);
  if (c.busy || live(p, it) == null) return;                    // the engine's area is not there yet, or Apply is running
  c.busy = true;
  try { await loadScript("m:integra-originale.js"); } catch (_) { c.busy = false; nearMsg(T("int.cmp.fail")); return; }   // stays pending: Apply can be tried again
  if (p._cmp !== c || find(p) !== it) return;                   // cancelled or replaced while the module loaded
  const area = live(p, it); if (area == null) { c.busy = false; return; }   // the series was hidden or is being measured again: still pending
  const draft = { ...it, area };
  pushIh(p, intSnap(p));                                        // the panel as committed now (the draft excluded): Undo keeps what was added meanwhile
  try {
    const rec = G.INTORIGINAL.commitEdit(c.hist ? { ...it, peakHistory: c.hist } : { ...it, ...c.prior }, draft, src(it), { gesture: "handle" });
    it.peakHistory = rec.peakHistory; for (const k of ["auto", "click", "gate", "sn"]) delete it[k];
  } catch (_) { /* a record without a portable history is still edited, just not tracked */ }
  close(p); uiSave();
  G.MANINT?.sync();
}

/** Dashed prior baseline of the record being compared. */
function paint(p, g, X, Y, U, s, it) {
  const c = p._cmp; if (!c || c.id !== it.id || typeof INTBASE === "undefined") return;
  if (!c.line.length) return;
  g.save(); g.strokeStyle = ecss("--ink"); g.globalAlpha = 0.8; g.lineWidth = 1.5; g.beginPath();
  c.line.forEach(([x, y], j) => (j ? g.lineTo(X(x), Y(U(s, y))) : g.moveTo(X(x), Y(U(s, y))))); g.stroke(); g.restore();
}

/** Keep the bar in step with every drawing (called from integra-estremi.js sync). */
export function sync(p) {
  const c = p._cmp, it = find(p); let bar = p.el.querySelector(".icmp");
  if (!c || !it) { drop(p, bar); if (c) { p._cmp = null; p._cmpEpoch = (p._cmpEpoch || 0) + 1; } return; }   // Undo ended it: late moves are dropped
  if (!bar) {
    bar = document.createElement("div"); bar.className = "icmp"; bar.setAttribute("role", "group"); bar.setAttribute("aria-label", T("int.cmp.name"));
    bar.innerHTML = '<span class="icmp-t" role="status" aria-live="polite"></span><button type="button" class="icmp-ok"></button><button type="button" class="icmp-no"></button>';
    bar.querySelector(".icmp-ok").addEventListener("click", () => apply(p)); bar.querySelector(".icmp-no").addEventListener("click", () => cancel(p));
    bar.addEventListener("keydown", ev => {
      if (ev.key === "Escape") { ev.preventDefault(); ev.stopPropagation(); cancel(p); }
      else if (ev.key === "Enter" && ev.target.tagName !== "BUTTON") { ev.preventDefault(); ev.stopPropagation(); apply(p); }
    });
    p.el.appendChild(bar);
  }
  const now = live(p, it), u = unit(p), ok = bar.querySelector(".icmp-ok");
  const txt = now == null ? T("int.cmp.wait") : T("int.cmp.text", { before: sci(c.area), after: sci(now), d: c.area == null ? "–" : signed(now - c.area), u });
  const t = bar.querySelector(".icmp-t"); if (t.textContent !== txt) t.textContent = txt;
  ok.textContent = T("int.cmp.apply"); ok.disabled = now == null; bar.querySelector(".icmp-no").textContent = T("int.cmp.cancel");
}

/** «Restore auto»: the engine's automatic record back in place, one undo step. */
export async function restore(p, it) {
  if (p._cmp) { nearMsg(T("int.cmp.open")); return false; }     // settle the open edit first
  await loadScript("m:integra-originale.js");
  if (p._cmp) { nearMsg(T("int.cmp.open")); return false; }     // an edit began while the module loaded
  const snap = intSnap(p), r = G.INTORIGINAL.restoreAuto(p, it, src(it), intClash, { gesture: "restore" });
  if (r.status !== "ok") { nearMsg(T({ stale: "int.restore.stale", clash: "int.restore.clash" }[r.status] || "int.restore.unavailable")); return false; }
  p._cmpEpoch = (p._cmpEpoch || 0) + 1;                          // a move still waiting for the engine is dropped
  pushIh(p, snap); p.ints[p.ints.indexOf(it)] = r.record; p.isel = r.record.id; draw(p); uiSave(); G.MANINT?.sync();
  return true;
}
// A noise pick belongs to the peak, but is independent of pending handle edits.
const restoreKeys = [...KEYS, "nz"];
const restorable = c => {
  // Shift+R and Shift+F10 use the chart midpoint for menu placement. Only a pointer can select a label there.
  const keyboard = c.e?.kbd || c.e?.type === "keydown";
  const it = AREACOPY.target(c.p, c.x, keyboard ? NaN : c.px, c.py)?.int;
  return it && !it.fol && it.peakHistory?.original && src(it) === it.peakHistory.source ? it : null;
};
AZIONI.register({ id: "int.restore", group: "tools", order: 2, views: ["xic", "mrm"], shortcut: { key: "r", shift: true, where: "chart", label: "int.restore.menu" },
  visible: c => { const it = restorable(c); return !!it && JSON.stringify(restoreKeys.map(k => it[k])) !== JSON.stringify(restoreKeys.map(k => it.peakHistory.original[k])); },
  name: () => T("int.restore.menu"), tip: () => T("int.restore.tip"), run: c => { const it = restorable(c); if (it) restore(c.p, it); } });
{
  const st = document.createElement("style");
  st.textContent = ".icmp{position:absolute;z-index:4;left:50%;bottom:4px;transform:translateX(-50%);display:flex;gap:6px;align-items:center;max-width:calc(100% - 8px);padding:2px 6px;background:var(--panel);border:1px solid var(--line);border-radius:6px;font-size:12px}" +
    ".icmp button{min-height:24px;min-width:24px;padding:0 8px;border:1px solid var(--line);border-radius:4px;background:transparent;color:var(--ink)}.icmp-ok:not(:disabled){border-color:var(--accent)}.icmp button:focus-visible{outline:2px solid var(--accent)}.icmp button:disabled{opacity:var(--off)}" +
    "@media (forced-colors:active){.icmp{border-color:CanvasText}}";
  document.head.appendChild(st);
}
// the drawing of a window (INTBASE.paint, called by grafici.js) also draws the prior baseline of the record under comparison
const panelOf = it => E.panels.find(q => q._cmp && q.ints && q.ints.includes(it));
if (typeof INTBASE !== "undefined" && !INTBASE._cmp) {
  const orig = INTBASE.paint; INTBASE._cmp = true;
  INTBASE.paint = (g, X, Y, U, s, it, chosen) => { orig(g, X, Y, U, s, it, chosen); const p = panelOf(it); if (p) paint(p, g, X, Y, U, s, it); };
}
window.INTCMP = { begin, cancel, apply, sync, restore, committed };
