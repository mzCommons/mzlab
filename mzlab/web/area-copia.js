// @ts-strict
// Area label of an integration ("A = 1.234E+05"): a click on it, or «Copia valore» in the context menu, puts the area on the clipboard at the precision of
// the CSV (1.23456E+05, so it pastes into Excel). A small «Copiato!» (aria-live, a DOM element: never in a PNG/PDF) sits by the pointer and fades after 1.2 s;
// a refused clipboard says so in the same place. `put` serves the other copyable values too (the cells of the «Integrations» table).
// The label boxes (p._a.lbls, with `copy` and `int`) come from grafici.js; a press on one is taken here, before the chart starts a drag or moves the cursor.
/** @typedef {Record<string, any>} Bag */
const hit = (/** @type {Bag} */ p, /** @type {number} */ px, /** @type {number} */ py) => (p._a?.lbls || []).find((/** @type {Bag} */ b) => b.copy != null && px >= b.x && px <= b.x + b.w && py >= b.y && py <= b.y + b.h);
// the label for the menu and the keyboard: under the pointer, else of the integration at the time x, else the selected peak
const target = (/** @type {Bag} */ p, /** @type {number} */ x, /** @type {number} */ px, /** @type {number} */ py) => {
  const l = hit(p, px, py); if (l) return l;
  const it = p.ints.find((/** @type {Bag} */ i) => x >= iLo(i) && x <= iHi(i)) || p.ints.find((/** @type {Bag} */ i) => i.id === p.isel);
  return it ? (p._a?.lbls || []).find((/** @type {Bag} */ b) => b.int === it && b.copy != null) : undefined;
};
/** @type {number | undefined} */ let tm;
// the notice at a point of the window (client pixels): «Copiato!» or the honest failure, 1.2 s then a 150 ms fade; a new copy restarts it
function notice(/** @type {number} */ x, /** @type {number} */ y, /** @type {boolean} */ ok) {
  let n = /** @type {HTMLElement | null} */ (document.querySelector(".areacopied"));
  if (!n) { n = document.createElement("div"); n.className = "areacopied"; n.setAttribute("role", "status"); n.setAttribute("aria-live", "polite"); }
  const host = document.querySelector("dialog[open]:not([data-page])") || document.body; if (n.parentElement !== host) host.appendChild(n);      // inside an open modal dialog: the top layer is the only place above it
  const el = n; el.textContent = ""; el.classList.remove("show"); el.classList.toggle("bad", !ok);
  el.style.left = Math.max(40, Math.min(innerWidth - 40, x)) + "px"; el.style.top = Math.min(innerHeight - 24, y + 14) + "px";
  setTimeout(() => { el.textContent = I18N.t(ok ? "int.copy.done" : "bn.noClip"); el.classList.add("show"); }, 20);      // text set after the clear: a screen reader announces every copy
  clearTimeout(tm); tm = window.setTimeout(() => el.classList.remove("show"), 1200);
}
// puts a text on the clipboard (called in the click or key handler: Safari asks for the gesture) and says how it went at (x, y)
async function put(/** @type {string} */ text, /** @type {number} */ x, /** @type {number} */ y) {
  let ok = true; try { await clipboardCopy({ "text/plain": text }); } catch (_) { ok = false; }
  notice(x, y, ok); return ok;
}
// a label: by the pointer when there is one, else under the label
function copy(/** @type {Bag} */ p, /** @type {Bag} */ l, /** @type {number[] | null} */ at = null) {
  const r = p.cv.getBoundingClientRect();
  return put(l.copy, at ? at[0] : r.left + l.x + l.w / 2, at ? at[1] : r.top + l.y + l.h);
}
/** @type {{ p: Bag, l: Bag, x: number, y: number } | null} */ let down = null;
const where = (/** @type {MouseEvent} */ e, /** @type {Bag} */ p) => { const r = p.cv.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; };
const panelOf = (/** @type {EventTarget | null} */ t) => (t instanceof HTMLCanvasElement ? E.panels.find((/** @type {Bag} */ q) => q.cv === t) : undefined);
// a press on a label starts a copy; a press that moves more than TAP px was a drag and copies nothing, one that stays (a tap with a tremor) still does
const TAP = 5;
document.addEventListener("mousedown", e => {
  down = null; const p = e.button === 0 && !e.shiftKey ? panelOf(e.target) : undefined; if (!p) return;
  const [px, py] = where(e, p), l = hit(p, px, py); if (!l) return;
  down = { p, l, x: e.clientX, y: e.clientY };
  if (p.ints.some((/** @type {Bag} */ i) => Math.abs(p._a.X(i.a) - px) < 6 || Math.abs(p._a.X(i.b) - px) < 6)) return;   // a border under the label still drags (eventi.js edgeAt); a click without movement copies too
  if (l.int?.id !== p._intCur) p._intCur = null; e.stopPropagation(); front(p.el); setActive(p);                  // no drag, no cursor move, no selection change; the panel still comes forward
}, true);
document.addEventListener("mouseup", e => {
  const d = down; down = null; if (!d || Math.hypot(e.clientX - d.x, e.clientY - d.y) > TAP) return;
  const [px, py] = where(e, d.p); const l = hit(d.p, px, py) || d.l;      // the label may have been redrawn (new object) or the pointer slid off its box: the one pressed is copied
  copy(d.p, l, [e.clientX, e.clientY]);
}, true);
if (typeof AZIONI !== "undefined") AZIONI.register({ id: "int.copyArea", group: "tools", order: 0, views: ["chrom", "xic", "mrm"],
  visible: (/** @type {Bag} */ c) => !!target(c.p, c.x, c.px, c.py), name: () => I18N.t("int.copy.menu"),
  run: (/** @type {Bag} */ c) => { const l = target(c.p, c.x, c.px, c.py); if (l) copy(c.p, l); } });
