// @ts-check
// Flow (administrator mode): result views of the transformation-product steps. The JSON a step or Tabui writes becomes tables: tptab/1 (products, and the conditions
// of groups/1 with a bar chart of one product), interp/1 (the reading of one row) and reatt/1 (the reactivity of the parent). Pure readers (F.read*) then views.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const { rounded: fx, plain: txt } = F;
  const STATUS = ["Product", "Control", "In-source fragment", "Formed, not explained", "Parent"], KIN = ["None", "Doubtful", "Possible", "Probable", "Certain"];
  /** the bits of the «via» byte: rule 1, cleavage 2, imported 4, MS2 8, network 16 */
  const VIA = /** @type {[number, string][]} */ ([[1, "rule"], [2, "cleavage"], [4, "imported"], [8, "MS2"], [16, "network"]]);
  /** the role of an ion in its row, in words */
  const ION = /** @type {Record<string, string>} */ ({ M: "main ion", adduct: "adduct", isf: "in-source fragment", dimer: "dimer", undetermined: "adduct or fragment" });
  const word = (/** @type {string[]} */ list, /** @type {any} */ n) => n === null || n === undefined ? "" : list[n] || String(n);

  const read = (/** @type {any} */ j) => (j.rows || []).some((/** @type {any} */ r) => r.change !== undefined);
  /** the modification of a product with its formula, or why it has none (`change` and `why` of its interp/1) @param {any} r */
  const change = r => {
    const c = r.change, w = r.why || {}, net = (/** @type {any} */ x) => x.from ? `through the network from row ${x.from} by the rule ${x.rule}` : "";
    if (c) return [c.delta, c.neutral_formula, c.on ? `found at m/z ${fx(c.on.mz, 4)}${ION[c.on.role] ? ` (${ION[c.on.role]})` : ""}` : "", net(c)].filter(Boolean).join(", ");
    return w.by ? `No formula: ${w.by === "ms2" ? "linked by its MS2 only" : net(w) || "its hypothesis has no formula within the tolerance"}` : "";
  };

  /** `tmax_over_half_life` of a row or of a product of kinetics-series/1 → «1.2 (0.8 to ≥ 2.1, n = 3)»; ≥ = a series is still rising at its last time @param {any} v @returns {string} */
  F.halfLives = v => {
    if (!v) return "";
    const at = (/** @type {string} */ k) => `${(v.at_least || []).includes(k) ? "≥ " : ""}${fx(v[k], 2)}`;
    return v.n > 1 ? `${at("median")} (${at("min")} to ${at("max")}, n = ${v.n})` : at("median");
  };
  const timed = (/** @type {any} */ j) => (j.rows || []).some((/** @type {any} */ r) => r.tmax_over_half_life);

  /** whether a control shows the row; null = the control files end before it, so nobody knows @param {boolean | null} there @param {number} ratio */
  const control = (there, ratio) => (there === null ? "not measured" : there ? `yes (×${fx(ratio, 2)})` : "no");

  /** tptab/1 → products table; the modification only for a table whose rows were interpreted, the maximum over the half-life only when the parent has one @param {any} j @returns {{head: string[], rows: string[][], ids: any[]}} */
  F.readTptab = j => ({
    head: ["Row", "ID", "m/z", "RT", "Status", "Kinship", "Explained by", ...(read(j) ? ["Modification"] : []), "Files detected", "Largest area", "Time of maximum", ...(timed(j) ? ["Maximum (parent half-lives)"] : []), "In time 0", "In blank or dark"],
    rows: (j.rows || []).map((/** @type {any} */ r) => [txt(r.row), txt(r.id), fx(r.mz, 4), fx(r.rt, 2), r.via & 128 ? "Not promoted: no local prominence" : word(STATUS, r.status), word(KIN, r.kinship),
      r.via ? VIA.filter(([b]) => r.via & b).map(x => x[1]).join(", ") : "", ...(read(j) ? [change(r)] : []), txt(r.n_det), fx(r.max_area, 0), fx(r.tmax, 1), ...(timed(j) ? [F.halfLives(r.tmax_over_half_life)] : []),
      control(r.in_t0, r.t0_ratio), control(r.in_blank, r.blank_ratio)]),
    ids: (j.rows || []).map((/** @type {any} */ r) => r.row),
  });

  /** groups/1 → the presence matrix (one row per product, one column per condition), the sets, the parent's kinetics @param {any} g */
  F.readGroups = g => {
    const ids = (g.conditions || []).map((/** @type {any} */ c) => c.id);
    const cell = (/** @type {any} */ c) => !c.present ? "absent" : `present, area ${fx(c.area, 0)}${c.ratio_ref !== null && c.ratio_ref !== undefined && c.ratio_ref !== 1 ? `, ×${fx(c.ratio_ref, 2)} of the reference` : ""}`;
    return {
      matrix: { ids: (g.rows || []).map((/** @type {any} */ r) => r.row), head: ["Product", "m/z", "RT", "Neutral formula", ...ids], rows: (g.rows || []).map((/** @type {any} */ r) => [txt(r.tp_name), fx(r.mz, 4), fx(r.rt, 2), txt(r.neutral_formula), ...(r.cond || []).map(cell)]) },
      sets: { members: (g.sets || []).map((/** @type {any} */ s) => s.rows || []), head: ["Conditions", "Products"], rows: (g.sets || []).map((/** @type {any} */ s) => [(s.conditions || []).join(" + "), String((s.rows || []).length)]) },
      parent: { head: ["Condition", "Rate constant k (1/min)", "Half-life (min)", "Share left"], rows: (g.conditions || []).map((/** @type {any} */ c) => [c.id, fx(c.parent && c.parent.k, 5), fx(c.parent && c.parent.half_life, 1), fx(c.parent && c.parent.remaining, 3)]) },
      ids,
    };
  };

  /** interp/1 → a list of «what, value» rows and the candidate classes of the site @param {any} j */
  F.readInterp = j => {
    const kv = /** @type {string[][]} */ ([]), add = (/** @type {string} */ k, /** @type {any} */ v) => { if (v !== "" && v !== null && v !== undefined) kv.push([k, String(v)]); };
    const ch = j.change || {}, ms2 = j.ms2 || {}, scans = ms2.scans || [], vp = j.vs_parent || {}, site = j.site || {}, p = j.parent || {};
    add("Row", j.id); add("Parent", [p.ion_formula, p.mz !== undefined ? `m/z ${fx(p.mz, 4)}` : ""].filter(Boolean).join(", "));
    add("Change", ch.delta); add("Product ion formula", ch.ion_formula); add("Found on another ion", ch.on ? `m/z ${fx(ch.on.mz, 4)}${ION[ch.on.role] ? ` (${ION[ch.on.role]})` : ""}` : ""); add("Mass error (ppm)", fx(ch.ppm, 2));
    add("Read through the network", ch.from ? `from row ${ch.from} by the rule ${ch.rule}` : "");
    add("No formula", !j.change && j.why ? { network: `linked by the network to row ${j.why.from} by the rule ${j.why.rule}, which has no formula`, ms2: "linked by its MS2 only", hypothesis: "its hypothesis has no formula within the tolerance" }[/** @type {"network" | "ms2" | "hypothesis"} */ (j.why.by)] : "");
    add("Other changes considered", (ch.alternatives || []).map((/** @type {any} */ a) => a.delta).join(", "));
    add("MS2 scans", scans.length); add("Files with MS2", ms2.files_with_ms2); add("Mixed spectra left out", scans.filter((/** @type {any} */ s) => s.chimeric).length || "");
    add("Modified cosine to the parent", fx(vp.cos_mod, 3)); add("Spectral entropy similarity", fx(vp.entropy, 3));
    add("Fragments shared with the parent", (vp.equal || []).length || ""); add("Fragments shifted by the change", (vp.shifted || []).length || "");
    const qc = j.qc || {}, qf = qc.files || [];
    add("Pooled and QC files with a peak", qf.length ? qf.filter((/** @type {any} */ f) => f.peak).length + " of " + qf.length : "");
    add("MS2 scans in pooled and QC files", qf.length ? qf.reduce((/** @type {number} */ n, /** @type {any} */ f) => n + f.scans, 0) : "");
    add("Pooled and QC: modified cosine to the parent", fx(qc.vs_parent?.cos_mod, 3));
    add("Site: change", site.transform); add("Site: confidence", txt(site.confidence)); add("Site: reasons", (site.reasons || []).join(", ")); add("Site: zone", site.region ? site.region.name : ""); add("Site: informative fragments", site.informative); add("Site: margin", fx(site.margin, 2));
    add("Row hidden by", j.hidden);
    return {
      summary: { head: ["What", "Value"], rows: kv },
      classes: { head: ["Class", "Kind", "Status", "Group", "Support", "For", "Against"], rows: (site.classes || []).map((/** @type {any} */ c) => [txt(c.id), txt(c.kind), txt(c.status), txt(c.group), fx(c.support, 3), txt(c.n_support), txt(c.n_against)]) },
    };
  };

  /** reatt/1 → one row per atom: the Fukui indices and the charge @param {any} j @returns {{head: string[], rows: string[][]}} */
  F.readReatt = j => ({
    head: ["Atom", "Element", "Heavy-atom index", "Charge", "f(+)", "f(0)", "f(−)", "Dual"],
    rows: (j.atoms || []).map((/** @type {any} */ a) => [txt(a.i), txt(a.el), txt(a.heavy_index), fx(a.q, 3), fx(a.f_plus, 3), fx(a.f_zero, 3), fx(a.f_minus, 3), fx(a.dual, 3)]),
  });

  /** bars of one number per condition: the data table sits under it (the caller) @param {{id: string, v: number}[]} items @param {string} label */
  F.condBars = (items, label) => {
    const ns = "http://www.w3.org/2000/svg", W = 480, H = 160, L = 10, B = 40, T = 8, svg = document.createElementNS(ns, "svg"), top = Math.max(...items.map(i => i.v), 0) || 1;
    svg.setAttribute("viewBox", `0 0 ${W} ${H}`); svg.setAttribute("class", "flx-sticks"); svg.setAttribute("role", "img"); svg.setAttribute("aria-label", label);
    const step = (W - L * 2) / Math.max(items.length, 1), bw = Math.min(48, step * 0.6);
    items.forEach((it, k) => {
      const h = (H - T - B) * it.v / top, x = L + step * k + (step - bw) / 2, r = document.createElementNS(ns, "rect");
      r.setAttribute("x", String(x)); r.setAttribute("y", String(H - B - h)); r.setAttribute("width", String(bw)); r.setAttribute("height", String(Math.max(h, 0)));
      r.setAttribute("class", "flx-bar"); r.setAttribute("style", `fill:var(--gv${(k % 8) + 1}, var(--accent))`);
      const t = document.createElementNS(ns, "text"); t.setAttribute("x", String(x + bw / 2)); t.setAttribute("y", String(H - B + 14)); t.setAttribute("text-anchor", "middle"); t.setAttribute("class", "flx-tick"); t.textContent = it.id;
      svg.append(r, t);
    });
    return svg;
  };

  /** @param {HTMLElement} host @param {string} caption @param {{head: string[], rows: string[][], ids?: any[], members?: any[][]}} t @param {string} label */
  const table = (host, caption, t, label) => t.rows.length && F.drawTable(host, { caption, head: t.head, rows: t.rows, label, ids: t.ids, members: t.members });

  /** the conditions block of a tptab/1: matrix, a chart of the area of one product per condition with its table, the sets and the parent @param {HTMLElement} host @param {any} g @param {string} name */
  const conditions = (host, g, name) => {
    const { el } = F, d = F.readGroups(g);
    table(host, `${name}, conditions`, d.matrix, `Conditions of ${name}`);
    if (g.rows && g.rows.length && d.ids.length) {
      const show = el("div", { class: "flx-one" }), pick = /** @type {HTMLSelectElement} */ (el("select", { "aria-label": "Product to draw", onchange: () => { draw(Number(pick.value)); F.select(String(g.rows[Number(pick.value)].row), "conditions"); } }, ...g.rows.slice(0, 300).map((/** @type {any} */ r, /** @type {number} */ i) => el("option", { value: String(i), text: `${r.tp_name} (m/z ${fx(r.mz, 4)})` }))));
      /** @param {number} i */
      const draw = i => {
        const r = g.rows[i], items = d.ids.map((/** @type {string} */ id, /** @type {number} */ k) => ({ id, v: Number(r.cond && r.cond[k] && r.cond[k].area) || 0 }));
        show.replaceChildren(F.condBars(items, `Area of ${r.tp_name} in each condition`));
        F.drawTable(show, { caption: `Area of ${r.tp_name}`, head: ["Condition", "Area"], rows: items.map((/** @type {any} */ x) => [x.id, fx(x.v, 0)]), label: `Area of ${r.tp_name} per condition` });
      };
      host.append(el("label", { class: "fl-note" }, "Product ", pick), show); draw(0);
      // the product picked in another view of the same table is the one drawn here
      const stop = F.onSelect((/** @type {string | null} */ id, /** @type {string} */ from) => {
        if (!host.isConnected) { stop(); return; }
        const at = g.rows.slice(0, 300).findIndex((/** @type {any} */ r) => String(r.row) === id);
        if (from !== "conditions" && at >= 0) { pick.value = String(at); draw(at); }
      });
    }
    table(host, `${name}, sets`, d.sets, `Sets of ${name}`); table(host, `${name}, parent`, d.parent, `Parent of ${name}`);
  };

  /** JSON → the view of its format; a wrong shape says so @param {string} text @param {string} label @param {HTMLElement} host */
  const open = (text, label, host) => {
    const { el } = F, j = JSON.parse(text), kind = j.schema || j.format;
    if (kind === "tptab/1" || kind === "groups/1") F.watchRows(host, "products");
    if (kind === "tptab/1") {
      if (!j.rows || !j.rows.length) { host.append(el("p", { class: "fl-note", text: `${label} has no products to show.` })); return; }
      table(host, label, F.readTptab(j), `Table ${label}`);
      if (F.tptabDetail) F.tptabDetail(host, j, label);
      if (j.groups) conditions(host, j.groups, label);
      else if (j.gruppi) host.append(el("p", { class: "fl-note", text: `${label} has the old \"gruppi\" key, which is no longer read: run the analysis again to get \"groups\".` }));
    } else if (kind === "groups/1") conditions(host, j, label);
    else if (kind === "interp/1") { const d = F.readInterp(j); table(host, label, d.summary, `Reading of ${label}`); table(host, `${label}, site classes`, d.classes, `Site classes of ${label}`); }
    else if (kind === "reatt/1" || j.atoms) table(host, label, F.readReatt(j), `Table ${label}`);
    else host.append(el("p", { class: "fl-note", text: `${label} is not a file this view knows (tptab/1, groups/1, interp/1 or reatt/1)${/^gruppi\b/.test(kind) ? "; the old gruppi format is now groups/1, run the analysis again" : ""}.` }));
  };
  F.openTabui = open;
  F.registerView({ id: "tp", title: "Products", types: ["tp"], accepts: (/** @type {any} */ item) => /\.json$/i.test(item.label), open: async (/** @type {HTMLElement} */ host, /** @type {any} */ item) => open(await item.text(), item.label, host) });
})();
