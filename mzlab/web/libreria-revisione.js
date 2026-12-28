// @ts-check
// Display controls operate on the rendered table. Level assessment always sees the full search.
// Both references in a comparison must index the same experimental peak list.
import { acquisitionContext, retentionDelta } from "./libreria-contesto.js";
import { sessionLedger as history } from "./libreria-registro.js";
import { structureController } from "./libreria-struttura.js";
const t = I18N.t.bind(I18N);


/** @param {any} V */
export function mount(V) {
  mountView(V);
  historyButton(V, history);
  acquisition(V, acquisitionContext());
}

/** @param {any} V @param {any} r */
export function selected(V, r) {
  intensity(V, r);
  compare(V, r);
  molecule(V, r, structureController, retentionDelta(r));
}
/** @param {string} label @param {()=>void} click */
function button(label, click) {
  const b = document.createElement("button");
  b.type = "button"; b.textContent = label; b.onclick = click;
  return b;
}

/** @param {any} V */
export function mountView(V) {
  const { st, $ } = V;
  const bar = document.createElement("div"), input = document.createElement("input"), count = document.createElement("output");
  const menu = document.createElement("details"), title = document.createElement("summary"), fields = document.createElement("div");
  bar.className = "lw-tools"; menu.className = "lw-pop"; fields.className = "lw-menu";
  title.textContent = t("lw.view.columns"); menu.append(title, fields);
  input.type = "search"; input.placeholder = t("lw.view.filter"); input.setAttribute("aria-label", input.placeholder);
  const hidden = [new Set(), new Set()];
  const reset = button(t("lw.view.reset"), () => {
    input.value = ""; hidden.forEach(s => s.clear()); menu.open = false; refresh(); input.focus();
  });
  bar.append(input, count, menu, reset); $("#lw-list").before(bar);
  bar.addEventListener("keydown", e => { if (e.key === "Escape" && menu.open) { e.preventDefault(); menu.open = false; title.focus(); } });
  menu.addEventListener("focusout", e => { if (e.relatedTarget instanceof Node && !menu.contains(e.relatedTarget)) menu.open = false; });
  /** @type {HTMLElement} */
  const box = $("#lw-list");
  function filter() {
    const term = input.value.toLowerCase().trim();
    let n = 0, total = 0;
    for (const tr of box.querySelectorAll("tr.row")) {
      const row = /** @type {HTMLTableRowElement} */ (tr);
      const i = Number(row.dataset.i);
      const r = (st.tab === "an" ? st.an : st.res).results[i];
      const match = !term || [r.name, r.lib, r.type, r.formula, r.ik, r.accession].some(x => String(x ?? "").toLowerCase().includes(term));
      if (!row.dataset.folded) row.dataset.folded = row.hidden ? "yes" : "no";
      row.hidden = term ? !match : row.dataset.folded === "yes";
      total++; if (match) n++;
    }
    const outside = term && !box.querySelector("tr.sel:not([hidden])");
    count.textContent = t("lw.view.count", { n, total }) + (outside ? " · " + t("lw.view.outside") : "");
  }
  function refresh() {
    const table = box.querySelector("table");
    bar.hidden = !table; fields.replaceChildren();
    if (!table) return;
    const set = hidden[st.tab === "an" ? 1 : 0];
    const cols = table.querySelectorAll("col");
    Array.from(table.rows[0].cells).forEach((cell, i) => {
      if (!i) return;
      const label = document.createElement("label"), check = document.createElement("input");
      check.type = "checkbox"; check.checked = !set.has(i);
      label.append(check, cell.textContent || ""); fields.append(label);
      const apply = () => {
        if (check.checked) set.delete(i); else set.add(i);
        if (cols[i]) cols[i].hidden = !check.checked;
        for (const row of table.rows) row.cells[i].hidden = !check.checked;
      };
      check.onchange = apply; apply();
    });
    filter();
  }
  input.oninput = filter;
  box.addEventListener("click", () => { if (input.value && box.querySelector("table")) filter(); });
  st.refreshView = refresh;
  refresh();
}

