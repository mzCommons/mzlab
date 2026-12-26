// @ts-strict
// @ts-noany
// The marked points of the RT x m/z map: the shapes drawn on the map, the Excel / copy export and the table under it (sort, groups, reference).
// Classic script, loaded before mappa.js, which calls MAPFORME(ctx) and MAPTAB(ctx, forms) once inside its closure: ctx carries the helpers that live there.
/**
 * @typedef {{ rt: number, mz: number, shape: string, ref?: boolean, note?: string }} MappaPunto  a marked point (NB.mappaPunti)
 * @typedef {{ n: number, rt: number | null, mz: number | null, ia?: number | null, ib?: number | null, d?: number | null, ratio?: number | null, sn?: number | null,
 *   g?: number | null, dm?: number | null, note?: string, isref?: boolean }} MappaRiga  a row of api/mappunti (g = group, dm = Δm to the reference)
 * @typedef {{ st: (p: Pannello) => Record<string, any>, is2d: (p: Pannello) => boolean, pts: (p: Pannello) => MappaPunto[], ptsOf: (key: string | null) => MappaPunto[], pairKey: (p: Pannello) => string | null, ptsSave: (p: Pannello, key?: string | null) => void,
 *   overlay: (p: Pannello) => void, margins: (p: Pannello) => void, follow: (p: Pannello, q: any) => void, grow: (p: Pannello, key: string, px: number) => void,
 *   ppmOf: (f: MzFile) => number, diffOpt: () => { show: string, thr: number, rttol: number }, isHrF: (f: MzFile) => boolean, PREF: Record<string, any>, grpTol: () => number,
 *   prefSave: () => void, SHAPES: string[], GLYPH: string[], SHAPE_KEY: Record<string, string>, spectrumAt: (p: Pannello, rt: number) => void }} MappaCtx  the helpers of mappa.js
 */
