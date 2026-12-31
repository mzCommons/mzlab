// @ts-check
// Flow: the view of formula.classes (element classes). The class table of one file comes from the samples CSV and the points of the H/C against O/C plot from the features CSV, both written by the engine:
// nothing is counted or summed here. One plot, colour by element class, size by the area in the chosen file; a point is picked by click or with the arrow keys and leads to its row. Texts: flow.classes.* keys.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (globalThis);
  const T = (/** @type {string} */ k, /** @type {any} */ p) => { const I = G.I18N; return I ? I.t(k, p) : k; };
  const W = 640, H = 420, L = 52, R = 12, TOP = 10, B = 44;
  /** classes that get a colour of their own, the ones with the most points; the others share the last one */
  const COLOURS = 6;
  const num = (/** @type {string | undefined} */ v) => (v === undefined || v === "" || !Number.isFinite(Number(v)) ? null : Number(v));
  const fx = (/** @type {number | null} */ n, /** @type {number} */ d) => (n === null ? "–" : n.toFixed(d));
  const area = (/** @type {number | null} */ n) => (n === null ? "–" : String(Number(n.toPrecision(4))));

  /** the two CSV texts → the files, their class totals and one row per feature (pure: no DOM) @param {string} featuresCsv @param {string} samplesCsv */
  F.readClasses = (featuresCsv, samplesCsv) => {
    const [head = [], ...body] = F.parseCsv(featuresCsv);
    const at = (/** @type {string} */ k) => head.indexOf(k);
    const files = /** @type {{name: string, col: number}[]} */ ([]);
    head.forEach((/** @type {string} */ h, /** @type {number} */ col) => { const m = /^datafile:([\s\S]*):area$/.exec(h); if (m) files.push({ name: m[1], col }); });
    const rows = body.map((/** @type {string[]} */ r) => ({ id: r[at("id")], status: r[at("status")], formula: r[at("formula")], cls: r[at("class")], oc: num(r[at("O/C")]), hc: num(r[at("H/C")]), candidates: num(r[at("candidates")]) || 1,
      mz: num(r[at("mz")]), rt: num(r[at("rt")]), areas: files.map(f => num(r[f.col])) }));
    const [sh = [], ...sums] = F.parseCsv(samplesCsv), s = (/** @type {string[]} */ r, /** @type {string} */ k) => r[sh.indexOf(k)] || "";
    // the engine writes the files of the two tables in the same order, each one as a run of lines with the same name
    const totals = /** @type {{classes: {cls: string, count: number, several: number, area: number | null, oc: number | null, hc: number | null}[], apart: Record<string, number>}[]} */ ([]);
    let seen = new Set();
    for (const r of sums) {
      if (!s(r, "sample")) continue;
      const key = s(r, "status") + "/" + s(r, "class");
      if (!totals.length || seen.has(key)) { totals.push({ classes: [], apart: {} }); seen = new Set(); }
      seen.add(key);
      const t = totals[totals.length - 1];
      if (s(r, "status") === "assigned") t.classes.push({ cls: s(r, "class"), count: Number(s(r, "count")), several: Number(s(r, "not_unique")), area: num(s(r, "area")), oc: num(s(r, "mean_O/C")), hc: num(s(r, "mean_H/C")) });
      else t.apart[s(r, "status")] = Number(s(r, "count"));
    }
    return { files: files.map(f => f.name), rows, totals };
  };

  /** the points of one file: a formula inside the limits, with carbon, in a feature that has an area there; sorted as the arrow keys walk them @param {any} doc @param {number} file */
  F.classPoints = (doc, file) => doc.rows.filter((/** @type {any} */ r) => (r.status === "assigned" || r.status === "first_of_several") && r.oc !== null && r.hc !== null && r.areas[file] !== null)
    .map((/** @type {any} */ r) => ({ ...r, area: r.areas[file] })).sort((/** @type {any} */ a, /** @type {any} */ b) => a.oc - b.oc || a.hc - b.hc);

  /** colour index of each class: the frequent ones first, the rest share `COLOURS` @param {any} doc @returns {Map<string, number>} */
  const colourOf = doc => {
    const n = /** @type {Map<string, number>} */ (new Map());
    for (const r of doc.rows) if (r.status === "assigned" || r.status === "first_of_several") n.set(r.cls, (n.get(r.cls) || 0) + 1);
    return new Map([...n].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).map(([c], i) => [c, Math.min(i, COLOURS)]));
  };

  /** the plot of the points of one file, without its behaviour; returns the svg, the ring of the chosen point and where a point is
   * @param {any[]} points @param {Map<string, number>} colours @param {string} caption */
  const plot = (points, colours, caption) => {
    const sv = F.svgEl, top = points.reduce((m, p) => Math.max(m, p.area), 0) || 1;
    const xmax = points.reduce((m, p) => Math.max(m, p.oc), 1) * 1.05, ymax = points.reduce((m, p) => Math.max(m, p.hc), 2) * 1.05;
    const x = (/** @type {number} */ v) => L + v / xmax * (W - L - R), y = (/** @type {number} */ v) => H - B - v / ymax * (H - B - TOP), size = (/** @type {any} */ p) => 7 * Math.sqrt(p.area / top);
    const svg = sv("svg", { viewBox: `0 0 ${W} ${H}`, class: "flx-vk", role: "application", tabindex: 0, "aria-label": caption + ". " + T("flow.classes.keys") });
    for (const [to, across] of /** @type {[number, boolean][]} */ ([[xmax, true], [ymax, false]])) {
      for (const v of F.ticks(0, to, 6)) {
        const label = sv("text", across ? { x: x(v), y: H - B + 16, "text-anchor": "middle" } : { x: L - 6, y: y(v) + 4, "text-anchor": "end" });
        label.textContent = String(Number(v.toPrecision(6)));
        svg.append(sv("line", across ? { x1: x(v), x2: x(v), y1: TOP, y2: H - B, class: "vk-grid" } : { x1: L, x2: W - R, y1: y(v), y2: y(v), class: "vk-grid" }), label);
      }
    }
    const xl = sv("text", { x: (L + W - R) / 2, y: H - 8, "text-anchor": "middle" }), yl = sv("text", { x: 14, y: (TOP + H - B) / 2, "text-anchor": "middle", transform: `rotate(-90 14 ${(TOP + H - B) / 2})` });
    xl.textContent = "O/C"; yl.textContent = "H/C";
    svg.append(sv("line", { x1: L, x2: W - R, y1: H - B, y2: H - B, class: "vk-axis" }), sv("line", { x1: L, x2: L, y1: TOP, y2: H - B, class: "vk-axis" }), xl, yl);
    // the largest first, so that a small point stays on top of a large one
    for (const p of [...points].sort((a, b) => b.area - a.area)) svg.append(sv("circle", { cx: x(p.oc), cy: y(p.hc), r: 2 + size(p), class: "vk-pt vk-c" + colours.get(p.cls) + (p.candidates > 1 ? " vk-several" : "") }));
    const ring = sv("circle", { r: 0, class: "vk-ring" });
    svg.append(ring);
    return { svg, ring, x, y, size };
  };

  /** a click picks the nearest point, the arrow keys walk them, Enter or the button shows the row; returns the line that says the point and the button
   * @param {ReturnType<typeof plot>} drawn @param {any[]} points @param {string} why the key of the line that says why there is no point @param {((row: any) => boolean) | undefined} onPick */
  const behaviour = ({ svg, ring, x, y, size }, points, why, onPick) => {
    const { el } = F, info = el("p", { class: "fl-note vk-info", role: "status", text: T(points.length ? "flow.classes.hint" : why) });
    const go = el("button", { type: "button", class: "fl-b", hidden: true, text: T("flow.classes.show") });
    let at = -1;
    /** @param {number} i */
    const select = i => {
      at = i;
      const p = points[i];
      ring.setAttribute("cx", String(x(p.oc))); ring.setAttribute("cy", String(y(p.hc))); ring.setAttribute("r", String(5 + size(p)));
      info.textContent = T("flow.classes.point", { formula: p.formula, cls: p.cls, oc: fx(p.oc, 3), hc: fx(p.hc, 3), area: area(p.area), mz: fx(p.mz, 4), rt: fx(p.rt, 2) }) + (p.candidates > 1 ? ". " + T("flow.classes.first", { n: p.candidates }) : "");
      go.hidden = !onPick;
    };
    const open = () => { if (at >= 0 && onPick && !onPick(points[at])) info.textContent = T("flow.classes.noRow", { formula: points[at].formula }); };
    go.addEventListener("click", open);
    svg.addEventListener("click", (/** @type {any} */ e) => {
      const b = svg.getBoundingClientRect(), k = W / (b.width || W), px = (e.clientX - b.left) * k, py = (e.clientY - b.top) * k;
      let best = -1, near = (22 * k) ** 2;
      points.forEach((p, i) => { const d = (x(p.oc) - px) ** 2 + (y(p.hc) - py) ** 2; if (d < near) { near = d; best = i; } });
      if (best >= 0) select(best);
    });
    svg.addEventListener("keydown", (/** @type {any} */ e) => {
      const step = e.key === "ArrowRight" || e.key === "ArrowUp" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowDown" ? -1 : 0;
      if (step && points.length) { e.preventDefault(); select(at < 0 ? 0 : (at + step + points.length) % points.length); } else if (e.key === "Enter") { e.preventDefault(); open(); }
    });
    return el("div", { class: "vk-said" }, info, go);
  };

  /** the classes of one file as the engine summed them, what was counted apart, and the colour of each class @param {any} t @param {string} file @param {Map<string, number>} colours */
  const summary = (t, file, colours) => {
    const { el } = F, caption = T("flow.classes.table", { file });
    const several = t.classes.reduce((/** @type {number} */ n, /** @type {any} */ c) => n + c.several, 0), total = t.classes.reduce((/** @type {number} */ n, /** @type {any} */ c) => n + c.count, 0);
    const head = ["flow.classes.col.cls", "flow.classes.col.count", ...(several ? ["flow.classes.col.several"] : []), "flow.classes.col.area", "flow.classes.col.oc", "flow.classes.col.hc"];
    const table = el("table", { class: "flx-table" }, el("caption", { text: caption }), el("thead", {}, el("tr", {}, ...head.map(k => el("th", { scope: "col", text: T(k) })))),
      el("tbody", {}, ...t.classes.map((/** @type {any} */ c) => el("tr", {}, el("th", { scope: "row", text: c.cls }), ...[String(c.count), ...(several ? [String(c.several)] : []), area(c.area), fx(c.oc, 3), fx(c.hc, 3)].map(text => el("td", { text }))))));
    const key = (/** @type {number} */ i, /** @type {string} */ text) => el("li", {}, el("span", { class: "vk-key vk-c" + i, "aria-hidden": "true" }), text);
    const legend = el("ul", { class: "vk-legend", "aria-label": T("flow.classes.legend") }, ...[...colours].filter(([, i]) => i < COLOURS).map(([c, i]) => key(i, c)),
      ...([...colours.values()].includes(COLOURS) ? [key(COLOURS, T("flow.classes.other"))] : []));
    const warning = several ? el("p", { class: "fl-note vk-warning" }, T("flow.classes.notUnique", { n: several, total })) : "";
    return [warning, t.classes.length ? el("div", { class: "flx-tablewrap", tabindex: 0, role: "region", "aria-label": caption }, table) : "",
      el("p", { class: "fl-note vk-apart", text: T("flow.classes.apart", { ambiguous: t.apart.ambiguous || 0, missing: t.apart.missing || 0, outside: t.apart.outside_limits || 0 }) }), legend];
  };

  /** why a file has no point to draw, in one line @param {any} t the totals of the file */
  const whyEmpty = t => (t.apart.ambiguous ? "flow.classes.allSeveral" : t.apart.outside_limits ? "flow.classes.allOutside" : t.apart.missing ? "flow.classes.allMissing" : "flow.classes.noPoints");

  /** the view of one run into `host`. `onPick(row)` shows the row of a point; it says false when the table on the page has no such row
   * @param {HTMLElement} host @param {{ features: string, samples: string, onPick?: (row: any) => boolean }} o */
  function drawClasses(host, { features, samples, onPick }) {
    const { el } = F, doc = F.readClasses(features, samples), colours = colourOf(doc), body = el("div", {});
    if (!doc.files.length) { host.append(el("p", { class: "fl-note", text: T("flow.classes.none") })); return; }
    const pick = el("select", {}, ...doc.files.map((/** @type {string} */ n, /** @type {number} */ i) => el("option", { value: String(i), text: n })));
    /** @param {number} file */
    const draw = file => {
      const points = F.classPoints(doc, file), name = doc.files[file], drawn = plot(points, colours, T("flow.classes.plot", { file: name, n: points.length }));
      const t = doc.totals[file] || { classes: [], apart: {} };
      body.replaceChildren(...summary(t, name, colours), drawn.svg, behaviour(drawn, points, whyEmpty(t), onPick));
    };
    pick.addEventListener("change", () => draw(Number(/** @type {any} */ (pick).value)));
    host.append(el("div", { class: "flx-classes" }, el("label", { class: "fl-note" }, T("flow.classes.file") + " ", pick), body));
    draw(0);
  }
  F.drawClasses = drawClasses;

  /** The element classes of a run of the guided Flow that asked for the formulas, closed until asked for. `files`: the two CSV of the step; `onPick` shows the row of a point in the table of the page
   * @param {HTMLElement} host @param {{ name: string, text: string }[]} files @param {(row: any) => boolean} onPick */
  F.classesBox = (host, files, onPick) => {
    const file = (/** @type {string} */ end) => files.find(f => f.name.endsWith(".classes." + end + ".csv"))?.text;
    const features = file("features"), samples = file("samples");
    if (!features || !samples || !host.isConnected) return;
    const inside = F.el("div", {}), box = F.el("details", { class: "flow-classes" }, F.el("summary", { text: T("flow.classes.title") }), inside);
    // drawn at the first opening only: a table of thousands of features costs nothing until it is asked for
    box.addEventListener("toggle", () => { if (/** @type {HTMLDetailsElement} */ (box).open && !inside.firstChild) F.drawClasses(inside, { features, samples, onPick }); });
    host.append(box);
  };

  // the canvas of Advanced: the same view for the features CSV of a run, with the samples CSV the run kept beside it (or written by the run folder)
  /** @param {string} name of the step */
  const kept = async name => {
    let d = await navigator.storage.getDirectory();
    for (const p of ["mzlab", "flow"]) d = await d.getDirectoryHandle(p);
    return (await (await d.getFileHandle(name)).getFile()).text();
  };
  F.extraResults?.push((/** @type {any} */ S, /** @type {any} */ node) => {
    const id = (node.ids || []).find((/** @type {string} */ i) => { const inst = F.instanceOf(S.plan, i); return inst && String(inst.step).split("@")[0] === "formula.classes"; });
    if (!id) return null;
    const slot = F.el("div", { class: "fl-results", "data-classes": "kept" });
    Promise.all([kept(id + ".classes.features.csv"), kept(id + ".classes.samples.csv")]).then(([features, samples]) => {
      slot.append(F.btn("file", T("flow.classes.open"), () => {
        const root = document.getElementById("flx-root");
        if (!root) return;
        root.querySelectorAll(".flx-res").forEach(n => n.remove());
        const host = F.el("div", { class: "flx-res-body" }), head = F.el("h3", { tabindex: -1, text: T("flow.classes.title") });
        root.append(F.el("section", { class: "flx-res", "aria-label": T("flow.classes.title") }, head, host));
        F.drawClasses(host, { features, samples });
        head.focus();
      }, T("flow.classes.open")));
    }).catch(() => { /* nothing kept yet */ });
    return slot;
  });
})();