// A history is a record of committed results. Never include the trace, sample names, file paths, annotations or a live measurement.
const fields = (/** @type {Bag} */ o, /** @type {string} */ keys) =>
  Object.fromEntries(keys.split(" ").filter(k => o && Object.hasOwn(o, k)).map(k => [k, o[k]]));
function measurement(/** @type {Bag} */ r) {
  return { ...fields(r, "a b area below height rt base bl bm zero lvl st splits nz"),
    snap: r.snap && fields(r.snap, "a b"), my: r.my && fields(r.my, "a b"),
    auto: r.auto && fields(r.auto, "half half_auto valley sn_min split baseline noise sn end0 end1 b0 b1 clamp0 clamp1 area below area_zero tail") };
}
function historyMetadata(/** @type {Bag} */ m) {
  return { ...fields(m, "engine version commit search unit noise indices state signal neighbors"),
    method: fields(m.method, "half half_auto valley sn min_pts despike split baseline noise min_half max_fwhm max_asym"),
    checks: m.checks.map((/** @type {Bag} */ v) => fields(v, "name value limit op pass")) };
}
function historyDocument(/** @type {Bag} */ h) {
  const o = h.original, m = h.metadata;
  if (!m?.method || !Array.isArray(m.checks) || !h.revisions.every((/** @type {Bag} */ r, /** @type {number} */ i) => {
    if (!r || typeof r.at !== "string" || !Number.isFinite(Date.parse(r.at))) return false;
    if (!i || r.action === "restore") return !r.result;
    const v = r.result;
    return ["manual", "recalculate"].includes(r.action) && v?.id === o.id && v.key === o.key && v.k === o.k && v.ion === o.ion &&
      Number.isFinite(v.a) && Number.isFinite(v.b) && v.a < v.b && Number.isFinite(v.area);
  })) return null;
  return { format: "peak-history/1", source: h.source, route: h.route, id: o.id, key: o.key,
    metadata: historyMetadata(m),
    original: measurement(o), revisions: h.revisions.map((/** @type {Bag} */ r) => ({ action: r.action, at: r.at,
      details: r.action === "recalculate" && Array.isArray(r.details?.metadata?.checks) ?
        {metadata: historyMetadata(r.details.metadata)} : fields(r.details, "gesture mode depthPercent"),
      result: r.result ? measurement(r.result) : undefined })) };
}
// Bind the menu row to this peak and history. Re-resolving the pointer could export a replacement after undo, or refuse when a repaint moved the label under the open menu.
function historyTarget(/** @type {Bag} */ c) {
  // Shift+F10 places the menu halfway down the chart. A label there can belong to a different peak.
  const it = target(c.p, c.x, c.e?.kbd ? NaN : c.px, c.py)?.int; return exportable(c.p, it) ? it : null;
}
function exportable(/** @type {Bag} */ p, /** @type {Bag} */ it) {
  const h = it?.peakHistory;
  return !p._cmp && !p._split && h?.version === 1 && h.route === "lr" && h.original && !it.fol && !it.none &&
    p.ints.includes(it) && /^[a-f0-9]{64}$/i.test(h.source) && E.files[it.k]?.sha256 === h.source;
}
function historyRows(/** @type {Bag} */ c) {
  const it = historyTarget(c); if (!it) return [];
  const h = it.peakHistory, f = E.files[it.k], G = /** @type {any} */ (window);
  return [{ name: I18N.t("int.history.menu"), run: async () => {
    const { originalOf } = await import("./integra-originale.js");
    if (!E.panels.includes(c.p) || !exportable(c.p, it) || E.files[it.k] !== f || it.peakHistory !== h) return G.nearMsg(I18N.t("int.restore.stale"));
    const doc = originalOf(it, f.sha256) && historyDocument(h);
    if (!doc) return G.nearMsg(I18N.t("int.restore.unavailable"));
    return G.dl("peak-history.json", JSON.stringify(doc, null, 2) + "\n", "application/json");
  } }];
}
if (typeof AZIONI !== "undefined") AZIONI.register({ id: "int.exportHistory", group: "tools", order: 0, views: ["chrom", "xic", "mrm"],
  iconKey: "save", visible: (/** @type {Bag} */ c) => !!historyTarget(c), rows: historyRows });
