// @ts-check
// How each signal of a run goes over time and what stands behind a product: the class of its course (kinetic-class/1) or, without one, its trend (trend/1), the evidence that supports the link to the
// molecule (pillars/1) and the values to check (plausible/1). Columns, tabs and words of the results; every verdict is the engine's (flow/auto_tp_judge.rs, flow/auto_rows.rs).
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node } = U;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.course.${key}`, params);

  /** @type {Record<string, string>} */
  const CLASS = { rising: "rises", bell: "both", decreasing: "falls" };
  /** @type {Record<string, string>} */
  const TREND = { rising: "rises", falling: "falls", flat: "steady" };
  /** Why a class is `background`, the first that fits. @type {[string, string][]} */
  const FLAT = [["blank_level", "blank"], ["dark_level", "dark"], ["below_pseudocount", "weak"], ["present_at_t0", "little"], ["flat", "little"]];
  /** The key of the word for the course of a row; "" when the run says nothing of it. @param {any} kin @param {any} trend @param {any} row */
  function wordOf(kin, trend, row) {
    if (!kin || kin.class === "unavailable") return TREND[trend?.direction] || "";
    if (CLASS[kin.class]) return CLASS[kin.class];
    if (row.tp === "parent") return "";      // the molecule was there at the start: that is no news
    const why = kin.by_condition.find((/** @type {any} */ c) => c.condition === kin.condition)?.reasons || [];
    return FLAT.find(([reason]) => why.includes(reason))?.[1] || "unclear";
  }

  /** What one piece of evidence says, in words. @type {Record<string, (x: any) => string>} */
  const WHY = {
    cosine: x => t("cosine", { v: x.cos_mod.toFixed(2) }), shared_peaks: x => t("shared", { n: x.equal + x.shifted + x.losses }), little_in_common: () => t("apart"),
    same_side: x => t(x.observed === "more_polar" ? "earlier" : "later"), other_side: x => t(x.observed === "more_polar" ? "earlierNot" : "laterNot"),
    rises_as_parent_decays: () => t("risesAs"), does_not_rise: () => t("risesNot"),
  };
  /** The evidence that says something of the link. @param {any} pillars a row of pillars/1 @returns {{ name: string, against: boolean, why: string }[]} */
  const linkOf = pillars => !pillars ? [] : ["ms2", "rt", "kinetics"].filter(k => pillars[k].sign !== "no_data")
    .map(k => ({ name: t(k), against: pillars[k].sign === "against", why: WHY[pillars[k].reason]?.(pillars[k]) || "" }));
  /** @param {{ name: string, against: boolean }} x */
  const said = x => x.against ? t("not", { name: x.name }) : x.name;

  /** The report of a step of the run. @param {any[]} files of the group @param {string} sign */
  const read = (files, sign) => JSON.parse(files.find(f => /\.json$/.test(f.name) && f.text.startsWith(`{"schema":"${sign}"`))?.text || "null");
  /** What the run says of each row. @param {any[]} files of the group @param {any[]} rows of the table, in its order
   * @returns {(row: any) => { course: string, half: number | null, link: { name: string, against: boolean, why: string }[], odd: string[] }} */
  function found(files, rows) {
    const kin = read(files, "kinetic-class/1")?.rows || [], trend = read(files, "trend/1")?.rows || [], links = new Map((read(files, "pillars/1")?.rows || []).map((/** @type {any} */ r) => [r.id, r])), odd = new Map();
    for (const c of read(files, "plausible/1")?.checks || []) for (const id of c.rows) odd.set(id, [...odd.get(id) || [], c.id]);
    // both files have a line for each row of the table they read, in its order; the m/z and the RT say whether it is this table
    const at = (/** @type {any[]} */ list, /** @type {any} */ row, /** @type {number} */ i) => { const r = list[i]; return r && U.rows.same({ mz: r.mz, rt: r.rt_min }, row) ? r : undefined; };
    const all = new Map(rows.map((row, i) => { const k = at(kin, row, i); return [row, { course: wordOf(k, at(trend, row, i), row), half: k?.t_half_min ?? null, link: linkOf(links.get(row.id)), odd: odd.get(row.id) || [] }]; }));
    return row => all.get(row) || { course: "", half: null, link: [], odd: [] };
  }

  /** The columns of the table that have something to say. @param {any[]} rows @param {(row: any) => any} of `found` @returns {{ head: HTMLElement, cell: (row: any) => HTMLElement }[]} */
  function columns(rows, of) {
    const head = (/** @type {string} */ key) => node("th", t(key)), all = [];
    if (rows.some(r => of(r).course)) all.push({ head: head("title"), cell: (/** @type {any} */ r) => node("td", of(r).course ? t(of(r).course) : "") });
    if (rows.some(r => of(r).link.length)) all.push({
      head: head("link"),
      cell: (/** @type {any} */ r) => Object.assign(node("td", of(r).link.map(said).join(", ")), { title: of(r).link.map((/** @type {any} */ x) => x.name + ": " + x.why).join("; ") }),
    });
    return all;
  }
  /** The values to check of a row, under its name. @param {any} x of `found` @returns {HTMLElement | null} */
  const line = x => x.odd.length ? node("small", x.odd.map((/** @type {string} */ id) => t("odd." + id)).join(", ")) : null;
  /** The evidence of the link with its reasons, for the page of a compound. @param {any} x of `found` */
  const words = x => x.link.map((/** @type {any} */ one) => said(one) + (one.why ? " (" + one.why + ")" : "")).join(", ");
  /** The tabs of the table: the word and the rows of each. @param {any[]} files of the group @returns {[string, (x: any) => boolean][]} */
  const tabs = files => [...["rises", "both", "falls"].map(k => /** @type {[string, (x: any) => boolean]} */ ([t("tab." + k), x => x.course === k])),
    [t(read(files, "plausible/1")?.checks.some((/** @type {any} */ c) => c.count > c.rows.length) ? "tab.first" : "tab.odd"), x => x.odd.length > 0]];      // a check names its first rows only
  /** Keep original file indices across sorting and repeated injections. @param {any[]} files @param {any[]} cells @param {any[]} [parent] */
  function series(files, cells, parent) {
    /** @type {Map<number, any[]>} */
    const groups = new Map();
    for (const f of files) if (Number.isFinite(f.time)) {
      if (!groups.has(f.time)) groups.set(f.time, []);
      groups.get(f.time)?.push(f);
    }
    return [...groups].map(([time, group]) => {
      const mean = (/** @type {any[]} */ source) => {
        const values = group.map(f => source[f.i]?.area).filter(Number.isFinite);
        return values.length ? values.reduce((a, b) => a + b) / values.length : null;
      };
      // A baseline is a drawing coordinate only. Never include it in a replicate mean.
      const area = mean(cells), ref = parent ? mean(parent) : null;
      const absent = (/** @type {any[]} */ source) => group.every(f => source[f.i]?.state === "absent" && source[f.i].area === null);
      return { time, area, parent: ref, plotted: area ?? (absent(cells) ? 0 : null), reference: ref ?? (parent && absent(parent) ? 0 : null),
        readings: group.map(f => ({ file: f.file, area: cells[f.i]?.area, parent: parent?.[f.i]?.area, state: cells[f.i]?.state, parentState: parent?.[f.i]?.state })) };
    });
  }

  /** One curve for each experiment of samples/1, so two time courses at the same times never make one mean. A time zero without an experiment is the start of all of them;
   * with one experiment, or none, there is one curve with no name. @param {any[]} files @param {any[]} cells @param {any[] | undefined} parent @param {string} [samples] @returns {{ name: string, points: any[] }[]} */
  function curves(files, cells, parent, samples) {
    const of = new Map(((samples && JSON.parse(samples).samples) || []).map((/** @type {any} */ s) => [s.file, s]));
    /** @type {Map<string, { name: string, files: any[] }>} */
    const named = new Map();
    const rest = [];
    for (const f of files) if (Number.isFinite(f.time)) {
      const s = of.get(f.file), name = s?.series || s?.experiment_id || "", key = name && JSON.stringify([s.experiment_id || "", s.series || ""]);
      if (!key) rest.push(f);
      else if (named.has(key)) named.get(key)?.files.push(f);
      else named.set(key, { name, files: [f] });
    }
    const others = rest.filter(f => f.time !== 0);
    if (named.size + (others.length ? 1 : 0) < 2) return [{ name: "", points: series(files, cells, parent) }];
    const zero = rest.filter(f => f.time === 0), list = [...named.values()].sort((a, b) => a.name.localeCompare(b.name, "en", { numeric: true })).map(e => ({ name: e.name, files: [...zero, ...e.files] }));
    if (others.length) list.push({ name: I18N.t("flow.trend.unnamed"), files: [...zero, ...others] });
    return list.map(e => ({ name: e.name, points: series(e.files, cells, parent) }));
  }

  /** The times of the curves, each once: the places the inspector steps through. One curve keeps its own points. @param {{ name: string, points: any[] }[]} list @returns {any[]} */
  function merge(list) {
    if (list.length === 1) return list[0].points;
    const times = [...new Set(list.flatMap(c => c.points.map(p => p.time)))].sort((a, b) => a - b);
    return times.map(time => {
      const parts = list.flatMap(c => c.points.filter(p => p.time === time).map(point => ({ name: c.name, point })));
      return { time, parts, readings: parts.flatMap(x => x.point.readings) };
    });
  }

  /** The colour and dashes of curve `i` of `n`: the colour alone never tells two experiments apart. @param {number} i @param {number} n @returns {{ colour: string, dash: string, key: string }} */
  const look = (i, n) => n < 2 ? { colour: "var(--accent)", dash: "", key: "solid" } : {
    colour: typeof PAL === "undefined" ? "var(--accent)" : PAL[i % PAL.length], dash: ["", "7 3", "2 3", "10 3 2 3"][i % 4], key: ["solid", "dashed", "dotted", "double"][i % 4] };

  /** The names of the experiments with their line, for a chart that has more than one. @param {{ name: string }[]} list @returns {HTMLElement | null} */
  function legend(list) {
    if (list.length < 2) return null;
    const box = node("span");
    box.className = "flow-keys";
    for (const [i, c] of list.entries()) {
      const mark = document.createElement("i"), { colour, key } = look(i, list.length), item = node("span", c.name);
      mark.className = "key-line";
      mark.setAttribute("aria-hidden", "true");
      mark.style.borderTop = `${key === "double" ? 4 : 2}px ${key} ${colour}`;
      item.prepend(mark);
      box.append(item);
    }
    return box;
  }

  /** The measured point with the largest area, with the name of its curve. @param {{ name: string, points: any[] }[]} list @returns {any} */
  function tallest(list) {
    let best = null;
    for (const c of list) for (const p of c.points) if (Number.isFinite(p.area) && (!best || p.area > best.area)) best = { ...p, name: c.name };
    return best;
  }

  /** The curves of the small chart of a table row: a line and its points for each experiment, the points marked with their time in `points` (the inspector finds them).
   * @param {SVGElement} svg @param {SVGElement} plot @param {{ name: string, points: any[] }[]} list @param {any[]} points @param {(p: any) => number} x @param {(a: number) => number} y
   * @param {(tag: string, at: Record<string, string | number>) => any} mark */
  function spark(svg, plot, list, points, x, y, mark) {
    for (const [i, c] of list.entries()) {
      const { colour, dash } = look(i, list.length);
      for (const part of segments(c.points, "plotted")) {
        const run = mark("polyline", { points: part.map((/** @type {any} */ p) => x(p).toFixed(1) + "," + y(p.plotted).toFixed(1)).join(" ") });
        Object.assign(run.style, { stroke: colour, strokeDasharray: dash });
        plot.append(run);
      }
    }
    for (const [i, c] of list.entries()) {
      const { colour } = look(i, list.length);
      for (const p of c.points) {
        const dot = mark("circle", { cx: (x(p) / .96).toFixed(1) + "%", cy: y(p.plotted ?? 0), r: p.area == null ? 2.5 : 2 });
        dot.style.fill = colour;
        dot.dataset.at = String(points.findIndex(q => q.time === p.time));
        svg.append(marker(dot, p, colour));
      }
    }
  }

  /** Where the dark ends on the time axis of `points`, from the confirmed phases of samples/1; null without both sides or when they overlap.
   * @param {any[]} points @param {string} samples */
  function boundary(points, samples) {
    const side = new Map();
    for (const s of (samples && JSON.parse(samples).samples) || []) {
      if (!s.phase_confirmed) continue;
      if (["initial", "adsorption", "adsorbed"].includes(s.phase)) side.set(s.file, "dark");
      else if (s.phase === "light") side.set(s.file, "light");
    }
    const at = (/** @type {string} */ which) => points.filter(p => p.readings?.some((/** @type {any} */ r) => side.get(r.file) === which)).map(p => p.time);
    const dark = at("dark"), light = at("light");
    if (!dark.length || !light.length) return null;
    const end = Math.max(...dark), start = Math.min(...light);
    return end <= start ? (end + start) / 2 : null;
  }

  /** The dark part of a small time course, shaded behind its line, and said in the chart's name. `x` places a time in the plot, `height` is its baseline.
   * @param {SVGElement} svg @param {SVGElement} plot @param {any[]} points @param {string} samples @param {string} unit @param {(p: any) => number} x @param {number} height */
  function shade(svg, plot, points, samples, unit, x, height) {
    const edge = boundary(points, samples);
    if (edge == null) return;
    svg.setAttribute("aria-label", svg.getAttribute("aria-label") + ". " + I18N.t("flow.trend.dark", { at: Number(edge.toPrecision(4)), unit }));
    const from = x(points[0]), rect = document.createElementNS("http://www.w3.org/2000/svg", "rect");
    for (const [k, v] of Object.entries({ x: from, y: 0, width: Math.max(0, x({ time: edge }) - from), height, style: "fill: var(--muted); fill-opacity: .12; stroke: none" })) rect.setAttribute(k, String(v));
    plot.append(rect);
  }

  /** @param {any} p @param {boolean} [ref] */
  function missing(p, ref = false) {
    const absent = ref ? p.reference === 0 || (p.parentState === "absent" && p.parent === null) : p.plotted === 0 || (p.state === "absent" && p.area === null);
    return I18N.t(absent ? "flow.report.emerging.not_detected" : "flow.trend.missing");
  }

  /** @param {SVGElement} dot @param {any} p @param {string} [colour] of its curve */
  function marker(dot, p, colour = "var(--accent)") {
    if (p.area == null) {
      dot.style.fill = "var(--panel)";
      dot.setAttribute("stroke", p.plotted == null ? "var(--muted)" : colour);
      dot.setAttribute("stroke-width", "1.5");
      if (p.plotted == null) dot.setAttribute("stroke-dasharray", "2 2");
    }
    return dot;
  }

  /** Break lines at unmeasured times. @param {any[]} points @param {string} key @returns {any[][]} */
  function segments(points, key) {
    /** @type {any[][]} */
    const parts = [[]];
    for (const p of points) {
      if (p[key] == null) parts.push([]);
      else parts[parts.length - 1].push(p);
    }
    return parts.filter(part => part.length > 1);
  }

  /** The words of a time: the mean and every replicate, of each experiment there. @param {any} p @param {string} unit @param {boolean} parent @returns {string} */
  function detail(p, unit, parent) {
    const area = (/** @type {number | null} */ v) => v == null ? null : Math.abs(v) >= 1000 ? I18N.sciE(v) : String(Number(v.toPrecision(4)));
    const values = (/** @type {any} */ r) => (area(r.area) ?? missing(r)) + (parent ? " · " + I18N.t("flow.trend.parent", { value: area(r.parent) ?? missing(r, true) }) : "");
    const one = (/** @type {any} */ q, /** @type {string} */ name) => {
      const label = I18N.t(q.readings.length > 1 ? "flow.trend.mean" : "flow.trend.area", { value: values(q) });
      return [(name ? name + ": " : "") + q.time + " " + unit + " · " + label, ...q.readings.map((/** @type {any} */ r) => r.file + " · " + values(r))].join("\n");
    };
    return p.parts ? p.parts.map((/** @type {any} */ x) => one(x.point, x.name)).join("\n") : one(p, "");
  }

  /** One inspector across the table and the expanded graph, inside the active dialog.
   * @param {SVGElement} svg @param {any[]} points @param {string} unit @param {(p:any)=>number} fraction @param {boolean} [parent]
   * @param {(p: any, unit: string, parent: boolean) => string} [say] the words of a point */
  function inspect(svg, points, unit, fraction, parent = false, say = detail) {
    const tip = document.createElement("div");
    tip.className = "flow-point";
    tip.id = "flow-point-detail";
    tip.setAttribute("role", "status");
    svg.tabIndex = 0;
    svg.classList.add("flow-inspect");
    svg.setAttribute("aria-keyshortcuts", "ArrowLeft ArrowRight Home End Escape");
    let index = 0;
    const unmark = () => { for (const dot of svg.querySelectorAll(".flow-current")) dot.classList.remove("flow-current"); };
    const close = () => {
      tip.remove();
      svg.removeAttribute("aria-describedby");
      unmark();
      if (dismiss === close) dismiss = null;
    };
    /** @param {number} n */
    function show(n) {
      if (tip.isConnected && index === n) return;
      if (dismiss !== close) {
        dismiss?.();
        dismiss = close;
        (svg.closest(".flow-one,dialog") || document.body).append(tip);
        svg.setAttribute("aria-describedby", tip.id);
      }
      unmark();
      index = n;
      const p = points[n], box = svg.getBoundingClientRect();
      for (const dot of svg.querySelectorAll(`circle[data-at="${n}"]`)) dot.classList.add("flow-current");
      tip.textContent = say(p, unit, parent);
      tip.scrollTop = 0;
      // Bounding boxes include CSS zoom. Percentages keep the offset in viewport coordinates.
      const { width, height } = tip.getBoundingClientRect();
      const left = box.left + fraction(p) * box.width - width / 2;
      const top = box.top >= height + 4 ? box.top - height : Math.min(box.bottom, innerHeight - height - 4);
      tip.style.left = 100 * Math.max(4, Math.min(left, innerWidth - width - 4)) / innerWidth + "%";
      tip.style.top = 100 * Math.max(4, top) / innerHeight + "%";
    }
    /** @param {MouseEvent} e */
    function nearest(e) {
      const box = svg.getBoundingClientRect(), at = (e.clientX - box.left) / box.width;
      const distance = (/** @type {number} */ i) => Math.abs(fraction(points[i]) - at);
      show(points.reduce((best, _, i) => distance(i) < distance(best) ? i : best, 0));
    }
    svg.onpointermove = e => { if (e.pointerType !== "touch") nearest(e); };
    svg.onclick = e => { e.stopPropagation(); if (e.detail) nearest(e); else show(index); };
    svg.onfocus = () => show(index);
    svg.onblur = close;
    svg.onpointerleave = e => { if (e.pointerType !== "touch" && e.relatedTarget !== tip) close(); };
    tip.onpointerleave = e => { if (e.pointerType !== "touch") close(); };
    svg.onkeydown = e => {
      if (e.altKey || e.ctrlKey || e.metaKey) return;
      const last = points.length - 1;
      const next = new Map([["ArrowLeft", Math.max(0, index - 1)], ["ArrowRight", Math.min(last, index + 1)], ["Home", 0], ["End", last], ["Enter", index]]).get(e.key);
      if (next != null) { e.preventDefault(); e.stopPropagation(); show(next); }
    };
  }
  /** @type {(() => void) | null} */
  let dismiss = null;
  window.addEventListener("keydown", e => {
    if (e.key === "Escape" && dismiss) { e.preventDefault(); e.stopPropagation(); dismiss(); }
  }, true);
  window.addEventListener("pointerdown", e => { if (!(e.target instanceof Element && e.target.closest(".flow-point"))) dismiss?.(); }, true);
  window.addEventListener("scroll", e => { if (!(e.target instanceof Element && e.target.closest(".flow-point"))) dismiss?.(); }, true);
  window.addEventListener("resize", () => dismiss?.());

  U.course = { series, curves, merge, look, legend, tallest, spark, boundary, shade, segments, marker, missing, inspect, found, columns, line, words, tabs };
})();