/** @param {any} V @param {any} ref */
export function compare(V, ref) {
  const { st, $ } = V, analog = st.sel.k === "an";
  const host = document.createElement("div");
  host.className = "lw-compare"; $("#lw-strip").after(host);
  const query = analog ? ref.qa : st.res.query;
  const pin = st.compare;
  if (pin && (pin.result !== st.res || pin.mode !== st.sel.k)) st.compare = null;
  /** @param {any} row */
  function matched(row) {
    const q = analog ? row.qa : query;
    if (!q?.mz?.length || !query?.it || !q.it || q.mz.length !== query.mz.length || !row.pairs?.length) return null;
    const indices = new Set();
    for (let i = 0; i < q.mz.length; i++) if (q.mz[i] !== query.mz[i] || q.it[i] !== query.it[i]) return null;
    for (const [i,j] of row.pairs) {
      if (!Number.isInteger(i) || !Number.isInteger(j) || !Number.isFinite(q.mz[i]) || !Number.isFinite((analog ? row.la : row).mz?.[j])) return null;
      indices.add(i);
    }
    return indices;
  }
  function show() {
    const a = st.compare?.ref;
    const b = button(t(a ? "lw.view.unpin" : "lw.view.compare"), () => {
      st.compare = a ? null : { result: st.res, mode: st.sel.k, ref };
      show(); host.querySelector("button")?.focus();
    });
    host.replaceChildren(b);
    if (!a) return;
    host.append(" ", a.name || "–");
    if (a === ref) { host.append(" · ", t("lw.view.pick")); return; }
    const left = matched(a), right = matched(ref);
    if (!left || !right) { host.append(" · ", t("lw.view.noPairs")); return; }
    for (const [label, ids] of /** @type {[string, number[]][]} */ ([
      [t("lw.view.common"), [...left].filter(i => right.has(i))],
      [t("lw.view.pinned"), [...left].filter(i => !right.has(i))],
      [t("lw.view.current"), [...right].filter(i => !left.has(i))]
    ])) {
      const line = document.createElement("div");
      line.textContent = label + " (" + ids.length + ")  " + ids.map(i => query.mz[i].toFixed(4)).join(" · ");
      host.append(line);
    }
  }
  show();
}

/** List the measured points, not canvas bins or inferred co-isolations. Build rows only on demand.
 * @param {HTMLElement} panel @param {any} event @param {number[]} indices */
function neighbors(panel, event, indices) {
  const details = document.createElement("details"), summary = document.createElement("summary");
  summary.textContent = t("lw.view.neighbors", { n: indices.length });
  if (!indices.length) { panel.append(summary.textContent); return; }
  details.append(summary); panel.append(details);
  details.ontoggle = () => {
    if (!details.open) return;
    details.ontoggle = null;
    const table = document.createElement("table"), head = table.createTHead().insertRow();
    table.style.overflowWrap = "anywhere";
    const mass = (/** @type {number} */ value) => Number(value.toFixed(4)) === value ? value.toFixed(4) : String(value);
    table.createCaption().textContent = Number.isFinite(event.precursor)
      ? t("lw.view.selectedIon", { mz: mass(event.precursor) }) : t("lw.view.ms1");
    for (const key of ["lw.view.mz", "lw.view.signal"]) {
      const th = document.createElement("th");
      th.scope = "col"; th.textContent = t(key); head.append(th);
    }
    const body = table.createTBody(), { mz, y } = event.ms1;
    let next = 0;
    function append() {
      const end = Math.min(next + 30, indices.length);
      while (next < end) {
        const i = indices[next++], row = body.insertRow();
        row.insertCell().textContent = mass(mz[i]);
        row.insertCell().textContent = String(y[i]);
      }
      more.hidden = next === indices.length;
    }
    const more = button(t("lw.view.morePoints"), append);
    details.append(table, more); append();
  };
}

/** One min/max envelope per pixel preserves narrow peaks on long traces.
 * @param {HTMLElement} host @param {any} event @param {boolean} survey */