// A removed peak has no area label. Use the same trace and time for both actions,
// never the strongest signal or the synthetic y position of a keyboard menu.
function autoWindow(/** @type {Bag} */ c, /** @type {boolean} */ allow) {
  const {p, x} = c;
  if (!p?._a?.sr || p._cmp || p._split || !Number.isFinite(x) || !E.panels.includes(p)) return null;
  const keyboard = c.e?.kbd || c.e?.type === "keydown";
  if (keyboard && p.cur !== x) return null;
  const visible = p._a.sr.filter((/** @type {Bag} */ s) => !isHid(p, s) && (!p.intf || p.intf === "all" || s.key === p.intf));
  if (visible.length !== 1 || hrTrace(visible[0])) return null;
  const s = visible[0], file = E.files[s.k], hash = file?.sha256;
  if (file?.gone || file?.excluded || file?.vis === false || typeof hash !== "string" || !/^[a-f0-9]{64}$/i.test(hash) ||
      E.files.filter((/** @type {Bag} */ f) => typeof f?.sha256 === "string" && f.sha256.toLowerCase() === hash.toLowerCase()).length !== 1) return null;
  const matches = (/** @type {Bag} */ w) => w?.k === s.k && w.key === s.key && w.ion === (s.ion || s.name) && x >= w.a && x <= w.b;
  const exclusions = (p.intExclusions || []).filter((/** @type {Bag} */ e) => e?.source === hash && Array.isArray(e.windows) && e.windows.some(matches));
  if (allow) {
    const entry = exclusions[0];
    return exclusions.length === 1 && savedExclusions([entry])?.length ? {entry, file} : null;
  }
  const peaks = p.ints.filter(matches), entry = peaks[0], h = entry?.peakHistory;
  const label = keyboard ? null : hit(p, c.px, c.py);
  if (label && label.int !== entry) return null;
  if (peaks.length !== 1 || exclusions.length || entry.fol || entry.none || entry.wait || entry.batch ||
      h?.version !== 1 || h.route !== "lr" || !h.original || h.source !== hash ||
      p.ints.some((/** @type {Bag} */ it) => it !== entry && it.id === entry.id)) return null;
  return {entry, file};
}

