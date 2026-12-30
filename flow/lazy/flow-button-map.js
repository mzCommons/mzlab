// @ts-check
// The canvas of a Flow run that goes on (flow-button-signals.js): the chromatograms, the signals that rise to their m/z once matched between the files, and the products tied to their parent.
// Labels are masses. Every number comes from the engine; this file only places it. With reduced motion the end of each stage is drawn at once.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  /** ms of a sweep, of the change into the map and between two products; the files that still have a row of their own. */
  const SWEEP = 700, MORPH = 3400, LINK = 450, ROWS = 16;
  /** Rows of a table drawn on the map and products tied to the parent: the largest. */
  const MAPPED = 1500, TIED = 8;
  const calm = () => matchMedia("(prefers-reduced-motion:reduce)").matches || document.documentElement.hasAttribute("data-a11y-reduce");
  const clamp = (/** @type {number} */ x) => Math.max(0, Math.min(1, x)), ease = (/** @type {number} */ x) => x * x * (3 - 2 * x), lerp = (/** @type {number} */ a, /** @type {number} */ b, /** @type {number} */ w) => a + (b - a) * w;
  const part = (/** @type {number} */ from, /** @type {number} */ ms, /** @type {number} */ now) => !from ? 0 : calm() ? 1 : clamp((now - from) / ms);
  const color = (/** @type {string} */ name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

  /** The height of the line at a time. @param {{ rt: number[], y: number[] }} c @param {number} t */
  function heightAt(c, t) {
    let a = 0, b = c.rt.length - 1;
    if (b < 1) return 0;
    while (b - a > 1) { const m = (a + b) >> 1; if (c.rt[m] <= t) a = m; else b = m; }
    const w = Math.max(0, Math.min(1, (t - c.rt[a]) / (c.rt[b] - c.rt[a] || 1)));
    return c.y[a] + w * (c.y[b] - c.y[a]);
  }

  /** The largest area of a row of a table. @param {any} t @param {number} i */
  const largest = (t, i) => { let m = 0; for (let j = 0; j < t.files; j++) { const a = t.area[i * t.files + j]; if (a > m) m = a; } return m; };
  const inputs = (/** @type {any} */ t) => /** @type {string[]} */ ((t.meta.inputs || []).map((/** @type {any} */ i) => i.name));
  /** A row of a table as the drawing keeps it: where it is and its area in each file. @param {any} t @param {number} i */
  const rowOf = (t, i) => ({ mz: t.mz[i], rt: t.rt[i], max: largest(t, i), areas: Object.fromEntries(inputs(t).map((n, j) => [n, t.area[i * t.files + j] || 0])) });

  /** The rows of the map: the largest of the table, by their time, and how many it has. @param {any} t a table read by PIPEV.readFeat */
  function mapOf(t) {
    const all = Array.from({ length: t.rows }, (_, i) => ({ mz: t.mz[i], rt: t.rt[i], max: largest(t, i) })).sort((a, b) => b.max - a.max);
    return { total: t.rows, rows: all.slice(0, MAPPED).sort((a, b) => a.rt - b.rt) };
  }
  /** The parent and the largest products of the table of tp.link: the rows that have an interpretation (interp/1). null without any. @param {any} t */
  function linked(t) {
    if (!t.interp_id?.length) return null;
    const text = new TextDecoder(), at = new Map(Array.from(t.id, (/** @type {any} */ id, i) => [Number(id), i]));
    const read = Array.from(t.interp_id, (/** @type {any} */ id, k) => ({ i: at.get(Number(id)), doc: JSON.parse(text.decode(t.interp.subarray(Number(t.interp_off[k]), Number(t.interp_off[k + 1])))) }))
      .filter((/** @type {any} */ x) => x.i !== undefined);
    const mz = read[0]?.doc.parent?.mz;
    if (!mz) return null;
    const parent = read.filter((/** @type {any} */ x) => Math.abs(t.mz[x.i] - mz) < .01).sort((/** @type {any} */ a, /** @type {any} */ b) => largest(t, b.i) - largest(t, a.i))[0];
    if (!parent) return null;
    const others = read.filter((/** @type {any} */ x) => Math.abs(t.mz[x.i] - mz) >= .01 && !x.doc.hidden).map((/** @type {any} */ x) => rowOf(t, x.i)).sort((a, b) => b.max - a.max);
    return { parent: rowOf(t, parent.i), list: others.slice(0, TIED), total: others.length };
  }
  /** The same from the candidates of tp.dig_lr (unit resolution), the best first. @param {any} doc tpd.json */
  function dug(doc) {
    const row = (/** @type {any} */ r) => { const areas = Object.fromEntries((r.points || []).map((/** @type {any} */ p) => [p.file, p.area || 0])); return { mz: r.observed_mz || r.mz, rt: r.ref_rt, max: r.max_area || 0, score: r.score || 0, areas }; };
    const parent = (doc.rows || []).find((/** @type {any} */ r) => r.label === "parent" && r.status === "Detected");
    if (!parent) return null;
    const others = doc.rows.filter((/** @type {any} */ r) => r !== parent && r.status === "Detected" && r.kind === "candidate" && r.label !== "weak").map(row).sort((/** @type {any} */ a, /** @type {any} */ b) => b.score - a.score || b.max - a.max);
    return { parent: row(parent), list: others.slice(0, TIED), total: others.length };
  }

  /** One file: its chromatogram, grey from the part not seen yet, and the dots of its signals, on their trace or on their way to their m/z. Adds the dots to `v.dots`; true while it moves. @param {any} f @param {number} i @param {any} v the view */
  function drawFile(f, i, v) {
    const { g, down, X, muted } = v, at = (/** @type {number} */ share) => v.start + (v.end - v.start) * share, seen = f.found ? part(f.at, SWEEP, v.now) : 0, ink = f.color || muted;
    // one row for each file; with many, and under the map, the lines go one over the other
    const own = v.lanes ? 1 - down : 0, strip = v.lanes ? v.strip : lerp(v.floor - 12, v.strip, down);
    const base = own * (v.row * (i + 1) - 3) + (1 - own) * (v.floor - 3), high = own * (v.row - 6) + (1 - own) * strip, Y = (/** @type {number} */ y) => base - Math.sqrt(y / v.top) * high;
    for (const [stroke, from, to] of /** @type {[string, number, number][]} */ (f.line ? [[muted, seen, 1], [ink, 0, seen]] : [])) {
      if (to <= from) continue;
      const a = from ? X(at(from)) : 0, b = to < 1 ? X(at(to)) : v.W;
      g.save();
      g.beginPath();
      g.rect(a, 0, b - a, v.floor);
      g.clip();
      g.beginPath();
      for (let k = 0; k < f.line.rt.length; k++) g.lineTo(X(f.line.rt[k]), Y(f.line.y[k]));
      g.strokeStyle = stroke;
      g.globalAlpha = (stroke === ink && f.color ? 1 : 0.55) * lerp(1, .5, down);
      g.lineWidth = lerp(1.4, 1, down);
      g.stroke();
      g.restore();
    }
    const p = v.changed(f.group), left = 1 - clamp((p - .6) / .4), big = f.found ? Math.max(...f.found.area, 1) : 1;
    g.fillStyle = ink;
    for (let k = 0; left > 0 && f.found && k < f.found.rt.length && f.found.rt[k] <= at(seen); k++) {
      const up = p ? ease(clamp(p * 2.6 - .25 - .6 * (f.found.rt[k] - v.start) / (v.end - v.start))) : 0, x = X(f.found.rt[k]), on = f.line ? Y(heightAt(f.line, f.found.rt[k])) : base;
      const y = up ? lerp(on, v.Y(f.found.mz[k]), up) : on;
      g.globalAlpha = lerp(.8, .55, up) * left;
      g.beginPath();
      g.arc(x, y, 1.4 + 2.6 * Math.sqrt(f.found.area[k] / big), 0, 7);
      g.fill();
      v.dots.push({ x, y, text: I18N.t("flow.wait.signal", { mz: f.found.mz[k].toFixed(f.digits), rt: f.found.rt[k].toFixed(2), file: f.label }) });
    }
    if (own > .5 && v.row > v.size * 1.6) {
      g.globalAlpha = 2 * own - 1;
      g.fillStyle = seen ? v.ink : muted;
      g.textAlign = "left";
      g.fillText(f.label, 12, base - v.row + v.size + 4);
    }
    g.globalAlpha = 1;
    return !!f.found && seen < 1;      // also at 0: a frame can bear a time before the one of the answer, and the next must follow
  }

  /** The rows of the matched tables: a dot each, the signals of all files become one. True while they come. @param {any} state @param {any} v */
  function drawRows(state, v) {
    const { g, X } = v;
    let moving = false;
    for (const [group, t] of state.tables) {
      const p = v.changed(group), shown = clamp((p - .6) / .4), upTo = v.start + (v.end - v.start) * shown * 1.02, big = Math.max(1, ...t.rows.map((/** @type {any} */ r) => r.max));
      moving ||= p < 1;
      g.fillStyle = v.accent;
      for (const r of t.rows) {
        if (!shown || r.rt > upTo) break;
        const x = X(r.rt), y = v.Y(r.mz);
        g.globalAlpha = lerp(.55, .18, v.tied);
        g.beginPath();
        g.arc(x, y, 1.4 + 3 * Math.sqrt(r.max / big), 0, 7);
        g.fill();
        v.dots.push({ x, y, text: I18N.t("flow.wait.row", { mz: r.mz.toFixed(state.digits), rt: r.rt.toFixed(2) }) });
      }
      if (shown > 0 && shown < 1) sweep(v, X(upTo));
    }
    g.globalAlpha = 1;
    return moving;
  }
  /** @param {any} v @param {number} x */
  function sweep({ g, accent, floor }, x) {
    g.strokeStyle = accent;
    g.globalAlpha = .6;
    g.lineWidth = 1.5;
    g.beginPath();
    g.moveTo(x, 6);
    g.lineTo(x, floor);
    g.stroke();
    g.globalAlpha = 1;
  }

  /** The parent and its products, tied one after the other, labelled with their masses; each also marked on the chromatogram. @param {any} state @param {any} v */
  function drawLinks(state, v) {
    const { g, X, accent } = v, { parent, list } = state.links, px = X(parent.rt), py = v.Y(parent.mz), taken = [[px + 40, py + 4, 90], ...list.map((/** @type {any} */ r) => [X(r.rt), v.Y(r.mz), 9, r])];
    const dot = (/** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ r, /** @type {string} */ c) => { g.fillStyle = c; g.beginPath(); g.arc(x, y, r, 0, 7); g.fill(); };
    const mark = (/** @type {any} */ row, /** @type {number} */ alpha) => {
      const x = X(row.rt), top = v.floor - 3 - Math.sqrt(Math.max(0, ...v.files.map((/** @type {any} */ f) => f.line ? heightAt(f.line, row.rt) : 0)) / v.top) * v.strip;
      g.strokeStyle = accent; g.lineWidth = 1; g.globalAlpha = alpha;
      g.beginPath(); g.moveTo(x, v.Y(row.mz) + 5); g.lineTo(x, top); g.stroke();
      g.globalAlpha = 1;
      dot(x, top, 2.2, accent);
    };
    mark(parent, .14);
    list.forEach((/** @type {any} */ row, /** @type {number} */ i) => {
      const age = v.k - i, w = ease(clamp(age));
      if (!w) return;
      const qx = X(row.rt), qy = v.Y(row.mz), cx = (px + qx) / 2 + (py - qy) * .16, cy = (py + qy) / 2 + (qx - px) * .16;
      // a soft curve from the parent; it fades to a hair line once it is there
      g.strokeStyle = accent; g.lineWidth = 1; g.globalAlpha = lerp(.85, .24, ease(clamp(age - 1)));
      g.beginPath();
      for (let n = 0; n <= 32; n++) {
        const u = Math.min(n / 32, w), o = 1 - u;
        g.lineTo(o * o * px + 2 * o * u * cx + u * u * qx, o * o * py + 2 * o * u * cy + u * u * qy);
      }
      g.stroke();
      g.globalAlpha = 1;
      if (w < 1) return;
      mark(row, .14);
      dot(qx, qy, 5.5, v.panel); dot(qx, qy, 4, accent);
      const label = row.mz.toFixed(state.digits), wide = g.measureText(label).width + 8;
      // above the dot, else beside or below it, else higher up
      const clear = (/** @type {number[]} */ at) => !taken.some(b => b[3] !== row && Math.abs(b[0] - at[0]) < (b[2] + wide) / 2 && Math.abs(b[1] - at[1]) < v.size);
      let [lx, ly] = [[qx, qy - 9], [qx + 4 + wide / 2, qy + 4], [qx - 4 - wide / 2, qy + 4], [qx, qy + v.size + 5]].find(clear) || [qx, qy - 9];
      while (!clear([lx, ly])) ly -= v.size;
      taken.push([lx, ly, wide]);
      g.fillStyle = v.ink; g.textAlign = "center";
      g.fillText(label, lx, ly);
      v.dots.push({ x: qx, y: qy, text: I18N.t("flow.wait.row", { mz: label, rt: row.rt.toFixed(2) }) });
    });
    dot(px, py, 8 * clamp(v.k * 2), v.panel); dot(px, py, 6 * clamp(v.k * 2), v.ink);
    g.fillStyle = v.ink; g.textAlign = "left";
    g.fillText(I18N.t("flow.wait.parent", { mz: parent.mz.toFixed(state.digits) }), px + 11, py + 4);
    if (v.side > 180 && v.k >= 1) drawAmounts(state, v, list[Math.min(list.length - 1, Math.floor(v.k) - 1)]);
    return v.k < list.length + 1;
  }

  /** At the side: the areas of the parent and of the last product in the files, in their order, each against its own largest. @param {any} state @param {any} v @param {any} row */
  function drawAmounts({ links, digits }, v, row) {
    const { g, files, size } = v, x = v.W - v.side + 16, w = v.side - 34, y = size * 3, h = Math.max(60, Math.min(180, v.floor - y - size * 5));
    g.textAlign = "left"; g.fillStyle = v.ink;
    g.fillText(I18N.t("flow.wait.areas", { mz: row.mz.toFixed(digits) }), x, size * 1.5);
    g.strokeStyle = v.line; g.lineWidth = 1;
    g.beginPath(); g.moveTo(x, y); g.lineTo(x, y + h); g.lineTo(x + w, y + h); g.stroke();
    for (const [of, ink, name] of /** @type {[any, string, string][]} */ ([[links.parent, v.muted, "flow.wait.of.parent"], [row, v.accent, "flow.wait.of.product"]])) {
      const areas = files.map((/** @type {any} */ f) => of.areas[f.name]).map((/** @type {any} */ a) => a || 0), top = Math.max(1, ...areas);
      g.strokeStyle = ink; g.fillStyle = ink; g.lineWidth = 2;
      const points = areas.map((/** @type {number} */ a, /** @type {number} */ j) => [x + 4 + (w - 8) * j / Math.max(1, areas.length - 1), y + h - (h - 6) * a / top]);
      g.beginPath();
      for (const [a, b] of points) g.lineTo(a, b);
      g.stroke();
      for (const [a, b] of points) { g.beginPath(); g.arc(a, b, 2.5, 0, 7); g.fill(); }
      g.fillText(I18N.t(name), x + (of === row ? w / 2 : 0), y + h + size * 3);
    }
    g.fillStyle = v.muted; g.textAlign = "center";
    const step = Math.ceil(files.length / Math.max(1, Math.floor(w / 28)));
    files.forEach((/** @type {any} */ f, /** @type {number} */ j) => { if (j % step === 0 && Number.isFinite(f.time)) g.fillText(String(f.time), x + 4 + (w - 8) * j / Math.max(1, files.length - 1), y + h + size * 1.3); });
  }

  /** The drawing at a moment. @param {HTMLCanvasElement} canvas @param {any} state the files, the matched tables and the products @param {number} now */
  function draw(canvas, state, now) {
    const files = state.files, W = canvas.clientWidth, H = canvas.clientHeight, dpr = Math.min(2, devicePixelRatio || 1), g = /** @type {CanvasRenderingContext2D} */ (canvas.getContext("2d"));
    const lines = files.filter((/** @type {any} */ f) => f.line), times = files.flatMap((/** @type {any} */ f) => { const rt = (f.line || f.found)?.rt || []; return rt.length ? [rt[0], rt[rt.length - 1]] : []; });
    const start = Math.min(...times), end = Math.max(...times), top = Math.max(1, ...lines.map((/** @type {any} */ f) => Math.max(...f.line.y))), dots = /** @type {any[]} */ ([]);
    if (!W || !H) return { dots, moving: false };
    if (canvas.width !== Math.round(W * dpr) || canvas.height !== Math.round(H * dpr)) { canvas.width = Math.round(W * dpr); canvas.height = Math.round(H * dpr); }
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, W, H);
    if (!(end > start)) return { dots, moving: false };
    const style = getComputedStyle(canvas), size = parseFloat(style.fontSize), floor = H - size * 2.9, muted = color("--muted");
    const changed = (/** @type {string} */ group) => part(state.tables.get(group)?.at || 0, MORPH, now), down = ease(clamp(3 * Math.max(0, ...[...state.tables.keys()].map(changed))));
    const lanes = files.length <= ROWS, strip = Math.min(96, floor * .24), links = state.links;
    const k = !links ? 0 : calm() ? links.list.length + 1 : Math.max(0, (now - links.at) / LINK);
    const side = links?.list.length && W > 800 ? 250 * ease(clamp(k / 1.5)) : 0, left = lerp(10, 44, down);
    const masses = [...state.tables.values()].flatMap(t => t.rows.map((/** @type {any} */ r) => r.mz)).concat(links ? [links.parent, ...links.list].map(r => r.mz) : []);
    const low = Math.min(...masses) - 10, high = Math.max(...masses) + 10;
    const X = (/** @type {number} */ t) => left + (W - left - 14 - side) * (t - start) / (end - start);
    const Y = (/** @type {number} */ mz) => floor - strip - 12 - (floor - strip - 30) * (Math.max(low, Math.min(high, mz)) - low) / (high - low || 1);
    g.font = `${size}px ${style.fontFamily}`;
    g.lineJoin = "round";
    const view = { g, down, X, Y, start, end, top, muted, W, floor, size, now, dots, files, lanes, strip, side, k, changed, tied: clamp(k), row: floor / files.length,
      ink: color("--ink"), line: color("--line"), accent: color("--accent"), panel: color("--panel") };
    if (down > 0) {
      // the m/z axis of the map, about five steps of a round size
      const step = [10, 20, 50, 100, 200, 500, 1000, 2000].find(s => (high - low) / s <= 7) || 5000;
      g.globalAlpha = clamp(2 * down - 1); g.strokeStyle = view.line; g.lineWidth = 1; g.textAlign = "right"; g.fillStyle = muted;
      for (let m = Math.ceil(low / step) * step; m < high; m += step) {
        g.beginPath(); g.moveTo(left - 2, Y(m)); g.lineTo(W - 14 - side, Y(m)); g.stroke();
        g.fillText(String(m), left - 6, Y(m) + 4);
      }
      g.textAlign = "left";
      g.fillText("m/z", 8, size + 2);
      g.globalAlpha = 1;
    }
    g.fillStyle = muted;
    g.textAlign = "center";
    for (const t of nice(start, end, Math.max(4, Math.round((W - side) / 110)))) g.fillText(String(t), X(t), floor + size * 1.25);
    g.fillText(I18N.t("axis.rt"), W / 2, H - 4);
    let moving = files.map((/** @type {any} */ f, /** @type {number} */ i) => drawFile(f, i, view)).some(Boolean);
    moving = drawRows(state, view) || moving;
    if (links && k > 0) moving = drawLinks(state, view) || moving;
    else if (links) moving = true;      // the products wait for the map to be there
    return { dots, moving };
  }

  /** A stage of the run into what is drawn: `groups` and `products` are tables (.mzfeat), `dig` is tpd.json. @param {any} state @param {Map<string, any>} found the products of each group @param {{ group: string, stage: string }} item @param {Uint8Array} bytes */
  function enter(state, found, item, bytes) {
    const table = item.stage === "dig" ? null : /** @type {any} */ (window).PIPEV.readFeat(bytes);
    if (table && !state.tables.has(item.group)) state.tables.set(item.group, { ...mapOf(table), at: performance.now() });
    const got = item.stage === "dig" ? dug(JSON.parse(new TextDecoder().decode(bytes))) : item.stage === "products" ? linked(table) : null;
    if (!got) return;
    // one parent for the run: the products of the groups side by side, the largest first
    found.set(item.group, got);
    const all = [...found.values()], list = all.flatMap(f => f.list).sort((a, b) => b.max - a.max).slice(0, TIED);
    const ready = Math.max(performance.now(), ...[...state.tables.values()].map(t => t.at + MORPH));
    state.links = { parent: all[0].parent, list, total: all.reduce((n, f) => n + f.total, 0), at: state.links?.at || ready };
  }
  U.map = { draw, enter };
})();