function chart(host, event, survey) {
  const panel = document.createElement("figure"), caption = document.createElement("figcaption");
  panel.append(caption); host.append(panel);
  const data = survey ? event.ms1 : event.xic, bounds = event.bounds;
  caption.textContent = survey ? t("lw.view.ms1") : t("lw.view.xic");
  if (!data || (survey && !bounds)) { panel.append(t("lw.view.unavailable")); return; }
  const x = survey ? data.mz : data.rt, y = data.y;
  const pad = survey ? (bounds.hi - bounds.lo) * 0.25 : 0;
  const lo = survey ? bounds.lo - pad : x[0], hi = survey ? bounds.hi + pad : x[x.length - 1];
  if (!(hi > lo)) { panel.append(t("lw.view.unavailable")); return; }
  const w = 640, h = 104;
  const pos = (/** @type {number} */ v) => Math.round((v - lo) / (hi - lo) * (w - 1));
  const indices = [];
  const top = new Float64Array(w), bottom = new Float64Array(w).fill(Infinity);
  for (let i = 0; i < x.length; i++) {
    if (!Number.isFinite(x[i]) || x[i] < lo || x[i] > hi || !Number.isFinite(y[i])) continue;
    if (survey && x[i] >= bounds.lo && x[i] <= bounds.hi && y[i] > 0) indices.push(i);
    const k = pos(x[i]); top[k] = Math.max(top[k], y[i]); bottom[k] = Math.min(bottom[k], Math.max(0, y[i]));
  }
  const max = top.reduce((peak, v) => Math.max(peak, v), 0);
  if (!max) { panel.append(t("lw.view.unavailable")); return; }
  const marker = survey ? event.precursor : event.rt;
  const cv = document.createElement("canvas");
  cv.width = w; cv.height = h;
  const c = cv.getContext("2d"); if (!c) return;
  const style = getComputedStyle(host), accent = style.getPropertyValue("--accent").trim() || style.color;
  if (survey) {
    c.fillStyle = accent; c.globalAlpha = 0.12;
    c.fillRect(pos(bounds.lo), 0, pos(bounds.hi) - pos(bounds.lo), h); c.globalAlpha = 1;
  }
  c.strokeStyle = style.color; c.lineWidth = 2; c.beginPath();
  const py = (/** @type {number} */ v) => h - 1 - (h - 6) * v / max;
  let first = true;
  for (let k = 0; k < w; k++) if (Number.isFinite(bottom[k])) {
    if (survey || first) c.moveTo(k, survey ? h : py(bottom[k])); else c.lineTo(k, py(bottom[k]));
    c.lineTo(k, py(top[k])); first = false;
  }
  c.stroke();
  if (Number.isFinite(marker) && marker >= lo && marker <= hi) {
    c.strokeStyle = accent; c.lineWidth = 3; c.setLineDash([6, 4]); c.beginPath(); c.moveTo(pos(marker), 0); c.lineTo(pos(marker), h); c.stroke();
  }
  const range = document.createElement("div");
  const source = survey ? t(data.source === "parent" ? "lw.view.parent" : "lw.view.nearest", { rt: data.rt.toFixed(3), dt: (data.offsetMin * 60).toFixed(2) })
    : t("lw.view.trace", { mz: data.mz.toFixed(4), tol: data.toleranceDa.toPrecision(3) });
  caption.append(" · ", source);
  const mid = survey ? t("lw.view.window", { lo: bounds.lo.toFixed(4), hi: bounds.hi.toFixed(4) }) : t("lw.view.event", { rt: event.rt.toFixed(3) });
  for (const text of [lo.toFixed(survey ? 3 : 2), mid, hi.toFixed(survey ? 3 : 2)]) {
    const s = document.createElement("span"); s.textContent = text; range.append(s);
  }
  cv.setAttribute("role", "img"); cv.setAttribute("aria-label", caption.textContent + " · " + mid);
  const toggle = button(t("lw.view.expand"), () => {
    const wide = panel.classList.toggle("lw-wide");
    toggle.setAttribute("aria-expanded", String(wide));
    toggle.textContent = t(wide ? "lw.view.reduce" : "lw.view.expand");
  });
  toggle.setAttribute("aria-expanded", "false");
  caption.prepend(toggle);
  panel.append(cv, range);
  if (survey) {
    const label = document.createElement("div");
    const notes = [];
    if (Number.isFinite(event.center)) notes.push(t("lw.view.center") + " " + event.center.toFixed(4));
    if (event.aggregate) {
      const a = event.aggregate;
      notes.push(t("lw.view.aggregate") + " " + Math.round(100 * a.share) + "% · " + a.scans + " MS²");
      if (a.assumed) notes.push(t("lw.view.assumed"));
    }
    label.textContent = notes.join(" · "); panel.append(label);
    neighbors(panel, event, indices);
  }
}

/** @param {any} V @param {any} context */
export function acquisition(V, context) {
  const { d, q, $ } = V;
  const host = document.createElement("section");
  host.className = "lw-quality"; host.setAttribute("aria-label", t("lw.view.quality"));
  $(".lw-left").append(host);
  d.addEventListener("close", () => context.clear(), { once: true });
  context.load(q, (/** @type {any} */ event) => {
    if (!host.isConnected || !event) { host.remove(); return; }
    chart(host, event, false); chart(host, event, true);
  });
}

