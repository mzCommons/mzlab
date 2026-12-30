// @ts-check
// The drawing of a Flow run that goes on. First one chromatogram for each file, with a dot on each of its strongest signals (`F.batch.signals`, signals/1). When the engine has matched the
// signals between the files (the stage `groups`) the chromatograms go one over the other at the bottom and the signals rise to their m/z: a map of the rows of the table. When it has the
// products of the molecule (`products` at high resolution, `dig` at unit resolution) they are tied to their parent one after the other. A run without `features.detect` has no drawing.
// This file keeps what is known of the run; flow-button-map.js draws it.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided, M = U.map;
  const { node } = U;
  /** Dots drawn in all and points kept of a chromatogram. */
  const DOTS = 2400, POINTS = 900;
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

  /** The chromatogram of each file, one after the other: the engine of Data serves the user first. @param {any[]} files @param {() => boolean} over @param {() => void} wake */
  async function trace(files, over, wake) {
    for (const f of files) {
      if (over()) return;
      if (f.k >= 0) f.line = await getChrom(f.k, "tic", 1).then(thin, () => null);
      wake();
    }
  }
  /** @param {any} F @param {any} choice what the settings gave: the plans and the request @param {() => void} [more] called when more signals are known
   * @returns {{ box: HTMLElement, found: () => string, event: (ev: any) => void, stage: (item: any) => Promise<void>, end: () => void } | null} */
  function signals(F, { plans, request }, more) {
    const files = filesOf(plans, request.files), left = new Set(plans.flatMap(p => p.plan.steps.filter(detects).map((/** @type {any} */ s) => p.id + "|" + s.id))), mine = new Set(left);
    if (!files.length) return null;
    const box = node("figure"), words = node("figcaption"), canvas = document.createElement("canvas"), tip = node("output"), most = Math.max(40, Math.floor(DOTS / files.length));
    box.className = "flow-signals";
    canvas.setAttribute("role", "img");
    canvas.style.height = "calc(26rem*var(--tz,1))";
    tip.hidden = true;
    tip.setAttribute("aria-live", "off");
    box.append(words, canvas, tip);
    const asking = new Set(), again = new Set(), read = new Map();      // read: the files each detection had read at the last question
    const state = { files, tables: new Map(), links: /** @type {any} */ (null), digits: files.some(f => f.digits === 4) ? 4 : 1 }, found = new Map();      // found: the products of each group
    let over = false, frame = 0, dots = /** @type {any[]} */ ([]);
    const show = pointed(canvas, tip, () => dots);
    const wake = () => {
      if (!frame && !over) frame = requestAnimationFrame(now => {
        frame = 0;
        const r = M.draw(canvas, state, now);
        dots = r.dots;
        show();
        if (r.moving) wake();
      });
    };
    const total = () => files.reduce((n, f) => n + (f.found?.count || 0), 0);
    const say = () => {
      const done = files.filter(f => f.found), rows = [...state.tables.values()].reduce((n, t) => n + t.total, 0), links = state.links;
      words.textContent = links?.list.length ? I18N.t("flow.wait.tied", { k: links.list.length, n: links.total.toLocaleString("en") })
        : rows ? I18N.t("flow.wait.rows", { n: rows.toLocaleString("en") })
          : I18N.t("flow.wait.signals", { n: total().toLocaleString("en"), k: done.length, m: files.length });
      canvas.setAttribute("aria-label", words.textContent);
    };
    /** A stage of the run has a table or the products: they enter the drawing. @param {{ group: string, stage: string, read: () => Promise<Uint8Array | null> }} item */
    async function stage(item) {
      try {
        const bytes = await item.read();
        if (!bytes || over) return;
        M.enter(state, found, item, bytes);
        say();
        wake();
      } catch { /* a drawing that cannot read a table stays as it is and never stops the run */ }
    }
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
      say();
      more?.();
      wake();
    }
    const seen = new ResizeObserver(wake);
    seen.observe(canvas);
    say();
    trace(files, () => over, wake);
    return {
      box,
      stage,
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