function autoWindowRows(/** @type {Bag} */ c, /** @type {boolean} */ allow) {
  const choice = autoWindow(c, allow);
  if (!choice) return [];
  const {entry, file} = choice, p = c.p, before = intSnap(p);
  const name = I18N.t(allow ? "int.allowAuto.menu" : "int.exclude.menu");
  const tip = I18N.t(allow ? "int.allowAuto.tip" : "int.exclude.tip");
  return [{ name, tip, run: async () => {
    const {exclusion, originalOf} = await import("./integra-originale.js");
    const now = autoWindow(c, allow);
    if (!now || now.entry !== entry || now.file !== file || intSnap(p) !== before) return nearMsg(I18N.t("int.restore.stale"));
    const list = p.intExclusions || [];
    if (allow) {
      pushIh(p, before);
      p.intExclusions = list.filter((/** @type {Bag} */ e) => e !== entry);
    } else {
      if (!originalOf(entry, file.sha256)) return nearMsg(I18N.t("int.restore.unavailable"));
      const item = exclusion(entry, file.sha256, {gesture:"exclude"});
      if (!savedExclusions([item])?.length) return nearMsg(I18N.t("int.restore.stale"));
      pushIh(p, before);
      p.intExclusions = [...list, item];
      p.ints = p.ints.filter((/** @type {Bag} */ it) => it !== entry);
      if (p.isel === entry.id) p.isel = null;
    }
    draw(p); uiSave(); /** @type {any} */ (window).MANINT?.sync();
    nearMsg(I18N.t(allow ? "int.allowAuto.done" : "int.exclude.done"));
  } }];
}
// A recalculation uses today's method, while Restore auto only reads the stored original.
const recalcMessages = /** @type {Record<string,string>} */ ({
  ok:"int.recalc.done", missing:"int.recalc.missing", ambiguous:"int.recalc.ambiguous", protected:"int.recalc.protected",
  excluded:"int.recalc.excluded", clash:"int.recalc.clash", stale:"int.recalc.stale", unavailable:"int.autoOff"
});
function recalcRows(/** @type {Bag} */ c) {
  const choice = autoWindow(c, false);
  if (!choice?.entry.peakHistory.metadata?.signal) return [];
  const {entry, file} = choice, before = intSnap(c.p);
  return [{ name:I18N.t("int.recalc.menu"), tip:I18N.t("int.recalc.tip"), run: async () => {
    try {
      const {recalculateLr} = await import("./integra-tutti.js");
      const now = autoWindow(c, false);
      if (!now || now.entry !== entry || now.file !== file || intSnap(c.p) !== before) return nearMsg(I18N.t("int.recalc.stale"));
      const status = await recalculateLr(c.p, entry);
      nearMsg(I18N.t(recalcMessages[status] || "int.recalc.review"));
    } catch (_) { nearMsg(I18N.t("int.recalc.review")); }
  } }];
}
if (typeof AZIONI !== "undefined") {
  AZIONI.register({ id: "int.recalculate", group: "tools", order: 1, views: ["mrm"], iconKey: "area",
    visible: (/** @type {Bag} */ c) => !!autoWindow(c, false)?.entry.peakHistory.metadata?.signal, rows: recalcRows });
  AZIONI.register({ id: "int.exclude", group: "tools", order: 1, views: ["chrom", "xic", "mrm"], iconKey: "filter",
    visible: (/** @type {Bag} */ c) => !!autoWindow(c, false), rows: (/** @type {Bag} */ c) => autoWindowRows(c, false) });
  AZIONI.register({ id: "int.allowAuto", group: "tools", order: 1, views: ["chrom", "xic", "mrm"], iconKey: "area",
    visible: (/** @type {Bag} */ c) => !!autoWindow(c, true), rows: (/** @type {Bag} */ c) => autoWindowRows(c, true) });
}
// the baseline of the integration under the pointer or selected (key B): its dialog in integra-base.js, loaded on demand
if (typeof AZIONI !== "undefined") AZIONI.register({ id: "int.baseline", group: "tools", order: 0, views: ["chrom", "xic", "mrm"], shortcut: { key: "b", where: "chart", label: "scorc.base" },
  visible: (/** @type {Bag} */ c) => !!target(c.p, c.x, c.px, c.py), name: () => I18N.t("int.base.menu"),
  run: (/** @type {Bag} */ c) => { const l = target(c.p, c.x, c.px, c.py); if (l) loadScript("integra-base.js").then(() => INTBASE.open(c.p, l.int)); } });