/** @param {any} V @param {any} r @param {any} controller @param {number|null} delta */
export function molecule(V, r, controller, delta) {
  const { $, d } = V, mol = $("#lw-mol"), info = document.createElement("div");
  info.className = "lw-properties"; $(".lw-meta").append(info);
  const actions = document.createElement("div");
  actions.className = "lw-actions";
  const annotate = $(".lw-meta [data-review=open]");
  if (annotate) actions.append(annotate);
  $(".lw-meta").append(actions);
  const panel = controller((/** @type {any} */ p) => {
    if (!mol.isConnected || !d.open) return;
    info.replaceChildren();
    if (p.stereoUnconfirmed) info.append(document.createTextNode(t("lw.view.stereo")));
    /** @param {string} key @param {Array<string|null>} items @param {string} [why] tooltip of the line */
    function add(key, items, why) {
      const values = items.filter(Boolean);
      if (!values.length) return;
      const line = document.createElement("div");
      if (why) line.title = why;
      line.textContent = t(key) + "  " + values.join(" · "); info.append(line);
    }
    const a = p.calculated, e = p.estimates;
    for (const value of p.reported) add("lw.view.reported", [value.key + " " + value.value, value.unit, value.source, value.conditions]);
    add("lw.view.reported", [$(".lw-meta [data-lw-copy=formula]") ? null : p.reportedFormula, delta == null ? null : "ΔRT " + (delta > 0 ? "+" : "") + delta.toFixed(3) + " min"]);
    if (a) add("lw.view.calculated", [!a.isotopes.length && a.formula !== p.reportedFormula ? a.formula : null,
      a.neutralExactMassDa == null ? null : a.neutralExactMassDa.toFixed(5) + " Da", a.tpsaA2 == null ? null : "TPSA " + a.tpsaA2.toFixed(0) + " Å²"]);
    if (e) add("lw.view.estimated", [e.logP == null ? null : "logP " + e.logP.toFixed(2),
      e.logSImpossible ? "logS (mol/L) –" : e.logSMolPerL == null ? null : "logS (mol/L) " + e.logSMolPerL.toFixed(2)],
      e.logSImpossible ? t("common.logs.impossible") : undefined);
    if (!p.svg) { mol.hidden = true; if (!p.smiles) info.append(t("lw.view.unknown")); return; }
    info.title = p.engine.name + " " + p.engine.version;
    mol.hidden = false; mol.innerHTML = p.svg;
    mol.setAttribute("role", "img");
    mol.setAttribute("aria-label", t("lw.view.candidate"));
    if (typeof setView === "function" && window.TPDraw?.load) actions.append(button(t("lw.view.draw"), async () => {
      if (await panel.openDraw() && mol.isConnected && d.open) { d.close(); setView("draw"); }
    }));
  });
  panel.select(r, Array.isArray(r.properties) ? r.properties.filter((/** @type {any} */ prop) => prop?.key && prop.value != null) : []);
}

/** Keep the engine's explanation when it uses a special evidence path.
 * @param {any} lv @param {any[]} analogs @param {any} limits */
export function reason(lv, analogs, limits) {
  const best = lv.best;
  const leading = analogs.reduce((value, row) => Math.max(value, row.mcos), -Infinity);
  const gates = lv.gates || [];
  const checks = gates.filter((/** @type {any} */ g) => !g.ok);
  const show = checks.length ? checks : [];   // a check that passed repeats a column of the table: only a failed one explains the level
  const evidence = show.map((/** @type {any} */ g) => g.txt).join(" · ");
  if (!best && lv.why === "empty" && Number.isFinite(leading) && Number.isFinite(limits.analog_mcos_min) && leading < limits.analog_mcos_min)
    return t("lw.view.limit", { score: leading.toFixed(3), limit: limits.analog_mcos_min });
  if (lv.why === "none" && best && evidence) return evidence;   // the name is in the box above and in the card
  if (lv.why === "2a" && evidence) return evidence;
  if (lv.why === "few_peaks" && best && Number.isFinite(best.explained))
    return t("lw.view.short", { n: best.shared, total: best.nlib, pct: Math.round(100 * best.explained) }) + " · " + evidence;
  if (lv.why === "provvisorio" && Number.isFinite(limits.entropy_provisional))
    return lv.decisive + " · " + t("lv.gate.ent") + " ≥ " + limits.entropy_provisional;
  if (lv.why === "analogo" && Number.isFinite(limits.analog_mcos_min))
    return lv.decisive + " · " + t("lib.an.mcos") + " ≥ " + limits.analog_mcos_min;
  return lv.decisive;
}

/** One session shared across review windows. Keep the existing per-entry storage independent.
 * @param {any} V @param {any} ledger */
