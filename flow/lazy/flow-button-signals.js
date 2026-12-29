// @ts-check
// The drawing of a Flow run that goes on: one chromatogram for each file, grey until its signals are found, then in the colour of the file with a dot on each of its strongest signals. When the
// signals are matched between the files the chromatograms go one over the other. The numbers come from the engine (`F.batch.signals`, signals/1); a run without `features.detect` has no drawing.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node } = U;
  /** Dots drawn in all, points kept of a chromatogram, ms of a change, and the files that still have a row of their own. */
  const DOTS = 2400, POINTS = 900, SWEEP = 700, MERGE = 900, ROWS = 16;
  const calm = () => matchMedia("(prefers-reduced-motion:reduce)").matches || document.documentElement.hasAttribute("data-a11y-reduce");
  const part = (/** @type {number} */ from, /** @type {number} */ ms, /** @type {number} */ now) => !from ? 0 : calm() ? 1 : Math.max(0, Math.min(1, (now - from) / ms));
  const color = (/** @type {string} */ name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

  /** A chromatogram with the highest point of each of `POINTS` pieces: the peaks keep their height. @param {{ rt: ArrayLike<number>, y: ArrayLike<number> }} c */
  function thin(c) {
    const size = Math.max(1, Math.ceil(c.rt.length / POINTS)), rt = [], y = [];
    for (let a = 0; a < c.rt.length; a += size) {
      let top = a;
      for (let i = a; i < Math.min(a + size, c.rt.length); i++) if (c.y[i] > c.y[top]) top = i;
      rt.push(c.rt[top]);
      y.push(Math.max(0, c.y[top]));
    }
    return { rt, y };
  }
  /** The height of the line at a time. @param {{ rt: number[], y: number[] }} c @param {number} t */
  function heightAt(c, t) {
    let a = 0, b = c.rt.length - 1;
    if (b < 1) return 0;
    while (b - a > 1) { const m = (a + b) >> 1; if (c.rt[m] <= t) a = m; else b = m; }
    const w = Math.max(0, Math.min(1, (t - c.rt[a]) / (c.rt[b] - c.rt[a] || 1)));
    return c.y[a] + w * (c.y[b] - c.y[a]);
  }

  const detects = (/** @type {any} */ s) => s.step.startsWith("features.detect@");
  /** The files of the plans that look for signals, in the order of their time, each with what is known of it. @param {any[]} plans @param {any[]} facts of the files: the resolution */
  function filesOf(plans, facts) {
    const open = typeof E !== "undefined" && Array.isArray(E.files) ? /** @type {any[]} */ (E.files) : [];
    return plans.filter(p => p.plan.steps.some(detects)).flatMap(p => (p.plan.inputs || [])
      .filter((/** @type {any} */ i) => i.type === "raw" || i.type === "mzml")
      .map((/** @type {any} */ i) => {
        const k = open.findIndex(f => f && !f._pre && !f.gone && String(f.file || "").split("#")[0] === /** @type {any} */ (globalThis).FLOW.inData(i.name));
        return { group: p.id, name: i.name, label: open[k]?.label || i.name, time: open[k]?.time ?? Infinity, k, digits: facts.find(f => f.name === i.name)?.resolution === "lr" ? 1 : 4, color: open[k]?.color || "", line: /** @type {any} */ (null), found: /** @type {any} */ (null), at: 0 };
      }).sort((/** @type {any} */ a, /** @type {any} */ b) => a.time - b.time || a.k - b.k));
  }

  /** One file: its line, grey from the part not seen yet, the dots of its signals and its name. Adds the dots to `v.dots`; true while it moves. @param {any} f @param {number} i @param {any} v the view */
  function drawFile(f, i, v) {
    const { g, m, X, muted } = v, at = (/** @type {number} */ share) => v.start + (v.end - v.start) * share, seen = f.found ? part(f.at, SWEEP, v.now) : 0, ink = f.color || muted;
    const base = (1 - m) * (v.row * (i + 1) - 3) + m * (v.floor - 3), high = (1 - m) * (v.row - 6) + m * (v.floor - 12), Y = (/** @type {number} */ y) => base - Math.sqrt(y / v.top) * high;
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
      g.globalAlpha = stroke === ink && f.color ? 1 : 0.55;
      g.lineWidth = 1.4;
      g.stroke();
      g.restore();
    }
    g.fillStyle = ink;
    g.globalAlpha = 0.8;
    const big = f.found ? Math.max(...f.found.area, 1) : 1;
    for (let k = 0; f.found && k < f.found.rt.length && f.found.rt[k] <= at(seen); k++) {
      const x = X(f.found.rt[k]), y = f.line ? Y(heightAt(f.line, f.found.rt[k])) : base;
      g.beginPath();
      g.arc(x, y, 1.4 + 2.6 * Math.sqrt(f.found.area[k] / big), 0, 7);
      g.fill();
      v.dots.push({ x, y, text: I18N.t("flow.wait.signal", { mz: f.found.mz[k].toFixed(f.digits), rt: f.found.rt[k].toFixed(2), file: f.label }) });
    }
    if (m < 1 && v.row > v.size * 1.6) {
      g.globalAlpha = 1 - m;
      g.fillStyle = seen ? v.ink : muted;
      g.textAlign = "left";
      g.fillText(f.label, 12, base - v.row + v.size + 4);
    }
    g.globalAlpha = 1;
    return !!f.found && seen < 1;      // also at 0: a frame can bear a time before the one of the answer, and the next must follow
  }

  /** The drawing at a moment. @param {HTMLCanvasElement} canvas @param {any[]} files @param {number} merge when the lines begin to go one over the other (0: not yet) @param {number} now */
  function draw(canvas, files, merge, now) {
    const W = canvas.clientWidth, H = canvas.clientHeight, dpr = Math.min(2, devicePixelRatio || 1), g = /** @type {CanvasRenderingContext2D} */ (canvas.getContext("2d"));
    const lines = files.filter(f => f.line), times = files.flatMap(f => { const rt = (f.line || f.found)?.rt || []; return rt.length ? [rt[0], rt[rt.length - 1]] : []; }), start = Math.min(...times), end = Math.max(...times), top = Math.max(1, ...lines.map(f => Math.max(...f.line.y))), dots = /** @type {any[]} */ ([]);
    if (!W || !H) return { dots, moving: false };
    if (canvas.width !== Math.round(W * dpr) || canvas.height !== Math.round(H * dpr)) { canvas.width = Math.round(W * dpr); canvas.height = Math.round(H * dpr); }
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, W, H);
    if (!(end > start)) return { dots, moving: false };
    const style = getComputedStyle(canvas), size = parseFloat(style.fontSize), floor = H - size * 2.9, muted = color("--muted"), X = (/** @type {number} */ t) => 10 + (W - 24) * (t - start) / (end - start);
    const raw = merge > now ? 0 : part(merge, MERGE, now), m = raw * raw * (3 - 2 * raw);
    g.font = `${size}px ${style.fontFamily}`;
    g.lineJoin = "round";
    g.fillStyle = muted;
    g.textAlign = "center";
    for (const t of nice(start, end, Math.max(4, Math.round(W / 110)))) g.fillText(String(t), X(t), floor + size * 1.25);
    g.fillText(I18N.t("axis.rt"), W / 2, H - 4);
    const view = { g, m, X, start, end, top, muted, W, floor, size, now, dots, ink: color("--ink"), row: floor / files.length };
    const moving = files.map((f, i) => drawFile(f, i, view)).some(Boolean);
    return { dots, moving: moving || (merge > 0 && raw < 1) };
  }

  /** The words for the signal nearest to the pointer, over the drawing. @param {HTMLCanvasElement} canvas @param {HTMLElement} tip @param {() => any[]} dots */
  function pointed(canvas, tip, dots) {
    /** @type {{ x: number, y: number } | null} */ let at = null;
    const show = () => {
      let best = null, far = 14 ** 2;
      if (at) for (const d of dots()) {
        const q = (d.x - at.x) ** 2 + (d.y - at.y) ** 2;
        if (q < far) { far = q; best = d; }
      }
      tip.hidden = !best;
      if (!best) return;
      tip.textContent = best.text;
      tip.style.left = Math.max(0, Math.min(canvas.clientWidth - tip.offsetWidth, best.x - tip.offsetWidth / 2)) + "px";
      tip.style.top = canvas.offsetTop + (best.y > tip.offsetHeight + 10 ? best.y - tip.offsetHeight - 8 : best.y + 12) + "px";
    };
    canvas.onpointermove = canvas.onpointerdown = e => {
      const box = canvas.getBoundingClientRect(), zoom = box.width / canvas.clientWidth || 1;
      at = { x: (e.clientX - box.left) / zoom, y: (e.clientY - box.top) / zoom };
      show();
    };
    canvas.onpointerleave = () => { at = null; show(); };
    return show;
  }

  /** @param {any} F @param {any} choice what the settings gave: the plans and the request @param {() => void} [more] called when more signals are known
   * @returns {{ box: HTMLElement, found: () => string, event: (ev: any) => void, end: () => void } | null} */
  function signals(F, { plans, request }, more) {
    const files = filesOf(plans, request.files), left = new Set(plans.flatMap(p => p.plan.steps.filter(detects).map((/** @type {any} */ s) => p.id + "|" + s.id))), mine = new Set(left);
    if (!files.length) return null;
    const box = node("figure"), words = node("figcaption"), canvas = document.createElement("canvas"), tip = node("output"), most = Math.max(40, Math.floor(DOTS / files.length));
    box.className = "flow-signals";
    canvas.setAttribute("role", "img");
    canvas.style.height = `calc(${files.length > ROWS ? 15 : Math.min(24, 6 + 3 * files.length)}rem*var(--tz,1))`;
    tip.hidden = true;
    tip.setAttribute("aria-live", "off");
    box.append(words, canvas, tip);
    const asking = new Set(), again = new Set(), read = new Map();      // read: the files each detection had read at the last question
    let merge = files.length > ROWS ? 1 : 0, over = false, frame = 0, dots = /** @type {any[]} */ ([]);
    const show = pointed(canvas, tip, () => dots);
    const wake = () => {
      if (!frame && !over) frame = requestAnimationFrame(now => {
        frame = 0;
        const r = draw(canvas, files, merge, now);
        dots = r.dots;
        show();
        if (r.moving) wake();
      });
    };
    const total = () => files.reduce((n, f) => n + (f.found?.count || 0), 0);
    const say = () => {
      const done = files.filter(f => f.found);
      words.textContent = I18N.t("flow.wait.signals", { n: total().toLocaleString("en"), k: done.length, m: files.length });
      canvas.setAttribute("aria-label", words.textContent);
    };
    /** Asks for the files of a group that have no signals yet, and once more when a file ended meanwhile. @param {string} group */
    async function ask(group) {
      again.add(group);
      if (asking.has(group)) return;
      asking.add(group);
      while (again.delete(group)) {
        const wait = files.filter(f => f.group === group && !f.found), got = wait.length ? await F.batch.signals(group, wait.map(f => f.name), most).catch(() => []) : [];
        for (const [i, found] of got.entries()) if (found) Object.assign(wait[i], { found, at: performance.now() });
      }
      asking.delete(group);
      if (over) return;
      if (!left.size && !merge) merge = performance.now() + (calm() ? 0 : SWEEP);
      say();
      more?.();
      wake();
    }
    // one after the other: the engine of Data serves the user first
    const trace = async () => {
      for (const f of files) {
        if (over) return;
        if (f.k >= 0) f.line = await getChrom(f.k, "tic", 1).then(thin, () => null);
        wake();
      }
    };
    const seen = new ResizeObserver(wake);
    seen.observe(canvas);
    say();
    trace();
    return {
      box,
      /** The signals of the files read so far, in words. */
      found: () => { const n = total(); return n ? I18N.t(n === 1 ? "flow.step.signals.one" : "flow.step.signals", { n: n.toLocaleString("en") }) : ""; },
      event(ev) {
        const id = ev.group + "|" + ev.passo;
        if (!mine.has(id)) return;
        if (!/^(running|waiting|blocked)$/.test(ev.stato)) left.delete(id);
        const n = left.has(id) ? ev.parte || 0 : files.length;
        if (n === (read.get(id) || 0)) return;
        read.set(id, n);
        ask(ev.group);
      },
      end() { over = true; cancelAnimationFrame(frame); seen.disconnect(); },
    };
  }
  U.signals = signals;
})();