const MAPFORME = (/** @type {MappaCtx} */ c) => {
  const { st, is2d, pts, ptsSave, overlay, margins, follow, grow, ppmOf, diffOpt, isHrF, PREF, grpTol, prefSave, SHAPES, GLYPH, SHAPE_KEY, spectrumAt } = c;
  /** @param {string} k @param {any} [o] */ const T = (k, o) => I18N.t(k, o);
  // the shape of a marker (circle, square, triangle, diamond, by turns) is decided when it is created and never changes when others are added or one is moved or removed:
  // a point within the RT window of an earlier one takes its shape, a new RT takes the shape after the one of the last point created. Old points without a shape get it in order.
  function shapeFor(/** @type {MappaPunto[]} */ list, /** @type {number} */ rt) {
    const w = grpTol(), near = list.find((/** @type {MappaPunto} */ q) => q.shape && Math.abs(q.rt - rt) <= w);
    if (near) return near.shape;
    const last = list.length ? list[list.length - 1].shape : null;
    return SHAPES[(SHAPES.indexOf(/** @type {string} */ (last)) + 1) % SHAPES.length];
  }
  const shapeFill = (/** @type {MappaPunto[]} */ list) => { list.forEach((/** @type {MappaPunto} */ q, /** @type {number} */ i) => { if (!q.shape) q.shape = shapeFor(list.slice(0, i), q.rt); }); return list; };
  const shapeNew = (/** @type {MappaPunto[]} */ list, /** @type {number} */ rt) => shapeFor(shapeFill(list), rt);
  const grpShape = (/** @type {Pannello} */ p, /** @type {number} */ i) => { const q = shapeFill(pts(p))[i]; return q ? q.shape : "circle"; };
  function shapePath(/** @type {CanvasRenderingContext2D} */ g, /** @type {string} */ kind, /** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ r) {
    g.beginPath();
    if (kind === "square") g.rect(x - r * .88, y - r * .88, r * 1.76, r * 1.76);
    else if (kind === "triangle") { g.moveTo(x, y - r * 1.15); g.lineTo(x + r * 1.1, y + r * .85); g.lineTo(x - r * 1.1, y + r * .85); g.closePath(); }
    else if (kind === "diamond") { g.moveTo(x, y - r * 1.2); g.lineTo(x + r * 1.2, y); g.lineTo(x, y + r * 1.2); g.lineTo(x - r * 1.2, y); g.closePath(); }
    else g.arc(x, y, r, 0, 2 * Math.PI);
  }
  function drawPoints(/** @type {Pannello} */ p, /** @type {CanvasRenderingContext2D} */ g) {
    const a = p._a, s = st(p); g.save(); g.font = fpx(11, "bold "); g.textAlign = "center";
    pts(p).forEach((/** @type {MappaPunto} */ q, /** @type {number} */ i) => {
      if (q.rt < a.x0 || q.rt > a.x1 || q.mz < a.y0 || q.mz > a.y1) return;
      const x = a.X(q.rt), y = a.Y(q.mz), on = s.psel === i;
      shapePath(g, grpShape(p, i), x, y, on ? 9 : 7.5); g.fillStyle = css("--panel"); g.globalAlpha = .9; g.fill(); g.globalAlpha = 1;
      g.lineWidth = on ? 2.4 : 1.4; g.strokeStyle = on ? css("--accent") : css("--ink"); g.stroke();
      g.fillStyle = css("--ink"); g.fillText(String(i + 1), x, y + 4);
    });
    g.restore();
  }
  const COLS = ["n", "rt", "mz", "ia", "ib", "d", "ratio", "sn", "g", "dm", "note"];
  /** @type {Record<string, string[]>} */ const COLK = { n: ["mappa.col.n", "mappa.col.n.title"], rt: ["mappa.col.rt", "mappa.col.rt.title"], mz: ["mappa.col.mz", "mappa.col.mz.title"], ia: ["mappa.col.ia", "mappa.col.ia.title"], ib: ["mappa.col.ib", "mappa.col.ib.title"], d: ["mappa.col.d", "mappa.col.d.title"], ratio: ["mappa.col.ratio", "mappa.col.ratio.title"], sn: ["mappa.col.sn", "mappa.col.sn.title"], g: ["mappa.col.g", "mappa.col.g.title"], dm: ["mappa.col.dm", "mappa.col.dm.title"], note: ["mappa.col.note", "mappa.col.note.title"] };     // literal keys: the i18n check finds them
  function sheetRows(/** @type {Pannello} */ p) {
    const s = st(p), hr = isHrF(p._a.f);
    return (s.rows || []).map((/** @type {MappaRiga} */ r) => [r.n, r.rt != null ? +r.rt.toFixed(3) : "", r.mz != null ? +r.mz.toFixed(hr ? 5 : 2) : "", r.ia ?? "", r.ib ?? "", r.d ?? "", r.ratio != null ? +r.ratio.toFixed(3) : "", r.sn != null ? +r.sn.toFixed(1) : "", r.g ?? "", r.dm != null ? +r.dm.toFixed(hr ? 5 : 2) : "", r.note || ""]);
  }
  const headRow = () => COLS.map(c => T(COLK[c][0]));
  /** @param {Pannello} p @param {boolean} [csv] */
  function excel(p, csv) {
    const a = p._a, f = a.f, meta = [[T("mappa.meta.fileA"), f.label], [T("mappa.meta.fileB"), a.ref ? a.ref.label : "–"], [T("mappa.meta.level"), f.lv === 2 ? "MS2" : "MS1"],
      [T("mappa.meta.xic"), isHrF(f) ? `± ${ppmOf(f)} ppm` : T("mappa.meta.xicLr")], [T("mappa.meta.rttol"), `± ${diffOpt().rttol} min`], [T("mappa.meta.grp"), `± ${grpTol()} min`],
      [T("mappa.meta.snap"), T("mappa.meta.snapVal")], [T("mappa.meta.date"), new Date().toLocaleString(LOCALE)]];
    const name = `${f.label}${a.ref ? "-" + a.ref.label : ""}_punti.xlsx`, sheets = [{ name: T("mappa.tab.sheet"), head: headRow(), rows: sheetRows(p), widths: [5, 9, 11, 12, 12, 12, 9, 8, 7, 10, 30] },
      { name: T("mappa.meta.sheet"), head: [T("mappa.meta.what"), T("mappa.meta.value")], rows: meta, widths: [30, 40] }];
    if (csv) dlc(name, sheets, { p, table: "map-points" }); else dlx(name, sheets, { p, table: "map-points" });
  }
  async function copyRows(/** @type {Pannello} */ p) {
    const txt = PROV.tsv([headRow(), ...sheetRows(p)].map(r => r.join("\t")).join("\n"), { p, table: "map-points" });      // not awaited: Safari takes the clipboard only while the click runs
    try { await clipboardCopy({ "text/plain": txt }); nearMsg(T("mappa.tab.copied")); } catch (e) { nearMsg(T("mappa.tab.copyFail")); }
  }
  return { grpShape, shapeNew, drawPoints, shapePath, COLS, COLK, excel, copyRows };
};
const MAPTAB = (/** @type {MappaCtx} */ c, /** @type {Pick<ReturnType<typeof MAPFORME>, "grpShape" | "COLS" | "COLK" | "excel" | "copyRows">} */ f) => {
  const { st, is2d, pts, ptsOf, pairKey, ptsSave, overlay, margins, follow, grow, ppmOf, diffOpt, isHrF, PREF, grpTol, prefSave, SHAPES, GLYPH, SHAPE_KEY, spectrumAt } = c;
  /** @param {string} k @param {any} [o] */ const T = (k, o) => I18N.t(k, o);
  const { COLS, COLK, excel, copyRows, grpShape } = f;
  const openDm = (/** @type {number} */ dm, /** @type {boolean} */ hr, /** @type {string} */ pol) => dmOpen(dm, hr, pol);      // the same recognition and destination as the ruler of the spectrum (spettro.js)
  const xicAB = (/** @type {Pannello} */ p, /** @type {number} */ mz) => xicDirect(mz, p);                // XIC of A and B overlaid: a new XIC panel with the m/z
  function table(/** @type {Pannello} */ p) {
    const s = st(p); clearTimeout(s.tableT); s.tableT = setTimeout(() => tableNow(p), 30);      // one wait for each map: two maps drawn together both ask
  }
  async function tableNow(/** @type {Pannello} */ p) {
    const s = st(p), a = p._a, ticket = s.tableCall = {}; if (!a || !s.grid) return;
    s.ft?.checkMarks?.();
    let box = s.tab;
    const list = is2d(p) ? pts(p) : [];
    if (!list.length) { if (box) { box.remove(); s.tab = null; grow(p, "tab", 0); } return; }
    if (!box) { box = s.tab = document.createElement("div"); box.className = "mztab"; s.grid.after(box); }
    const f = a.f, ref = a.ref, mzq = list.map((/** @type {MappaPunto} */ q) => `${(+q.rt).toFixed(4)},${(+q.mz).toFixed(5)}`).join(";"); let rows = [];
    try { rows = (await J(`api/mappunti?k=${f.k}&level=${f.lv || 1}${ref ? "&ref=" + ref.k : ""}&ppm=${ppmOf(f)}&grp=${grpTol()}&pts=${mzq}`)).rows; } catch (e) { rows = list.map((/** @type {MappaPunto} */ q) => ({ rt: q.rt, mz: q.mz })); }
    if (s.tableCall !== ticket) return;                           // asked again meanwhile, perhaps for another file: only the newest answer is written
    rows = rows.map((/** @type {MappaRiga} */ r, /** @type {number} */ i) => ({ ...r, n: i + 1, note: list[i] ? list[i].note || "" : "" }));
    if (PREF.align && !s.aligning) {                              // «align»: every point of a group takes the RT of its first marked point, so they stand on one vertical line (measures are asked again there)
      const first = new Map(); let moved = false;
      rows.forEach((/** @type {MappaRiga} */ r, /** @type {number} */ i) => { if (r.g && list[i]) { if (!first.has(r.g)) first.set(r.g, list[i].rt); else if (list[i].rt !== first.get(r.g)) { list[i].rt = first.get(r.g); moved = true; } } });
      if (moved) { ptsSave(p); s.aligning = true; try { return await tableNow(p); } finally { s.aligning = false; } }
    }
    const ri = list.findIndex((/** @type {MappaPunto} */ q) => q.ref);                      // the point the student chose as the reference of Δm (none: the most intense of each group)
    if (ri >= 0 && rows[ri] && rows[ri].mz != null) rows.forEach((/** @type {MappaRiga} */ r) => { r.dm = r.mz == null ? null : r.mz - rows[ri].mz; r.isref = r.n - 1 === ri; });
    s.rows = rows; overlay(p);                                          // the shape of a point is its own (shapeNew)
    const so = s.sort || { c: "n", d: 1 }, val = (/** @type {Record<string, any>} */ r, /** @type {string} */ c) => r[c] == null ? -Infinity : r[c];
    const view = rows.slice().sort((/** @type {MappaRiga} */ u, /** @type {MappaRiga} */ v) => typeof val(u, so.c) === "string" ? so.d * String(val(u, so.c)).localeCompare(String(val(v, so.c))) : so.d * (val(u, so.c) - val(v, so.c)));
    const dec = mzd(p), hr = isHrF(f), num = (/** @type {number | null | undefined} */ v, /** @type {number} */ d) => v == null || !Number.isFinite(v) ? "–" : v.toFixed(d);
    const head = COLS.map((/** @type {string} */ c) => `<th data-c="${c}" title="${T(COLK[c][1])}">${T(COLK[c][0])}${so.c === c ? (so.d > 0 ? " ▲" : " ▼") : ""}</th>`).join("") + `<th title="${T("mappa.tab.ref.title")}">${T("mappa.tab.ref")}</th><th></th>`;
    const rowHtml = (/** @type {MappaRiga} */ r) => `<tr data-i="${r.n - 1}" tabindex="-1" class="${s.psel === r.n - 1 ? "on" : ""}">` +
      `<td>${r.g ? `<span aria-hidden="true">${GLYPH[SHAPES.indexOf(grpShape(p, r.n - 1))]}</span> ` : ""}${r.n}</td><td>${num(r.rt, 2)}</td><td>${num(r.mz, hr ? 4 : 1)}</td><td>${r.ia == null ? "–" : fmt(r.ia)}</td><td>${r.ib == null ? "–" : fmt(r.ib)}</td><td>${r.d == null ? "–" : fmt(r.d)}</td>` +
      `<td>${num(r.ratio, 2)}</td><td>${num(r.sn, 1)}</td><td>${r.g ?? "–"}</td><td>${r.dm == null ? "–" : r.dm === 0 ? "0" : `<a href="#" data-dm="${r.dm}">${(r.dm > 0 ? "+" : "") + r.dm.toFixed(hr ? 4 : 1)}</a>`}</td>` +
      `<td><input data-note="${r.n - 1}" value="${EH(r.note || "")}" placeholder="${T("mappa.tab.note")}"></td><td><button data-ref="${r.n - 1}" aria-pressed="${r.isref ? "true" : "false"}" title="${T("mappa.tab.ref.pick", { n: r.n })}" aria-label="${T("mappa.tab.ref.pick", { n: r.n })}">${r.isref ? "●" : "○"}</button></td><td><button data-xic="${r.n - 1}" title="${T("mappa.tab.xic.title")}">XIC</button></td></tr>`;
    const html = `<div class="mzt-bar"><b data-n>${T("mappa.tab.title", { n: rows.length })}</b><input type="search" data-t="q" autocomplete="off" value="${EH(s.flt || "")}" placeholder="${T("flt.ph")}" title="${T("flt.tip")}" aria-label="${T("flt.lab")}"><label class="muted" title="${T("mappa.tab.grp.title")}">${T("mappa.tab.grp")} ± <input data-t="grp" class="mzf" data-num=">0" value="${grpTol()}"> min</label><label class="muted" title="${T("mappa.tab.align.title")}"><input type="checkbox" data-t="align"${PREF.align ? " checked" : ""}> ${T("mappa.tab.align")}</label>` +
      `<span class="sp"></span>${window.MZLAB_FLOW && p._a && !p._a.pda && (p._a.f.lv || 1) === 1 ? `<button data-t="rows" title="${T("mappa.tab.rows.title")}">${T("mappa.tab.rows")}</button>` : ""}<button data-t="xl" title="${T("mappa.tab.xl.title")}">Excel</button><button data-t="csv" title="${T("mappa.tab.csv.title")}">CSV</button><button data-t="cp" title="${T("mappa.tab.cp.title")}">${T("mappa.tab.cp")}</button><button data-t="clear">${T("mappa.tab.clear")}</button></div>` +
      `<div class="mzt-sc"><table><thead><tr>${head}</tr></thead><tbody>${groupedRows(s, view, rowHtml, !s.sort, (/** @type {MappaRiga} */ r) => grpShape(p, r.n - 1))}</tbody></table></div>`;
    // the filter field is the same element through every drawing (a resize or a new point draws the table again): whoever is typing in it keeps the focus and the caret
    const field = box.querySelector('[data-t="q"]'), typing = !!field && document.activeElement === field;
    box.innerHTML = h`${raw(html)}`; if (field) box.querySelector('[data-t="q"]').replaceWith(field); if (typing) field.focus({ preventScroll: true }); const stop = box.querySelector("tbody tr.on[data-i]") || box.querySelector("tbody tr[data-i]"); if (stop) stop.tabIndex = 0;   // one tab stop, arrows move (panels-undo.js)
    const titleOf = (/** @type {number} */ n, /** @type {number} */ of) => T("mappa.tab.title", { n: n < of ? `${n}/${of}` : of });
    const wire = (/** @type {any} */ m) => m.wireMapTable(box, s, rows, titleOf), rf = /** @type {any} */ (window).ROWFILTER;
    if (rf) wire(rf); else import("./row-filter.js").then(wire).catch(console.error);      // at once after the first time: no moment with every row shown
    box.querySelectorAll("[data-gtog]").forEach((/** @type {ElementoDati} */ b) => b.onclick = () => { const g = +b.dataset.gtog; if (s.gcol.has(g)) s.gcol.delete(g); else s.gcol.add(g); tableNow(p); });
    box.querySelectorAll("th[data-c]").forEach((/** @type {ElementoDati} */ th) => th.onclick = () => { const c = th.dataset.c; s.sort = { c, d: so.c === c ? -so.d : 1 }; tableNow(p); });
    box.querySelector('[data-t="grp"]').onchange = (/** @type {Event & { target: HTMLInputElement }} */ ev) => { const v = numIt(ev.target.value); if (v > 0) { PREF.grp = v; prefSave(); } tableNow(p); };
    box.querySelector('[data-t="align"]').onchange = (/** @type {Event & { target: HTMLInputElement }} */ ev) => { PREF.align = ev.target.checked; prefSave(); tableNow(p); };
    box.querySelector('[data-t="xl"]').onclick = () => excel(p); const rb = box.querySelector('[data-t="rows"]'); if (rb) rb.onclick = () => import("./mappa-tabella-run.js").then(m => m.marked(p), console.error);   // the points as a target list (union::plain_csv)
    box.querySelector('[data-t="csv"]').onclick = () => excel(p, true);
    box.querySelector('[data-t="cp"]').onclick = () => copyRows(p);
    box.querySelector('[data-t="clear"]').onclick = () => {          // no question: «Removed · Undo» (history.js) puts the marks back
      const k = pairKey(p), gone = ptsOf(k).splice(0), refresh = () => { ptsSave(p, k); overlay(p); tableNow(p); }; refresh();      // `k`: the undo may come when the map shows other files
      if (gone.length && HISTORY) HISTORY.removed({ what: T("history.marks"), p, data: JSON.stringify(gone), undo: () => { ptsOf(k).splice(0, 0, ...gone); refresh(); }, redo: () => { ptsOf(k).splice(0); refresh(); } });
    };
    box.querySelectorAll("tbody tr[data-i]").forEach((/** @type {ElementoDati} */ tr) => {
      const i = +tr.dataset.i;
      tr.onclick = (/** @type {MouseEvent} */ ev) => { if (/** @type {Element} */ (ev.target).closest("input,button,a")) return; const q = pts(p)[i]; if (!q) return; s.psel = i; s.lock = { rt: q.rt, mz: q.mz }; follow(p, s.lock); overlay(p); margins(p); tableNow(p); };
      tr.ondblclick = (/** @type {MouseEvent} */ ev) => { if (/** @type {Element} */ (ev.target).closest("input,button,a")) return; const q = pts(p)[i]; if (q) spectrumAt(p, q.rt); };
    });
    box.querySelectorAll("[data-note]").forEach((/** @type {CampoDati} */ inp) => inp.onchange = () => { const q = pts(p)[+inp.dataset.note]; if (q) { COMMANDS.run("map.marks", p, () => { q.note = inp.value; }); ptsSave(p); } });
    box.querySelectorAll("[data-ref]").forEach((/** @type {ElementoDati} */ b) => b.onclick = () => { const i = +b.dataset.ref, was = !!(pts(p)[i] || {}).ref; COMMANDS.run("map.marks", p, () => { pts(p).forEach((/** @type {MappaPunto} */ q) => { delete q.ref; }); if (!was && pts(p)[i]) pts(p)[i].ref = true; }); ptsSave(p); tableNow(p); });
    box.querySelectorAll("[data-xic]").forEach((/** @type {ElementoDati} */ b) => b.onclick = () => { const q = pts(p)[+b.dataset.xic]; if (q) xicAB(p, q.mz); });
    box.querySelectorAll("[data-dm]").forEach((/** @type {ElementoDati} */ l) => l.onclick = (/** @type {MouseEvent} */ ev) => { ev.preventDefault(); openDm(+l.dataset.dm, isHrF(f), f.polarity); });
    grow(p, "tab", Math.ceil(box.offsetHeight) + 5);                    // the panel grows by the height of the table (it scrolls inside beyond its maximum): the map keeps its size
  }
  // HR: the rows of one group (more than one point) sit together under a row of the group that can be folded; the other points follow as they are
  function groupedRows(/** @type {Record<string, any>} */ s, /** @type {MappaRiga[]} */ view, /** @type {(r: MappaRiga) => string} */ rowHtml, /** @type {boolean} */ byRt, /** @type {(r: MappaRiga) => string} */ shapeOf) {
    const gcol = s.gcol || (s.gcol = new Set()), by = new Map(), out = [];
    view.forEach((/** @type {MappaRiga} */ r) => { if (!by.has(r.g)) by.set(r.g, []); by.get(r.g).push(r); });
    for (const [g, mem] of by) {
      if (mem.length < 2) { out.push(rowHtml(mem[0])); continue; }
      if (byRt) mem.sort((/** @type {Record<string, number>} */ x, /** @type {Record<string, number>} */ y) => x.rt - y.rt || y.ia - x.ia);                  // unsorted table: the members by RT, then the most intense first
      const open = !gcol.has(g), rts = mem.map((/** @type {MappaRiga} */ r) => r.rt).filter((/** @type {number | null} */ v) => v != null), sh = shapeOf(mem[0]), gl = GLYPH[SHAPES.indexOf(sh)], nm = T(SHAPE_KEY[sh]);
      const lab = T("mappa.grp.row", { g, shape: nm, n: mem.length, members: mem.map((/** @type {MappaRiga} */ r) => r.n).sort((/** @type {number} */ x, /** @type {number} */ y) => x - y).join(", ") });
      out.push(`<tr class="mzgr"><td colspan="${COLS.length + 2}"><button data-gtog="${g}" aria-expanded="${open}" aria-label="${T(open ? "mappa.grp.fold" : "mappa.grp.unfold", { g })}" title="${T(open ? "mappa.grp.fold" : "mappa.grp.unfold", { g })}">${open ? "▾" : "▸"}</button> ` +
        `<b><span aria-hidden="true">${gl}</span> ${EH(lab)}</b> <span class="muted">RT ${Math.min(...rts).toFixed(2)}–${Math.max(...rts).toFixed(2)} min</span></td></tr>`);
      if (open) mem.forEach((/** @type {MappaRiga} */ r) => out.push(rowHtml(r)));
    }
    return out.join("");
  }
  return { table, tableNow };
};
