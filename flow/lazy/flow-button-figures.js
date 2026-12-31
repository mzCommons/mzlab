// @ts-check
// The figures of the page of one compound (flow-button-compound.js): the chromatogram of every sample, the area over time, the isotopes and the MS2 against the one of the molecule.
// Each one is drawn at the width of its box, so its text keeps one size, and again when the width changes. The numbers come from the engine; nothing is computed here but the places.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const NS = "http://www.w3.org/2000/svg", GAP = 12, BOTTOM = 34;
  /** Fragments that moved with the change of the molecule. */
  const MOVED = "var(--flow-moved)";
  /** @param {string} tag @param {Record<string, string | number>} at @param {string} [text] */
  function el(tag, at, text) {
    const e = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(at)) e.setAttribute(k, String(typeof v === "number" ? Number(v.toFixed(2)) : v));
    if (text != null) e.textContent = text;
    return e;
  }
  /** 2.0E+06 @param {number} v */
  const sci = v => v ? v.toExponential(1).replace(/e([+-])(\d)$/, "E$10$2").replace("e", "E") : "0";
  /** Round values from `from` to `to`, about `n` of them. @param {number} from @param {number} to @param {number} n */
  function ticks(from, to, n) {
    const raw = (to - from) / n || 1, unit = 10 ** Math.floor(Math.log10(raw)), step = unit * ([1, 2, 5].find(k => k * unit >= raw * .99) || 10), out = [];
    for (let k = Math.ceil(from / step - 1e-9); k * step <= to + step * 1e-6; k++) out.push(Number((k * step).toPrecision(10)));
    return out;
  }
  /** An empty plot with its axes. @param {{ w: number, h: number, left: number, x: number[], y: number[], xs: number[], ys?: number[], unit?: string, xText?: (v: number) => string, yText?: (v: number) => string, label: string }} o */
  function plot({ w, h, left, x, y, xs, ys = [], unit, xText = String, yText = String, label }) {
    const svg = el("svg", { width: w, height: h, viewBox: `0 0 ${w} ${h}`, role: "img", "aria-label": label });
    const X = (/** @type {number} */ v) => left + (v - x[0]) / (x[1] - x[0] || 1) * (w - left - GAP), Y = (/** @type {number} */ v) => h - BOTTOM - (v - y[0]) / (y[1] - y[0] || 1) * (h - GAP - BOTTOM);
    for (const v of ys) svg.append(el("path", { d: `M${left} ${Y(v).toFixed(1)}H${w - GAP}`, class: "grid" }), el("text", { x: left - 7, y: Y(v) + 4, "text-anchor": "end" }, yText(v)));
    svg.append(el("path", { d: `M${left} ${h - BOTTOM}H${w - GAP}`, class: "axis" }));
    for (const v of xs) svg.append(el("text", { x: X(v), y: h - BOTTOM + 15, "text-anchor": "middle" }, xText(v)));
    if (unit) svg.append(el("text", { x: w - GAP, y: h - 4, "text-anchor": "end" }, unit));
    return { svg, X, Y };
  }
  const line = (/** @type {number[][]} */ points, /** @type {string} */ colour, more = {}) => el("polyline", { points: points.map(p => p[0].toFixed(1) + "," + p[1].toFixed(1)).join(" "), stroke: colour, class: "line", ...more });

  /** A signal beside the peak of the row goes over the top of the plot when it is more than this many times larger: on its scale the peak would be a flat line. */
  const LARGER = 3;
  let clips = 0;
  const BAR = 4;      // the height one sample's window takes under the baseline
  /** The signal of the row in every sample, with the window each area was integrated over (without one, the edges of the row's peak). @param {number} w @param {number} h @param {{ name: string, colour: string, rt: number[], y: number[], lo?: number | null, hi?: number | null }[]} traces @param {{ apexRt: number | null, lo: number | null, hi: number | null }} peak */
  function signal(w, h, traces, peak) {
    const all = traces.filter(t => t.rt.length > 1), from = Math.min(...all.map(t => t.rt[0])), to = Math.max(...all.map(t => t.rt[t.rt.length - 1]));
    let high = 0, at = 0, own = 0;      // the largest point of the plot, its time, and the largest one in the peak of the row
    for (const t of all) for (const [i, rt] of t.rt.entries()) {
      const v = t.y[i] || 0;
      if (v > high) { high = v; at = rt; }
      if (peak.lo != null && peak.hi != null && rt >= peak.lo && rt <= peak.hi) own = Math.max(own, v);
    }
    const cut = own > 0 && high > own * LARGER, top = Math.max(1, cut ? own : high), over = cut ? I18N.t("flow.one.chart.over", { rt: at.toFixed(2), height: sci(high) }) : "";
    const said = [peak.apexRt != null && I18N.t("flow.one.chart.apex", { rt: peak.apexRt.toFixed(2) }), peak.lo != null && peak.hi != null && I18N.t("flow.one.chart.edges", { from: peak.lo.toFixed(2), to: peak.hi.toFixed(2) }), over].filter(Boolean).join(", ");
    const windows = all.filter(t => t.lo != null && t.hi != null), strip = windows.length ? windows.length * BAR + 2 : 0, high_ = top * 1.14;
    const { svg, X, Y } = plot({ w, h: h + strip, left: 62, x: [from, to], y: [-high_ * strip / (h - GAP - BOTTOM), high_], xs: ticks(from, to, w / 90), ys: ticks(0, top, 4), unit: "RT (min)", yText: sci, label: I18N.t("flow.one.chart.signal") + (said ? ": " + said : "") });
    for (const [i, t] of windows.entries()) {
      const a = X(Math.max(from, Number(t.lo))), bar = el("rect", { x: a, y: h - BOTTOM + 2 + i * BAR, width: Math.max(1, X(Math.min(to, Number(t.hi))) - a), height: BAR - 1, fill: t.colour, class: "window" });
      bar.append(el("title", {}, I18N.t(t.da ? "flow.one.chart.windowDa" : "flow.one.chart.window", { name: t.name, from: Number(t.lo).toFixed(2), to: Number(t.hi).toFixed(2), da: t.da })));
      svg.append(bar);
    }
    if (!windows.length && peak.lo != null && peak.hi != null) { const a = X(Math.max(from, peak.lo)), b = X(Math.min(to, peak.hi)); svg.prepend(el("rect", { x: a, y: GAP, width: Math.max(0, b - a), height: h - GAP - BOTTOM, class: "band" })); }
    const lines = el("g", {});
    if (cut) {
      const id = "flow-clip-" + ++clips, clip = el("clipPath", { id }), x = X(at), right = x > w - 90;
      clip.append(el("rect", { x: 62, y: GAP, width: w - 62 - GAP, height: h - GAP - BOTTOM }));
      lines.setAttribute("clip-path", `url(#${id})`);
      const mark = el("text", { x: right ? w - GAP - 4 : Math.max(66, x - 34), y: GAP - 2, "text-anchor": right ? "end" : "start", class: "over" }, "↑ " + sci(high));
      mark.append(el("title", {}, over));
      svg.append(clip, mark);
    }
    svg.append(lines);
    for (const t of all) lines.append(line(t.rt.map((r, i) => [X(r), Y(t.y[i] || 0)]), t.colour));
    // the places, for what listens to the pointer (flow-button-scan.js)
    return Object.assign(svg, { at: { X, Y, from, to, floor: h + strip - BOTTOM, ceiling: GAP } });
  }

  /** The chromatogram of one file with a dashed line at some heights, for the choice of a threshold. A height over the largest signal has no line.
   * @param {number} w @param {number} h @param {{ name: string, colour: string, rt: number[], y: number[] }} trace @param {number[]} heights */
  function levels(w, h, trace, heights) {
    const svg = signal(w, h, [trace], { apexRt: null, lo: null, hi: null }), { Y, ceiling } = svg.at;
    svg.setAttribute("aria-label", [trace.name, I18N.t("flow.setup.bpc"), ...heights.map(sci)].join(", "));
    for (const v of heights) if (Y(v) > ceiling) svg.append(el("path", { d: `M62 ${Y(v).toFixed(1)}H${w - GAP}`, class: "level" }), el("text", { x: w - GAP - 4, y: Y(v) - 4, "text-anchor": "end", class: "said" }, sci(v)));
    return svg;
  }

  /** The area over the times of the series, as a share of the largest area of the molecule; the molecule is dashed, on a scale of its own. Without the molecule the scale is the area.
   * @param {number} w @param {number} h @param {{ name: string, points: any[] }[]} curves one for each experiment (U.course.curves) @param {number | null} parentTop @param {string} [unit] of the times
   * @param {string} [course] localized summary from the same report as the table
   * @param {number | null} [edge] the time where the dark ends (U.course.boundary) */
  function overTime(w, h, curves, parentTop, unit = "min", course = "", edge = null) {
    const points = U.course.merge(curves), own = curves.flatMap(c => c.points);
    const times = points.map((/** @type {any} */ p) => p.time), share = (/** @type {number} */ a) => parentTop ? a / parentTop * 100 : a, top = Math.max(...own.filter(p => p.area != null).map(p => share(p.area))) * 1.1 || 1, ys = ticks(0, top, 4);
    // times too close to be written side by side keep the first one
    const room = (w - 80) / (times[times.length - 1] - times[0] || 1), xs = times.filter((/** @type {number} */ t, /** @type {number} */ i) => i === 0 || i === times.length - 1 || (t - times[i - 1]) * room > 24 && (times[times.length - 1] - t) * room > 24);
    const said = (/** @type {{ name: string, points: any[] }} */ c) => (curves.length > 1 ? c.name + ": " : "") + c.points.map(p => p.time + " " + unit + " " + (p.area == null ? U.course.missing(p) : parentTop ? share(p.area).toFixed(1) + "%" : p.area.toPrecision(4))).join(", ");
    const { svg, X, Y } = plot({ w, h, left: parentTop ? 52 : 62, x: [times[0], times[times.length - 1]], y: [0, top], xs, ys, unit: I18N.t("flow.one.time", { unit }), yText: v => parentTop ? v + "%" : sci(v), label: I18N.t("flow.one.chart.time") + ": " + curves.map(said).join("; ") });
    if (course) {
      svg.prepend(el("desc", {}, course));
      svg.setAttribute("aria-description", course);
    }
    if (edge != null) {
      const dark = I18N.t("flow.trend.dark", { at: Number(edge.toPrecision(4)), unit });
      svg.setAttribute("aria-label", svg.getAttribute("aria-label") + ". " + dark);
      const [from, to, low, high] = [X(times[0]), X(edge), Y(0), Y(top)];
      svg.append(el("rect", { x: from, y: high, width: Math.max(0, to - from), height: low - high, fill: "var(--muted)", "fill-opacity": .08 }),
        line([[to, low], [to, high]], "var(--muted)", { "stroke-dasharray": "2 3" }),
        el("text", { x: to - 3, y: high + 10, "text-anchor": "end", fill: "var(--muted)", "font-size": 11 }, I18N.t("flow.trend.darkWord")),
        el("text", { x: to + 3, y: high + 10, fill: "var(--muted)", "font-size": 11 }, I18N.t("flow.trend.lightWord")));
    }
    // the molecule keeps one scale for all the experiments, so its curves compare
    const most = Math.max(...own.map(p => p.parent ?? 0));
    for (const [i, c] of curves.entries()) {
      const look = U.course.look(i, curves.length), dots = curves.length > 1 ? { "stroke-dasharray": "1 3", "stroke-opacity": .8 } : { "stroke-dasharray": "4 4" };
      if (most > 0) for (const part of U.course.segments(c.points, "reference")) svg.append(line(part.map((/** @type {any} */ p) => [X(p.time), Y(p.reference / most * top * .97)]), curves.length > 1 ? look.colour : "var(--muted)", dots));
      for (const part of U.course.segments(c.points, "plotted")) svg.append(line(part.map((/** @type {any} */ p) => [X(p.time), Y(share(p.plotted))]), look.colour, { "stroke-width": 2, ...look.dash && { "stroke-dasharray": look.dash } }));
    }
    for (const [i, c] of curves.entries()) {
      const { colour } = U.course.look(i, curves.length);
      for (const p of c.points) {
        const dot = U.course.marker(el("circle", { cx: X(p.time), cy: Y(share(p.plotted ?? 0)), r: 3.2, fill: colour }), p, colour);
        dot.dataset.at = String(times.indexOf(p.time));
        svg.append(dot);
      }
    }
    U.course.inspect(svg, points, unit, (/** @type {any} */ p) => X(p.time) / w, most > 0);
    return svg;
  }

  /** Measured and expected isotopes of a formula. @param {number} w @param {number} h @param {any[]} sticks of iso-fit/1 */
  function isotopes(w, h, sticks) {
    const name = (/** @type {number} */ k) => k ? "M+" + k : "M", rows = sticks.map(s => ({ at: s.off, seen: s.found ? s.rel_obs : 0, due: s.rel_theo })), last = rows[rows.length - 1].at;
    const { svg, X, Y } = plot({ w, h, left: 8, x: [-.6, last + .6], y: [0, 112], xs: rows.map(r => r.at), xText: name, label: I18N.t("flow.one.isotopes") + ": " + rows.map(r => I18N.t("flow.one.chart.isotope", { name: name(r.at), seen: r.seen.toFixed(1), due: r.due.toFixed(1) })).join(", ") });
    for (const r of rows) {
      const bar = (/** @type {number} */ v, /** @type {number} */ dx, /** @type {string} */ cls) => svg.append(el("rect", { x: X(r.at) + dx, y: Y(v), width: 14, height: Math.max(1, Y(0) - Y(v)), class: cls }));
      bar(r.seen, -16, "seen");
      bar(r.due, 2, "due");
      if (r.at) svg.append(el("text", { x: X(r.at), y: Y(Math.max(r.seen, r.due)) - 7, "text-anchor": "middle", class: "said" }, r.seen.toFixed(1) + " / " + r.due.toFixed(1) + "%"));
    }
    return svg;
  }

  /** The highest peaks get their m/z, when there is room. @param {any} svg @param {{ x: number, y: number, mz: number, high: number, loud: boolean }[]} peaks @param {number} digits @param {number} side 1 above, -1 below */
  function names(svg, peaks, digits, side) {
    const used = /** @type {number[]} */ ([]);
    for (const p of peaks.filter(q => q.high > .02).sort((a, b) => Number(b.loud) - Number(a.loud) || b.high - a.high).slice(0, 40)) {
      if (used.length > 7 || used.some(x => Math.abs(x - p.x) < 8 * digits + 24)) continue;
      used.push(p.x);
      svg.append(el("text", { x: p.x, y: p.y - side * 5 + (side < 0 ? 8 : 0), "text-anchor": "middle", class: "said" }, p.mz.toFixed(digits)));
    }
  }
  /** The MS2 of the row above and the one of the molecule below; the heights are square roots, so the small fragments show. Without the molecule the spectrum stands alone.
   * @param {number} w @param {number} h @param {any} own {mz, y} @param {any} parent {mz, y} or null @param {{ equal: number[], shifted: number[], by: number } | null} shared @param {number} digits @param {string[]} titles */
  function spectrum(w, h, own, parent, shared, digits, titles) {
    const all = [...own.mz, ...(parent ? parent.mz : [])], from = Math.min(...all), to = Math.max(...all), pad = (to - from) * .04 || 1, floor = h - BOTTOM, middle = parent ? floor / 2 : floor, tall = middle - 30;
    const { svg, X } = plot({ w, h, left: 14, x: [from - pad, to + pad], y: [0, 1], xs: ticks(from, to, w / 110), unit: "m/z", label: titles.join(", ") });
    const near = (/** @type {number} */ m, /** @type {number[]} */ list) => list.some(v => Math.abs(v - m) < (digits > 1 ? .005 : .3));
    /** @param {any} s @param {number} side */
    const draw = (s, side) => {
      const top = s.y.reduce((/** @type {number} */ a, /** @type {number} */ v) => Math.max(a, v), 0) || 1, peaks = [];
      for (const [i, mz] of s.mz.entries()) {
        const high = s.y[i] / top;
        if (high < .002) continue;
        const moved = !!shared && near(side > 0 ? mz : mz + shared.by, shared.shifted), equal = !!shared && near(mz, shared.equal), y = middle - side * Math.sqrt(high) * tall, loud = moved || equal;
        svg.append(el("path", { d: `M${X(mz).toFixed(1)} ${middle}V${y.toFixed(1)}`, stroke: moved ? MOVED : equal || !shared ? "var(--accent)" : "var(--muted)", "stroke-width": loud ? 2 : 1.2, class: loud || !shared ? "peak" : "peak quiet" }));
        peaks.push({ x: X(mz), y, mz, high, loud });
      }
      names(svg, peaks, digits, side);
    };
    draw(own, 1);
    if (parent) {
      draw(parent, -1);
      svg.append(el("path", { d: `M14 ${middle}H${w - GAP}`, class: "axis" }), el("text", { x: w - GAP, y: floor - 6, "text-anchor": "end" }, titles[1]));
    }
    return svg;
  }

  /** A formula with its numbers lowered and the charge raised. @param {number} x @param {number} y @param {string} formula @param {string} charge */
  function ion(x, y, formula, charge) {
    const text = el("text", { x, y, "text-anchor": "middle", class: "said" });
    let low = 0;
    for (const part of formula.split(/(\d+)/).filter(Boolean)) { const down = /\d/.test(part) ? 3 : 0; text.append(el("tspan", { dy: down - low, ...(down ? { class: "small" } : {}) }, part)); low = down; }
    text.append(el("tspan", { dy: -4 - low, class: "small" }, charge));
    return text;
  }
  /** The MS2 of a product over the one of its parent, each peak marked by what it says for one structure (`tp-structures/1` with its pieces). The peaks the engine did not use stay faint.
   * @param {number} w @param {number} h @param {{ raw: { mz: number[], y: number[] }, peaks: { mz: number, height: number, state: string, formula?: string }[], title: string }[]} sides the product, then the parent when it has a spectrum
   * @param {number} digits @param {string} charge @returns {{ svg: SVGElement, places: { side: number, k: number, x: number }[], middle: number }} */
  function annotated(w, h, sides, digits, charge) {
    const all = sides.flatMap(s => [...s.raw.mz, ...s.peaks.map(p => p.mz)]), from = Math.min(...all), to = Math.max(...all), pad = (to - from) * .04 || 1, floor = h - BOTTOM, two = sides.length > 1, middle = two ? floor / 2 : floor, tall = middle - 46;
    const { svg, X } = plot({ w, h, left: 14, x: [from - pad, to + pad], y: [0, 1], xs: ticks(from, to, w / 110), unit: "m/z", label: sides.map(s => s.title).join(", ") }), places = /** @type {{ side: number, k: number, x: number }[]} */ ([]);
    for (const [side, s] of sides.entries()) {
      const up = side ? -1 : 1, top = s.raw.y.reduce((a, v) => Math.max(a, v), 0) || 1, Y = (/** @type {number} */ high) => middle - up * Math.sqrt(high) * tall, used = /** @type {number[]} */ ([]);
      for (const [i, mz] of s.raw.mz.entries()) if (s.raw.y[i] / top >= .002) svg.append(el("path", { d: `M${X(mz).toFixed(1)} ${middle}V${Y(s.raw.y[i] / top).toFixed(1)}`, class: "peak unused" }));
      const drawn = s.peaks.map((p, k) => {
        const x = X(p.mz), y = Y(p.height / 100), g = el("g", { class: "tp-peak " + p.state, "data-side": side, "data-k": k });
        g.append(el("path", { d: `M${x.toFixed(1)} ${middle}V${y.toFixed(1)}`, class: "peak" }));
        if (p.state === "against") g.append(el("path", { d: `M${(x - 4).toFixed(1)} ${(y - 4).toFixed(1)}l8 8m0 -8l-8 8`, class: "peak" }));
        else if (p.state === "for") g.append(el("circle", { cx: x, cy: y, r: 3.5 }));
        svg.append(g);
        places.push({ side, k, x });
        return { p, x, y, g };
      });
      // the peaks that say most get their name first, then the highest
      const rank = (/** @type {string} */ state) => ["for", "against", "fits", "none"].indexOf(state);
      for (const { p, x, y, g } of [...drawn].filter(d => d.p.height > 2).sort((a, b) => rank(a.p.state) - rank(b.p.state) || b.p.height - a.p.height)) {
        const room = Math.max(8 * digits + 24, p.formula ? p.formula.length * 7 + 14 : 0), edge = Math.min(w - GAP - room / 2, Math.max(14 + room / 2, x));
        if (used.length > 9 || used.some(o => Math.abs(o - edge) < room)) continue;
        used.push(edge);
        svg.append(g);      // no other peak runs over a name
        const near = side ? y + 18 : y - 8;
        g.append(el("text", { x: edge, y: near, "text-anchor": "middle", class: "said" }, p.mz.toFixed(digits)));
        if (p.formula) g.append(ion(edge, side ? near + 15 : near - 14, p.formula, charge));
      }
    }
    if (two) svg.append(el("path", { d: `M14 ${middle}H${w - GAP}`, class: "axis" }));
    for (const [side, s] of (two ? sides : []).entries()) svg.append(el("text", { x: w - GAP, y: side ? floor - 6 : GAP + 4, "text-anchor": "end" }, s.title));
    return { svg, places, middle };
  }

  /** A box that holds a figure as wide as itself; `redraw` draws it again when what it shows changed. @param {(w: number) => Node} draw */
  function fluid(draw) {
    const box = Object.assign(document.createElement("div"), { redraw: () => { if (last) box.replaceChildren(draw(last)); } });
    let last = 0;
    box.className = "flow-figure";
    new ResizeObserver(() => { const w = Math.floor(box.clientWidth); if (w > 60 && w !== last) { last = w; box.replaceChildren(draw(w)); } }).observe(box);
    return box;
  }
  /** A figure as a PNG at twice its size, with the colours it has on the page. @param {SVGElement} svg @returns {Promise<Blob>} */
  async function png(svg) {
    const copy = /** @type {SVGElement} */ (svg.cloneNode(true)), from = [svg, ...svg.querySelectorAll("*")], to = [copy, ...copy.querySelectorAll("*")];
    for (const [i, e] of from.entries()) { const s = getComputedStyle(e); for (const p of ["fill", "stroke", "stroke-width", "stroke-dasharray", "opacity", "font-size", "font-family", "font-weight", "text-anchor"]) /** @type {SVGElement} */ (to[i]).style.setProperty(p, s.getPropertyValue(p)); }
    const { width, height } = svg.getBoundingClientRect(), image = new Image(), canvas = document.createElement("canvas"), g = /** @type {CanvasRenderingContext2D} */ (canvas.getContext("2d"));
    copy.setAttribute("xmlns", NS);
    copy.setAttribute("width", String(width));
    copy.setAttribute("height", String(height));
    image.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(new XMLSerializer().serializeToString(copy));
    await image.decode();
    canvas.width = width * 2;
    canvas.height = height * 2;
    let back = /** @type {Element | null} */ (svg), colour = "";
    while (back && (!colour || /^(transparent|rgba\(0, 0, 0, 0\))$/.test(colour))) { colour = getComputedStyle(back).backgroundColor; back = back.parentElement; }
    g.fillStyle = colour;
    g.fillRect(0, 0, canvas.width, canvas.height);
    g.drawImage(image, 0, 0, canvas.width, canvas.height);
    return new Promise((resolve, reject) => canvas.toBlob(b => b ? resolve(b) : reject(Error("png")), "image/png"));
  }
  U.figures = { signal, levels, overTime, isotopes, spectrum, annotated, fluid, png };
})();
