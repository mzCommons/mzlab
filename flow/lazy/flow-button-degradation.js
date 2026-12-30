// @ts-check
// The three drawings of the Preview box of Flow (below): the height of the parent along the time or, without it, the total signal of each file, and the map of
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
    const path = [], ends = [-Infinity, -Infinity];
    /** A time under the axis; one that would run into its neighbour goes on a second line (5 and 7 in a series that ends at 120). @param {number} t */
    const tick = t => {
      const text = I18N.num(t), half = text.length * 3, row = ends.findIndex(end => x(t) - half > end + 2);
      if (row < 0) return;
      ends[row] = x(t) + half;
      s.append(el("text", { x: x(t), y: H - 14 + row * 11, "text-anchor": "middle", class: "flow-pv-tick" }, text));
    };
    times.forEach((t, i) => {
      if (t.time == null) return;
      const v = t.files.map((/** @type {any} */ f) => pct.get(f.name)).filter((/** @type {any} */ n) => n != null);
      if (!v.length) return;
      path.push(`${x(t.time)},${y(v.reduce((/** @type {number} */ a, /** @type {number} */ b) => a + b, 0) / v.length)}`);
      for (const n of v) s.append(el("circle", { cx: x(t.time), cy: y(n), r: 4.5, fill: colorOf(i), class: "flow-pv-dot" }));
      tick(t.time);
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

// The Preview box of the Flow settings (issue FLOW-PREVIEW-CHANGES): before Start, how the parent goes along the time (the total signal of each file when there is
// no parent curve) and the signals that are new or gone between two times. Each piece asks the engine (`api/flowpreview`, mzlab_core::flowpreview) and appears when its answer comes; none
// of them holds the settings or Start. The page that owns the box calls `U.preview` after each check of the plan; a newer call cancels the older one. Docs: docs/agenti/flow-preview.md.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided, { node } = U;
  const CSS = `.flow-pv{container-type:inline-size;width:100%}.flow-pv-grid{display:grid;grid-template-columns:1fr;gap:16px;min-height:150px}.flow-pv h4{margin:0;font-size:.95rem}.flow-pv .flow-pv-sub{margin:2px 0 6px;color:var(--muted);font-size:.85rem}
.flow-pv-part{min-width:0}.flow-pv-svg{width:100%;height:auto;display:block;overflow:visible}.flow-pv-svg text{stroke:none;paint-order:normal;font-weight:400}.flow-pv-grid{stroke:var(--line);stroke-width:1}.flow-pv-tick{fill:var(--muted);font-size:10px}
.flow-pv-line{fill:none;stroke:var(--accent);stroke-width:2}.flow-pv-dot{stroke:var(--panel);stroke-width:1.5}.flow-pv-rows{display:grid;gap:4px}.flow-pv-rows>div{display:grid;grid-template-columns:5.5rem 1fr 3rem;gap:8px;align-items:center;font-size:.85rem}
.flow-pv-rows>div>span:last-child{text-align:end;font-variant-numeric:tabular-nums}.flow-pv-bar{display:block;height:12px;border-radius:2px}.flow-pv-odd .flow-pv-bar,.flow-pv-odd-bar{outline:2px solid var(--warn);outline-offset:1px}
.flow-pv-note{margin:6px 0 0;font-size:.85rem}.flow-pv-note b{padding:2px 8px;border-radius:4px;background:color-mix(in srgb,var(--warn) 18%,transparent);font-weight:600}.flow-pv-cap{margin:2px 0 0;text-align:center;color:var(--muted);font-size:.85rem}
.flow-pv-map{position:relative}.flow-pv-map svg{max-width:560px}.flow-pv-head{display:flex;flex-wrap:wrap;gap:6px 16px;align-items:center}.flow-pv-head select{margin-inline-start:auto;max-width:100%}.flow-pv-key{font-size:.85rem;font-weight:600}
.flow-pv-key i{display:inline-block;width:9px;height:9px;margin-inline-end:4px;border-radius:50%;background:#c4500a}.flow-pv-key.gone i{background:#1c58b8;border-radius:0;transform:rotate(45deg) scale(.85)}
.flow-pv-pt{opacity:.85}.flow-pv-on{stroke:var(--ink);stroke-width:2;opacity:1}.flow-pv-map svg:focus-visible{outline:2px solid var(--accent);outline-offset:2px}.flow-pv-tip{position:absolute;z-index:2;padding:4px 8px;border-radius:4px;background:var(--ink);color:var(--bg);font-size:.8rem;pointer-events:none;white-space:nowrap}
.flow-pv-wait{min-height:90px;display:grid;place-items:center;color:var(--muted);font-size:.85rem}
@container (min-width:720px){.flow-pv-grid{grid-template-columns:minmax(0,260px) minmax(0,440px);column-gap:32px}}.flow-pv-parent svg{max-width:360px}
@container (max-width:519px){.flow-pv-rows>div{grid-template-columns:4.5rem 1fr 2.5rem}}`;
  /** The names of the files and their slots in the engine, from the session of the page. */
  const slots = async () => {
    const r = await fetch("api/session");
    const session = r.ok ? ((await r.json()).session || []) : [], by = /** @type {Map<string, number>} */ (new Map());
    session.forEach((/** @type {any} */ item, /** @type {number} */ k) => { const name = String(item.file || "").split("#")[0]; if (name && !by.has(name)) by.set(name, k); });
    return by;
  };
  /** One question to the engine; null when it is not served (a file still being indexed, no MS1 scans). @param {string} query */
  const ask = async query => {
    try { const r = await fetch("api/flowpreview?" + query); return r.ok ? await r.json() : null; } catch (_) { return null; }
  };
  /** The name a file has in the session of the page (a Thermo file is read as .mzML). @param {string} name */
  const inData = name => G.FLOW?.inData?.(name) ?? name;
  /** The files that count, in time order, grouped by their time: `[{ time, files: [{ name, k }] }]`. @param {any[]} files @param {any} doc @param {any[]} plans @param {Map<string, number>} k */
  function series(files, doc, plans, k) {
    const time = new Map(plans.flatMap(p => (typeof p.samples === "string" ? JSON.parse(p.samples) : p.samples)?.samples || []).map(s => [s.file, s.time_min ?? null]));
    const role = new Map(doc.groups.flatMap((/** @type {any} */ g) => g.files).map((/** @type {any} */ f) => [f.file, f.role]));
    const by = new Map();
    for (const f of files) {
      const r = role.get(f.name), t = time.get(f.name);
      if ((r !== "sample" && r !== "t0") || t == null || !k.has(inData(f.name))) continue;
      const key = Math.round(t * 1000);
      if (!by.has(key)) by.set(key, { time: t, files: [] });
      by.get(key).files.push({ name: f.name, k: k.get(inData(f.name)) });
    }
    return [...by.values()].sort((a, b) => a.time - b.time).map(t => ({ ...t, files: t.files.sort((a, b) => a.name < b.name ? -1 : 1) }));
  }
  const ids = (/** @type {any[]} */ list) => list.map(f => f.k).join(",");
  /** The m/z of the parent the engine plans for; the window of each file is the engine's. @param {any} doc */
  function parent(doc) {
    const mz = doc.groups.find((/** @type {any} */ x) => x.tp?.expected_mz)?.tp.expected_mz;
    return mz ? { mz } : null;
  }
  let calls = 0, revision = 0, shown = "", box = /** @type {HTMLElement | null} */ (null);
  let style = /** @type {HTMLStyleElement | null} */ (null);

  /** The pieces of the box, in a grid that follows the width of the box itself. @param {HTMLElement} host @param {boolean} withParent */
  function layout(host, withParent) {
    if (!style) { style = document.createElement("style"); style.textContent = CSS; document.head.append(style); }
    const wait = () => { const w = node("div", I18N.t("flow.pv.wait")); w.className = "flow-pv-wait"; return w; };
    const part = (/** @type {string} */ cls, /** @type {string} */ title, /** @type {string} */ sub) => {
      const s = node("div"), h = node("h4", I18N.t(title)), p = node("p", sub), plot = node("div");
      s.className = "flow-pv-part " + cls;
      p.className = "flow-pv-sub";
      plot.append(wait());
      s.append(h, p, plot);
      return { s, plot, sub: p };
    };
    const parentBox = part("flow-pv-parent", "flow.pv.parent", I18N.t("flow.pv.parent.sub")), signal = part("flow-pv-signal", "flow.pv.signal", I18N.t("flow.pv.billions")), map = part("flow-pv-map", "flow.pv.map", "");
    const note = node("p"), pick = document.createElement("select"), legend = node("div");
    note.className = "flow-pv-note";
    (withParent ? parentBox : signal).s.append(note);
    const cap = node("p", I18N.t("flow.pv.exposure"));
    cap.className = "flow-pv-cap";
    parentBox.s.append(cap);
    pick.setAttribute("aria-label", I18N.t("flow.pv.pick"));
    pick.hidden = true;
    legend.className = "flow-pv-head";
    map.s.replaceChildren(legend, map.plot);
    const heading = node("h4", I18N.t("flow.pv.map"));
    legend.append(heading, pick);
    const root = node("div"), grid = node("div");
    root.className = "flow-pv";
    grid.className = "flow-pv-grid";
    root.setAttribute("aria-busy", "true");
    grid.append(withParent ? parentBox.s : signal.s, map.s);
    root.append(grid);
    host.replaceChildren(root);
    /** No parent peak in any file: the signal per file takes the place of the curve. */
    const noParent = () => { signal.s.append(note); parentBox.s.replaceWith(signal.s); };
    return { root, parent: parentBox.plot, noParent, signal: signal.plot, signalSub: signal.sub, note, map: map.plot, legend, pick };
  }

  /** @param {HTMLElement} body @param {{ files: any[], request?: any, doc: any, plans: any[] }} what @returns {boolean | Promise<boolean>} whether there is something to show */
  U.preview = (body, { files, doc, plans }) => {
    const call = ++calls;   // `revision` moves only when the pieces are drawn again: a check that changes nothing must not stop the run in progress
    return slots().then(async k => {
      if (call !== calls) return false;
      const times = series(files, doc, plans, k), all = times.flatMap(t => t.files);
      if (times.length < 2) { shown = ""; revision++; return false; }
      const par = parent(doc), key = JSON.stringify([times.map(t => [t.time, ids(t.files)]), par?.mz]);
      if (key === shown && box === body.firstElementChild) return true;
      shown = key;
      const turn = ++revision, ui = layout(body, !!par);
      box = ui.root;
      run(turn, ui, times, all, par).catch(() => { /* a piece that fails stays empty: the settings do not depend on it */ }).finally(() => { if (turn === revision) ui.root.removeAttribute("aria-busy"); });
      return true;
    }).catch(() => false);
  };

  /** The pieces, one after the other, each drawn when its answer arrives. The signal per file is shown only when there is no parent curve: with it the bars say
   * the same thing twice. @param {number} turn @param {any} ui @param {any[]} times @param {any[]} all @param {{ mz: number } | null} par */
  async function run(turn, ui, times, all, par) {
    const D = U.pvDraw, live = () => turn === revision;
    let reference = all[0], curve = false;
    if (par) {
      const p = await ask(`kind=parent&k=${ids(all)}&mz=${par.mz}`);
      if (!live()) return;
      const h = p?.files?.map((/** @type {any} */ r) => r.height) || [], top = Math.max(0, ...h), first = h.findIndex((/** @type {number} */ v) => v >= top * 0.1 && v > 0);
      if (first >= 0) {
        curve = true;
        reference = all[first];
        D.line(ui.parent, times, new Map(all.map((f, i) => [f.name, h[i] / h[first] * 100])));
      } else ui.noParent();
    }
    let sig = /** @type {Map<string, number> | null} */ (null);
    if (!curve) {
      const signal = await ask(`kind=signal&k=${ids(all)}`);
      if (!live()) return;
      sig = new Map(signal?.files?.map((/** @type {any} */ r, /** @type {number} */ i) => [all[i].name, r.signal]) || []);
      if (sig.size) D.bars(ui.signal, times, sig, new Set()); else ui.signal.replaceChildren();
      const n = times[0].files.length;
      if (n > 1 && times.every(t => t.files.length === n)) ui.signalSub.textContent = I18N.t("flow.pv.replicates", { n });
    }
    await changes(turn, ui, times, reference);
    if (!live()) return;
    await replicates(turn, ui, times, sig);
  }

  /** The map for each time against the reference; the time with most new signals is the first shown, until the user chooses. @param {number} turn @param {any} ui @param {any[]} times @param {{ name: string, k: number }} reference */
  async function changes(turn, ui, times, reference) {
    const D = U.pvDraw, found = /** @type {{ label: string, change: any }[]} */ ([]), refTime = times.find(t => t.files.some((/** @type {any} */ f) => f.name === reference.name));
    let chosen = -1, touched = false;
    const draw = () => {
      const c = found[chosen]?.change;
      if (!c) return;
      ui.legend.querySelectorAll(".flow-pv-key").forEach((/** @type {HTMLElement} */ n) => n.remove());
      for (const [kind, n] of /** @type {[string, number][]} */ ([["new", c.new.blobs], ["gone", c.gone.blobs]])) {
        const k = node("span", I18N.t("flow.pv." + kind) + " " + n);
        k.className = "flow-pv-key " + kind;
        k.prepend(document.createElement("i"));
        ui.pick.before(k);
      }
      D.map(ui.map, { new: c.new.top, gone: c.gone.top });
    };
    ui.pick.onchange = () => { touched = true; chosen = Number(ui.pick.value); draw(); };
    for (const t of times) {
      if (t === refTime) continue;
      const file = t.files[0], r = await ask(`kind=changes&k=${file.k},${reference.k}`);
      if (turn !== revision) return;
      if (!r) continue;
      found.push({ label: I18N.t("flow.pv.vs", { time: D.minutes(t.time), ref: D.minutes(refTime?.time ?? null) }), change: r });
      ui.pick.replaceChildren(...found.map((f, i) => new Option(f.label, String(i))));
      ui.pick.hidden = found.length < 2;
      if (!touched) chosen = found.reduce((best, f, i) => f.change.new.blobs >= found[best].change.new.blobs ? i : best, 0);
      ui.pick.value = String(chosen);
      draw();
    }
    if (!found.length) ui.map.replaceChildren();
  }

  /** Replicates of one time: the file that has far more changes against the others than they have among themselves is told under the curve or the bars.
   * @param {number} turn @param {any} ui @param {any[]} times @param {Map<string, number> | null} sig the signal per file, when its bars are shown */
  async function replicates(turn, ui, times, sig) {
    const odd = new Set(), said = [];
    for (const t of times) {
      if (t.files.length < 3) continue;
      const r = await ask(`kind=group&k=${ids(t.files)}`);
      if (turn !== revision) return;
      r?.files?.forEach((/** @type {any} */ x, /** @type {number} */ i) => { if (x.odd) { odd.add(t.files[i].name); said.push(I18N.t("flow.pv.differs", { time: U.pvDraw.minutes(t.time), n: i + 1 })); } });
    }
    if (!odd.size) return;
    if (sig?.size) U.pvDraw.bars(ui.signal, times, sig, odd);
    ui.note.replaceChildren(...said.map(s => { const b = node("b", s); return b; }));
  }
})();