export function historyButton(V, ledger) {
  const { st, $ } = V;
  function open() {
    const dlg = document.createElement("dialog"), heading = document.createElement("h3");
    dlg.className = "lw-ledger"; heading.textContent = t("lw.view.review"); dlg.setAttribute("aria-label", heading.textContent);
    const search = document.createElement("input"), scope = document.createElement("select"), count = document.createElement("output");
    search.type = "search"; search.placeholder = t("lw.view.filter"); search.setAttribute("aria-label", search.placeholder);
    scope.setAttribute("aria-label", heading.textContent);
    scope.add(new Option(t("lw.view.latest"), "latest")); scope.add(new Option(t("lw.view.revisions"), "all"));
    const area = document.createElement("div"), table = document.createElement("table");
    area.append(table);
    const all = JSON.parse(ledger.exportRows().json).rows;
    const replaced = new Set(all.map((/** @type {any} */ r) => r.previous));
    function reviewFilter() {
      const query = search.value.trim(), term = query.toLowerCase();
      // The standalone review window can run without the main page helpers.
      const formula = (window.MOLUI?.formulaInput(query) ?? query).toLowerCase();
      return (/** @type {any} */ r) => (scope.value === "all" || !replaced.has(r.id)) &&
        ([r.name,r.library,r.file,r.status,r.accession].some(x => String(x ?? "").toLowerCase().includes(term)) ||
          String(r.formula ?? "").toLowerCase().includes(formula));
    }
    /** @param {"json"|"tsv"} ext */
    function download(ext) {
      const out = ledger.exportRows(reviewFilter());
      if (!out.count) return;
      const link = document.createElement("a");
      link.download = "library-reviews." + ext;
      link.href = URL.createObjectURL(new Blob([out[ext]], { type: ext === "json" ? "application/json" : "text/tab-separated-values" }));
      link.click(); setTimeout(() => URL.revokeObjectURL(link.href), 30000);
    }
    const tsv = button("TSV", () => download("tsv")), json = button("JSON", () => download("json"));
    function render() {
      table.replaceChildren();
      const head = table.createTHead().insertRow();
      for (const name of [t("lw.view.rev"), t("lw.view.file"), t("lw.view.scan"), t("lw.view.mode"), t("lib.col.name"),
        t("lib.col.library"), t("lv.proposed"), t("lv.decided"), t("lw.review.status"), t("lw.review.notes")]) {
        const th = document.createElement("th"); th.scope = "col"; th.textContent = name; head.append(th);
      }
      const body = table.createTBody(), rows = all.filter(reviewFilter());
      for (const r of rows) {
        const tr = body.insertRow();
        for (const v of [r.revision,r.file,r.scan,r.mode,r.name,r.library,r.proposedLevel,r.decidedLevel,r.status,r.note])
          tr.insertCell().textContent = String(v ?? "–");
      }
      count.textContent = all.length ? t("lw.view.records", { n: rows.length, total: all.length }) : t("lw.view.noDecision");
      tsv.disabled = json.disabled = !rows.length;
    }
    search.oninput = scope.onchange = render;
    dlg.append(heading, search, scope, count, tsv, json, button(t("lw.review.close"), () => dlg.close()), area);
    document.body.append(dlg); dlg.onclose = () => dlg.remove(); render(); dlg.showModal();
  }
  st.record = (/** @type {any} */ scope, /** @type {any} */ row) => ledger.append(scope, row);
  $(".lw-tools").append(button(t("lw.view.review"), open));
}

/** @param {any} V @param {any} limits @param {(code:string)=>string} tag */
export function explain(V, limits, tag) {
  const { st, $ } = V, lv = st.lv;
  const line = document.createElement("div");
  line.className = "lw-reason";
  const label = lv.decided ? t("lw.view.proposal") + " " + tag(lv.proposed) : t("lw.view.proposal");
  const why = reason(lv, st.an?.results || [], limits);
  line.textContent = [label, why].filter(Boolean).join(" · ");
  if (lv.decided) $(".lw-vd .lvb").after(" " + t("lw.view.saved") + " · ");
  $(".lw-why").before(line);
}

/** @param {any} V @param {any} r */
export function intensity(V, r) {
  const { st, $ } = V;
  let text;
  if (st.sel.k === "an") {
    if (!Number.isInteger(r.shifted) || !Number.isInteger(r.matched) || r.shifted > r.matched) return;
    text = t("lw.view.direct") + " " + (r.matched - r.shifted) + " · " + t("lw.view.shifted") + " " + r.shifted;
  } else {
    if (!Number.isFinite(r.explained)) return;
    text = t("lw.view.intensity") + " " + (100 * r.explained).toFixed(1) + "%";
  }
  const row = $(".lw-meta h4").nextElementSibling;
  row.append(" · ", text);
}
