// @ts-check
// The mass spectrum at a time of the chromatogram of one compound (flow-button-compound.js): a click, a tap or the arrow keys on the chromatogram pick the time, a mark says where
// an MS2 of the compound was taken. The scans come from the indexes Data reads and are painted with Data's own axes and peaks. It knows nothing of where the page puts its box.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.one.scan.${key}`, params);
  const NS = "http://www.w3.org/2000/svg", NB = "\u00a0";
  /** An MS2 this close to the time picked (min), or inside the peak with it, is offered. */
  const CLOSE = 0.1;
  /** How far from a mark (px) a click or a tap still means that mark, and how long a drag must be to zoom. */
  const REACH = 12, DRAG = 6;
  /** The precursor of an MS2 of the row is this close to its m/z (Da): unit resolution, high resolution. */
  const PRECURSOR = { unit: 0.7, hr: 0.02 };

  /** @param {string} tag @param {Record<string, string | number>} at @param {string} [text] */
  function svgEl(tag, at, text) {
    const e = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(at)) e.setAttribute(k, String(v));
    if (text != null) e.textContent = text;
    return e;
  }
  /** The place of the sample of an ascending list nearest to `v`. @param {number[]} list @param {number} v */
  function near(list, v) {
    let best = 0;
    for (let i = 1; i < list.length; i++) if (Math.abs(list[i] - v) < Math.abs(list[best] - v)) best = i;
    return best;
  }

  /** @typedef {{ name: string, file: string, colour: string, rt: number[], y: number[], area: number }} Trace */
  /** @typedef {{ sid: string | number, rt: number, prec: number }} Fragmented */
  /** @typedef {{ mz: number[], y: number[], pmz?: number[], py?: number[], rt: number }} Scan */
  /** What one chromatogram and its spectrum hold. @typedef {{ usable: Trace[], row: { mz: number | null, adduct?: string | null }, unit: boolean, peak: { apexRt: number | null, lo: number | null, hi: number | null },
   *   chosen: Trace, rt: number, token: number, ms2: Fragmented | null, shown: Scan | null, zoom: number[] | null, box: HTMLElement | null, marks: Map<Trace, Fragmented[]>,
   *   section: HTMLElement, title: HTMLElement, files: HTMLElement, levels: HTMLElement, full: HTMLButtonElement, said: HTMLElement, canvas: HTMLCanvasElement }} View */

  const open = (/** @type {View} */ v, /** @type {Trace} */ x) => U.evidence.find(x.file, v.row.adduct).file;
  const drawn = (/** @type {View} */ v) => /** @type {any} */ (v.box?.querySelector("svg"));

  /** The MS2 scans of the compound in one file, from the list Data draws its flags from. @param {View} v @param {Trace} x */
  async function fragmented(v, x) {
    const f = open(v, x);
    if (!f || !(f.dda || f.ms2 > 0) || v.row.mz == null) return [];
    const j = await J(`api/dda?k=${f.k}` + (G.HR ? G.HR.q() : "")), tol = v.unit ? PRECURSOR.unit : PRECURSOR.hr;
    return j.sid.flatMap((/** @type {any} */ sid, /** @type {number} */ i) => j.prec[i] != null && Math.abs(j.prec[i] - Number(v.row.mz)) <= tol ? [{ sid, rt: j.rt[i], prec: j.prec[i] }] : []);
  }
  /** The MS2 of the chosen file that goes with the time picked: the nearest one, close to it or in the same peak. @param {View} v */
  function offered(v) {
    const inPeak = (/** @type {number} */ x) => v.peak.lo != null && v.peak.hi != null && x >= v.peak.lo && x <= v.peak.hi;
    const all = (v.marks.get(v.chosen) || []).filter(m => Math.abs(m.rt - v.rt) <= CLOSE || (inPeak(m.rt) && inPeak(v.rt)));
    return all.sort((a, b) => Math.abs(a.rt - v.rt) - Math.abs(b.rt - v.rt))[0] || null;
  }

  /** Where a mark sits: on the trace of its file. @param {any} at @param {Trace} x @param {Fragmented} m */
  const place = (at, x, m) => ({ x: at.X(m.rt), y: Math.max(at.ceiling + 8, at.Y(x.y[near(x.rt, m.rt)] || 0) - 3) });
  /** The line of a time, with its minutes. @param {Element} layer @param {any} at @param {number} time @param {string} cls @param {string} [name] of the curve pointed at */
  function line(layer, at, time, cls, name) {
    const x = at.X(Math.min(at.to, Math.max(at.from, time))), said = (name ? name + ", " : "") + time.toFixed(2) + NB + "min";
    const right = x > at.X(at.to) - Math.max(62, said.length * 6.5);      // about 6.5 px a character: a name must not run off the figure
    layer.append(svgEl("line", { x1: x, x2: x, y1: at.ceiling, y2: at.floor, class: "flow-cursor " + cls }),
      svgEl("text", { x: right ? x - 4 : x + 4, y: at.ceiling + 10, "text-anchor": right ? "end" : "start", class: "said" }, said));
  }
  /** The curve nearest the pointer at its time, when there is more than a couple to tell apart. @param {View} v @param {{ time: number, y: number } | null} p @param {any} at */
  function curve(v, p, at) {
    if (!p || v.usable.length <= 2) return null;
    let found = null, best = REACH;
    for (const x of v.usable) {
      const value = x.y[near(x.rt, p.time)] || 0, far = Math.abs(at.Y(value) - p.y);
      if (value > 0 && far < best) { best = far; found = x; }
    }
    return found;
  }
  /** What lies over the chromatogram: the marks, the time picked and the one under the pointer, with the name of its curve. @param {View} v @param {{ time: number, y: number } | null} [pointed] */
  function over(v, pointed = null) {
    const svg = drawn(v), at = svg?.at;
    if (!at) return;
    svg.querySelector(".flow-over")?.remove();
    const layer = svgEl("g", { class: "flow-over" });
    for (const [x, list] of v.marks) for (const m of list) {
      if (m.rt < at.from || m.rt > at.to) continue;
      const p = place(at, x, m), mark = /** @type {SVGElement} */ (svgEl("path", { d: `M${p.x.toFixed(1)} ${p.y.toFixed(1)}l-5 -8h10z`, class: "flow-ms2mark" }));
      mark.style.fill = x.colour;
      layer.append(mark);
    }
    if (!v.section.hidden) line(layer, at, v.rt, "picked");
    const named = curve(v, pointed, at), curves = [...svg.querySelectorAll("polyline.line")];
    for (const [i, c] of curves.entries()) c.classList.toggle("lit", named === v.usable[i]);
    if (pointed) line(layer, at, pointed.time, "under", named?.name);
    svg.append(layer);
  }

  /** The highest peaks in view get their m/z, when there is room. @param {CanvasRenderingContext2D} g @param {Scan} d @param {number[]} span of the window @param {(mz: number) => number} X @param {(y: number) => number} Y @param {number} digits */
  function names(g, d, [from, to, top], X, Y, digits) {
    const used = /** @type {number[]} */ ([]), high = [];
    for (let j = from; j < to; j++) if (d.y[j] > top * 0.03) high.push(j);
    g.fillStyle = ecss("--ink"); g.font = fpx(12); g.textAlign = "center";
    for (const j of high.sort((a, b) => d.y[b] - d.y[a]).slice(0, 40)) {
      const x = X(d.mz[j]);
      if (used.length > 7 || used.some(u => Math.abs(u - x) < 8 * digits + 30)) continue;
      used.push(x);
      g.fillText(d.mz[j].toFixed(digits), x, Math.max(M.t + 10, Y(d.y[j]) - 4));
    }
  }
  /** The peaks of the scan shown, with Data's axes and lines. @param {View} v */
  function paint(v) {
    const d = v.shown, canvas = v.canvas;
    if (!d || !canvas.clientWidth) return;
    const { g, W, H } = setup(canvas), pm = d.pmz || d.mz;
    const [x0, x1] = v.zoom || [Math.max(0, pm[0] - 1), pm[pm.length - 1] + 1], [from, to] = spanOf(d.mz, x0, x1);
    let top = 0;
    for (let j = from; j < to; j++) if (d.y[j] > top) top = d.y[j];
    const { X, Y } = axes(g, W, H, x0, x1, (top || 1) * 1.14, fmt, { xt: "m/z", yt: I18N.t("axis.intensity") }), color = v.chosen.colour.startsWith("var(") ? ecss("--accent") : v.chosen.colour;
    g.save();
    g.beginPath(); g.rect(M.l, M.t - 1, W - M.l - M.r, H - M.t - M.b + 1); g.clip();
    g.strokeStyle = color; g.lineWidth = 1.4;
    if (d.pmz && d.py) { g.beginPath(); profileLine(g, d.pmz, d.py, { X, Y, x0, x1, color, fill: 0.12 }); }
    else drawSpec.sticks(g, d, { X, Y, W, x0, x1, color, vis0: from, vis1: to, hid: null });
    names(g, d, [from, to, top], X, Y, G.HR ? G.HR.dec([open(v, v.chosen)].filter(Boolean), v.ms2 ? 2 : 1) : 1);
    g.restore();
    canvas.dataset.range = x0.toFixed(3) + " " + x1.toFixed(3);
    v.full.hidden = !v.zoom;
  }

  /** More files than this are chosen from a list, not from a row of buttons. */
  const BUTTONS = 8;
  /** The choice of the file of the spectrum. @param {View} v */
  function files(v) {
    if (v.usable.length < 2) return;
    if (v.usable.length <= BUTTONS) { for (const x of v.usable) pick(v.files, x.name, x === v.chosen, () => show(v, v.rt, x), x.colour, x.file); return; }
    const list = document.createElement("select");
    list.setAttribute("aria-label", t("files"));
    for (const x of v.usable) list.add(new Option(x.name, x.file, false, x === v.chosen));
    list.onchange = () => show(v, v.rt, v.usable[list.selectedIndex]);
    v.files.append(list);
  }

  /** One choice of a group of the heading. @param {HTMLElement} group @param {string} label @param {boolean} on @param {() => void} go @param {string} [colour] @param {string} [tip] */
  function pick(group, label, on, go, colour, tip) {
    const b = U.button(label, go);
    b.setAttribute("aria-pressed", String(on));
    if (colour) { const i = document.createElement("i"); i.style.background = colour; b.prepend(i); }
    if (tip) b.title = tip;
    group.append(b);
  }
  /** The heading of the box: the time, the files and the levels to choose from. @param {View} v */
  function heading(v) {
    const name = t(v.ms2 ? "title2" : "title", { rt: (v.ms2 ? v.ms2.rt : v.shown?.rt ?? v.rt).toFixed(2) });
    v.title.textContent = name;
    v.canvas.setAttribute("aria-label", name + ", " + v.chosen.name);
    const focused = v.section.contains(document.activeElement) ? /** @type {HTMLElement} */ (document.activeElement).textContent : null;
    v.files.replaceChildren(); v.levels.replaceChildren();
    files(v);
    const other = v.ms2 || offered(v);
    if (other) {
      pick(v.levels, t("ms"), !v.ms2, () => show(v, v.rt));
      pick(v.levels, t("ms2", { rt: other.rt.toFixed(2) }), !!v.ms2, () => show(v, v.rt, v.chosen, other), "", t("ms2Tip", { mz: other.prec.toFixed(v.unit ? 1 : 4) }));
    }
    if (focused != null) [...v.section.querySelectorAll("button")].find(b => b.textContent === focused)?.focus();
  }

  /** The scan of one file at a time, or the MS2 asked. @param {View} v @param {number} time @param {Trace} x @param {Fragmented | null} fragment @returns {Promise<Scan | null>} */
  async function scanAt(v, time, x, fragment) {
    const f = open(v, x);
    if (!f) throw new Error(I18N.t("flow.one.dataClosed"));
    if (fragment) return { ...await J(`api/scan?k=${f.k}&sid=${fragment.sid}` + (G.HR ? G.HR.q() : "")), rt: fragment.rt };
    const n = await J(`api/nearest_scan?k=${f.k}&rt=${time}&level=1`);
    return n?.rt == null ? null : { ...await getSpec(f.k, n.rt - NEAR, n.rt + NEAR, 1, "", null), rt: n.rt };
  }
  /** Picks a time in a file (and one of its MS2, when asked) and shows that spectrum. @param {View} v @param {number} time @param {Trace} [x] @param {Fragmented | null} [fragment] */
  async function show(v, time, x = v.chosen, fragment = null) {
    const mine = ++v.token;
    if (x !== v.chosen || !!fragment !== !!v.ms2) v.zoom = null;
    Object.assign(v, { rt: time, chosen: x, ms2: fragment });
    v.section.hidden = false;
    if (!v.canvas.isConnected) v.section.append(v.canvas);
    v.said.textContent = t("reading");
    slider(v);
    over(v);
    let scan = null, failed = "";
    try { scan = await scanAt(v, time, x, fragment); } catch (error) { failed = t("failed") + " " + U.reason(error); }
    if (mine !== v.token || !v.section.isConnected) return;
    if (scan && !fragment) { v.rt = scan.rt; slider(v); over(v); }      // the line lands on the scan shown
    v.shown = scan?.mz?.length ? scan : null;
    v.said.textContent = failed || (v.shown ? "" : t("none"));
    v.canvas.hidden = !v.shown;
    heading(v);
    paint(v);
  }

  /** The chromatogram says its time to the keys and the screen reader. @param {View} v */
  function slider(v) {
    v.box?.setAttribute("aria-valuenow", v.rt.toFixed(3));
    v.box?.setAttribute("aria-valuetext", v.rt.toFixed(2) + NB + "min");
  }
  /** The time under the pointer and the mark within reach of it. @param {View} v @param {MouseEvent} e */
  function under(v, e) {
    const svg = drawn(v), at = svg?.at;
    if (!at) return null;
    const r = svg.getBoundingClientRect(), view = svg.viewBox?.baseVal, k = view?.width ? view.width / r.width : 1, x = (e.clientX - r.left) * k, y = (e.clientY - r.top) * k;
    const left = at.X(at.from), right = at.X(at.to), time = at.from + (Math.min(right, Math.max(left, x)) - left) / (right - left || 1) * (at.to - at.from);
    let hit = null, best = REACH;
    for (const [trace, list] of v.marks) for (const m of list) {
      if (m.rt < at.from || m.rt > at.to) continue;
      const p = place(at, trace, m), far = Math.hypot(p.x - x, p.y - 4 - y);
      if (far < best) { best = far; hit = { trace, m }; }
    }
    return { time, y, hit, inside: x >= left - REACH && x <= right + REACH };
  }
  /** The arrows walk the scans of the chosen file, Enter shows the one picked. @param {View} v @param {KeyboardEvent} e */
  function walk(v, e) {
    const rts = v.chosen.rt, last = rts.length - 1, step = /** @type {Record<string, number>} */ ({ ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1, PageDown: -10, PageUp: 10, Home: -last, End: last })[e.key];
    if (step == null && e.key !== "Enter" && e.key !== " ") return;
    e.preventDefault(); e.stopPropagation();
    show(v, step == null ? v.rt : rts[Math.min(last, Math.max(0, near(rts, v.rt) + step))]);
  }
  /** Takes the chromatogram: `box` holds its figure, which is drawn again at each width. @param {View} v @param {HTMLElement} box */
  function listen(v, box) {
    v.box = box;
    box.tabIndex = 0;
    box.classList.add("flow-pick");
    box.setAttribute("role", "slider");
    box.setAttribute("aria-label", t("cursor"));
    box.setAttribute("aria-valuemin", String(Math.min(...v.usable.map(x => x.rt[0]))));
    box.setAttribute("aria-valuemax", String(Math.max(...v.usable.map(x => x.rt[x.rt.length - 1]))));
    slider(v);
    box.addEventListener("pointermove", e => { if (e.pointerType === "mouse") over(v, under(v, e)); });
    box.addEventListener("pointerleave", () => over(v));
    box.addEventListener("click", e => {
      const p = under(v, e);
      if (!p?.inside) return;
      if (p.hit) show(v, p.hit.m.rt, p.hit.trace, p.hit.m); else show(v, p.time);
    });
    box.addEventListener("keydown", e => walk(v, e));
    new ResizeObserver(() => over(v)).observe(box);
    Promise.all(v.usable.map(async x => v.marks.set(x, await fragmented(v, x).catch(() => [])))).then(() => { over(v); if (!v.section.hidden) heading(v); });
  }

  /** Zoom of the m/z axis: a drag (mouse or finger) keeps the stretch, the keys move, widen or narrow it, a double click gives the whole range back. @param {View} v */
  function zooming(v) {
    const canvas = v.canvas, range = () => (canvas.dataset.range || "0 1").split(" ").map(Number);
    const mzAt = (/** @type {number} */ clientX) => { const [a, b] = range(), r = canvas.getBoundingClientRect(); return a + Math.min(1, Math.max(0, (clientX - r.left - M.l) / (r.width - M.l - M.r))) * (b - a); };
    const set = (/** @type {number[] | null} */ z) => { v.zoom = z; paint(v); };
    let from = /** @type {number | null} */ (null);
    canvas.addEventListener("pointerdown", e => { if (e.button) return; from = e.clientX; canvas.setPointerCapture(e.pointerId); });
    canvas.addEventListener("pointercancel", () => { from = null; });
    canvas.addEventListener("pointerup", e => {
      if (from == null) return;
      const a = mzAt(from), b = mzAt(e.clientX), far = Math.abs(e.clientX - from);
      from = null;
      if (far >= DRAG && Math.abs(b - a) >= 0.05) set([Math.min(a, b), Math.max(a, b)]);
    });
    canvas.addEventListener("dblclick", () => set(null));
    canvas.addEventListener("keydown", e => {
      const [a, b] = range(), mid = (a + b) / 2, step = (b - a) / 5;
      const by = (/** @type {number} */ k) => { const half = Math.max(0.025, (b - a) * k / 2); set([Math.max(0, mid - half), mid + half]); };
      if (e.key === "+" || e.key === "=") by(0.6);
      else if (e.key === "-") by(1 / 0.6);
      else if (e.key === "ArrowLeft") set([a - step, b - step]);
      else if (e.key === "ArrowRight") set([a + step, b + step]);
      else if (e.key === "0" || (e.key === "Escape" && v.zoom)) set(null);
      else return;
      e.preventDefault(); e.stopPropagation();
    });
    new ResizeObserver(() => paint(v)).observe(canvas);
  }

  /** The box of the spectrum, hidden until a time is picked. */
  function frame() {
    const section = document.createElement("section"), head = document.createElement("div"), title = document.createElement("h3"), files = document.createElement("span"),
      levels = document.createElement("span"), full = U.button(t("full"), () => {}), said = document.createElement("p"), canvas = document.createElement("canvas");
    section.className = "flow-scan";
    section.hidden = true;
    head.className = "flow-part";
    for (const [group, name] of /** @type {[HTMLElement, string][]} */ ([[files, t("files")], [levels, t("levels")]])) { group.className = "flow-picks"; group.setAttribute("role", "group"); group.setAttribute("aria-label", name); }
    said.setAttribute("role", "status");
    canvas.tabIndex = 0;
    canvas.setAttribute("role", "img");
    canvas.title = t("zoom");
    full.hidden = true;
    head.append(title, files, levels, full);
    section.append(head, said);      // the canvas joins at the first time picked
    return { section, title, files, levels, full, said, canvas };
  }

  /** @param {Trace[]} traces one per file of the row, in the order of the series @param {View["row"]} row @param {boolean} unit unit resolution @param {View["peak"]} peak */
  function create(traces, row, unit, peak) {
    const usable = traces.filter(x => x.rt.length > 1), most = [...usable].sort((a, b) => b.area - a.area)[0];
    const top = most ? most.rt[most.y.reduce((best, y, i) => y > most.y[best] ? i : best, 0)] : 0;
    const v = /** @type {View} */ ({ usable, row, unit, peak, chosen: most, rt: peak.apexRt ?? top, token: 0, ms2: null, shown: null, zoom: null, box: null, marks: new Map(), ...frame() });
    v.full.onclick = () => { v.zoom = null; paint(v); };
    zooming(v);
    return { section: v.section, listen: (/** @type {HTMLElement} */ box) => { if (most) listen(v, box); }, start: () => { if (most) show(v, v.rt); }, hint: t("hint") };
  }
  U.scan = { create };
})();