// «Automatic integration in all panels»: one command for every chromatogram, XIC and MRM panel (palette; the per-panel tool is the I button). One undo step.
const tracePanels = () => tabPanels().filter((/** @type {Bag} */ q) => ["chrom", "xic", "mrm"].includes(q.type) && q._mode);
const allAuto = () => { const l = tracePanels(); return l.length > 0 && l.every((/** @type {Bag} */ q) => q.imode === "auto"); };
// the tool of a panel through its own switch (cursor, buttons, overlay), which toggles: leave the current tool first
const setMode = (/** @type {Bag} */ q, /** @type {string | null} */ m) => { if ((q.imode || null) === m) return; if (m) { q.imode = null; q._mode(m); } else q._mode(q.imode); };
if (typeof COMMANDS !== "undefined") COMMANDS.handler("peaks.modeAll", {
  read: () => JSON.stringify(tracePanels().map((/** @type {Bag} */ q) => [q.id, q.imode || null])),
  apply: (_p, snap) => { const was = new Map(JSON.parse(snap)); tracePanels().forEach((/** @type {Bag} */ q) => { if (was.has(q.id)) setMode(q, /** @type {string | null} */ (was.get(q.id))); }); },
});
if (typeof AZIONI !== "undefined") AZIONI.register({ id: "peaks.modeAll", group: "disp", order: 7, menu: false, views: ["chrom", "xic", "mrm"], iconKey: "area",
  name: () => I18N.t(allAuto() ? "int.all.off" : "int.all.on"), available: () => tracePanels().length > 0,
  run: () => { const off = allAuto(); COMMANDS.run("peaks.modeAll", COMMANDS.GLOBAL, () => tracePanels().forEach((/** @type {Bag} */ q) => setMode(q, off ? null : "auto"))); } });
// «Copy peak list»: the integrated peaks as tab-separated text, like the button of the table; grey with the reason when the chart has none (pulsanti-grigi)
if (typeof AZIONI !== "undefined") AZIONI.register({ id: "chrom.copyList", group: "copy", order: 0, views: ["chrom", "xic", "mrm"],
  name: () => I18N.t("int.copyList.menu"), tip: () => I18N.t("int.copyList.tip"), needs: (/** @type {Bag} */ c) => (c.p.ints && c.p.ints.length ? "" : "peaksNone"),
  run: async (/** @type {Bag} */ c) => { const W = /** @type {any} */ (window); if (!W.MANINT) await loadScript("m:integrazioni-manuali.js"); const e = c.e; W.MANINT.copyList(e ? e.clientX : innerWidth / 2, e ? e.clientY : innerHeight / 2); } });
window.AREACOPY = { target, copy, put, say: notice };
