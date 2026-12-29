// @ts-check
// The three drawings of the Preview box of Flow (flow-button-degradation.js): the height of the parent along the time, the total signal of each file and the map of
// the signals that are new or gone. Plain SVG and DOM; every number comes from the engine (`flowpreview/1`). One colour for each time, with the time written too.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const SVG = "http://www.w3.org/2000/svg";
  /** The colours of the times, in order: they follow the tick colours of the design and never carry a meaning alone, every time is written. */
  const COLORS = ["#2f6fd6", "#c28a1a", "#2aa58a", "#1f7a0f", "#5b3fa8", "#c2467a", "#7a6a58", "#0e8aa3"];
  const NEW = "#c4500a", GONE = "#1c58b8";
  /** @param {string} tag @param {Record<string, string | number>} [attrs] @param {string} [text] */
  function el(tag, attrs = {}, text = "") {
    const n = document.createElementNS(SVG, tag);
    for (const [k, v] of Object.entries(attrs)) n.setAttribute(k, String(v));
    if (text) n.textContent = text;
    return n;
  }
  /** @param {number} w @param {number} h @param {string} label */
  const svg = (w, h, label) => el("svg", { viewBox: `0 0 ${w} ${h}`, role: "img", "aria-label": label, class: "flow-pv-svg" });
  /** The table of a chart under the key T of the focused chart, when the page has it (TDATI). @param {Element} node @param {string} title @param {string[]} head @param {string[][]} rows */
  function data(node, title, head, rows) {
    const T = /** @type {any} */ (window).TDATI;
    if (T) T.addButton(node, () => ({ title, head, rows, rowHeader: false }), true);
  }
  /** The colour of the time at position `i`. @param {number} i */
  const colorOf = i => COLORS[i % COLORS.length];

  /** The minutes of a time as the files show it. @param {number | null} t */
  const minutes = t => t == null ? "" : I18N.t("flow.pv.min", { n: I18N.num(t) });

  /** Parent height relative to time zero. `times`: `[{ time, files: [{ name }] }]` in time order; `pct`: name -> percent of the reference.
   * @param {HTMLElement} host @param {any[]} times @param {Map<string, number>} pct */
  function line(host, times, pct) {
    const W = 300, H = 170, L = 38, R = 12, T = 12, B = 30;
    const all = [...pct.values()], top = Math.max(100, Math.ceil(Math.max(...all, 0) / 50) * 50);
    const ts = times.map(t => t.time).filter(t => t != null), t0 = Math.min(...ts, 0), t1 = Math.max(...ts, 1);
    const x = (/** @type {number} */ t) => L + (t - t0) / (t1 - t0 || 1) * (W - L - R), y = (/** @type {number} */ v) => T + (1 - v / top) * (H - T - B);
    const s = svg(W, H, I18N.t("flow.pv.parent.label"));
    for (const v of [0, 100, ...(top > 100 ? [top] : [])]) {
      s.append(el("line", { x1: L, x2: W - R, y1: y(v), y2: y(v), class: "flow-pv-grid" }), el("text", { x: L - 4, y: y(v) + 3, "text-anchor": "end", class: "flow-pv-tick" }, v + "%"));
    }
    const path = [];
    times.forEach((t, i) => {
      if (t.time == null) return;
      const v = t.files.map((/** @type {any} */ f) => pct.get(f.name)).filter((/** @type {any} */ n) => n != null);
      if (!v.length) return;
      path.push(`${x(t.time)},${y(v.reduce((/** @type {number} */ a, /** @type {number} */ b) => a + b, 0) / v.length)}`);
      for (const n of v) s.append(el("circle", { cx: x(t.time), cy: y(n), r: 4.5, fill: colorOf(i), class: "flow-pv-dot" }));
      s.append(el("text", { x: x(t.time), y: H - 14, "text-anchor": "middle", class: "flow-pv-tick" }, I18N.num(t.time)));
    });
    if (path.length > 1) s.prepend(el("polyline", { points: path.join(" "), class: "flow-pv-line" }));
    data(s, I18N.t("flow.pv.parent"), [I18N.t("flow.pv.col.time"), I18N.t("flow.pv.col.file"), I18N.t("flow.pv.col.pct")],
      times.flatMap(t => t.files.filter((/** @type {any} */ f) => pct.has(f.name)).map((/** @type {any} */ f) => [minutes(t.time), f.name, I18N.num(pct.get(f.name), 1)])));
    host.replaceChildren(s);
  }

  /** The total signal of each file, in billions. A few files are rows with the time written; many are bars side by side, a replicate of a time next to the others.
   * @param {HTMLElement} host @param {any[]} times @param {Map<string, number>} signal counts @param {Set<string>} odd the names of the files that differ */
  function bars(host, times, signal, odd) {
    const top = Math.max(...signal.values(), 1), bn = top >= 1e8, show = (/** @type {number} */ v) => bn ? I18N.num(v / 1e9, top >= 2e10 ? 1 : 2) : I18N.num(v, 0);
    const files = times.flatMap((t, i) => t.files.map((/** @type {any} */ f, j) => ({ ...f, i, j, time: t.time, many: t.files.length > 1 }))).filter(f => signal.has(f.name));
    const cols = [I18N.t("flow.pv.col.time"), I18N.t("flow.pv.col.file"), I18N.t("flow.pv.col.signal")];
    const rows = files.map(f => [minutes(f.time), f.name, I18N.num(/** @type {number} */ (signal.get(f.name)), 0)]);
    if (files.length <= 10) {
      const box = document.createElement("div");
      box.className = "flow-pv-rows";
      for (const f of files) {
        const v = /** @type {number} */ (signal.get(f.name)), row = document.createElement("div"), bar = document.createElement("span"), name = document.createElement("span"), n = document.createElement("span");
        name.textContent = minutes(f.time) + (f.many ? " R" + (f.j + 1) : "");
        bar.style.cssText = `width:${Math.max(2, v / top * 100)}%;background:${colorOf(f.i)}`;
        bar.className = "flow-pv-bar";
        n.textContent = show(v);
        row.className = odd.has(f.name) ? "flow-pv-odd" : "";
        row.append(name, bar, n);
        box.append(row);
      }
      data(box, I18N.t("flow.pv.signal"), cols, rows);
      host.replaceChildren(box);
      return;
    }
    const W = 300, H = 120, B = 20, gap = 1, w = (W - gap * files.length) / files.length, s = svg(W, H, I18N.t("flow.pv.signal.label"));
    files.forEach((f, i) => {
      const v = /** @type {number} */ (signal.get(f.name)), h = v / top * (H - B - 4), r = el("rect", { x: i * (w + gap), y: H - B - h, width: w, height: h, fill: colorOf(f.i), class: odd.has(f.name) ? "flow-pv-odd-bar" : "" });
      r.append(el("title", {}, minutes(f.time) + " R" + (f.j + 1) + ": " + show(v)));
      s.append(r);
      if (f.j === 0) s.append(el("text", { x: i * (w + gap), y: H - 6, class: "flow-pv-tick" }, f.time == null ? "" : I18N.num(f.time)));
    });
    data(s, I18N.t("flow.pv.signal"), cols, rows);
    host.replaceChildren(s);
  }

  /** The map of the signals that one file has and the other lacks. `change`: `{ new: [{ rt, mz, height }], gone: [...] }`. A tooltip tells the minutes and the m/z; the arrows go from one to the next.
   * @param {HTMLElement} host @param {{ new: any[], gone: any[] }} change */
  function map(host, change) {
    const dots = [...change.new.map(d => ({ ...d, kind: "new" })), ...change.gone.map(d => ({ ...d, kind: "gone" }))].sort((a, b) => a.rt - b.rt);
    const W = 420, H = 180, L = 42, R = 10, T = 8, B = 30, tip = document.createElement("div");
    tip.className = "flow-pv-tip";
    tip.hidden = true;
    tip.setAttribute("role", "status");
    if (!dots.length) { host.replaceChildren(); return; }
    const rts = dots.map(d => d.rt), mzs = dots.map(d => d.mz), r0 = Math.floor(Math.min(...rts)), r1 = Math.ceil(Math.max(...rts)) || r0 + 1, m0 = Math.floor(Math.min(...mzs) / 25) * 25, m1 = Math.ceil(Math.max(...mzs) / 25) * 25 || m0 + 25;
    const x = (/** @type {number} */ v) => L + 8 + (v - r0) / (r1 - r0 || 1) * (W - L - R - 16), y = (/** @type {number} */ v) => T + 6 + (1 - (v - m0) / (m1 - m0 || 1)) * (H - T - B - 12);
    const s = svg(W, H, I18N.t("flow.pv.map.label", { new: change.new.length, gone: change.gone.length }));
    s.setAttribute("tabindex", "0");
    for (const v of [m0, Math.round((m0 + m1) / 50) * 25, m1]) s.append(el("line", { x1: L, x2: W - R, y1: y(v), y2: y(v), class: "flow-pv-grid" }), el("text", { x: L - 4, y: y(v) + 3, "text-anchor": "end", class: "flow-pv-tick" }, I18N.num(v, 0)));
    for (const v of [r0, (r0 + r1) / 2, r1]) s.append(el("text", { x: x(v), y: H - 14, "text-anchor": "middle", class: "flow-pv-tick" }, I18N.num(v, v % 1 ? 1 : 0)));
    s.append(el("text", { x: (L + W - R) / 2, y: H - 2, "text-anchor": "middle", class: "flow-pv-tick" }, I18N.t("flow.pv.rt")));
    const top = Math.max(...dots.map(d => d.height), 1), marks = dots.map(d => {
      const r = 2.6 + 3 * Math.log10(1 + d.height) / Math.log10(1 + top), c = d.kind === "new" ? el("circle", { cx: x(d.rt), cy: y(d.mz), r, fill: NEW }) : el("path", { d: `M${x(d.rt)} ${y(d.mz) - r - 1}l${r + 1} ${r + 1}l${-r - 1} ${r + 1}l${-r - 1} ${-r - 1}z`, fill: GONE });
      c.setAttribute("class", "flow-pv-pt");
      s.append(c);
      return c;
    });
    let at = -1;
    /** @param {number} i */
    const point = i => {
      for (const m of marks) m.classList.remove("flow-pv-on");
      at = i;
      if (i < 0) { tip.hidden = true; return; }
      const d = dots[i], box = s.getBoundingClientRect(), hb = host.getBoundingClientRect();
      marks[i].classList.add("flow-pv-on");
      tip.textContent = I18N.t("flow.pv.tip", { rt: I18N.num(d.rt, 1), mz: I18N.num(d.mz, d.mz % 1 ? 4 : 0) });
      tip.hidden = false;
      tip.style.left = Math.min(box.width - 110, Math.max(0, x(d.rt) * box.width / W + box.left - hb.left + 8)) + "px";
      tip.style.top = Math.max(0, y(d.mz) * box.height / H + box.top - hb.top - 38) + "px";
    };
    s.onpointermove = e => {
      const box = s.getBoundingClientRect(), px = (e.clientX - box.left) * W / box.width, py = (e.clientY - box.top) * H / box.height;
      let best = -1, near = 14 * 14;
      dots.forEach((d, i) => { const q = (x(d.rt) - px) ** 2 + (y(d.mz) - py) ** 2; if (q < near) { near = q; best = i; } });
      if (best !== at) point(best);
    };
    s.onpointerleave = () => { if (document.activeElement !== s) point(-1); };
    s.onkeydown = e => {
      const step = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
      if (e.key === "Escape") point(-1);
      if (!step) return;
      e.preventDefault();
      point(Math.max(0, Math.min(dots.length - 1, at + step)));
    };
    s.onblur = () => point(-1);
    data(s, I18N.t("flow.pv.map"), [I18N.t("flow.pv.col.change"), I18N.t("flow.pv.rt"), "m/z", I18N.t("flow.pv.col.height")],
      dots.map(d => [I18N.t(d.kind === "new" ? "flow.pv.new" : "flow.pv.gone"), I18N.num(d.rt, 2), I18N.num(d.mz, 4), I18N.num(d.height, 0)]));
    host.replaceChildren(s, tip);
  }

  U.pvDraw = { colorOf, minutes, line, bars, map, NEW, GONE };
})();
