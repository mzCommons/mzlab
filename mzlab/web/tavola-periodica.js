// @ts-check
// @ts-strict
// @ts-noany
"use strict";
// Periodic table for mass spectrometry: ONE place for the markup, the layout and the behaviour, used by the program (tables.js, dialog
// "Tavola periodica"). The data is the Rust `elements/1` (route api/elements = `mzlab-cli ion elements --json`): names, classes, masses, isotopes.
// Classic script (not an ES module).
// TAVOLA.create({ data, t, ions, ask, read }) -> { periodic(), bindPeriodic(root), info(element) }
//   data: the parsed elements/1 document; t(key, params): the texts (keys tbl.pt.*, tbl.na; the program passes I18N.t).
//   ions, ask (optional): the adduct names and the program's JSON fetch (for the engine's api/ion_pattern); read (optional): the formula reading of read/1 (an adduct written after the formula, or the default one); with them «Build a formula» turns the clicks on the
//   elements into atoms of a formula whose isotope pattern (sticks and table) takes the place of the card.
/** @typedef {{ a: number, mass: number, abund: number }} TavIso */
/** @typedef {{ z: number, symbol: string, name: string, class: string, mono: number | null, avg: number | null, mono_only: boolean, m2_rel: number | null, isotopes: TavIso[] }} TavEl */
/** @typedef {{ key: string, code: string, name: string }} TavClass */
/** @typedef {{ n: Record<string, number>, z: number, mass?: number, rest?: Record<string, number>, peaks: { mz: number, abundance_pct: number }[] }} TavPattern */
/** @typedef {{ why: () => string, go: (d: TavPattern, formula: string, adduct: string) => unknown }} TavSpec */
window.TAVOLA = (() => {
  // Class colours: Okabe-Ito hues mixed into the panel colour (so the ink keeps its contrast in light, dark and high contrast), a 4 px
  // bar of the pure hue and a fine, faint pattern (one per class, nothing else on the cell): colour is never the only signal (WCAG 1.4.1).
  // The class name is in the legend, the tooltip, the accessible name and the card. Fixed row heights, so the table never changes size;
  // the focus ring is drawn inside the cell, so no scrolling parent can cut it.
  const HUES = { alkali: "#d55e00", alkaline: "#e69f00", transition: "#56b4e9", post_transition: "#009e73", metalloid: "#f0e442", nonmetal: "#cc79a7", noble: "#0072b2", lanthanide: "#999999", actinide: "#6b6b6b" };
  const LINE = "color-mix(in srgb,var(--ink) 11%,transparent)";
  // 4 px period lines (diagonals, horizontal, vertical), dots, a cross-hatch, a grid and sparse dots: nine different shapes, none of them heavy.
  const ln = (/** @type {number} */ deg, /** @type {number} */ per) => `repeating-linear-gradient(${deg}deg,transparent 0 ${per - 1}px,${LINE} ${per - 1}px ${per}px)`;
  const PATTERNS = {
    alkali: ln(45, 4),
    alkaline: ln(135, 4),
    transition: "none",
    post_transition: ln(0, 4),
    metalloid: ln(90, 4),
    nonmetal: `radial-gradient(${LINE} .7px,transparent 1.1px) 0 0/4px 4px`,
    noble: `${ln(45, 5)},${ln(135, 5)}`,
    lanthanide: `${ln(0, 5)},${ln(90, 5)}`,
    actinide: `radial-gradient(${LINE} 1.1px,transparent 1.5px) 0 0/8px 8px`,
  };
  const classCss = Object.keys(HUES).map(k => {
    const h = /** @type {Record<string, string>} */ (HUES)[k], p = /** @type {Record<string, string>} */ (PATTERNS)[k];
    return `.pt-c[data-k="${k}"],.pt-sw[data-k="${k}"]{background:${p},color-mix(in srgb,${h} 26%,var(--panel));border-left:4px solid ${h}}
.pt[data-f="${k}"] .pt-c:not([data-k="${k}"]){opacity:.3}`;
  }).join("\n");
  const CSS = `.pt{display:grid;grid-template-columns:repeat(18,minmax(0,1fr));grid-template-rows:repeat(7,46px) 12px repeat(2,46px);gap:3px;margin:8px 0;padding:2px;position:relative}
.pt-c{font:inherit;color:var(--ink);text-align:inherit;border:1px solid var(--line);border-radius:4px;padding:2px 3px;background:var(--panel);cursor:pointer;line-height:1.1;height:46px;min-width:24px;overflow:hidden;position:relative;display:flex;flex-direction:column;align-items:center}
.pt-t{display:flex;justify-content:space-between;align-items:baseline;width:100%;min-width:0;font-size:calc(8px*var(--tz,1));color:var(--ink)}.pt-c b{font-size:calc(15px*var(--tz,1));line-height:1.05}.pt-c small{font-size:calc(9px*var(--tz,1));color:var(--ink)}
.pt-m{font-style:normal;font-size:calc(8px*var(--tz,1));font-weight:600;color:var(--ink);opacity:0;white-space:nowrap}.pt-m::after{content:attr(data-m)}
/* a narrow cell (tablet in portrait, 200% zoom) cut the mass and showed another number (12.0000 as 2.000): one decimal there, none where that does not fit */
.pt-c{container-type:inline-size}@container (max-width:2.5em){.pt-c small{font-size:0}.pt-c small::after{content:attr(data-m);font-size:calc(9px*var(--tz,1))}}@container (max-width:1.65em){.pt-c small{display:none}}
.pt-c:hover .pt-m,.pt-c:focus-visible .pt-m,.pt-c.pin .pt-m{opacity:1}
.pt-c.org{box-shadow:inset 0 0 0 2px var(--accent)}.pt-c.org b{font-weight:800}
.pt-c:hover,.pt-c.pin{outline:2px solid var(--accent);outline-offset:-2px;z-index:1}.pt-c:focus-visible{outline:3px solid var(--accent);outline-offset:-3px;z-index:1}
${classCss}
.pt-info{grid-row:1/4;grid-column:3/13;height:144px;padding:2px 10px;font-size:calc(11px*var(--tz,1));line-height:1.3;overflow:auto;scrollbar-gutter:stable}.pt-info table th,.pt-info table td{padding:0 6px}
.pt-big{float:left;margin:0 10px 4px 0;border:1px solid var(--line);border-radius:6px;padding:2px 8px;text-align:center}.pt-big span{display:block;font-size:calc(10px*var(--tz,1));color:var(--muted)}.pt-big b{font-size:calc(26px*var(--tz,1))}
.pt-bar{display:inline-block;height:8px;background:var(--accent);border-radius:2px}
.pt-leg{display:flex;flex-wrap:wrap;gap:4px 6px;align-items:center;margin:2px 0 6px;font-size:calc(10px*var(--tz,1));color:var(--ink)}
.pt-key{font:inherit;font-size:calc(10px*var(--tz,1));color:var(--ink);background:var(--panel);border:1px solid var(--line);border-radius:4px;padding:2px 6px 2px 3px;min-height:24px;cursor:pointer;display:inline-flex;align-items:center;gap:5px}.pt-sw{display:inline-block;width:20px;height:14px;border-radius:2px;border-top:1px solid var(--line);border-right:1px solid var(--line);border-bottom:1px solid var(--line)}
.pt-cls{color:var(--muted)}.pt-key[aria-pressed="true"]{outline:2px solid var(--accent);outline-offset:-2px;font-weight:700}
.pt-key:focus-visible{outline:3px solid var(--accent);outline-offset:-3px}
.pt-fx{display:flex;flex-wrap:wrap;gap:4px 6px;align-items:center;margin:2px 0;font-size:calc(11px*var(--tz,1))}.pt-fx>*{min-height:24px;font:inherit;font-size:calc(11px*var(--tz,1))}
.pt-fx #pt-f{flex:1 1 180px;min-width:120px}.pt-fx #pt-mass{width:90px}.pt-fx #pt-spec[aria-disabled=true]{opacity:var(--off);cursor:default}
.pt-fb[aria-pressed="true"]{outline:2px solid var(--accent);outline-offset:-2px;font-weight:700}
.pt-c.in{outline:2px solid var(--accent);outline-offset:-2px;z-index:1}.pt-c.in b{text-decoration:underline}.pt-c.in .pt-m{display:none}
.pt-c.in::after{content:"";position:absolute;top:3px;right:3px;width:7px;height:7px;border-radius:50%;background:var(--accent)}
.pt-pat{display:flex;gap:10px;align-items:flex-start;margin-top:4px}.pt-pat svg{flex:0 0 60%;min-width:0;height:96px}.pt-info .pt-pat table{flex:1 1 0;width:auto;min-width:0;margin:0}
.pt-pat line{stroke:var(--accent);stroke-width:3}.pt-pat .ax{stroke:var(--line);stroke-width:1}.pt-pat text{fill:var(--ink);font-size:calc(9px*var(--tz,1));text-anchor:middle}
@media (forced-colors:active){.pt-c,.pt-key,.pt-sw{border-color:CanvasText}.pt-c.pin,.pt-c.in,.pt-c:focus-visible,.pt-key[aria-pressed="true"],.pt-fb[aria-pressed="true"]{outline-color:Highlight}.pt-bar{background:CanvasText}.pt-c.org{box-shadow:inset 0 0 0 2px Highlight}.pt-pat line{stroke:CanvasText}.pt-c.in::after{background:Highlight}}`;
  let styled = false;
  /** Grid cell of an element: the 18 columns of the main table, the f-block (La-Yb, Ac-No) on rows 9 and 10, Lu and Lr under Y. @param {number} z */
  function cell(z) {
    if (z >= 57 && z <= 70) return [9, z - 54];
    if (z >= 89 && z <= 102) return [10, z - 86];
    if (z === 1) return [1, 1];
    if (z === 2) return [1, 18];
    if (z <= 10) return [2, z <= 4 ? z - 2 : z + 8];
    if (z <= 18) return [3, z <= 12 ? z - 10 : z];
    if (z <= 36) return [4, z - 18];
    if (z <= 54) return [5, z - 36];
    if (z <= 56) return [6, z - 54];
    if (z <= 86) return [6, z - 68];
    if (z <= 88) return [7, z - 86];
    return [7, z - 100];
  }
  const TOKEN = /([A-Z][a-z]?)(\d*)|[()[\]]/g;
  /** The formula text with one atom of `sym` more (d = 1) or less (d = -1): the count of its last token outside the groups, else a new token at the end. @param {string} text @param {string} sym @param {number} d */
  function bump(text, sym, d) {
    let depth = 0, /** @type {RegExpMatchArray | null} */ hit = null;
    for (const m of text.matchAll(TOKEN)) {
      if (m[0] === "(" || m[0] === "[") depth++; else if (m[0] === ")" || m[0] === "]") depth--; else if (!depth && m[1] === sym) hit = m;
    }
    if (!hit) return d > 0 ? text + sym : text;
    const n = (hit[2] ? +hit[2] : 1) + d, i = hit.index || 0;
    return text.slice(0, i) + (n <= 0 ? "" : sym + (n > 1 ? n : "")) + text.slice(i + hit[0].length);
  }
  /** Element counts as a formula in Hill order, with subscripts. @param {Record<string, number>} n */
  const hill = n => Object.keys(n).filter(s => n[s] > 0).sort((a, b) => (("C" in n ? { C: 0, H: 1 }[a] : undefined) ?? 2) - (("C" in n ? { C: 0, H: 1 }[b] : undefined) ?? 2) || (a < b ? -1 : 1))
    .map(s => EH(s) + (n[s] > 1 ? `<sub>${n[s]}</sub>` : "")).join("");
  /** @typedef {(key: string, params?: Record<string, unknown>) => string} TavText */
  /** The formula reading of `read/1` in positive mode. @typedef {{ formula: string, adduct: string | null, default_adduct: string | null }} TavRead */
  /** A charge as a superscript: 1 -> +, -2 -> 2\u2212. @param {number} z */
  const chargeSup = z => `<sup>${Math.abs(z) > 1 ? Math.abs(z) : ""}${z > 0 ? "+" : "\u2212"}</sup>`;
  /** The molecule inside its adduct name (`[M+H]+` with ZnO -> [ZnO+H]+): numbers after an element or a closing bracket are subscripts, the charge is a superscript.
   * A group left open is closed. @param {string} mol @param {string} adduct */
  function ionLabel(mol, adduct) {
    let open = 0;
    for (const ch of mol) open += ch === "(" ? 1 : ch === ")" ? -1 : 0;
    const m = adduct.match(/^(.*\])(\d*)([+\u2212-])$/);
    if (!m) return EH(adduct);
    const sub = (/** @type {string} */ x) => EH(x).replace(/([A-Za-z)])(\d+)/g, "$1<sub>$2</sub>");
    const body = m[1].replace("M", () => mol + ")".repeat(Math.max(open, 0)));
    return sub(body) + chargeSup((m[3] === "+" ? 1 : -1) * (+m[2] || 1));
  }
  /** The pattern of the engine as sticks (m/z against % of the highest) beside its table. @param {TavPattern} d @param {TavText} t @param {string} [mol] @param {string} [adduct] @param {boolean} [auto] */
  function patternView(d, t, mol, adduct, auto) {
    const ps = d.peaks, lo = ps[0].mz - 1, hi = ps[ps.length - 1].mz + 1, W = 360, x = (/** @type {number} */ m) => (12 + (m - lo) / (hi - lo) * (W - 24)).toFixed(1);
    const top = ps.reduce((a, b) => (b.abundance_pct > a.abundance_pct ? b : a)), marks = new Set([ps[0], top, ps[ps.length - 1]]);
    const ion = mol && adduct && !d.rest ? ionLabel(mol, adduct) : hill(d.n) + chargeSup(d.z);
    return `<div><b style="font-size:calc(13px*var(--tz,1))">${ion}</b>${auto ? ` <span class="pt-cls">${EH(t("tbl.pt.pat.auto", { adduct }))}</span>` : ""}${d.rest ? ` <span class="pt-cls">${t("tbl.pt.pat.rest", { rest: hill(d.rest) || "0" })}</span>` : ""}</div>
      <div class="pt-pat"><svg viewBox="0 0 ${W} 96" role="img" aria-label="${EH(t("tbl.pt.pat.aria"))}"><line class="ax" x1="4" y1="80" x2="${W - 4}" y2="80"/>` +
      ps.map(p => `<line x1="${x(p.mz)}" y1="80" x2="${x(p.mz)}" y2="${(80 - 0.72 * p.abundance_pct).toFixed(1)}"/>` + (marks.has(p) ? `<text x="${x(p.mz)}" y="92">${Math.round(p.mz)}</text>` : "")).join("") +
      `</svg><table class="sm"><tr><th class="num">${t("tbl.pt.col.mz")}</th><th class="num">${t("tbl.pt.col.abund")}</th></tr>` +
      ps.map(p => `<tr><td class="num">${p.mz.toFixed(4)}</td><td class="num">${p.abundance_pct.toFixed(1)}</td></tr>`).join("") + "</table></div>";
  }
  /** «Build a formula»: while it is on a click adds an atom (Shift + click, Backspace or Delete takes one away) and the card is the pattern of the
   * formula, asked of the engine. `home` puts the element card back. Without the engine's `pattern` there is no row and it stays off.
   * `spec` (optional): «On spectrum» sends the pattern shown to the spectrum panel; `why` is the reason it cannot ("" = it can).
   * @param {{ root: HTMLElement, t: TavText, pattern?: (formula: string, ion: string, mass: string) => Promise<TavPattern>, read?: (text: string) => Promise<TavRead | null>, tiles: NodeListOf<HTMLElement>, box: HTMLElement, home: () => void, spec?: TavSpec }} arg */
  function builder({ root, t, pattern, read, tiles, box, home, spec }) {
    const sb = /** @type {HTMLButtonElement | null} */ (root.querySelector("#pt-spec"));
    /** @type {{ d: TavPattern, mol: string, adduct: string } | null} */ let shown = null;
    // grey with its reason until a pattern is shown and a spectrum is open
    const state = () => { if (!sb || !spec) return; const why = shown ? spec.why() : t("tbl.pt.spec.empty"); sb.setAttribute("aria-disabled", String(!!why)); sb.title = why || t("tbl.pt.spec.tip"); };
    const fb = /** @type {HTMLElement | null} */ (root.querySelector("#pt-fb")), fi = /** @type {HTMLInputElement} */ (root.querySelector("#pt-f")), fm = /** @type {HTMLInputElement} */ (root.querySelector("#pt-mass")), fa = /** @type {HTMLSelectElement} */ (root.querySelector("#pt-ion"));
    let picked = false, building = false, ask = 0, /** @type {number | undefined} */ timer;
    const none = () => `<div class="pt-cls">${EH(t("tbl.pt.pat.none"))}</div>`;
    const draw = async () => {
      const f = MOLUI.formulaInput(fi.value.trim()), my = ++ask, used = new Set([...f.matchAll(TOKEN)].map(m => m[1]));
      tiles.forEach(c => c.classList.toggle("in", used.has(c.dataset.s || "")));
      let html = none(); shown = null;
      // an adduct written after the formula (C9H8O4 [M-H]-, C6H12O6+Na) is read by the common reader (read/1) and wins over the ion list
      if (f && pattern) try {
        const got = read ? await read(f) : null; if (my !== ask) return;   // a newer text was read meanwhile
        const has = (/** @type {string | null | undefined} */ a) => !!a && [...fa.options].some(o => o.value === a);
        const ion = got && has(got.adduct) ? got : null;
        if (ion) fa.value = /** @type {string} */ (ion.adduct);
        // without an adduct typed or picked, the engine's default for the kind of formula (metal -> [M]+)
        const auto = !ion && !picked && !!got && has(got.default_adduct);
        if (auto) fa.value = /** @type {string} */ (got.default_adduct);
        const mol = ion ? ion.formula : f;
        const d = await pattern(mol, fa.value, fm.value.trim().replace(",", "."));
        html = patternView(d, t, mol, fa.value, auto && fa.value === "[M]+"); shown = { d, mol, adduct: fa.value };
      } catch (e) { html = `<div>${EH(/** @type {Error} */ (e).message)}</div>`; }
      if (my === ask && building) { box.innerHTML = html; state(); }
    };
    const later = () => { clearTimeout(timer); timer = setTimeout(draw, 200); };
    const setBuild = (/** @type {boolean} */ on) => {
      if (!fb || building === on) return;
      building = on; fb.setAttribute("aria-pressed", String(on)); box.setAttribute("aria-label", t(on ? "tbl.pt.bar" : "tbl.pt.info"));
      root.querySelectorAll(".pt-c.pin").forEach(x => x.classList.remove("pin"));
      if (on) draw(); else { clearTimeout(timer); ask++; shown = null; state(); tiles.forEach(c => c.classList.remove("in")); home(); }
    };
    if (sb && spec) { state(); sb.onclick = () => { if (shown && !spec.why()) spec.go(shown.d, shown.mol, shown.adduct); }; }
    if (fb) {
      fb.onclick = () => setBuild(!building);
      fi.oninput = () => { setBuild(true); later(); }; fm.oninput = later; fa.onchange = () => { picked = true; if (building) draw(); };
      /** @type {HTMLElement} */ (root.querySelector("#pt-fc")).onclick = () => { fi.value = fm.value = ""; picked = false; if (building) draw(); };
    }
    return { on: () => building, atom: (/** @type {HTMLElement} */ c, /** @type {number} */ d) => { fi.value = bump(fi.value, /** @type {string} */ (c.dataset.s), d); draw(); } };
  }
  /** @param {{ data: { classes: TavClass[], elements: TavEl[] }, t: (key: string, params?: Record<string, unknown>) => string, ions?: string[], ask?: (url: string) => Promise<TavPattern>, read?: (text: string) => Promise<TavRead | null>, spec?: TavSpec }} arg */
  function create({ data, t, ions, ask, read, spec }) {
    const enc = encodeURIComponent, pattern = ask && ((/** @type {string} */ f, /** @type {string} */ ad, /** @type {string} */ mass) => ask(`api/ion_pattern?f=${enc(f)}&adduct=${enc(ad)}${mass ? "&mass=" + enc(mass) : ""}`));
    if (!styled) { styled = true; const s = document.createElement("style"); s.id = "tavola-css"; s.textContent = CSS; document.head.appendChild(s); }
    const elements = data.elements, classes = data.classes;
    const EL = Object.fromEntries(elements.map(e => [e.symbol, e])), CL = Object.fromEntries(classes.map(c => [c.key, c]));
    const ORGANIC = new Set(["H", "C", "N", "O", "F", "P", "S", "Cl", "Br", "I", "Na", "K", "Si", "Li"]);
    const mono = (/** @type {TavEl} */ e) => (e.mono == null ? "" : e.mono < 100 ? e.mono.toFixed(4) : e.mono.toFixed(3));
    const pct = (/** @type {number} */ a) => String(+a.toFixed(4));
    function info(/** @type {TavEl} */ e) {
      const main = e.isotopes.length ? e.isotopes.reduce((a, b) => (b.abund > a.abund ? b : a)) : null;
      let h = `<div class="pt-big"><span>${e.z}</span><b>${EH(e.symbol)}</b></div><div><b style="font-size:calc(15px*var(--tz,1))">${EH(e.name)}</b></div><div class="pt-cls">${EH(t("tbl.pt.class", { cls: CL[e.class].name }))}</div>`;
      const mark = e.m2_rel != null ? t("tbl.pt.tip.m2") : e.mono_only ? t("tbl.pt.tip.one") : "";
      if (e.mono == null) return h + `<div>${t("tbl.na")}</div>`;
      if (!main || e.avg == null) return h + `<div>${t("tbl.pt.monoOnly", { m: e.mono.toFixed(5) })}</div>` + (mark ? `<div class="pt-cls">${EH(mark)}</div>` : "");
      h += `<div>${t("tbl.pt.card", { w: e.avg.toFixed(4), m: e.mono.toFixed(5) })}</div>` + (mark ? `<div class="pt-cls">${EH(mark)}</div>` : "") + `
        <table class="sm" style="margin-top:6px"><tr><th>${t("tbl.pt.col.iso")}</th><th class="num">${t("tbl.pt.col.mass")}</th><th class="num" title="${EH(t("tbl.pt.tip.abund"))}">${t("tbl.pt.col.abund")}</th><th class="num" title="${EH(t("tbl.pt.tip.delta"))}">${t("tbl.pt.col.delta")}</th><th></th></tr>` +
        e.isotopes.map(i => `<tr><td><sup>${i.a}</sup>${EH(e.symbol)}</td><td class="num">${i.mass.toFixed(5)}</td><td class="num">${pct(i.abund)}</td>` +
          `<td class="num">${i === main ? "" : (i.mass - main.mass > 0 ? "+" : "") + (i.mass - main.mass).toFixed(4)}</td>` +
          `<td><i class="pt-bar" style="width:${Math.max(1, Math.round(i.abund * 0.8))}px"></i></td></tr>`).join("") + "</table>";
      return h;
    }
    function periodic() {
      const cells = elements.map(e => {
        const [r, c] = cell(e.z), cls = CL[e.class], shown = mono(e);
        // The name starts with the visible text in its order (number, symbol, mass: WCAG 2.5.3 Label in Name), then the rest.
        const p = { name: e.name, s: e.symbol, z: e.z, cls: cls.name, shown, m: e.mono == null ? "" : e.mono.toFixed(5), w: e.avg == null ? "" : e.avg.toFixed(4) };
        const label = e.mono == null ? t("tbl.pt.ariaNone", p) : e.avg == null ? t("tbl.pt.ariaMono", p) : t("tbl.pt.aria", p);
        const note = e.m2_rel != null ? t("tbl.pt.tip.m2") : e.mono_only ? t("tbl.pt.tip.one") : "";
        // The marker is drawn by CSS (data-m), so it is not part of the text of the button; it shows on hover, focus and pin.
        const mark = e.m2_rel != null ? "+2" : e.mono_only ? "1" : "";
        return `<button type="button" class="pt-c${ORGANIC.has(e.symbol) ? " org" : ""}${e.mono == null ? " nd" : ""}" data-s="${e.symbol}" data-k="${e.class}" data-r="${r}" data-c="${c}" tabindex="${e.z === 1 ? 0 : -1}" aria-label="${EH(label + (note ? ". " + note : ""))}" title="${EH(t("tbl.pt.tip.cell", p))}" style="grid-row:${r};grid-column:${c}">` +
          `<span class="pt-t"><span>${e.z}</span>${mark ? `<i class="pt-m" data-m="${mark}" aria-hidden="true"></i>` : ""}</span> <b>${e.symbol}</b> <small data-m="${e.mono == null ? "" : e.mono.toFixed(1)}">${shown}</small></button>`;   // the spaces keep the words apart for axe (Label in Name); a flex container ignores them
      }).join("");
      const keys = classes.map(c => `<button type="button" class="pt-key" data-k="${c.key}" aria-pressed="false" title="${EH(t("tbl.pt.tip.class"))}"><span class="pt-sw" data-k="${c.key}" aria-hidden="true"></span>${EH(c.name)}</button>`).join("");
      // «Build a formula»: the toggle, the formula (typed or clicked), the ion and the m/z of the whole ion when the formula is only a part of it
      const build = !pattern ? "" : `<div class="pt-fx" role="group" aria-label="${EH(t("tbl.pt.bar"))}"><button type="button" class="pt-fb" id="pt-fb" aria-pressed="false" title="${EH(t("tbl.pt.build.tip"))}">${EH(t("tbl.pt.build"))}</button>` +
        `<input id="pt-f" autocomplete="off" spellcheck="false" aria-label="${EH(t("tbl.pt.formula"))}" placeholder="${EH(t("tbl.pt.formula.ph"))}">` +
        `<select id="pt-ion" aria-label="${EH(t("tbl.pt.ion"))}">${(ions || []).map(n => `<option>${EH(n)}</option>`).join("")}</select>` +
        `<input id="pt-mass" inputmode="decimal" autocomplete="off" aria-label="${EH(t("tbl.pt.mass"))}" placeholder="${EH(t("tbl.pt.mass"))}" title="${EH(t("tbl.pt.mass.tip"))}">` +
        `<button type="button" id="pt-fc">${EH(t("tbl.pt.clear"))}</button>` + (spec ? `<button type="button" id="pt-spec" aria-disabled="true">${EH(t("tbl.pt.spec"))}</button>` : "") + `</div>`;
      const legend = `<div class="pt-leg" role="group" aria-label="${EH(t("tbl.pt.legend"))}">${keys}</div>${build}`;
      // Data sources (kept here, not shown in the page): see crates/mzlab-core/src/periodic.rs. Hovering or focusing an element shows its card
      // (click or Enter pins it); the elements of the formulas are boxed with the accent colour.
      return `${legend}<div class="pt" role="group" aria-label="${EH(t("icon.pt"))}">${cells}<div class="pt-info" id="pt-info" tabindex="0" role="region" aria-label="${EH(t("tbl.pt.info"))}" aria-live="polite">${info(EL.C)}</div></div>`;
    }
    function bindPeriodic(/** @type {HTMLElement} */ root) {
      /** @type {string | null | undefined} */ let pinned = null; const box = /** @type {HTMLElement} */ (root.querySelector("#pt-info")), grid = /** @type {HTMLElement} */ (root.querySelector(".pt"));
      /** @type {NodeListOf<HTMLElement>} */
      const tiles = root.querySelectorAll(".pt-c"), at = new Map([...tiles].map(c => [`${c.dataset.r},${c.dataset.c}`, c]));
      const fx = builder({ root, t, pattern, read, tiles, box, spec, home: () => { pinned = null; box.innerHTML = info(EL.C); } });
      let entry = [...tiles].find(tile => tile.tabIndex === 0);
      tiles.forEach(c => {
        // A pointer click can activate a button without focusing it. Hover only previews.
        const remember = () => {
          if (entry === c) return;
          if (entry) entry.tabIndex = -1;
          c.tabIndex = 0; entry = c;
        };
        const preview = () => { if (!pinned && !fx.on()) box.innerHTML = info(EL[/** @type {string} */ (c.dataset.s)]); };
        c.onmouseenter = preview;
        c.onfocus = () => { remember(); preview(); };
        c.onclick = ev => { remember(); if (fx.on()) { fx.atom(c, ev.shiftKey ? -1 : 1); return; }
          root.querySelectorAll(".pt-c.pin").forEach(x => x.classList.remove("pin")); if (pinned === c.dataset.s) { pinned = null; return; }
          pinned = c.dataset.s; c.classList.add("pin"); box.innerHTML = info(EL[/** @type {string} */ (pinned)]); };
        c.onkeydown = ev => {          // arrows move over the cells that exist; Home/End to the ends of the row
          if (fx.on() && (ev.key === "Backspace" || ev.key === "Delete")) { ev.preventDefault(); fx.atom(c, -1); return; }
          const r = +(c.dataset.r || 0), k = +(c.dataset.c || 0), dr = ev.key === "ArrowDown" ? 1 : ev.key === "ArrowUp" ? -1 : 0, dc = ev.key === "ArrowRight" ? 1 : ev.key === "ArrowLeft" ? -1 : 0;
          /** @type {HTMLElement | undefined} */ let to;
          if (dc) for (let x = k + dc; x >= 1 && x <= 18 && !to; x += dc) to = at.get(`${r},${x}`);
          else if (dr) { let rr = r + dr; if (rr === 8) rr += dr; if (rr >= 1 && rr <= 10) for (let d = 0; d < 18 && !to; d++) to = at.get(`${rr},${k + d}`) || at.get(`${rr},${k - d}`); }
          else if (ev.key === "Home" || ev.key === "End") for (let x = ev.key === "Home" ? 1 : 18; x >= 1 && x <= 18 && !to; x += ev.key === "Home" ? 1 : -1) to = at.get(`${r},${x}`);
          if (!to) return;
          ev.preventDefault(); to.focus();
        };
      });
      root.querySelectorAll(".pt-key").forEach(b => {          // the legend dims the other classes; the same key again clears it
        /** @type {HTMLElement} */ (b).onclick = () => { const on = b.getAttribute("aria-pressed") !== "true"; root.querySelectorAll(".pt-key").forEach(x => x.setAttribute("aria-pressed", "false"));
          b.setAttribute("aria-pressed", String(on)); if (on) grid.dataset.f = /** @type {HTMLElement} */ (b).dataset.k; else delete grid.dataset.f; };
      });
    }
    return { periodic, bindPeriodic, info };
  }
  return { create };
})();
