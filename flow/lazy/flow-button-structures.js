// @ts-check
// The structures a product can have, in the page of one compound (flow-button-compound.js): the MS2 of the product over the one of its parent, the drawing of one structure and the peaks that
// speak for it, against it or that it does not explain. A peak lights its piece of the drawing, an atom lights the peaks of the pieces that hold it. Numbers and pieces are the engine's
// (`tp-structures/1` with `pieces`, `draw-image/1`); nothing is computed here but which side of zero a peak is on.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, chem } = U;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.tps.${key}`, params);
  const NS = "http://www.w3.org/2000/svg", STATES = ["for", "against", "fits", "none"];
  /** Log odds under this say nothing (`LEAST` of tp_structures.rs). */
  const LEAST = .1;
  /** The atoms that changed and those of a fragment, on the white ground of a drawing in both themes (`key-change`, `key-zone`). */
  const CHANGE = "#9db7ee", PIECE = "#8ecfc0";
  /** The outline of the atoms where the change can be, and the width of the zone under it in angstrom. */
  const SITE = "#8a3a55", SITE_WIDE = .9;
  const signed = (/** @type {number} */ v, /** @type {number} */ digits) => (v < 0 ? "\u2212" : "+") + Math.abs(v).toFixed(digits);
  const percent = (/** @type {number} */ p) => p > .995 ? "> 99%" : p < .01 ? "< 1%" : Math.round(p * 100) + "%";
  /** @param {string} tag @param {Record<string, string | number>} at */
  function el(tag, at) {
    const e = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(at)) e.setAttribute(k, String(v));
    return e;
  }
  /** @param {string} tag @param {string} cls @param {...(Node | string | null | false)} kids */
  const box = (tag, cls, ...kids) => { const e = document.createElement(tag); if (cls) e.className = cls; e.append(.../** @type {(Node | string)[]} */ (kids.filter(Boolean))); return e; };

  const draw = async (/** @type {string} */ request, /** @type {string} */ kind) => (await import(/* webpackIgnore: true */ new URL("disegno-verifica.js", G.QTOOLS.ctx?.base || document.baseURI).href)).ask(request, kind);
  /** @type {Promise<(request: string) => Promise<string>> | null} */ let engine = null;
  /** `tp-structures/1` of a request: the native engine in the app, a worker on the site. @param {string} request @returns {Promise<string>} */
  async function ask(request) {
    if (G.MZLAB_DESKTOP) return draw(request, "tp_structures");
    engine ||= (async () => {
      const w = new Worker(new URL("mzfinder/lazy/worker-flow-structures.js", G.QTOOLS.ctx.base), { type: "module" }), waits = new Map();
      let last = 0;
      /** A worker that broke is not asked again: the next request starts another one. */
      const drop = () => { engine = null; w.terminate(); for (const { reject } of waits.values()) reject(Error("worker")); waits.clear(); };
      w.onerror = drop;
      w.onmessage = ({ data }) => { const { resolve, reject } = waits.get(data.id); waits.delete(data.id); if (!data.error) { resolve(data.text); return; } reject(Error(data.error)); if (!data.error.startsWith('{"error_key"')) drop(); };
      return text => new Promise((resolve, reject) => { waits.set(++last, { resolve, reject }); w.postMessage({ id: last, request: text }); });
    })();
    return (await engine)(request);
  }

  /** The answer of the engine for a row in `said`, or `why` there is none (the cases of flow-button-reasons.js); null for the parent. At unit resolution no structure is proposed: only the `zone` of the parent that changed, when the engine says one. A unit-resolution run has no `sites/1` (`tp.position` is a high-resolution step), so there the reason is `unit`, not a parent without structure.
   * @param {any} r the row @param {any} d what the table knows @param {any} doc `row_traces/2` of the row @param {any} parentDoc the same of the parent, or null */
  async function answer(r, d, doc, parentDoc) {
    const formula = r.proposal?.formula, positive = !(doc.polarity < 0), plain = (/** @type {string | undefined} */ a) => !a || a === (positive ? "[M+H]+" : "[M-H]-");
    if (r.tp === "parent") return null;
    await G.TPLAZY.load("flow-button-ions.js", "product-losses.js");
    const never = !d.sites?.parent ? (d.digits <= 1 ? "unit" : "parent") : !formula ? "formula" : !plain(r.adduct) ? "ion" : !doc.ms2?.mz.length ? "ms2" : doc.ms2.own === false ? "shared" : "";
    if (never) return { why: never };
    const peaks = (/** @type {any} */ s) => s ? s.mz.map((/** @type {number} */ mz, /** @type {number} */ i) => [mz, s.y[i]]) : [];
    const parent = parentDoc?.ms2 && parentDoc.ms2.own !== false && plain(d.parent.adduct) ? parentDoc.ms2 : null;
    /** How a spectrum was measured, as its row states it, with the instrument of its file and a scan ID that no other file shares (what the file does not state stays missing: the engine then says unassessable). */
    const measured = (/** @type {any} */ s) => {
      const file = (G.FLOW?.openFiles?.() || []).find((/** @type {any} */ f) => String(f.file) === s?.file);
      const acq = { ...(s?.acq || {}), ...(file?.instrument ? { instrument: String(file.instrument) } : {}) };
      return acq.scan ? { ...acq, scan: `${s.file}#${acq.scan}` } : acq;
    };
    /** The other files' scans of the product ion: the engine reads a missing fragment over them. */
    const replicates = (doc.ms2.replicates || []).map((/** @type {any} */ x) => ({ ...measured(x), ms2: peaks(x) })).filter((/** @type {any} */ x) => x.scan);
    const said = JSON.parse(await ask(JSON.stringify({ smiles: d.sites.parent, product: formula, ms2: peaks(doc.ms2), parent_ms2: peaks(parent), positive, resolution: d.digits > 1 ? "high" : "unit", pieces: true, hypothesis: true, detail: true, ion_evidence: { parent: measured(parent), product: measured(doc.ms2), replicates }, where: true })));
    if (said.answer === "none") return { why: said.reason };
    if (!said.spectra.product.length) return { why: "peaks" };
    if (d.digits <= 1) return { why: "unit", zone: said.answer === "zone" && said.zone.atoms.length ? said.zone : null };
    /** The formulas the user may pick for the product, and the question to the engine for one of them (the groups behind its losses, `loss_groups`). */
    const formulas = [...new Set([formula, ...d.formulas(r).map((/** @type {any} */ c) => c.neutral)])].slice(0, 6);
    const run = async (/** @type {string} */ f) => {
      const request = { product: f, ms2: peaks(doc.ms2), positive, resolution: "high" };
      if (G.MZLAB_DESKTOP) return JSON.parse(await ask(JSON.stringify({ ...request, smiles: d.sites.parent, loss_groups: true }))).loss_groups;
      const { lossGroups } = await import(/* webpackIgnore: true */ new URL("rust-msngrafo.js", G.QTOOLS.ctx?.base || document.baseURI).href);   // the rules are in the msngrafo module, not in molkit
      return JSON.parse(await lossGroups(JSON.stringify(request)));
    };
    return { said, positive, raw: [doc.ms2, parent], formulas, run };
  }

  /** Use the same one-based labels as the drawing. @param {number[]} atoms */
  const atomText = atoms => t("atoms", { ids: atoms.map(i => i + 1).join(", ") });

  /** What each peak is for structure `s`. @param {any} said @param {any} s */
  function marks(said, s) {
    const sides = [said.spectra.product, said.spectra.parent].map(list => list.map((/** @type {any} */ p) => ({ ...p, state: "none", says: 0 })));
    for (const e of s.explains) {
      const m = sides[e.of === "product" ? 0 : 1][e.peak];
      Object.assign(m, { says: e.log_odds, formula: e.formula, error: e.error, atoms: e.atoms, cuts: e.cuts, hydrogens: e.hydrogens });
      m.state = e.log_odds <= -LEAST ? "against" : !e.atoms ? "none" : e.log_odds >= LEAST ? "for" : "fits";
    }
    return sides;
  }

  /** The drawing of a structure with the atoms that can be asked. @param {string} smiles @param {number[]} change @param {number} [scale] */
  async function picture(smiles, change, scale) {
    const doc = JSON.parse(await draw(JSON.stringify({ spec: smiles, format: "svg", cip: "off", json: true, ...(scale ? { scale } : {}) }), "draw"));
    const svg = /** @type {any} */ (document.importNode(new DOMParser().parseFromString(doc.svg, "image/svg+xml").documentElement, true)), unit = doc.px_per_angstrom, halo = el("g", {}), edit = el("g", {});
    const [x0, y0] = svg.getAttribute("viewBox").split(" ").map(Number), at = doc.atoms_px.map((/** @type {number[]} */ p) => [p[0] + x0, p[1] + y0]);      // the picture counts from its corner, the drawing from its own origin
    svg.style.setProperty("--wide", doc.width_px + "px");
    /** @param {Element} to @param {number[]} atoms @param {number} wide in angstrom @param {string} colour @param {string} cls */
    const paint = (to, atoms, wide, colour, cls) => {
      const on = new Set(atoms), bonds = doc.bonds.filter((/** @type {number[]} */ b) => on.has(b[0]) && on.has(b[1]));
      to.replaceChildren(...bonds.map((/** @type {number[]} */ b) => el("line", { x1: at[b[0]][0], y1: at[b[0]][1], x2: at[b[1]][0], y2: at[b[1]][1], "stroke-width": wide * unit, stroke: colour, "stroke-linecap": "round", class: cls })), ...atoms.map(i => el("circle", { cx: at[i][0], cy: at[i][1], r: wide * unit / 2, fill: colour, class: cls })));
    };
    paint(edit, change, .55, CHANGE, "tp-change");
    // under the bonds, over the white ground the engine draws first
    const ground = svg.querySelector("rect");
    if (ground && ground.parentNode === svg) ground.after(halo, edit); else svg.prepend(halo, edit);
    return { svg, at, unit, bonds: doc.bonds, light: (/** @type {number[]} */ atoms) => paint(halo, atoms, 1, PIECE, "tp-piece") };
  }

  /** @param {any} drawing @param {number[]} atoms */
  function bracket({ svg, at, unit, bonds }, atoms) {
    if (!atoms.length || !(unit > 0 && Number.isFinite(unit))) return;
    if (atoms.some(i => !Number.isInteger(i) || !Number.isFinite(at[i]?.[0]) || !Number.isFinite(at[i]?.[1]))) return;
    // Never span disjoint alternatives with a single bracket.
    const remaining = new Set(atoms), stack = [atoms[0]];
    while (stack.length) {
      const i = stack.pop();
      if (i === undefined || !remaining.delete(i)) continue;
      for (const [a, b] of bonds || []) {
        if (a === i && remaining.has(b)) stack.push(b);
        if (b === i && remaining.has(a)) stack.push(a);
      }
    }
    if (remaining.size) return;
    const xs = atoms.map(i => at[i][0]), ys = atoms.map(i => at[i][1]);
    const pad = unit * .55, x = Math.min(...xs) - pad, y = Math.min(...ys) - pad;
    const right = Math.max(...xs) + pad, bottom = Math.max(...ys) + pad;
    const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
    path.setAttribute("d", `M${x + pad} ${y}H${x}V${bottom}h${pad} M${right - pad} ${y}H${right}V${bottom}h${-pad}`);
    path.setAttribute("fill", "none");
    path.setAttribute("stroke", "#2a4d86");
    path.setAttribute("stroke-width", String(unit * .1));
    path.setAttribute("stroke-dasharray", unit * .25 + " " + unit * .15);
    path.setAttribute("pointer-events", "none");
    path.setAttribute("aria-hidden", "true");
    svg.append(path);
  }
  U.productPicture = picture;

  /** The parent with the two marks of `where` (`tp-structures/1`): a light area for the atoms that stay and a thin outline for the atoms where the change can be. One side alone when the other is empty; nothing when both are. @param {string} smiles @param {{ stays?: number[], changes?: number[] } | null | undefined} where */
  async function marked(smiles, where) {
    const stays = where?.stays || [], site = where?.changes || [], drawing = await picture(smiles, []);
    if (site.length) {
      // the outline is the zone drawn a little wider in the colour of the line, then in the colour of the ground: only the rim is left
      const outline = el("g", { class: "tp-site" }), inner = el("g", { class: "tp-site-ground" });
      const widen = (/** @type {Element} */ to, /** @type {number} */ wide, /** @type {string} */ colour) => {
        const on = new Set(site);
        to.replaceChildren(...drawing.bonds.filter((/** @type {number[]} */ b) => on.has(b[0]) && on.has(b[1])).map((/** @type {number[]} */ b) => el("line", { x1: drawing.at[b[0]][0], y1: drawing.at[b[0]][1], x2: drawing.at[b[1]][0], y2: drawing.at[b[1]][1], "stroke-width": wide * drawing.unit, stroke: colour, "stroke-linecap": "round" })),
          ...site.map(i => el("circle", { cx: drawing.at[i][0], cy: drawing.at[i][1], r: wide * drawing.unit / 2, fill: colour })));
      };
      widen(outline, SITE_WIDE + .16, SITE);
      widen(inner, SITE_WIDE, "#fff");
      const ground = drawing.svg.querySelector("rect");
      if (ground && ground.parentNode === drawing.svg) ground.after(outline, inner); else drawing.svg.prepend(outline, inner);
    }
    if (stays.length) drawing.light(stays);
    return { ...drawing, stays, site };
  }
  /** The table of the peaks, by what they say, and the buttons that name the marks of the figure and go to their peaks. @param {any[][]} sides @param {number} digits @param {string} charge @param {(key: string, keep: boolean) => void} light @param {number} unexplained */
  function table(sides, digits, charge, light, unexplained) {
    const keys = /** @type {HTMLElement[]} */ ([]), out = box("table", "tp-peaks"), head = out.createTHead().insertRow(), two = sides[1].length > 0, rows = new Map();
    for (const [word, tip] of [["mz", ""], ...(two ? [["spectrum", ""]] : []), ["ion", "ionTip"], ["error", "errorTip"], ["says", "saysTip"]]) {
      const th = box("th", ["ion", "spectrum"].includes(word) ? "" : "num", word === "mz" ? box("i", "", "m/z") : t(word));
      th.scope = "col";
      if (tip) th.title = t(tip);
      head.append(th);
    }
    for (const state of STATES) {
      const list = sides.flatMap((all, side) => all.map((p, k) => ({ p, key: side + ":" + k, side }))).filter(x => x.p.state === state).sort((a, b) => Math.abs(b.p.says) - Math.abs(a.p.says) || b.p.height - a.p.height);
      if (!list.length) continue;
      const body = out.createTBody(), th = box("th", "", box("span", "tp-key " + state), t(state)), go = box("button", "", box("span", "tp-key " + state), t(state), " ", box("small", "", state === "none" && list.some(x => !x.side) ? t("share", { n: list.length, p: percent(unexplained) }) : String(list.length)));
      th.colSpan = head.children.length;
      th.scope = "rowgroup";
      go.type = "button";
      go.title = t(state + "Tip");
      go.onclick = () => { const view = /** @type {HTMLElement} */ (out.parentElement); view.scrollTop = body.offsetTop - /** @type {HTMLElement} */ (out.tHead).offsetHeight; };
      keys.push(go);
      body.append(box("tr", "tp-group", th));
      for (const { p, key, side } of list) {
        const pick = box("button", "", p.mz.toFixed(digits)), da = p.error == null ? "" : digits > 1 ? signed(p.error * 1000, 1) : signed(p.error, 2);
        pick.type = "button";
        pick.setAttribute("aria-pressed", "false");
        const tr = box("tr", "", box("td", "num", pick), two && box("td", "", t(side ? "parent" : "product")), box("td", "", p.formula ? chem(node("span"), "[" + p.formula + "]" + charge, { ions: ["[" + p.formula + "]" + charge] }) : ""), box("td", "num", da), box("td", "num", Math.abs(p.says) >= LEAST ? signed(p.says, 1) : ""));
        if (p.atoms) tr.title = t("cuts", { n: p.cuts, h: p.hydrogens ? signed(p.hydrogens, 0) : "0" });
        tr.dataset.key = key;
        tr.onpointerenter = e => { if (e.pointerType === "mouse") light(key, false); };
        tr.onpointerleave = e => { if (e.pointerType === "mouse") light("", false); };
        tr.onclick = () => light(key, true);
        pick.onfocus = () => { if (pick.matches(":focus-visible")) light(key, false); };
        rows.set(key, { tr, pick });
        body.append(tr);
      }
    }
    return { out, rows, keys };
  }

  /** Puts on a drawing its atoms, to point at or to go along with the arrows. @param {{ svg: any, at: number[][], unit: number }} drawing @param {(atom: number) => any} ofAtom @param {(what: any, keep: boolean, scrolls?: boolean) => void} light */
  function atomsOn({ svg, at, unit }, ofAtom, light) {
    const dots = at.map((/** @type {number[]} */ p, /** @type {number} */ i) => {
      const c = el("circle", { cx: p[0], cy: p[1], r: unit * .62, class: "tp-atom", role: "button", tabindex: i ? -1 : 0, "aria-label": t("atom", { n: i + 1, of: at.length, peaks: ofAtom(i).peaks.size }) });
      c.addEventListener("pointerenter", e => { if (/** @type {PointerEvent} */ (e).pointerType === "mouse") light(ofAtom(i), false, true); });
      c.addEventListener("pointerleave", e => { if (/** @type {PointerEvent} */ (e).pointerType === "mouse") light(null, false); });
      c.addEventListener("click", () => light(ofAtom(i), true, true));
      c.addEventListener("focus", () => { if (c.matches(":focus-visible")) light(ofAtom(i), false, true); });
      c.addEventListener("keydown", e => {
        const key = /** @type {KeyboardEvent} */ (e).key, by = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[key];
        if (key === "Enter" || key === " ") { e.preventDefault(); light(ofAtom(i), true, true); }
        if (!by) return;
        e.preventDefault();
        const to = dots[(i + by + dots.length) % dots.length];
        c.setAttribute("tabindex", "-1");
        to.setAttribute("tabindex", "0");
        to.focus();
      });
      return c;
    });
    svg.append(...dots);
    svg.setAttribute("role", "group");
    svg.setAttribute("aria-label", t("drawing"));
  }

  /** The original input, independent of the selected hypothesis. @param {string} smiles */
  function parentDrawing(smiles) {
    const host = box("figure", "tp-parent", box("figcaption", "", t("original")));
    picture(smiles, []).then(({ svg }) => {
      svg.setAttribute("role", "img");
      svg.setAttribute("aria-label", t("original"));
      host.append(svg);
    }, () => host.remove());
    return host;
  }

  /** Include even candidates for which the engine supplied no peak assignments.
   * @param {any[]} all @param {(s:any)=>void} choose */
  function alternatives(all, choose) {
    const select = document.createElement("select");
    select.setAttribute("aria-label", t("alternatives"));
    for (const [i, s] of all.entries()) {
      const label = t("structure", { n: i + 1, p: percent(s.probability) });
      select.add(new Option(label + (s.kept === false ? " (" + t("outside") + ")" : ""), String(i)));
    }
    select.onchange = () => choose(all[select.selectedIndex]);
    return select;
  }

  /** One button for each structure, in `list`. @param {HTMLElement} list @param {any[]} kept @param {(s: any) => void} choose */
  function thumbs(list, kept, choose) {
    for (const [i, s] of kept.entries()) {
      const b = box("button", "", box("span", "tp-thumb"), box("span", "", percent(s.probability)));
      b.type = "button";
      b.setAttribute("aria-label", t("structure", { n: i + 1, p: percent(s.probability) }));
      b.onclick = () => choose(s);
      list.append(b);
      picture(s.smiles, s.change, 10).then(p => {
        const image = new Image();      // a picture, so the letters of its atoms are not words of the button
        image.alt = "";
        image.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(new XMLSerializer().serializeToString(p.svg));
        b.firstElementChild?.append(image);
      }, () => {});
    }
  }

  /** Pointing at the figure of the spectra lights the nearest peak on the side of the pointer. @param {{ svg: any, places: any[], middle: number }} figure @param {boolean} two @param {(key: string, keep: boolean, scrolls?: boolean) => void} light */
  function peaksOn({ svg, places, middle }, two, light) {
    const near = (/** @type {MouseEvent} */ e) => {
      const at = svg.getBoundingClientRect(), x = e.clientX - at.left, side = two && e.clientY - at.top > middle ? 1 : 0;
      const p = places.filter((/** @type {any} */ q) => q.side === side).sort((/** @type {any} */ a, /** @type {any} */ b) => Math.abs(a.x - x) - Math.abs(b.x - x))[0];
      return p && Math.abs(p.x - x) < 14 ? p.side + ":" + p.k : "";
    };
    svg.onpointermove = (/** @type {PointerEvent} */ e) => { if (e.pointerType === "mouse") { const key = near(e); light(key, false, !!key); } };
    svg.onpointerleave = (/** @type {PointerEvent} */ e) => { if (e.pointerType === "mouse") light("", false); };
    svg.onclick = (/** @type {MouseEvent} */ e) => { const key = near(e); light(key, true, true); };
  }

  /** Clear both the rows and their shortcuts when the selected alternative has no fragment assignments.
   * @param {ReturnType<typeof table> | null} made @param {HTMLElement} scroll @param {HTMLElement} keys */
  function assignments(made, scroll, keys) {
    scroll.replaceChildren(made?.out ?? node("p", t("noAssignments")));
    keys.replaceChildren(...(made?.keys || []));
    return made?.rows ?? new Map();
  }

  /** Only a resolved structure can be selected before the user chooses.
   * @param {any} said @param {HTMLSelectElement} selector @param {HTMLElement} holder
   * @param {HTMLElement} list @param {(s:any)=>void} choose */
  function initialChoice(said, selector, holder, list, choose) {
    if (said.answer === "structure") {
      choose(said.structures[0]);
      return;
    }
    selector.selectedIndex = -1;
    holder.textContent = t("choose");
    for (const b of list.children) b.setAttribute("aria-pressed", "false");
  }

  /** The line under the table for the one ion of the product that is lit: the parent ion it keeps or moves, and the groups the rules link to its loss if the formula is the first one of the row.
   * @param {any} found of `answer` @param {any} d @param {() => any} sides the peaks of both spectra */
  function ionLink(found, d, sides) {
    const link = box("p", "tp-said tp-ions-status tp-ion-link");
    link.setAttribute("role", "status");
    /** @type {Map<string, Promise<any>>} */ const groupsOf = new Map();
    let turn = 0;
    /** @param {{ peaks: Set<string> } | null} what */
    const linked = async what => {
      const mine = ++turn, key = what?.peaks.size === 1 ? [...what.peaks][0] : "", [side, k] = key ? key.split(":").map(Number) : [-1, -1];
      const p = side === 0 ? sides()[0][k] : null;
      if (!p) { link.textContent = ""; return; }
      const evidence = U.ions.about(found.said.ion_evidence, p.mz);
      link.textContent = evidence.join(" ");
      const f = d.digits > 1 ? found.formulas?.[0] : "";
      if (!f || !found.run) return;
      if (!groupsOf.has(f)) groupsOf.set(f, found.run(f).catch(() => null));
      const groups = U.losses.about(await groupsOf.get(f), p.mz);
      if (mine === turn && groups.length) link.textContent = [...evidence, I18N.t("flow.losses.if", { f }), ...groups].join(" ");
    };
    return { link, linked };
  }

  /** The part of the page. @param {any} found of `answer` @param {any} d @param {{ name: string, parent: string, contrary: boolean, tools: { copy: any, picture: any, legend: any } }} o */
  function part(found, d, o) {
    const { said, positive, raw } = found, charge = positive ? "+" : "\u2212", kept = said.structures.filter((/** @type {any} */ s) => s.explains), left = said.structures.length - said.structures.filter((/** @type {any} */ s) => s.kept).length;
    const best = said.structures[0], level = d.digits > 1 ? box("span", "tp-level", t("level")) : null;
    if (level) level.title = t("levelTip") + ". " + t("scope");
    const verdict = box("p", "tp-said", box("b", "", said.answer === "structure" ? t("one", { p: percent(best.probability) }) : said.answer === "zone" ? t("zone", { p: percent(said.zone.probability) }) : t("open")), level, left > 0 && Object.assign(box("span", "", t("excluded", { n: left })), { title: t("excludedTip") }));
    const holder = box("div", "tp-molecule"), scroll = box("div", "tp-scroll"), list = box("div", "tp-list"), keys = box("div", "tp-keys"), smiles = box("span", "");
    scroll.tabIndex = 0;
    scroll.setAttribute("role", "region");
    scroll.setAttribute("aria-label", t("peaks"));
    list.setAttribute("role", "group");
    list.setAttribute("aria-label", t("title"));
    /** @type {any} */ let sides = marks(said, { explains: [] });
    /** @type {any} */ let shown = null;      // the drawing
    /** @type {Map<string, any>} */ let rows = new Map();
    /** @type {{ peaks: Set<string>, atoms: number[], atom: number } | null} */ let pinned = null;
    /** @type {any} */ let figure = null;
    let turn = 0;

    const { link, linked } = ionLink(found, d, () => sides);

    /** Marks what is lit, in the three places. @param {{ peaks: Set<string>, atoms: number[], atom: number } | null} what */
    const show = what => {
      for (const g of figure?.svg.querySelectorAll(".tp-peak") || []) { const on = what?.peaks.has(g.dataset.side + ":" + g.dataset.k); g.classList.toggle("on", !!on); g.classList.toggle("off", !!what && !on); }
      for (const [key, { tr, pick }] of rows) { tr.classList.toggle("on", !!what?.peaks.has(key)); pick.setAttribute("aria-pressed", String(!!pinned?.peaks.has(key) && pinned.atom < 0)); }
      shown?.light(what?.atoms || []);
      linked(what);
      for (const [i, c] of [...(shown?.svg.querySelectorAll(".tp-atom") || [])].entries()) c.classList.toggle("on", what?.atom === i);
    };
    const ofPeak = (/** @type {string} */ key) => { const [side, k] = key.split(":").map(Number); return { peaks: new Set([key]), atoms: sides[side][k].atoms || [], atom: -1 }; };
    const ofAtom = (/** @type {number} */ atom) => ({ peaks: new Set(sides.flatMap((/** @type {any[]} */ all, /** @type {number} */ side) => all.flatMap((p, k) => p.atoms?.includes(atom) ? [side + ":" + k] : []))), atoms: [atom], atom });
    /** `what` is shown while the pointer is there; `keep` holds it until it is asked again. @param {{ peaks: Set<string>, atoms: number[], atom: number } | null} what @param {boolean} keep @param {boolean} [scrolls] */
    const light = (what, keep, scrolls = false) => {
      if (keep) pinned = what && pinned && pinned.atom === what.atom && [...what.peaks].join() === [...pinned.peaks].join() ? null : what;
      const now = keep ? pinned : what || pinned;
      show(now);
      const first = scrolls && now && [...rows].find(([key]) => now.peaks.has(key))?.[1].tr;
      if (first) scroll.scrollTop = first.offsetTop - scroll.clientHeight / 2;
    };
    /** A key of a peak, or "" for none, which with `keep` lets go of the one that is held. @param {string} key @param {boolean} keep @param {boolean} [scrolls] */
    const byKey = (key, keep, scrolls = false) => { if (key || !keep) light(key ? ofPeak(key) : null, keep, scrolls); else { pinned = null; show(null); } };

    const spectrum = U.figures.fluid((/** @type {number} */ w) => {
      const used = [0, 1].filter(i => sides[i].length && raw[i]);
      figure = U.figures.annotated(w, used.length > 1 ? 380 : 260, used.map(i => ({ raw: raw[i], peaks: sides[i], title: i ? o.parent : o.name })), d.digits > 1 ? 4 : 1, charge);
      peaksOn(figure, used.length > 1, byKey);
      show(pinned);
      return figure.svg;
    });

    /** @param {any} s the structure to look at */
    const choose = async s => {
      const mine = ++turn;
      pinned = null;
      shown = null;
      holder.replaceChildren();
      selector.selectedIndex = said.structures.indexOf(s);
      whole.classList.toggle("tp-unassigned", !s.explains);
      sides = marks(said, s.explains ? s : { explains: [] });
      for (const [i, b] of [...list.children].entries()) b.setAttribute("aria-pressed", String(kept[i] === s));
      const made = s.explains ? table(sides, d.digits > 1 ? 4 : 1, charge, byKey, s.unexplained) : null;
      rows = assignments(made, scroll, keys);
      smiles.replaceChildren(o.tools.copy(I18N.t("flow.one.copy", { what: "SMILES" }), () => ({ "text/plain": s.smiles })));
      spectrum.redraw();
      const next = await picture(s.smiles, s.change || []).catch(() => null);
      if (mine !== turn) return;
      if (!next) { holder.textContent = t("unavailable"); return; }
      shown = next;
      if (s.explains) atomsOn(next, ofAtom, light);
      holder.replaceChildren(next.svg);
      show(null);
    };

    const selector = alternatives(said.structures, choose);
    if (kept.length > 1) thumbs(list, kept, choose);
    const { picture: figureCopy, legend } = o.tools;
    const whole = box("section", "flow-tps",
      box("div", "flow-part", node("h3", t("title")), verdict, figureCopy(spectrum)),
      o.contrary && box("p", "tp-contrary", t("contrary")),
      box("div", "tp-grid", spectrum, box("div", "tp-side", box("label", "tp-support", t("relative"), selector), box("div", "tp-drawing", holder, smiles), legend([["key-change", t("change")], ["key-zone", t("piece")]]), list), box("div", "tp-table", keys, scroll, link)),
      U.ions.detail(said.detail, o.tools.copy, said.where),
      U.ions.block(said.ion_evidence, o.tools.copy),
      U.losses.block({ formulas: found.formulas, run: found.run }, o.tools.copy));
    initialChoice(said, selector, holder, list, choose);
    return whole;
  }

  /** Whether the atoms the other method points at (`sites/1`) all lie outside what is said here. @param {any} said @param {number[]} atoms */
  const contrary = (said, atoms) => atoms.length > 0 && said.answer !== "open" && !atoms.some(i => said.zone.atoms.includes(i));

  U.structures = { answer, part, contrary, parentDrawing, bracket, marked };
})();
