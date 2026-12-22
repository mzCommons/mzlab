// @ts-check
// @ts-strict
"use strict";
// Markup of the «What can this number be?» block (calc-qui.js): the choices row and the groups of candidates. Pure functions of the groups and of the
// options, shared by the calculator, the Adducts panel and the Neutral losses panel. Classic script, after calc-addotti-html.js.

const CALCQUIHTML = (() => {
  /** @param {string} k @param {Bag} [p] */
  const T = (k, p) => I18N.t(k, p);
  const AH = CALCADDHTML, sgn = AH.sgn;
  const err = (/** @type {number} */ d, /** @type {number} */ dec) => sgn(d) + Math.abs(d).toFixed(dec);
  const loss = (/** @type {Bag} */ l) => (window.QQQRef ? QQQRef.lossName(l) : `<b>${EH(l.f)}</b>`);

  /** The choices row: tolerance (field, then its name), unit, polarity (ESI+ and ESI− toggle on their own: both can be on). Ids are `<idp>tol|unit|pol`.
   * @param {string} idp @param {{ hr: boolean, unit: string, tol: number, pol: number, noPol?: boolean, mode: { src: string, name: string } }} o */
  function ctrlHtml(idp, o) {
    const on = (/** @type {boolean} */ b) => ` class="${b ? "on" : ""}" aria-pressed="${b}"`;
    return `<div class="cadd cq-ctl" data-mode="${o.hr ? "hr" : "lr"}" role="group" aria-label="${EH(T("cq.ctl"))}">
      <label class="cadd-f cq-tolf" title="${EH(T("cq.tol.tip"))}"><input id="${idp}tol" data-num=">0" value="${o.tol}"><span class="cq-tl">${T("calc.tol.plain")}</span></label>
      <span class="seg" id="${idp}unit" role="group" aria-label="${EH(T("cq.unit"))}" title="${EH(T("cq.unit"))}"><button type="button" data-u="da"${on(o.unit === "da")}>Da</button><button type="button" data-u="ppm"${on(o.unit === "ppm")}>ppm</button></span>
      ${o.noPol ? "" : `<span class="seg" id="${idp}pol" role="group" aria-label="${EH(T("calc.pol"))}" title="${EH(T("cq.pol.tip"))}"><button type="button" data-p="1"${on(o.pol !== -1)}>ESI+</button><button type="button" data-p="-1"${on(o.pol !== 1)}>ESI&minus;</button></span>`}
      </div>`;
  }

  const rowsOf = (/** @type {string} */ gid, /** @type {string[]} */ lis, /** @type {boolean} */ all) => {
    const lim = CALCQUI.LIMIT, shown = all ? lis : lis.slice(0, lim);
    return `<ul class="cq-l">${shown.join("")}</ul>${lis.length > lim ? `<button type="button" class="cadd-more cq-all" data-g="${gid}" title="${EH(T("cq.all.tip"))}" aria-expanded="${all}">${T(all ? "cq.less" : "cq.all", { n: lis.length })}</button>` : ""}`;
  };
  /** @param {CqGroup} g @param {Bag} o */
  function listsRows(g, o) {
    return g.items.map(x => `<li><b>${EH(x.name)}</b> <span class="muted">${x.adduct ? fmtAdduct(x.adduct) + ", " : ""}${x.mz.toFixed(o.dec)}, ${EH(x.listName)}, ${o.unit === "ppm" ? err(x.err, 1) + " ppm" : err(x.diffDa, o.hr ? 4 : 1) + " Da"}</span></li>`);
  }
  /** One candidate: the name is a button that opens the detail of its losses (as in the Neutral losses table). @param {Bag} x @param {number} i @param {number} dec */
  function lossRow(x, i, dec) {
    const nm = x.kind === "pair" ? `${loss(x.ls[0])} + ${loss(x.ls[1])}` : x.kind === "rep" ? `${x.n} &times; ${loss(x.ls[0])}` : loss(x.ls[0]);
    const det = x.ls.map((/** @type {Bag} */ l) => (window.QQQRef ? QQQRef.lossDet(l) : "")).join("");
    // at unit resolution the error of a loss («+0.0 Da») says nothing: only the mass; in high resolution the error in mDa
    const e = dec > 1 ? ` · ${err(x.err * 1000, 1)} mDa` : "";
    return `<li><button type="button" class="cq-lb" title="${EH(T("cq.loss.tip"))}" aria-expanded="false" aria-controls="cq-ld-${i}">${nm}</button> <span class="muted">${x.mass.toFixed(dec)}${e}</span><div class="nldet cq-ld" id="cq-ld-${i}" hidden>${det}</div></li>`;
  }
  /** @param {CqGroup} g @param {Bag} o */
  const lossRows = (g, o) => g.items.map((x, i) => lossRow(x, i, o.hr ? 4 : 1));
  /** @param {CqGroup} g */
  function diffRows(g) {
    return g.items.map(h => `<li>${fmtAdduct(h.a)} &minus; ${fmtAdduct(h.b)} <span class="muted">(${sgn(h.d)}${Math.abs(h.d).toFixed(4)}, ${err(h.err_mda, 2)} mDa)</span></li>`);
  }
  /** The table of the adducts (formula, or the number taken as an observed m/z). @param {Bag} g @param {Bag} o @param {Bag} view */
  function addHtml(g, o, view) {
    const st = { pol: o.pol, more: !!view.more, lr: !o.hr, unit: o.unit, tol: o.tol };
    return AH.mainHtml(g.tab, !!g.formula, !g.catalogue && (!!g.obs || !g.formula), st);
  }
  const TITLE = { lists: "cq.g.lists", losses: "cq.g.losses", adducts: "cq.g.adducts", diff: "cq.g.diff" };
  const TIP = { lists: "cq.g.lists.tip", losses: "cq.g.losses.tip", adducts: "al.t.adducts.tip", diff: "cq.g.diff.tip" };
  /** The groups, each a `details` (open while it has a close match, or the adduct table of a formula).
   * flat (a tab of the Adducts & losses page, which already names the group): the body of each group without its fold, the catalogue of differences still folded.
   * @param {CqGroup[]} gs @param {Bag} o @param {{ open: Set<string>, all: Set<string>, more?: boolean }} view @param {{ formula: boolean, flat?: boolean }} ctx */
  function groupsHtml(gs, o, view, ctx) {
    if (ctx.flat && !gs.length) return "";
    if (!gs.length) return `<p class="muted cq-none">${T("cq.none", { tol: o.tol + " " + (o.unit === "ppm" ? "ppm" : "Da") })}</p>`;
    return gs.map(g => {
      if (g.id === "diff" && /** @type {Bag} */ (g).catalogue) return AH.diffsHtml(g.tab, { diffs: view.open.has("catdiff"), delta: "" });
      const open = view.open.has(g.id) || (!view.open.has("-" + g.id) && (g.near <= 1 || (g.id === "adducts" && (ctx.formula || /** @type {Bag} */ (g).catalogue))));
      const all = view.all.has(g.id);
      const body = g.id === "adducts" ? addHtml(g, o, view) : rowsOf(g.id, g.id === "lists" ? listsRows(g, o) : g.id === "losses" ? lossRows(g, o) : diffRows(g), all);
      if (ctx.flat && g.id !== "diff") return `<div class="cq-flat" data-g="${g.id}">${g.id === "losses" ? `<p class="cq-sub">${T("cq.g.combos")} <span class="cq-n">${g.n}</span></p>` : ""}${body}</div>`;
      const n = g.id === "adducts" ? "" : ` <span class="cq-n">${g.n}</span>`;
      return `<details class="cq-g" data-g="${g.id}"${open ? " open" : ""}><summary title="${EH(T(/** @type {Bag} */ (TIP)[g.id]))}">${T(/** @type {Bag} */ (TITLE)[g.id])}${n}</summary>${body}</details>`;
    }).join("");
  }
  return { ctrlHtml, groupsHtml };
})();
