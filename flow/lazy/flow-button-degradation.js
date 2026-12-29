// @ts-check
// The Preview box of the Flow settings (issue FLOW-PREVIEW-CHANGES): before Start, how the parent goes along the time, the total signal of each file and the
// signals that are new or gone between two times. Each piece asks the engine (`api/flowpreview`, mzlab_core::flowpreview) and appears when its answer comes; none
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
@container (min-width:520px){.flow-pv-grid{grid-template-columns:1fr 1fr}.flow-pv-map{grid-column:1/-1}}@container (min-width:860px){.flow-pv-grid{grid-template-columns:minmax(0,1fr) minmax(0,1.1fr) minmax(0,2fr)}.flow-pv-map{grid-column:auto}.flow-pv-two{grid-template-columns:minmax(0,1fr) minmax(0,2fr)}}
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
  let revision = 0, shown = "", box = /** @type {HTMLElement | null} */ (null);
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
    signal.s.append(note);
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
    grid.className = "flow-pv-grid" + (withParent ? "" : " flow-pv-two");
    root.setAttribute("aria-busy", "true");
    grid.append(...(withParent ? [parentBox.s] : []), signal.s, map.s);
    root.append(grid);
    host.replaceChildren(root);
    return { root, parent: parentBox.plot, signal: signal.plot, signalSub: signal.sub, note, map: map.plot, legend, pick };
  }

  /** @param {HTMLElement} body @param {{ files: any[], request?: any, doc: any, plans: any[] }} what @returns {boolean | Promise<boolean>} whether there is something to show */
  U.preview = (body, { files, doc, plans }) => {
    const turn = ++revision;
    return slots().then(async k => {
      if (turn !== revision) return false;
      const times = series(files, doc, plans, k), all = times.flatMap(t => t.files);
      if (times.length < 2) { shown = ""; return false; }
      const par = parent(doc), key = JSON.stringify([times.map(t => [t.time, ids(t.files)]), par?.mz]);
      if (key === shown && box === body.firstElementChild) return true;
      shown = key;
      const ui = layout(body, !!par);
      box = ui.root;
      run(turn, ui, times, all, par).catch(() => { /* a piece that fails stays empty: the settings do not depend on it */ }).finally(() => { if (turn === revision) ui.root.removeAttribute("aria-busy"); });
      return true;
    }).catch(() => false);
  };

  /** The pieces, one after the other, each drawn when its answer arrives. @param {number} turn @param {any} ui @param {any[]} times @param {any[]} all @param {{ mz: number } | null} par */
  async function run(turn, ui, times, all, par) {
    const D = U.pvDraw, live = () => turn === revision;
    const signal = await ask(`kind=signal&k=${ids(all)}`);
    if (!live()) return;
    const sig = new Map(signal?.files?.map((/** @type {any} */ r, /** @type {number} */ i) => [all[i].name, r.signal]) || []);
    if (sig.size) D.bars(ui.signal, times, sig, new Set()); else ui.signal.replaceChildren();
    const n = times[0].files.length;
    if (n > 1 && times.every(t => t.files.length === n)) ui.signalSub.textContent = I18N.t("flow.pv.replicates", { n });
    let reference = all[0];
    if (par) {
      const p = await ask(`kind=parent&k=${ids(all)}&mz=${par.mz}`);
      if (!live()) return;
      const h = p?.files?.map((/** @type {any} */ r) => r.height) || [], top = Math.max(0, ...h), first = h.findIndex((/** @type {number} */ v) => v >= top * 0.1 && v > 0);
      if (first >= 0) {
        reference = all[first];
        D.line(ui.parent, times, new Map(all.map((f, i) => [f.name, h[i] / h[first] * 100])));
      } else ui.parent.replaceChildren();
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

  /** Replicates of one time: the file that has far more changes against the others than they have among themselves is told under the bars. @param {number} turn @param {any} ui @param {any[]} times @param {Map<string, number>} sig */
  async function replicates(turn, ui, times, sig) {
    const odd = new Set(), said = [];
    for (const t of times) {
      if (t.files.length < 3) continue;
      const r = await ask(`kind=group&k=${ids(t.files)}`);
      if (turn !== revision) return;
      r?.files?.forEach((/** @type {any} */ x, /** @type {number} */ i) => { if (x.odd) { odd.add(t.files[i].name); said.push(I18N.t("flow.pv.differs", { time: U.pvDraw.minutes(t.time), n: i + 1 })); } });
    }
    if (!odd.size) return;
    U.pvDraw.bars(ui.signal, times, sig, odd);
    ui.note.replaceChildren(...said.map(s => { const b = node("b", s); return b; }));
  }
})();
