// @ts-check
// The page of one compound of the Flow results: it takes the place of the table and gives it back. What the row is and what changed from the molecule stay in view with the signal, the MS2,
// the areas and the isotopes; the rest waits closed, and a part without data is not there. The numbers are the engine's (attrib/1, row_traces/2, iso-fit/1, rete/1, sites/1).
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, chem } = U;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.one.${key}`, params);
  const NB = "\u00a0";
  /** `32.0×`; from 100 up a whole number, never `3.20e+3` @param {number} v */
  const fold = v => (v < 99.95 ? v.toPrecision(3) : String(Math.round(v))) + "×";
  const signed = (/** @type {number} */ v, /** @type {number} */ digits) => (v < 0 ? "\u2212" : "+") + Math.abs(v).toFixed(digits);
  /** @param {string} tag @param {string} cls @param {...(Node | string | null | false | undefined)} kids */
  function el(tag, cls, ...kids) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    e.append(.../** @type {(Node | string)[]} */ (kids.filter(Boolean)));
    return e;
  }
  const formula = (/** @type {string} */ text, tag = "span") => chem(node(tag), text, { formulas: [text] });

  /** A button that copies one thing: the icon becomes a tick, and the box beside it says how it went. @param {string} name @param {() => Record<string, any>} parts what goes to the clipboard, by type @param {string} [text] for a button with words */
  function copy(name, parts, text) {
    const said = el("span", "flow-said"), b = U.button(text || "", async () => {
      let ok = true;
      try { await G.clipboardCopy(parts()); } catch (_) { ok = false; }
      said.textContent = t(ok ? "copied" : "copyFailed");
      b.dataset.done = ok ? "yes" : "no";
      setTimeout(() => { said.textContent = ""; delete b.dataset.done; }, 1800);
    });
    said.setAttribute("role", "status");
    if (!text) { b.className = "flow-copy"; b.title = name; b.setAttribute("aria-label", name); b.innerHTML = typeof AZIONI_ICONE === "undefined" ? "" : AZIONI_ICONE.svg("copy"); }
    return el("span", "flow-copier", b, said);
  }

  /** More files than this, and a legend would hide the figure. */
  const MANY = 8;
  /** What names the colours of the chromatogram: each file, or for a long list only the blanks, which share one. @param {any[]} files @returns {[string, string][]} */
  function keys(files) {
    if (files.length <= MANY) return files.map(s => [s.colour, s.name]);
    const blanks = files.filter(s => s.blank);
    return blanks.length ? [[blanks[0].colour, t("blanks", { n: blanks.length })]] : [];
  }

  /** The files of the row in the order of the series, each with the name and the colour it has in the file list; a study over time (two times or more, one for every sample, and a molecule to follow or no time that is only a guess from a name) calls them by their time. @param {any} d */
  function samples(d) {
    const of = new Map((d.samples && JSON.parse(d.samples).samples || []).map((/** @type {any} */ s) => [s.file, s])), at = U.times(d.samples);
    const list = d.order.map((/** @type {number} */ i) => {
      const { file } = d.doc.files[i], s = of.get(file) || {}, blank = /^(blank|dark)/i.test(s.kind || ""), open = U.evidence.find(file).file;
      return { i, file, blank, time: blank ? null : at.of.get(file) ?? null, name: open?.label || file.replace(/\.[^.]+$/, ""), colour: open?.color || (typeof PAL === "undefined" ? "var(--accent)" : PAL[i % PAL.length]) };
    });
    const timed = list.filter((/** @type {any} */ s) => !s.blank), followed = !!d.parent || timed.every((/** @type {any} */ s) => of.get(s.file)?.time_confirmed !== false), trend = followed && timed.every((/** @type {any} */ s) => s.time != null) && new Set(timed.map((/** @type {any} */ s) => s.time)).size > 1, seen = new Map();
    if (!trend) return list.map((/** @type {any} */ s) => ({ ...s, time: null }));
    // with two experiments or more their names go before the times, and only files of one experiment are replicates
    const several = new Set(timed.map((/** @type {any} */ s) => of.get(s.file)?.series || "").filter(Boolean)).size > 1, words = (/** @type {any} */ s) => (several && of.get(s.file)?.series ? of.get(s.file).series + " " : "") + s.time + NB + at.unit;
    const count = new Map();
    for (const s of timed) count.set(words(s), (count.get(words(s)) || 0) + 1);
    for (const s of timed) {       // the replicates of one time get a number
      const name = words(s), n = (seen.get(name) || 0) + 1;
      seen.set(name, n);
      s.name = name + (count.get(name) > 1 ? " (" + n + ")" : "");
    }
    return list;
  }
  /** @param {string} name @param {(Node | string | null | false)[]} value @param {string} [tip] */
  function fact(name, value, tip) {
    const dt = el("dt", "", name === "m/z" ? el("i", "", name) : name);
    if (tip) dt.title = tip;
    return el("div", "", dt, el("dd", "", ...value));
  }
  /** `−C2H3 +O3` with its numbers set as in a formula. @param {string} net */
  const change = net => chem(node("span"), net, { formulas: net.split(/(?=[+\u2212])/).map(x => x.slice(1).trim()) });
  /** What stands under the name. @param {any} r @param {any} d @param {any} m measured */
  function facts(r, d, m) {
    const p = r.proposal || {}, product = r.tp !== "parent" && (!!p.net || r.tp === "tp"), over = d.info.decision?.decided || d.info.level;
    const traits = d.traits(r), course = d.course(r), shift = p.dm ?? (d.parent && r.mz != null ? r.mz - d.parent.mz : null);
    const net = p.tentative ? "" : p.net;      // a tentative formula has a part of its own
    return el("dl", "flow-facts",
      r.mz != null && fact("m/z", [d.mass(r) + (r.adduct && d.digits > 1 ? NB : ""), r.adduct && d.digits > 1 ? chem(node("span"), r.adduct, { ions: [r.adduct] }) : null, copy(t("copy", { what: "m/z" }), () => ({ "text/plain": d.mass(r) }))]),
      r.rt != null && fact("RT", [r.rt.toFixed(2) + NB + "min"]),
      product && (net || shift != null) && fact(t("change"), [net && change(net), shift != null && (net ? ", " : "") + signed(shift, d.digits) + NB + "Da"]),
      product && !p.tentative && p.change && fact(t("reaction"), [p.change]),
      product && p.loss && fact(t("note"), [t("loss", { group: p.loss })], t(/NO/.test(p.loss) ? "lossNitrogenTip" : "lossTip")),
      course.link.length && fact(I18N.t("flow.course.link"), [U.course.words(course)]),
      course.half != null && fact(I18N.t("flow.course.half"), [course.half.toPrecision(3) + NB + "min"]),
      course.odd.length && fact(I18N.t("flow.course.tab.odd"), [U.course.line(course).textContent]),
      traits.background && fact(I18N.t(U.traits.sure(traits.background) ? "flow.traits.contaminant" : "flow.traits.possible"), [U.traits.nameOf(traits.background)]),
      traits.halogen && fact(I18N.t("flow.traits.pattern"), [formula(traits.halogen.call)]),
      ...blankFacts(r),
      over && fact(t("level"), [[over, d.info.decision?.reason, d.info.decision?.date].filter(Boolean).join(", ")]),
      d.imported && fact(t("id", { program: d.imported.program }), [String(d.imported.ids.get(r.id) ?? "—")]));
  }
  /** The signal against the blank, in the page and in the card. `blank_mean` null: the run has no blank; 0: the signal is not in the blank, and there is no ratio. @param {any} r */
  const blankFacts = r => [
    r.blank_mean != null && r.sample_max != null && fact(t("sampleMax"), [r.sample_max ? I18N.sciE(r.sample_max) : "0"]),
    r.blank_mean != null && fact(t("blankMean"), [r.blank_mean ? I18N.sciE(r.blank_mean) : t("notInBlank")]),
    r.sample_to_blank != null && fact(t("ratio"), [fold(r.sample_to_blank)], t("ratioTip"))];
  /** @param {string} title @param {(Node | null | false)[]} beside @param {...Node} body */
  const part = (title, beside, ...body) => el("section", "", el("div", "flow-part", node("h3", title), ...beside), ...body);
  /** The names of the colours of a figure. @param {[string, string | Node][]} items colour or class, name @param {string} [tip] */
  const legend = (items, tip = "") => Object.assign(el("span", "flow-keys", ...items.map(([colour, name]) => { const i = el("i", colour.startsWith("key-") ? colour : ""); if (!i.className) i.style.background = colour; return el("span", "", i, name); })), { title: tip });
  const picture = (/** @type {HTMLElement} */ box) => copy(t("copy", { what: t("figure") }), () => ({ "image/png": U.figures.png(/** @type {any} */ (box.querySelector("svg"))) }));

  /** A bar as long as its share of the largest, with a line from the least to the most for a mean. @param {number} part @param {string} colour @param {[number, number]} [range] */
  function bar(part, colour, range) {
    const fill = el("i", ""), span = range && el("b", "");
    Object.assign(fill.style, { width: (part || 0) * 100 + "%", background: colour });
    if (span) Object.assign(span.style, { insetInlineStart: range[0] * 100 + "%", width: (range[1] - range[0]) * 100 + "%" });
    return el("td", "flow-bar", el("span", "", fill, span));
  }
  /** One row for all the blanks: their mean, the least and the most. It opens their own rows. @param {HTMLElement[]} rows @param {any[]} blanks @param {any} m @param {number} most @param {number} columns the cells between the area and the bar */
  function together(rows, blanks, m, most, columns) {
    const all = blanks.map(s => m.cells[s.i]?.area ?? 0), mean = all.reduce((a, b) => a + b, 0) / all.length, range = /** @type {[number, number]} */ ([Math.min(...all), Math.max(...all)]);
    const key = el("i", ""), open = U.button(t("blanks", { n: blanks.length }), () => {
      const shown = open.getAttribute("aria-expanded") !== "true";
      open.setAttribute("aria-expanded", String(shown));
      for (const tr of rows) tr.hidden = !shown;
    });
    key.style.background = blanks[0].colour;
    open.setAttribute("aria-expanded", "false");
    const tr = el("tr", "flow-blanks", el("td", "", key, open), bar(mean / most, blanks[0].colour, [range[0] / most, range[1] / most]), el("td", "num", mean ? I18N.sciE(mean) : "0"), ...Array.from({ length: columns }, () => el("td", "")));
    tr.title = t("blanksTip", { min: I18N.sciE(range[0]), max: I18N.sciE(range[1]) });
    return tr;
  }
  /** The area of each treated file against the control of its condition (`conditions/1`). @param {any} d @param {any} r @returns {Map<string, number>} */
  function againstControl(d, r) {
    const of = new Map(), x = d?.conditions?.of(r);
    for (const [k, c] of x ? d.conditions.doc.conditions.entries() : []) if (x.cells[k]?.ratio != null) for (const file of c.treated) of.set(file, x.cells[k].ratio);
    // a condition whose controls are all blank files says so: the column then reads "blank", not "control"
    const used = x ? x.cells.filter((/** @type {any} */ c) => c.ratio != null) : [];
    return Object.assign(of, { blank: used.length > 0 && used.every((/** @type {any} */ c) => c.blank) });
  }
  /** The area of the row in each sample, the blanks last. @param {any} m @param {boolean} shares @param {Map<string, number>} [ratios] against the control */
  function areas(m, shares, ratios = new Map()) {
    const against = t(/** @type {any} */ (ratios).blank ? "controlBlank" : "control");
    const timed = m.files.some((/** @type {any} */ s) => m.cells[s.i]?.to_blank != null), xBlank = (/** @type {any} */ c) => c?.to_blank != null ? fold(c.to_blank) : "";
    const table = el("table", "flow-areas"), several = m.files.length > 2, most = Math.max(...m.files.map((/** @type {any} */ s) => m.cells[s.i]?.area ?? 0)), rows = /** @type {string[][]} */ ([]), head = table.appendChild(el("tr", "", node("th", t("sample")), several && el("td", "flow-bar"), el("th", "num", t("area")), shares && el("th", "num", t("share")), timed && el("th", "num", t("toBlank")), ratios.size > 0 && el("th", "num", against)));
    for (const th of head.querySelectorAll("th")) th.scope = "col";
    table.classList.toggle("bars", several);
    if (shares) /** @type {HTMLElement} */ (head.children[several ? 3 : 2]).title = t("shareTip");
    const blanks = m.files.filter((/** @type {any} */ s) => s.blank), grouped = several && blanks.length > 1, own = /** @type {HTMLElement[]} */ ([]);
    for (const s of [...m.files].sort((a, b) => Number(a.blank) - Number(b.blank))) {
      const times = ratios.has(s.file) ? Number(ratios.get(s.file)).toPrecision(3) + "×" : "", c = m.cells[s.i], area = c?.area ?? 0, key = el("i", ""), said = c?.state && !["detected", "absent"].includes(c.state) ? c.state.replace(/_/g, " ") : "", share = shares && !(said && !area) ? (area ? (area / m.parentTop * 100).toFixed(1) + "%" : "0") : "";
      key.style.background = s.colour;
      const tr = el("tr", "", el("td", "", key, s.name), several && bar(area / most, s.colour), el("td", "num", said && el("small", "", said), said && !area ? "" : area ? I18N.sciE(area) : "0"), shares && el("td", "num", share), timed && el("td", "num", xBlank(c)), ratios.size > 0 && el("td", "num", times));
      tr.title = s.file;
      if (area && area === most) tr.className = "most";
      if (grouped && s.blank) { tr.hidden = true; own.push(tr); }
      table.append(tr);
      rows.push([s.name, String(area), ...(shares ? [share] : []), ...(timed ? [xBlank(c)] : []), ...(ratios.size ? [times] : [])]);
    }
    if (grouped) table.insertBefore(together(own, blanks, m, most, Number(shares) + Number(timed) + Number(ratios.size > 0)), own[0]);
    const text = () => [[t("sample"), t("area"), ...(shares ? [t("share")] : []), ...(timed ? [t("toBlank")] : []), ...(ratios.size ? [against] : [])], ...rows].map(r => r.join("\t")).join("\n");
    return part(t("areas"), [copy(t("copy", { what: t("table") }), () => ({ "text/plain": text() }))], table);
  }
  /** A closed part, when there is something in it. @param {HTMLElement} host @param {string} title @param {number} n @param {Node[]} body */
  function more(host, title, n, body) {
    if (!body.length) return;
    host.append(el("details", "", el("summary", "", title, n ? el("small", "", String(n)) : null), ...body));
    host.hidden = false;
  }
  const items = (/** @type {(Node | string)[][]} */ list) => el("ul", "", ...list.map(x => el("li", "", ...x)));

  /** Isotopes of the proposed formula in the MS1 spectrum at the top of the peak (`iso-fit/1`). @param {HTMLElement} place @param {any} r @param {any} d @param {any} doc row_traces/2 */
  async function isotopes(place, r, d, doc) {
    const f = r.proposal?.formula;
    if (!f || !doc.ms1?.mz.length) return;
    await G.loadScript("iso-overlay.js");
    const adduct = r.adduct || (doc.polarity < 0 ? "[M-H]-" : "[M+H]+");
    const fit = JSON.parse(await G.ISOOVER.text(JSON.stringify({ mz: doc.ms1.mz, y: doc.ms1.y, formula: f, adduct, mode: "unit", scale: "mono", kind: "centroid", tol_da: d.digits > 1 ? .02 : .5 })));
    if (!fit.sticks.some((/** @type {any} */ s) => s.found) || fit.sticks.length < 2) return;
    const box = U.figures.fluid((/** @type {number} */ w) => U.figures.isotopes(w, 180, fit.sticks));
    place.replaceWith(part(t("isotopes"), [legend([["key-seen", t("measured")], ["key-due", t("expected")]]), picture(box)], box));
  }
  /** The MS2 of the row, against the one of the molecule when the run compared them. @param {HTMLElement} place @param {any} r @param {any} d @param {any} doc @param {any} parentDoc */
  async function fragments(place, r, d, doc, parentDoc) {
    if (!doc.ms2?.mz.length) return false;
    const { arc } = r.proposal || {}, other = arc?.ms2 ? parentDoc?.ms2 : null;
    const shared = other ? { equal: arc.ms2.equal, shifted: arc.ms2.shifted, by: -arc.dm } : null, titles = [d.name(r).name, d.parent ? d.name(d.parent).name : ""].filter(Boolean);
    const box = U.figures.fluid((/** @type {number} */ w) => U.figures.spectrum(w, other ? 300 : 240, doc.ms2, other, shared, d.digits > 1 ? 4 : 1, titles));
    const keys = shared && legend([["key-seen", t("shared", { n: shared.equal.length })], ["key-moved", t("moved", { n: shared.shifted.length })]]);
    const whole = part("MS²", [keys, picture(box)], box);
    whole.className = "flow-ms2";
    place.replaceWith(whole);
    return true;
  }
  /** The atoms `tp.position` points at: only for a signal with an MS2 of its own, and only where the engine declared a position (`site`: its supported class, `region`: its zone).
   * `uncertain` and `cannot_say` point nowhere, whatever the classes say: the alternatives stay in the inspector and in `tp-evidence/1`, none is drawn as the answer (#8984).
   * @param {any} r @param {any} d @returns {number[]} */
  function pointed(r, d) {
    const site = r.ms2 && d.digits > 1 && d.sites?.rows.find((/** @type {any} */ x) => x.id === r.id)?.site;
    if (site?.confidence === "region") return [...new Set(site.region?.atoms || [])];
    if (site?.confidence !== "site") return [];
    return [...new Set((site.classes || []).filter((/** @type {any} */ c) => c.status === "supported" && !c.n_against).flatMap((/** @type {any} */ c) => c.atoms))];
  }
  /** Where the molecule changed. @param {any} r @param {any} d @param {{ atoms: number[], probability: number } | null} [said] what the engine of the structures says, at unit resolution */
  function zone(r, d, said) {
    const atoms = said?.atoms || pointed(r, d);
    if (!atoms.length) return null;
    const box = el("div", "flow-zone");
    const draw = async () => {
      if (said) {
        const drawing = await U.productPicture(d.sites.parent, atoms);
        U.structures.bracket(drawing, atoms);
        drawing.svg.setAttribute("role", "img");
        drawing.svg.setAttribute("aria-label", t("zone"));
        box.append(drawing.svg);
        return;
      }
      const { ask } = await import(/* webpackIgnore: true */ new URL("disegno-verifica.js", G.QTOOLS.ctx?.base || document.baseURI).href);
      const text = await ask(JSON.stringify({ spec: d.sites.parent, format: "svg", cip: "off", highlight: atoms.join(",") + "@blue" }), "draw"), svg = document.importNode(new DOMParser().parseFromString(text, "image/svg+xml").documentElement, true);
      if (!svg.getAttribute("viewBox")) svg.setAttribute("viewBox", `0 0 ${parseFloat(svg.getAttribute("width") || "300")} ${parseFloat(svg.getAttribute("height") || "200")}`);
      svg.setAttribute("role", "img");
      svg.setAttribute("aria-label", t("zone"));
      box.append(svg);
    };
    const whole = part(t("zone"), [said && el("p", "tp-said", el("b", "", I18N.t("flow.tps.zone", { p: Math.round(said.probability * 100) + "%" }))), picture(box)], box, el("p", "flow-keys", el("span", "", el("i", "key-zone"), t("zoneHere"))));
    draw().catch(() => whole.remove());
    return whole;
  }

  /** The other ions of the compound (ionnet/1). Its rows are the ones before the search for products, which numbers them again: the m/z and the RT say which is which. @param {any} r @param {any} d */
  function ionsOf(r, d) {
    const g = d.family, { same } = U.rows, at = g ? g.mz?.findIndex((/** @type {number} */ mz, /** @type {number} */ i) => same(r, { mz, rt: g.rt[i] })) ?? -1 : -1;
    if (at < 0 || !g.ion[at]) return [];
    return g.group.flatMap((/** @type {number} */ n, /** @type {number} */ i) => {
      const row = n === g.group[at] && i !== at && g.ion[i] && d.doc.rows.find((/** @type {any} */ x) => same(x, { mz: g.mz[i], rt: g.rt[i] }));
      return row ? [{ ion: g.ion[i], row }] : [];
    });
  }

  const GROUPED_ROLES = /** @type {Record<string, string>} */ ({ M: "flow.grouped.role.M", isotope: "flow.grouped.role.isotope", adduct: "flow.grouped.role.adduct", isf: "flow.grouped.role.isf", dimer: "flow.grouped.role.dimer", undetermined: "flow.grouped.role.undetermined" });
  /** One ion the table groups under the row (`ions` of rete/1): its m/z, what it is, its time and its largest area; the ion that stands for the row says so. @param {any} x @param {number} digits */
  function groupedLine(x, digits) {
    const what = [x.adduct, I18N.t(GROUPED_ROLES[x.role] || "flow.grouped.role.none")].filter(Boolean).join(", ");
    return [x.main ? el("b", "", "m/z " + x.mz.toFixed(digits)) : "m/z " + x.mz.toFixed(digits), ", " + what, ", RT " + x.rt.toFixed(2) + NB + "min", x.area ? ", " + I18N.t("flow.grouped.area", { area: I18N.sciE(x.area) }) : "", x.main ? " (" + I18N.t("flow.grouped.main") + ")" : ""];
  }

  /** What waits closed. @param {HTMLElement} host @param {any} r @param {any} d */
  function closed(host, r, d) {
    const p = r.proposal || {}, others = [...new Set((r.tp === "parent" ? [] : p.others || []).map((/** @type {string} */ o) => o.split(" ")[0]))].filter(f => f !== p.formula).map(f => [formula(f)]);
    if (r.tp !== "parent" && Number.isFinite(p.score)) {
      more(host, I18N.t("flow.order.raw", { score: String(p.score) }), 0, [
        node("p", I18N.t("flow.order.factors")),
        node("p", I18N.t("flow.order.screening")),
      ]);
    }
    if (p.tentative && r.tp !== "parent") {
      const foreign = p.balance?.new_elements || [];
      more(host, t("tentative"), 0, [Object.assign(node("p", t("tentativeWhy")), { className: "flow-tentative" }), el("dl", "flow-facts",
        fact(I18N.t("flow.one.formulaName"), [formula(p.formula)]),
        p.net && fact(t("change"), [change(p.net)], t("balanceTip")),
        foreign.length > 0 && fact(t("foreign"), [foreign.join(", ")]),
        p.change && fact(t("reaction"), [p.change]))]);
    }
    const all = d.formulas(r), fits = all.filter((/** @type {any} */ c) => c.neutral !== p.formula).slice(0, 5)
      .map((/** @type {any} */ c) => [U.chem(node("span"), I18N.t(c.n_explained == null ? "flow.formulas.one" : "flow.formulas.ms2", { formula: c.neutral, ppm: signed(c.error_ppm, 1), share: Math.round(c.confidence * 100), peaks: c.n_explained }), { formulas: [c.neutral] })]);
    const list = fits.length ? fits : others;      // the same question: what the user asked for says more
    const sure = all.pFirst == null ? [] : [Object.assign(U.chem(node("p"), I18N.t("flow.formulas.sure", { formula: all[0].neutral, share: Math.round(all.pFirst * 100) }), { formulas: [all[0].neutral] }), { title: I18N.t("flow.formulas.sure.tip") })];
    more(host, p.formula ? t("formulas") : I18N.t("flow.formulas.legend"), list.length || sure.length, [...sure, ...(list.length ? [items(list)] : [])]);
    const suspects = d.suspects(r);
    more(host, I18N.t("flow.suspects.title"), suspects.length, suspects.length ? [items(suspects.map((/** @type {any} */ h) => [U.suspects.one(h)]))] : []);
    const lists = d.lists(r), twins = d.others(r);
    more(host, I18N.t("flow.lists.title"), lists.length, lists.length ? [items(lists.map((/** @type {any} */ h) => [U.lists.one(h)]))] : []);
    more(host, I18N.t("flow.both.tab"), twins.length, twins.length ? [items(twins.map((/** @type {any} */ x) => [U.pairs.one(x, d.partner(x), d.digits)]))] : []);
    for (const s of d.traits(r).series) more(host, I18N.t("flow.traits.unit", { unit: s.unit }), s.members.length, [items(s.members.map((/** @type {any} */ x) => ["m/z " + x.mz.toFixed(d.digits) + ", RT " + x.rt.toFixed(2) + NB + "min"]))]);
    const ions = ionsOf(r, d);
    more(host, t("ions"), ions.length, ions.length ? [items(ions.map((/** @type {any} */ x) => [chem(node("span"), x.ion, { ions: [x.ion] }), ", m/z " + d.mass(x.row) + ", RT " + x.row.rt.toFixed(2) + NB + "min"]))] : []);
    const grouped = /** @type {any[]} */ (p.ions || []);
    more(host, I18N.t("flow.grouped.title"), grouped.length, grouped.length ? [Object.assign(items(grouped.map(x => groupedLine(x, d.digits))), { title: I18N.t("flow.grouped.tip") })] : []);
    if (r.tp !== "parent" && p.net && d.parent) {
      const box = node("div"), line = el("p", "", signed(r.rt - d.parent.rt, 2) + NB + "min " + t("fromParent"));
      box.append(line);
      more(host, d.sites?.parent ? t("rtLogp") : t("rt"), 0, [box]);
      if (d.sites?.parent) logp(d.sites.parent).then(v => box.append(node("p", t("logp", { v: v.toFixed(2) }))), () => {});
    }
    const { name } = d.name(r), seen = new Set([d.info.status, ...d.info.rivals.map((/** @type {any} */ x) => [x.name, x.entry, x.score != null && I18N.t("flow.start.score") + x.score, x.why === "lower_score" ? I18N.t("flow.start.lowerScore") : x.why === "gates" && I18N.t("flow.start.failedGates") + (x.failed?.join(", ") || "\u2014")].filter(Boolean).join(", ")), ...(r.alternatives || []).filter((/** @type {string} */ x) => !d.info.rivals.some((/** @type {any} */ v) => v.name === x))].filter(x => x && x !== name));
    more(host, t("candidates"), seen.size, seen.size ? [items([...seen].map(x => [x]))] : []);
    if (d.info.said) { const box = node("div"); U.programs.detail(box, d.info.said); more(host, I18N.t("flow.programs.title"), 0, [box]); }
    if (d.scheme && r.tp && r.tp !== "none") {
      const svg = document.importNode(new DOMParser().parseFromString(d.scheme, "image/svg+xml").documentElement, true), box = el("div", "flow-scheme");
      box.style.cssText = "background:#fff;border-radius:6px;padding:.4rem";
      svg.setAttribute("aria-label", t("scheme"));
      svg.style.cssText = "display:block;width:100%;height:auto";
      box.append(svg);
      more(host, t("scheme"), 0, [box]);
    }
    if (p.formula && r.tp !== "parent") known(p.formula).then(found => more(host, t("known"), found.length, found.length ? [items(found.map(x => [x.name]))] : []), () => {});
  }
  /** @param {string} smiles */
  async function logp(smiles) {
    const { ask } = await import(/* webpackIgnore: true */ new URL("disegno-verifica.js", G.QTOOLS.ctx?.base || document.baseURI).href);
    return JSON.parse(await ask(JSON.stringify({ molfile: await ask(JSON.stringify({ spec: smiles }), "draw") }), "descriptors")).logp;
  }
  /** The molecules of the archive with this formula. @param {string} f @returns {Promise<{ name: string, formula: string }[]>} */
  async function known(f) {
    const { search } = await import(/* webpackIgnore: true */ new URL("molecules-archive.js", G.QTOOLS.ctx?.base || document.baseURI).href);
    return (await search(f, 12)).filter((/** @type {any} */ x) => x.formula === f);
  }

  /** The structures the product can have with its MS2, or the MS2 alone and where the molecule changed. What the two methods say of the place is shown once, unless they disagree. @param {any} at @param {any} r @param {any} d @param {any} doc */
  async function spectra(at, r, d, doc) {
    const parentDoc = r.tp !== "parent" && d.parent && doc.ms2 ? (await U.traces.read(d.F, d.o, d.parent).catch(() => null))?.doc : null, answer = await U.structures.answer(r, d, doc, parentDoc).catch((/** @type {any} */ error) => ({ why: "failed", error })), found = answer?.said ? answer : null;
    const contrary = !!found && U.structures.contrary(found.said, pointed(r, d)), held = at.structures.contains(document.activeElement);
    const next = found ? U.structures.part(found, d, { name: d.name(r).name, parent: d.parent ? d.name(d.parent).name : "", contrary, tools: { copy, picture, legend } })
      : answer && r.tp === "tp" ? U.reasons.part(answer, r, () => spectra(at, r, d, doc)) : node("div");
    at.structures.replaceWith(next);
    at.structures = next;
    if (held) { const to = next.querySelector(".flow-part>button") || next.querySelector("h3"); to.tabIndex = to.tagName === "H3" ? -1 : 0; to.focus(); }      // Try again went away with its answer
    at.zone(!found || contrary, answer?.zone);
    if (!found) await fragments(at.fragments, r, d, doc, parentDoc);
    else for (const e of at.library.parentElement.querySelectorAll(".flow-ms2")) e.remove();      // drawn while there was no answer
  }

  /** The figures that need the raw files. @param {any} at the places @param {any} r @param {any} d @param {any} m */
  async function read(at, r, d, m) {
    if (d.imported) { at.zone(); return at.signal.remove(); }
    if (r.q3) { at.zone(); at.said.textContent = I18N.t("flow.traces.transition"); return; }
    try {
      const got = await U.traces.read(d.F, d.o, r);
      if (!at.signal.isConnected) return;
      if (got.away) { at.zone(); at.said.textContent = I18N.t("flow.traces.away", { files: got.away.join(", ") }); U.programs.whenOpened(at.signal, () => read(at, r, d, m)); return; }
      if (at.data.disabled) { const b = toData(r, m); at.data.replaceWith(b); at.data = b; }
      const traces = m.files.map((/** @type {any} */ s) => { const x = got.doc.xic.find((/** @type {any} */ q) => q.file === s.file); return { name: s.name, colour: s.colour, rt: x?.rt || [], y: x?.y || [], lo: x?.rt_lo, hi: x?.rt_hi, da: got.doc.window.unit === "Da" ? got.doc.window.value : 0 }; });
      const scan = U.scan.create(traces.map((/** @type {any} */ x, /** @type {number} */ i) => ({ ...x, file: m.files[i].file, area: m.cells[m.files[i].i]?.area ?? 0 })), r, d.digits <= 1, got.peak);
      const box = U.figures.fluid((/** @type {number} */ w) => U.figures.signal(w, Math.min(360, Math.max(240, w * .4)), traces, got.peak));
      at.said.replaceWith(box);
      box.after(scan.section);
      scan.listen(box);
      at.signal.firstElementChild.append(legend(keys(m.files)), picture(box));
      const own = got.doc.ms2?.own !== false;
      await Promise.all([isotopes(at.isotopes, r, d, got.doc).catch(() => {}), spectra(at, r, d, got.doc).catch(() => at.zone())]);
      if (got.doc.ms2 && own) await U.traces.compared(at.library, d.F, d.o, got.doc, [{ name: r.name }, ...d.info.rivals, ...(r.alternatives || []).map((/** @type {string} */ name) => ({ name }))].filter(n => n.name || n.entry));
      // the same spectrum is not drawn twice: against the library, or against the molecule
      if (at.library.querySelector("canvas") && !r.proposal?.arc?.ms2) for (const e of at.library.parentElement.querySelectorAll(".flow-ms2")) e.remove();
    } catch (error) { at.zone(); at.said.textContent = I18N.t("flow.traces.failed") + U.reason(error); }
  }

  /** Everything of a row as text, for a sheet or a notebook; a tentative formula says so. @param {HTMLElement} page @param {any} name @param {string[][]} tentative */
  const wordsOf = (page, name, tentative) => [[t("name"), name.name], ...(name.formula ? [[t("formula"), name.formula]] : []), ...[...page.querySelectorAll(".flow-facts>div")].filter(x => !x.closest("details")).map(x => [x.children[0].textContent, (x.children[1].textContent || "").replace(/\s+/g, " ").replace(" ,", ",").trim()]), ...tentative].map(x => x.join("\t")).join("\n");

  /** The XIC of the row in Data, from every sample that is open there. @param {any} r @param {any} m */
  function toData(r, m) {
    const top = [...m.files].sort((a, b) => (m.cells[b.i]?.area ?? 0) - (m.cells[a.i]?.area ?? 0)).find(s => U.evidence.kinds(U.evidence.at(s.file, r)).includes("xic"));
    const b = U.button(t("data"), () => U.evidence.open({ kind: "xic", ...U.evidence.at(top.file, r), with: m.files.map((/** @type {any} */ s) => s.file) }));
    b.className = "primary";
    b.disabled = !top;
    if (!top) b.title = t("dataClosed");
    return b;
  }

  /** The page of a row. @param {any} r @param {any} d what the table knows @param {{ back: () => void, step: (by: number) => void, n: number, of: number }} nav */
  function page(r, d, nav) {
    const cells = d.measures.get(r.id) || [], files = samples(d), parentCells = d.parent && d.measures.get(d.parent.id), curves = U.course.curves(files, cells, r.tp === "parent" ? undefined : parentCells, d.samples), points = U.course.merge(curves);
    const parentTop = parentCells ? Math.max(0, ...parentCells.map((/** @type {any} */ c) => c.area ?? 0)) : 0, best = [...files].sort((a, b) => (cells[b.i]?.area ?? 0) - (cells[a.i]?.area ?? 0))[0], top = cells[best?.i]?.area ? best : null;
    const m = { files, cells, parentTop, top }, name = d.name(r), shares = r.tp !== "parent" && r.tp !== "none" && parentTop > 0;
    const unnamed = name.name === I18N.t("flow.start.signal") + " " + r.id && r.mz != null && r.rt != null;
    const title = node("h2", unnamed ? "m/z " + d.mass(r) + ", " + r.rt.toFixed(2) + NB + "min" : name.name), back = U.button(t("back"), nav.back), move = (/** @type {number} */ by, /** @type {string} */ key) => { const b = U.button(by < 0 ? "‹" : "›", () => nav.step(by)); b.dataset.go = String(by); b.setAttribute("aria-label", t(key)); b.title = t(key); b.disabled = nav.n + by < 0 || nav.n + by >= nav.of; return b; };
    title.tabIndex = -1;
    title.setAttribute("aria-level", "1");
    back.className = "flow-back";
    const box = el("article", "flow-one"), role = d.role(r), at = { signal: el("section", ""), said: node("p", I18N.t("flow.traces.reading")), isotopes: node("div"), structures: node("div"), fragments: node("div"), library: node("div"), data: toData(r, m) };
    at.said.setAttribute("role", "status");
    at.signal.append(el("div", "flow-part", node("h3", t("signal"))), at.said);
    // drawn once, when it is known that nothing else says it
    const where = node("div"), area = areas(m, shares, againstControl(d, r)), rest = el("div", "flow-more"), curve = points.length > 1 && files.some((/** @type {any} */ s) => s.time != null) && curves.some((/** @type {any} */ c) => c.points.some((/** @type {any} */ p) => p.area != null));
    if (r.tp === "tp") { const detail = d.controls?.(r); if (detail) area.append(detail); }
    rest.hidden = true;
    const course = curve && d.course(r).course;
    const drawn = curve && U.figures.fluid((/** @type {number} */ w) => U.figures.overTime(w, 240, curves, shares ? parentTop : null, U.times(d.samples).unit, course ? I18N.t("flow.course." + course) : "", U.course.boundary(points, d.samples)));
    const time = drawn && part(t("overTime"), [U.course.legend(curves), shares && legend([["key-dash", t("parent")]], t("parentScale")), picture(drawn)], drawn);
    // the MSn spectra of the parent from its infusion files, on the page of the parent only
    const infusion = r.tp === "parent" && d.msn ? node("div") : null;
    infusion && d.msn().then((/** @type {any[]} */ list) => { if (list.length) infusion.replaceWith(U.msn.section(list, (/** @type {string} */ h, /** @type {HTMLElement[]} */ ...body) => part(h, [], ...body))); }, () => {});
    const under = files.length <= MANY && !!d.o?.libraries?.length;      // under a short table of areas when the structure of a library stands beside it
    const product = r.tp === "tp" && !!d.sites?.parent;      // its proposed structures come before the figures
    box.append(el("div", "flow-top", back, title, name.formula && el("span", "flow-formula", formula(name.formula), copy(t("copy", { what: t("formula") }), () => ({ "text/plain": name.formula }))), role && el("small", "", role), el("span", "flow-nav", move(-1, "previous"), el("span", "", t("place", { n: nav.n + 1, of: nav.of })), move(1, "next")), copy("", () => ({ "text/plain": wordsOf(box, name, r.tp !== "parent" && r.proposal?.tentative ? [[t("tentative"), r.proposal.formula]] : []) }), t("copyAll")), !d.imported && at.data),
      r.tp === "tp" && d.sites?.parent ? el("div", "tp-context", U.structures.parentDrawing(d.sites.parent), facts(r, d, m)) : facts(r, d, m),
      el("div", "flow-cols flow-main", el("div", "", area, under && at.signal, at.fragments, at.library, infusion, time, rest), el("div", "", el("div", "flow-id"), where, !under && at.signal)), at.isotopes);
    box.insertBefore(at.structures, /** @type {Node} */ (box.querySelector(product ? ".flow-main" : ":scope > :last-child")));
    /** @type {HTMLElement} */ let place = where;
    at.zone = (shown = true, said = null) => { const next = (shown && zone(r, d, said)) || node("div"); place.replaceWith(next); place = next; };
    closed(rest, r, d);
    read(at, r, d, m);
    return box;
  }

  /** Opens the page of `rows[at]` over the dialog of the results, and gives the table back at the end. @param {HTMLElement} from the button of the row @param {any[]} rows as the table shows them @param {number} at @param {(r: any) => any} known what the table knows of a row */
  async function open(from, rows, at, known) {
    await G.TPLAZY.load(...PARTS);
    const host = /** @type {HTMLElement} */ (from.closest("dialog")), scroller = /** @type {HTMLElement} */ (document.scrollingElement), kept = scroller.scrollTop;
    /** @type {HTMLElement | null} */ let shown = null;
    // the table draws its rows a page at a time: the button after it is its "Show more"
    const more = /** @type {HTMLButtonElement | null} */ (from.closest("table")?.nextElementSibling ?? null);
    let uid = "";
    const rowButton = () => /** @type {HTMLElement | null} */ (host.querySelector(`tr[data-uid="${CSS.escape(uid)}"] button`));
    const back = () => {
      shown?.remove();
      host.classList.remove("flow-single");
      scroller.scrollTop = kept;
      while (!rowButton() && more && !more.hidden) more.click();      // the row reached with the arrows may not be drawn yet
      (rowButton() || (from.isConnected ? from : host.querySelector("button")))?.focus();
    };
    const show = (/** @type {number} */ k, /** @type {number} */ by) => {
      const next = page(rows[k], known(rows[k]), { back, step: d => show(k + d, d), n: k, of: rows.length });
      if (shown) shown.replaceWith(next); else host.append(next);
      shown = next;
      uid = rows[k].row_uid;
      from = rowButton() || from;
      const go = /** @type {HTMLButtonElement | null} */ (by ? next.querySelector(`[data-go="${by}"]`) : null);
      (go && !go.disabled ? go : /** @type {HTMLElement} */ (next.querySelector("h2"))).focus({ preventScroll: true });
      next.onkeydown = e => { if (e.key === "Escape" && !e.defaultPrevented) { e.preventDefault(); back(); } };
    };
    host.classList.add("flow-single");
    show(at, 0);
    scroller.scrollTop = 0;
  }
  const PARTS = ["flow-button-figures.js", "flow-button-structures.js", "flow-button-reasons.js", "flow-evidence.js", "flow-button-traces.js", "flow-button-scan.js", "flow-button-msn.js"];
  /** The card of a row, for the side of the table: the element is there at once and fills when its parts have loaded.
   * @param {any} r @param {any} d what the table knows @param {{ back: () => void, step: (by: number) => void, n: number, of: number, details?: () => void }} nav */
  function card(r, d, nav) {
    const box = el("article", "flow-one flow-card");
    G.TPLAZY.load(...PARTS, "flow-button-card.js").then(() => U.card.fill(box, r, d, nav), (/** @type {any} */ error) => box.append(node("p", I18N.t("flow.traces.failed") + U.reason(error))));
    return box;
  }
  U.compound = { open, page: card, kit: { el, part, legend, samples, keys, areas, againstControl, blankFacts, pointed, toData } };
})();
