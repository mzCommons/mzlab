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
  /** @param {Trace[]} traces one per file of the row, in the order of the series @param {{ mz: number | null, adduct?: string | null }} row @param {boolean} unit unit resolution
   * @param {{ apexRt: number | null, lo: number | null, hi: number | null }} peak */
  function create(traces, row, unit, peak) {
    const usable = traces.filter(x => x.rt.length > 1), most = [...usable].sort((a, b) => b.area - a.area)[0];
    const section = document.createElement("section"), head = document.createElement("div"), title = document.createElement("h3"), files = document.createElement("span"),
      levels = document.createElement("span"), full = U.button(t("full"), () => { zoom = null; paint(); }), said = document.createElement("p"), canvas = document.createElement("canvas");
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
    section.append(head, said, canvas);

    let chosen = most, rt = peak.apexRt ?? (most ? most.rt[near(most.y.map(v => -v), -Infinity)] : 0), token = 0;
    /** @type {Fragmented | null} */ let ms2 = null;
    /** @type {{ mz: number[], y: number[], pmz?: number[], py?: number[], rt: number } | null} */ let shown = null;
    /** @type {number[] | null} */ let zoom = null;
    /** @type {HTMLElement} */ let box;
    /** @type {Map<Trace, Fragmented[]>} */ const marks = new Map();

    const open = (/** @type {Trace} */ x) => U.evidence.find(x.file, row.adduct).file;
    const drawn = () => /** @type {any} */ (box?.querySelector("svg"));

    /** The MS2 scans of the compound in one file, from the list Data draws its flags from. @param {Trace} x */
    async function fragmented(x) {
      const f = open(x);
      if (!f || !(f.dda || f.ms2 > 0) || row.mz == null) return [];
      const j = await J(`api/dda?k=${f.k}` + (G.HR ? G.HR.q() : "")), tol = unit ? PRECURSOR.unit : PRECURSOR.hr;
      return j.sid.flatMap((/** @type {any} */ sid, /** @type {number} */ i) => j.prec[i] != null && Math.abs(j.prec[i] - Number(row.mz)) <= tol ? [{ sid, rt: j.rt[i], prec: j.prec[i] }] : []);
    }
    /** The MS2 of the chosen file that goes with the time picked: the nearest one, close to it or in the same peak. */
    function offered() {
      const inPeak = (/** @type {number} */ v) => peak.lo != null && peak.hi != null && v >= peak.lo && v <= peak.hi;
      const all = (marks.get(chosen) || []).filter(m => Math.abs(m.rt - rt) <= CLOSE || (inPeak(m.rt) && inPeak(rt)));
      return all.sort((a, b) => Math.abs(a.rt - rt) - Math.abs(b.rt - rt))[0] || null;
    }

    /** Where a mark sits: on the trace of its file. @param {any} at @param {Trace} x @param {Fragmented} m */
    const place = (at, x, m) => ({ x: at.X(m.rt), y: Math.max(at.ceiling + 8, at.Y(x.y[near(x.rt, m.rt)] || 0) - 3) });
    /** The line of a time, with its minutes. @param {SVGElement} layer @param {any} at @param {number} v @param {string} cls */
    function line(layer, at, v, cls) {
      const x = at.X(Math.min(at.to, Math.max(at.from, v))), right = x > at.X(at.to) - 62;
      layer.append(svgEl("line", { x1: x, x2: x, y1: at.ceiling, y2: at.floor, class: "flow-cursor " + cls }),
        svgEl("text", { x: right ? x - 4 : x + 4, y: at.ceiling + 10, "text-anchor": right ? "end" : "start", class: "said" }, v.toFixed(2) + NB + "min"));
    }
    /** What lies over the chromatogram: the marks, the time picked and the one under the pointer. @param {number | null} [under] */
    function over(under = null) {
      const svg = drawn(), at = svg?.at;
      if (!at) return;
      svg.querySelector(".flow-over")?.remove();
      const layer = svgEl("g", { class: "flow-over" });
      for (const [x, list] of marks) for (const m of list) {
        if (m.rt < at.from || m.rt > at.to) continue;
        const p = place(at, x, m), mark = svgEl("path", { d: `M${p.x.toFixed(1)} ${p.y.toFixed(1)}l-5 -8h10z`, class: "flow-ms2mark" });
        mark.style.fill = x.colour;
        layer.append(mark);
      }
      if (!section.hidden) line(layer, at, rt, "picked");
      if (under != null) line(layer, at, under, "under");
      svg.append(layer);
    }

    /** The peaks of the scan shown, with Data's axes and lines. */
    function paint() {
      const d = shown;
      if (!d || !canvas.clientWidth) return;
      const { g, W, H } = setup(canvas), pm = d.pmz || d.mz;
      const whole = [Math.max(0, pm[0] - 1), pm[pm.length - 1] + 1], [x0, x1] = zoom || whole, [from, to] = spanOf(d.mz, x0, x1);
      let top = 0;
      for (let j = from; j < to; j++) if (d.mz[j] >= x0 && d.mz[j] <= x1 && d.y[j] > top) top = d.y[j];
      const { X, Y } = axes(g, W, H, x0, x1, (top || 1) * 1.14, fmt, { xt: "m/z", yt: I18N.t("axis.intensity") }), color = chosen.colour.startsWith("var(") ? ecss("--accent") : chosen.colour;
      g.save();
      g.beginPath(); g.rect(M.l, M.t - 1, W - M.l - M.r, H - M.t - M.b + 1); g.clip();
      g.strokeStyle = color; g.lineWidth = 1.4;
      if (d.pmz && d.py) { g.beginPath(); profileLine(g, d.pmz, d.py, { X, Y, x0, x1, color, fill: 0.12 }); }
      else drawSpec.sticks(g, d, { X, Y, W, x0, x1, color, vis0: from, vis1: to, hid: null });
      // the highest peaks in view get their m/z, when there is room
      const digits = G.HR ? G.HR.dec([open(chosen)].filter(Boolean), ms2 ? 2 : 1) : 1, used = /** @type {number[]} */ ([]);
      g.fillStyle = ecss("--ink"); g.font = fpx(12); g.textAlign = "center";
      for (const j of Array.from({ length: to - from }, (_, i) => from + i).filter(j => d.mz[j] >= x0 && d.mz[j] <= x1 && d.y[j] > top * 0.03).sort((a, b) => d.y[b] - d.y[a]).slice(0, 40)) {
        const x = X(d.mz[j]);
        if (used.length > 7 || used.some(u => Math.abs(u - x) < 8 * digits + 30)) continue;
        used.push(x);
        g.fillText(d.mz[j].toFixed(digits), x, Math.max(M.t + 10, Y(d.y[j]) - 4));
      }
      g.restore();
      canvas.dataset.range = x0.toFixed(3) + " " + x1.toFixed(3);
      full.hidden = !zoom;
    }

    /** The heading of the box: the time, the files and the levels to choose from. */
    function heading() {
      const time = (ms2 ? ms2.rt : shown?.rt ?? rt).toFixed(2), name = t(ms2 ? "title2" : "title", { rt: time });
      title.textContent = name;
      canvas.setAttribute("aria-label", name + ", " + chosen.name);
      const pick = (/** @type {HTMLElement} */ group, /** @type {string} */ label, /** @type {boolean} */ on, /** @type {() => void} */ go, /** @type {string} */ [colour, tip]) => {
        const b = U.button(label, go);
        b.setAttribute("aria-pressed", String(on));
        if (colour) { const i = document.createElement("i"); i.style.background = colour; b.prepend(i); }
        if (tip) b.title = tip;
        group.append(b);
      };
      const focused = section.contains(document.activeElement) ? /** @type {HTMLElement} */ (document.activeElement).textContent : null;
      files.replaceChildren(); levels.replaceChildren();
      if (usable.length > 1) for (const x of usable) pick(files, x.name, x === chosen, () => show(rt, x), [x.colour, x.file]);
      const other = ms2 || offered();
      if (other) {
        pick(levels, t("ms"), !ms2, () => show(rt, chosen), ["", ""]);
        pick(levels, t("ms2", { rt: other.rt.toFixed(2) }), !!ms2, () => show(rt, chosen, other), ["", t("ms2Tip", { mz: other.prec.toFixed(unit ? 1 : 4) })]);
      }
      if (focused != null) [...section.querySelectorAll("button")].find(b => b.textContent === focused)?.focus();
    }

    /** Picks a time in a file (and one of its MS2, when asked) and shows that spectrum. @param {number} at @param {Trace} [x] @param {Fragmented | null} [fragment] */
    async function show(at, x = chosen, fragment = null) {
      const mine = ++token, moved = x !== chosen || !!fragment !== !!ms2;
      rt = at; chosen = x; ms2 = fragment;
      if (moved) zoom = null;
      section.hidden = false;
      said.textContent = t("reading");
      slider();
      over();
      try {
        const f = open(x);
        if (!f) throw new Error(I18N.t("flow.one.dataClosed"));
        let d;
        if (fragment) d = { ...await J(`api/scan?k=${f.k}&sid=${fragment.sid}` + (G.HR ? G.HR.q() : "")), rt: fragment.rt };
        else {
          const n = await J(`api/nearest_scan?k=${f.k}&rt=${at}&level=1`);
          if (mine !== token) return;
          d = n?.rt == null ? null : { ...await getSpec(f.k, n.rt - NEAR, n.rt + NEAR, 1, "", null), rt: n.rt };
          if (mine !== token) return;
          if (d) { rt = d.rt; slider(); over(); }      // the line lands on the scan shown
        }
        if (mine !== token || !section.isConnected) return;
        shown = d?.mz?.length ? d : null;
        said.textContent = shown ? "" : t("none");
        canvas.hidden = !shown;
        heading();
        paint();
      } catch (error) {
        if (mine !== token) return;
        shown = null; canvas.hidden = true;
        heading();
        said.textContent = t("failed") + " " + U.reason(error);
      }
    }

    /** The chromatogram says its time to the keys and the screen reader. */
    function slider() {
      box.setAttribute("aria-valuenow", rt.toFixed(3));
      box.setAttribute("aria-valuetext", rt.toFixed(2) + NB + "min");
    }
    /** The time under the pointer and the mark within reach of it. @param {PointerEvent | MouseEvent} e */
    function under(e) {
      const svg = drawn(), at = svg?.at;
      if (!at) return null;
      const r = svg.getBoundingClientRect(), view = svg.viewBox?.baseVal, k = view?.width ? view.width / r.width : 1, x = (e.clientX - r.left) * k, y = (e.clientY - r.top) * k;
      const left = at.X(at.from), right = at.X(at.to), time = at.from + (Math.min(right, Math.max(left, x)) - left) / (right - left || 1) * (at.to - at.from);
      let hit = null, best = REACH;
      for (const [trace, list] of marks) for (const m of list) {
        if (m.rt < at.from || m.rt > at.to) continue;
        const p = place(at, trace, m), far = Math.hypot(p.x - x, p.y - 4 - y);
        if (far < best) { best = far; hit = { trace, m }; }
      }
      return { time, hit, inside: x >= left - REACH && x <= right + REACH };
    }

    /** Takes the chromatogram: `figure` is its box, whose figure is drawn again at each width. @param {HTMLElement} figure */
    function listen(figure) {
      box = figure;
      if (!most) return;
      box.tabIndex = 0;
      box.classList.add("flow-pick");
      box.setAttribute("role", "slider");
      box.setAttribute("aria-label", t("cursor"));
      box.setAttribute("aria-valuemin", String(Math.min(...usable.map(x => x.rt[0]))));
      box.setAttribute("aria-valuemax", String(Math.max(...usable.map(x => x.rt[x.rt.length - 1]))));
      slider();
      box.addEventListener("pointermove", e => { if (e.pointerType === "mouse") over(under(e)?.time ?? null); });
      box.addEventListener("pointerleave", () => over());
      box.addEventListener("click", e => {
        const p = under(e);
        if (!p?.inside) return;
        if (p.hit) show(p.hit.m.rt, p.hit.trace, p.hit.m); else show(p.time);
      });
      box.addEventListener("keydown", e => {
        const i = near(chosen.rt, rt), last = chosen.rt.length - 1, step = /** @type {Record<string, number>} */ ({ ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1, PageDown: -10, PageUp: 10, Home: -last, End: last })[e.key];
        if (step == null && e.key !== "Enter" && e.key !== " ") return;
        e.preventDefault(); e.stopPropagation();
        show(step == null ? rt : chosen.rt[Math.min(last, Math.max(0, i + step))]);
      });
      new ResizeObserver(() => over()).observe(box);
      Promise.all(usable.map(async x => marks.set(x, await fragmented(x).catch(() => [])))).then(() => { over(); if (!section.hidden) heading(); });
    }

    // zoom of the m/z axis: a drag (mouse or finger) keeps the stretch, the keys move, widen or narrow it
    const range = () => (canvas.dataset.range || "0 1").split(" ").map(Number);
    const mzAt = (/** @type {number} */ clientX) => { const [a, b] = range(), r = canvas.getBoundingClientRect(), w = r.width - M.l - M.r; return a + Math.min(1, Math.max(0, (clientX - r.left - M.l) / w)) * (b - a); };
    const scale = (/** @type {number} */ by, /** @type {number} */ about) => { const [a, b] = range(); zoom = [Math.max(0, about - (about - a) * by), about + (b - about) * by]; if (zoom[1] - zoom[0] < 0.05) zoom = [about - 0.025, about + 0.025]; paint(); };
    let from = /** @type {number | null} */ (null);
    canvas.addEventListener("pointerdown", e => { if (e.button) return; from = e.clientX; canvas.setPointerCapture(e.pointerId); });
    canvas.addEventListener("pointercancel", () => { from = null; });
    canvas.addEventListener("pointerup", e => {
      if (from == null) return;
      const a = mzAt(from), b = mzAt(e.clientX), far = Math.abs(e.clientX - from);
      from = null;
      if (far < DRAG || Math.abs(b - a) < 0.05) return;
      zoom = [Math.min(a, b), Math.max(a, b)];
      paint();
    });
    canvas.addEventListener("dblclick", () => { zoom = null; paint(); });
    canvas.addEventListener("keydown", e => {
      const [a, b] = range(), mid = (a + b) / 2, step = (b - a) / 5;
      if (e.key === "+" || e.key === "=") scale(0.6, mid);
      else if (e.key === "-") scale(1 / 0.6, mid);
      else if (e.key === "ArrowLeft" || e.key === "ArrowRight") { const by = e.key === "ArrowLeft" ? -step : step; zoom = [a + by, b + by]; paint(); }
      else if (e.key === "0" || (e.key === "Escape" && zoom)) { zoom = null; paint(); }
      else return;
      e.preventDefault(); e.stopPropagation();
    });
    new ResizeObserver(() => paint()).observe(canvas);

    return { section, listen, hint: t("hint") };
  }
  U.scan = { create };
})();
