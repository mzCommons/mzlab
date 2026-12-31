// @ts-check
// The card of one compound beside the table of the Flow results: its chromatogram, the spectrum of a time, the area over time, where the molecule changed and, closed, the areas by file.
// It is the short form of the page of flow-button-compound.js and shares its parts; the table says where the card goes and how wide it is.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, chem } = U;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.one.${key}`, params);
  /** One colour for each time when the series has replicates: the legend then names the times. @param {any[]} files */
  function series(files) {
    // the name of a timed file says its experiment and time, so the replicates of one differ in the number alone
    const bare = (/** @type {any} */ s) => s.name.replace(/ \(\d+\)$/, "");
    if (new Set(files.map(bare)).size === files.length) return { files, keys: U.compound.kit.keys(files) };
    const of = new Map();
    for (const s of files) if (!of.has(bare(s))) of.set(bare(s), { colour: s.colour, name: bare(s) });
    return {
      files: files.map(s => ({ ...s, colour: of.get(bare(s)).colour })),
      keys: [...of.values()].map(x => [x.colour, x.name]),
    };
  }

  /** Name, level, formula, time and what changed. @param {HTMLElement} box @param {any} r @param {any} d @param {any} nav */
  function head(box, r, d, nav) {
    const { el } = U.compound.kit, name = d.name(r), p = r.proposal || {}, level = d.info.decision?.decided || d.info.level;
    const title = node("h2", name.name), close = U.button("\u00d7", nav.back);
    const move = (/** @type {number} */ by, /** @type {string} */ key) => { const b = U.button(by < 0 ? "‹" : "›", () => nav.step(by)); b.setAttribute("aria-label", t(key)); b.title = t(key); b.disabled = nav.n + by < 0 || nav.n + by >= nav.of; return b; };
    title.tabIndex = -1;
    close.className = "flow-close";
    close.setAttribute("aria-label", t("cardClose"));
    close.title = t("cardClose");
    box.setAttribute("aria-label", name.name);
    box.addEventListener("keydown", e => { if (e.key === "Escape" && !e.defaultPrevented) { e.preventDefault(); nav.back(); } });
    const words = r.tp !== "parent" && !p.tentative && (p.change || (p.net && p.net !== "—" ? p.net : ""));
    box.append(el("div", "flow-top", title, level && el("span", "tp-level", t("level") + " " + level), el("span", "flow-nav", move(-1, "previous"), el("span", "", t("place", { n: nav.n + 1, of: nav.of })), move(1, "next"), close)),
      el("p", "flow-card-line", name.formula && el("b", "", chem(node("span"), name.formula, { formulas: [name.formula] })), r.adduct && d.digits > 1 && chem(node("span"), r.adduct, { ions: [r.adduct] }),
        r.mz != null && el("span", "", "m/z " + d.mass(r)), r.rt != null && el("span", "", r.rt.toFixed(2) + "\u00a0min")),
      words ? node("p", words) : "");
  }

  /** The area over the times of the series, with the word the table says of its course. @param {any} r @param {any} d @param {any} m */
  function course(r, d, m) {
    const { part } = U.compound.kit, curves = U.course.curves(m.files, m.cells, undefined, d.samples), points = U.course.merge(curves);
    if (points.length < 2 || !curves.some((/** @type {any} */ c) => c.points.some((/** @type {any} */ p) => p.area != null))) return null;
    const word = d.course(r).course, said = word ? I18N.t("flow.course." + word) : "";
    const drawn = U.figures.fluid((/** @type {number} */ w) => U.figures.overTime(w, 130, curves, null, U.times(d.samples).unit, said, U.course.boundary(points, d.samples)));
    return part(t("overTime"), [said && node("small", said), U.course.legend(curves)], drawn);
  }

  /** The engine's zone order and the fragments on each side. Each zone is a button: one at a time it marks its atoms on the parent, so a keyboard or touch user sees every alternative and none is taken as joint with another.
   * @param {any} h @param {string} smiles the parent */
  function hypotheses(h, smiles) {
    const { el } = U.compound.kit;
    const detail = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.detail.${key}`, params);
    const list = node("ul"), panel = el("details", "tp-detail", node("summary", detail("locations")));
    const ranked = h.tier === "hypothesis" && h.ordered;
    if (!ranked) {
      const known = ["no_ms2", "nothing_separates", "change_not_ordered"].includes(h.reason);
      panel.append(node("p", known ? detail("reason." + h.reason) : detail("unranked")));
    }
    const holder = el("div", "flow-zone"), buttons = [];
    let turn = 0;
    /** @param {HTMLButtonElement} button @param {number[]} atoms */
    const choose = async (button, atoms) => {
      const mine = ++turn, off = button.getAttribute("aria-pressed") === "true";
      buttons.forEach(b => b.setAttribute("aria-pressed", "false"));
      holder.replaceChildren();
      if (off || !smiles) return;
      button.setAttribute("aria-pressed", "true");
      const drawing = await U.productPicture(smiles, atoms).catch(() => null);
      if (!drawing || mine !== turn) return;
      U.structures.bracket?.(drawing, atoms);
      drawing.svg.setAttribute("role", "img");
      drawing.svg.setAttribute("aria-label", t("zone"));
      holder.replaceChildren(drawing.svg);
    };
    for (const zone of h.zones) {
      const atoms = I18N.t("flow.tps.atoms", { ids: zone.atoms.map((/** @type {number} */ i) => i + 1).join(", ") });
      const button = /** @type {HTMLButtonElement} */ (node("button", ranked ? detail("rank", { rank: zone.rank, atoms }) : atoms));
      button.type = "button";
      button.className = "tp-zone-pick";
      button.setAttribute("aria-pressed", "false");
      button.onclick = () => choose(button, zone.atoms);
      buttons.push(button);
      const row = node("li", "");
      row.append(button);
      for (const side of ["for", "against"]) {
        if (!zone[side]?.length) continue;
        const peaks = zone[side].map((/** @type {any} */ peak) => detail(peak.of === "parent" ? "parentPeak" : "productPeak", { mz: I18N.fix(peak.mz, 4) }));
        row.append(node("div", detail(side, { peaks: peaks.join(", ") })));
      }
      list.append(row);
    }
    panel.append(list, holder);
    if (h.more) panel.append(node("p", detail("more", { n: h.more })));
    return panel;
  }

  /** Where the molecule changed: a drawing of the structure when the MS2 gives one, else the molecule with the zone the MS2 supports, which places no group on one atom.
   * @param {HTMLElement} place @param {any} r @param {any} d @param {any} doc row_traces/2 */
  async function structure(place, r, d, doc) {
    if (r.tp !== "tp" || !d.sites?.parent) return;
    const { el, pointed } = U.compound.kit;
    const parentDoc = doc.ms2 && d.parent ? (await U.traces.read(d.F, d.o, d.parent).catch(() => null))?.doc : null;
    const found = await U.structures.answer(r, d, doc, parentDoc).catch((/** @type {any} */ error) => ({ why: "failed", error }));
    const said = found?.said, one = said?.answer === "structure" && said.structures[0]?.explains ? said.structures[0] : null;
    if (said?.answer === "open" && said.hypothesis?.zones?.length) place.after(hypotheses(said.hypothesis, d.sites.parent));
    const zone = said?.answer === "zone" ? said.zone : found?.zone, atoms = one ? one.change || [] : zone?.atoms.length ? zone.atoms : pointed(r, d);
    if (!one && !atoms.length) {
      if (found?.why) place.replaceChildren(U.reasons.part(found, r, () => structure(place, r, d, doc)));
      else if (said) await undecided(place, r, d);
      return;
    }
    const drawing = await U.productPicture(one ? one.smiles : d.sites.parent, atoms);
    if (!one) U.structures.bracket(drawing, atoms);
    drawing.svg.setAttribute("role", "img");
    drawing.svg.setAttribute("aria-label", one ? I18N.t("flow.tps.title") : t("zone"));
    const probability = one ? one.probability : zone?.probability, key = one ? "flow.tps.one" : "flow.tps.zone";
    place.replaceChildren(el("div", "flow-card-structure", el("div", "flow-zone", drawing.svg),
      el("p", "", probability != null && el("b", "", I18N.t(key, { p: Math.round(probability * 100) + "%" })), node("span", t(one ? "cardProposed" : "cardRegion")))));
  }

  /** Not decided: the parent with no mark, the change and its m/z; the reason waits in the tooltip. @param {HTMLElement} place @param {any} r @param {any} d */
  async function undecided(place, r, d) {
    const { el } = U.compound.kit, p = r.proposal || {}, net = p.tentative || p.net === "\u2014" ? "" : p.net;
    const shift = p.dm ?? (d.parent && r.mz != null ? r.mz - d.parent.mz : null);
    const drawing = await U.productPicture(d.sites.parent, []);
    drawing.svg.setAttribute("role", "img");
    drawing.svg.setAttribute("aria-label", I18N.t("flow.tps.original"));
    drawing.svg.setAttribute("aria-description", I18N.t("flow.tps.open"));
    const box = el("div", "flow-card-structure", el("div", "flow-zone", drawing.svg),
      el("p", "", net && el("b", "", chem(node("span"), net, { formulas: net.split(/(?=[+\u2212])/).map((/** @type {string} */ x) => x.slice(1).trim()) })),
        shift != null && el("span", "", (shift < 0 ? "\u2212" : "+") + Math.abs(shift).toFixed(d.digits) + "\u00a0Da")));
    box.title = I18N.t("flow.tps.open");
    place.replaceChildren(box);
  }

  /** The figures that need the raw files. @param {any} at the places @param {any} r @param {any} d @param {any} m */
  async function read(at, r, d, m) {
    if (d.imported || r.q3) { at.signal.replaceChildren(node("p", r.q3 ? I18N.t("flow.traces.transition") : t("cardImported"))); return; }
    try {
      const got = await U.traces.read(d.F, d.o, r);
      if (!at.signal.isConnected) return;
      if (got.away) { at.said.textContent = I18N.t("flow.traces.away", { files: got.away.join(", ") }); U.programs.whenOpened(at.signal, () => read(at, r, d, m)); return; }
      if (at.data.disabled) { const b = U.compound.kit.toData(r, m); at.data.replaceWith(b); at.data = b; }
      const shown = series(m.files), traces = shown.files.map((/** @type {any} */ s) => { const x = got.doc.xic.find((/** @type {any} */ q) => q.file === s.file); return { name: s.name, file: s.file, colour: s.colour, rt: x?.rt || [], y: x?.y || [], area: m.cells[s.i]?.area ?? 0, lo: x?.rt_lo, hi: x?.rt_hi, da: got.doc.window.unit === "Da" ? got.doc.window.value : 0 }; });
      const scan = U.scan.create(traces, r, d.digits <= 1, got.peak);
      const box = U.figures.fluid((/** @type {number} */ w) => U.figures.signal(w, 180, traces, got.peak));
      const { part, legend } = U.compound.kit, whole = part(t("signal"), [], legend(shown.keys), box);
      at.signal.replaceChildren(whole, scan.section);
      scan.listen(box);
      scan.start();
      await structure(at.structure, r, d, got.doc);
    } catch (error) { at.said.textContent = I18N.t("flow.traces.failed") + U.reason(error); }
  }

  /** Fills the card of a row. @param {HTMLElement} box @param {any} r @param {any} d what the table knows @param {{ back: () => void, step: (by: number) => void, n: number, of: number, details?: () => void }} nav */
  function fill(box, r, d, nav) {
    const kit = U.compound.kit, { el } = kit, cells = d.measures.get(r.id) || [], files = kit.samples(d), parentCells = d.parent && d.measures.get(d.parent.id);
    const m = { files, cells, parentTop: parentCells ? Math.max(0, ...parentCells.map((/** @type {any} */ c) => c.area ?? 0)) : 0 };
    const at = { signal: el("div", "flow-card-signal"), said: node("p", I18N.t("flow.traces.reading")), structure: el("div", ""), data: kit.toData(r, m) };
    at.said.setAttribute("role", "status");
    at.signal.append(at.said);
    head(box, r, d, nav);
    const list = el("details", "", el("summary", "", t("cardAreasByFile"), el("small", "", t("cardFiles", { n: files.length }))), kit.areas(m, r.tp !== "parent" && r.tp !== "none" && m.parentTop > 0, kit.againstControl(d, r)));
    const all = nav.details && U.button(t("cardDetails"), nav.details);
    const blank = kit.blankFacts(r);
    box.append(blank.some(Boolean) ? el("dl", "flow-facts", ...blank) : "", at.signal, course(r, d, m) || "", at.structure, list, el("div", "flow-card-actions", !d.imported && at.data, all));
    read(at, r, d, m);
  }
  U.card = { fill };
})();
