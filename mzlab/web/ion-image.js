// @ts-strict
// The image of an ion over the pixels of an imaging run (`api/ionimage`, crates/mzlab-core/src/ion_image.rs; docs/agenti/ion-image.md), in a box over the
// chart of a chromatogram (the total ion current) or of an XIC (its ion). A run of transitions (MRM) has their list in place of the m/z. A click on a pixel, or an arrow key, shows its spectrum. Opened by the panel action
// `ionimg`, and by itself in place of the empty chart of a file without times; loaded on first use. Interface only: every number comes from the engine.
const T = (/** @type {string} */ k, /** @type {any} */ o = {}) => I18N.t(k, o);
const COLOR = (/** @type {string} */ v) => getComputedStyle(document.documentElement).getPropertyValue(v).trim();
const PPM = 20;

/** The imaging file the panel shows: the current one, else the first. @param {Bag} p */
export function fileOf(p) {
  const l = tabFiles(p.tab || E.tab).filter((/** @type {Bag} */ f) => f.pixels && !f.gone && f.vis);
  return l.find((/** @type {Bag} */ f) => f.k === E.cur) ?? l[0] ?? null;
}

/** @param {Bag} p @param {boolean} [back] the focus returns to the button (Esc, the close button) */
export function close(p, back = false) {
  const s = p._ionImg; if (!s) return;
  s.stop(); s.pop.remove(); p._ionImg = null;
  AZIONI.expanded(p, "ionimg", false); if (back) AZIONI.btn(p, "ionimg")?.focus({ preventScroll: true });
}

/** The box under the header of the panel; a second click closes it. @param {Bag} p @param {boolean} [auto] opened by the panel itself: the focus stays */
export function open(p, auto = false) {
  if (p._ionImg) { if (!auto) close(p, true); return; }
  const f = fileOf(p); if (!f) return;
  const mrm = onlyTraces(f), t = p.type === "xic" ? p.traces?.find((/** @type {Bag} */ x) => x.mz > 0 && !x.mdf) : null, hr = !!window.HR?.isHr(f, f.lv);
  const pop = document.createElement("div");
  pop.className = "sp-pop im-pop"; pop.setAttribute("role", "dialog"); pop.setAttribute("aria-label", T("img.title"));
  pop.innerHTML = h`<div class="im-ctl"><b>${T("img.title")}</b><label${raw(mrm ? "" : " hidden")}>${T("img.tr")} <select data-f="tr"><option value="all">${T("img.tr.all")}</option></select></label><label title="${T("img.mz.tip")}"${raw(mrm ? " hidden" : "")}>m/z <input data-f="mz" inputmode="decimal" autocomplete="off" placeholder="${T("img.mz.none")}" value="${t ? String(t.mz) : ""}"></label>
    <label${raw(mrm ? " hidden" : "")}>± <input data-f="ppm" inputmode="decimal" autocomplete="off" aria-label="${T("img.tol")}" title="${T("img.tol")}" value="${hr ? PPM : t?.w ?? p.tol ?? 0.3}"><select data-f="unit" aria-label="${T("img.unit")}" title="${T("img.unit")}"><option value="ppm">ppm</option><option value="tol"${raw(hr ? "" : " selected")}>Da</option></select></label>
    <label title="${T("img.z.tip")}" hidden>${T("img.z")} <select data-f="z"></select></label><label title="${T(mrm ? "img.norm.tr" : "img.norm.tip")}"><input type="checkbox" data-f="norm">${T("img.norm")}</label>
    <button type="button" class="bt" data-f="table">${T("ims.table")}</button><button type="button" class="bt" data-f="png">PNG</button><button type="button" class="x" data-f="no" aria-label="${T("panel.close")}" title="${T("panel.close")}">&times;</button></div>
    <canvas tabindex="0" role="img"></canvas><div class="sm muted im-st" role="status" aria-live="polite"></div>`;
  p.el.append(pop);
  const hd = p.el.querySelector(".hd").getBoundingClientRect(), box = p.el.getBoundingClientRect(), top = Math.round(hd.bottom - box.top) + 4;
  pop.style.top = top + "px"; pop.style.height = `calc(100% - ${top + 8}px)`;
  const cv = /** @type {HTMLCanvasElement} */ (pop.querySelector("canvas"));
  const s = /** @type {Bag} */ (p._ionImg = { pop, cv, key: "", map: null, pic: null, ref: 0, sid: null, seq: 0, stop: FRAME.ro(cv, () => paint(p)) });
  const field = (/** @type {string} */ n) => /** @type {HTMLInputElement} */ (pop.querySelector(`[data-f="${n}"]`));
  pop.addEventListener("change", () => sync(p));
  pop.addEventListener("keydown", e => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(p, true); } });
  cv.addEventListener("click", e => { const c = cellAt(p, e.offsetX, e.offsetY); if (c >= 0) go(p, c); });
  cv.addEventListener("pointermove", e => { const c = cellAt(p, e.offsetX, e.offsetY); cv.title = c < 0 ? "" : words(s.map, c); });
  cv.addEventListener("keydown", e => {
    const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key]; if (!d || !s.map) return;
    e.preventDefault(); e.stopPropagation(); const c = step(p, d); if (c >= 0) go(p, c);
  });
  field("no").onclick = () => close(p, true); field("table").onclick = () => { const o = tableOf(p); if (o) TDATI.table(o); };
  field("png").onclick = () => cv.toBlob(async b => { if (b && s.map) saveBlob(await described(b, s.map), `${f.label || "image"}${s.map?.mz != null ? "_mz" + s.map.mz : s.map?.transition?.q1 ? `_${s.map.transition.q1}-${s.map.transition.q3}` : "_TIC"}.png`); });
  TDATI.attach(cv, () => tableOf(p));
  AZIONI.expanded(p, "ionimg", true); window.CLOSABLE?.add(pop, () => close(p, true), AZIONI.btn(p, "ionimg"));
  if (!auto) field(mrm ? "tr" : "mz").focus(); sync(p);
}

/** An MRM run: transitions and no spectra. @param {Bag} f */
const onlyTraces = f => ESP.voce(f.kind)?.spettri === false;
const trName = (/** @type {Bag} */ t) => `${SIMUI.label(trKey(t))} ${t.name || ""}`.trim();
/** The list of the transitions of `f`; at first the one the panel shows, when it shows one. @param {Bag} p @param {Bag} f */
async function transitions(p, f) {
  const s = p._ionImg, el = s.pop.querySelector('[data-f="tr"]'), id = FILEMEM.id(f); if (s.trOf === id) return;
  const l = await getMrm(f.k).catch(() => /** @type {Bag[]} */ ([])); if (p._ionImg !== s) return;
  const was = el.selectedIndex > 0 ? el.selectedOptions[0].textContent : null, one = ESP.mrm(p) && p._a?.sr?.length === 1 ? p._a.sr[0].ion : null;
  s.trOf = id; el.innerHTML = h`<option value="all">${T("img.tr.all")}</option>${raw(l.map((/** @type {Bag} */ t) => h`<option value="${t.id}">${trName(t)}</option>`).join(""))}`;
  const i = l.findIndex((/** @type {Bag} */ t) => was ? trName(t) === was : trKey(t) === one); el.selectedIndex = i + 1;
}

/** The box follows the panel (its file, its level) and its own fields. @param {Bag} p */
export async function sync(p) {
  const s = p._ionImg; if (!s) return;
  const f = fileOf(p); if (!f) { close(p); return; }
  if (onlyTraces(f) !== !s.pop.querySelector('[data-f="tr"]').closest("label").hidden) { close(p); open(p, true); return; }      // the other kind of run has other fields
  const val = (/** @type {string} */ n) => { const x = CAMPI.num(s.pop.querySelector(`[data-f="${n}"]`).value); return x != null && isFinite(x) && x > 0 ? x : null; };
  const mrm = onlyTraces(f); if (mrm) { await transitions(p, f); if (p._ionImg !== s) return; }
  const mz = mrm ? null : val("mz"), tol = val("ppm"), q = new URLSearchParams(mrm ? { k: String(f.k), tr: s.pop.querySelector('[data-f="tr"]').value } : { k: String(f.k), level: String(p.flv ?? f.lv ?? 1) });
  if (mz != null) { q.set("mz", String(mz)); if (tol != null) q.set(s.pop.querySelector('[data-f="unit"]').value, String(tol)); }
  if (p.prec != null && p.prec !== "" && f.kind === ESP.ms2) q.set("precursor", String(p.prec));
  if (s.pop.querySelector('[data-f="norm"]').checked) q.set("norm", "tic");
  const cut = s.pop.querySelector('[data-f="z"]'); if (!mrm && cut.dataset.k === String(FILEMEM.id(f)) && cut.value) q.set("z", cut.value);
  const key = FILEMEM.id(f) + "|" + q; if (s.key === key) { paint(p); return; }
  s.key = key; const n = ++s.seq; say(p, T("img.wait"));
  try {
    const j = await memo("ionimage|" + key, () => J("api/ionimage?" + q).then((/** @type {Bag} */ r) => ({ ...r, data: b64F32(r.data, r.x.n * r.y.n), raw: r.raw && b64F32(r.raw, r.x.n * r.y.n), scan: b64F32(r.scan, r.x.n * r.y.n), rt: r.rt && b64F32(r.rt, r.x.n * r.y.n) })));
    if (p._ionImg !== s || n !== s.seq) return;
    s.map = { ...j, k: f.k, name: f.label }; s.ref = MAPREND.ref(j.data.filter((/** @type {number} */ v) => v > 0)); s.pic = null;
    sections(cut, s.map, String(FILEMEM.id(f))); paint(p); say(p, summary(s.map));
  } catch (e) { if (p._ionImg === s && n === s.seq) { s.map = s.pic = null; paint(p); say(p, I18N.why(e)); } }
}

/** The list of the sections of an image of several; hidden for a flat one. @param {HTMLSelectElement} el @param {Bag} j @param {string} id */
function sections(el, j, id) {
  const l = j.sections || []; /** @type {HTMLElement} */ (el.closest("label")).hidden = !l.length; if (el.dataset.k === id && el.options.length === l.length) return;
  el.dataset.k = id; el.innerHTML = l.map((/** @type {number} */ z) => h`<option value="${String(z)}">${String(z)}</option>`).join(""); el.value = String(j.z);
}
/** The PNG with what it shows and how it was made: the answer of the engine without its arrays. @param {Blob} b @param {Bag} j */
async function described(b, j) {
  const { data, raw: own, scan, rt, k, name, ...what } = j;
  try { const M = await import("./png-meta.js"); return await M.pngWithMeta(b, [["Title", T("img.title")], ["Description", JSON.stringify(what)], ...M.softwareFields()]); } catch { return b; }
}

const say = (/** @type {Bag} */ p, /** @type {string} */ t) => { if (p._ionImg) p._ionImg.pop.querySelector(".im-st").textContent = t; };
const what = (/** @type {Bag} */ j) => j.transition ? j.transition === "all" ? T("img.tr.all") : trName(j.transition) : j.mz == null ? T("img.tic") : `m/z ${j.mz} ± ${+j.tol.toPrecision(3)}`;
const summary = (/** @type {Bag} */ j) => T("img.sum", { what: what(j), n: j.pixels, w: j.x.n, h: j.y.n }) + (j.pixel ? T("img.size", { x: I18N.num(j.pixel.x), y: I18N.num(j.pixel.y) }) : "") + (j.merged ? " " + T("img.merged") : "") + (j.max > 0 ? "" : " " + T("img.noIon"));
const value = (/** @type {Bag} */ j, /** @type {number} */ v) => j.norm === "tic" ? I18N.sci(v, 2) : fmt(v);
/** The place of cell `c` on one axis, with the decimals of its unit. @param {Bag} j @param {number} c */
const place = (j, c) => { const d = j.unit === "mm" ? 3 : 0, i = c % j.x.n, r = (c - i) / j.x.n; return [(j.x.from + i * j.x.step).toFixed(d), (j.y.from + r * j.y.step).toFixed(d)]; };
const words = (/** @type {Bag} */ j, /** @type {number} */ c) => { const [x, y] = place(j, c); return T("img.pixel", { x, y, unit: j.unit, i: value(j, j.data[c]) }); };

/** Shows the spectrum of the pixel `c`. @param {Bag} p @param {number} c */
async function go(p, c) {
  const s = p._ionImg, j = s.map, sid = j.scan[c]; if (!(sid >= 0)) return;
  s.sid = sid; paint(p); say(p, words(j, c));
  if (j.rt) { p.cur = j.rt[c]; cursorLine(p); return; }      // a point of the traces: no spectrum, only its time
  if (E.files[j.k]?.no_times) { await loadScript("m:banco-scans.js"); /** @type {any} */ (window).BENCH_SCANS.open(p, sid, j.k); return; }
  const r = await J(`api/scaninfo?k=${j.k}&sid=${sid}`).catch(() => null); if (r?.rt == null || p._ionImg !== s || s.sid !== sid) return;
  p.cur = r.rt; cursorLine(p); pushLinked(p, r.rt - NEAR, r.rt + NEAR, j.k, true, {}); uiSave();
}

/** The cell of the scan on screen; -1 when it is not in the image. @param {Bag} p */
function current(p) {
  const s = p._ionImg, sid = (E.files[s.map.k]?.no_times ? /** @type {any} */ (window).BENCH_SCANS?.shown(p) : null) ?? s.sid;
  return sid == null ? -1 : s.map.scan.indexOf(sid);
}
/** The next pixel that was acquired in the direction `d`; without one on screen, the first of the image. @param {Bag} p @param {number[]} d */
function step(p, d) {
  const j = p._ionImg.map, c = current(p); if (c < 0) return j.scan.findIndex((/** @type {number} */ v) => v >= 0);
  for (let x = c % j.x.n + d[0], y = Math.floor(c / j.x.n) + d[1]; x >= 0 && y >= 0 && x < j.x.n && y < j.y.n; x += d[0], y += d[1]) if (j.scan[y * j.x.n + x] >= 0) return y * j.x.n + x;
  return -1;
}

/** Where the image is on the canvas, in CSS pixels: both axes on one scale, so that the sample keeps its shape. @param {HTMLCanvasElement} cv @param {Bag} j */
function box(cv, j) {
  const z = typeof fz === "function" ? fz() : 1, W = cv.clientWidth, H = cv.clientHeight, l = Math.round(44 * z), b = Math.round(32 * z), bar = Math.round(84 * z);
  const w0 = Math.max(10, W - l - bar), h0 = Math.max(10, H - b - 8), long = (/** @type {"x"|"y"} */ a) => j[a].n * (j.pixel ? j[a].step * j.pixel[a] : j.unit === "mm" ? j[a].step : 1), sx = long("x"), sy = long("y");
  const k = Math.min(w0 / sx, h0 / sy), w = Math.max(1, sx * k), hh = Math.max(1, sy * k);
  return { W, H, z, x: Math.round(l + (w0 - w) / 2), y: Math.round(8 + (h0 - hh) / 2), w, h: hh };
}
/** The rectangle of the cell `c` on the canvas. @param {Bag} p @param {number} c */
export function cellBox(p, c) {
  const j = p._ionImg.map, B = box(p._ionImg.cv, j), w = B.w / j.x.n, hh = B.h / j.y.n;
  return { x: B.x + (c % j.x.n) * w, y: B.y + Math.floor(c / j.x.n) * hh, w, h: hh };
}
/** @param {Bag} p @param {number} x @param {number} y */
function cellAt(p, x, y) {
  const s = p._ionImg, j = s?.map; if (!j) return -1;
  const B = box(s.cv, j), i = Math.floor((x - B.x) / B.w * j.x.n), r = Math.floor((y - B.y) / B.h * j.y.n);
  return i >= 0 && r >= 0 && i < j.x.n && r < j.y.n && j.scan[r * j.x.n + i] >= 0 ? r * j.x.n + i : -1;
}

/** @param {Bag} p */
function paint(p) {
  const s = p._ionImg; if (!s) return;
  const cv = s.cv, d = devicePixelRatio || 1, j = s.map;
  cv.width = Math.round(cv.clientWidth * d); cv.height = Math.round(cv.clientHeight * d);
  const g = /** @type {CanvasRenderingContext2D} */ (cv.getContext("2d")); g.setTransform(d, 0, 0, d, 0, 0); g.clearRect(0, 0, cv.clientWidth, cv.clientHeight);
  if (!j || !cv.clientWidth) return;
  // the first colour is no colour: a pixel that was not acquired is not a pixel without signal
  const B = box(cv, j), pal = mapPal(), tab = Uint8ClampedArray.from(lutSeq(pal)); tab[3] = 0;
  if (s.pic?.pal !== pal) {
    const { n: nx } = j.x, { n: ny } = j.y, q = new Uint8Array(nx * ny);       // the painter wants the horizontal axis first and the last row at the top
    for (let r = 0; r < ny; r++) for (let i = 0; i < nx; i++) { const v = j.data[r * nx + i]; q[i * ny + ny - 1 - r] = Number.isNaN(v) ? 0 : 1 + Math.round(254 * Math.min(1, Math.max(0, v) / s.ref)); }
    s.pic = { pal, q, off: MAPREND.image(q, nx, ny, tab) };
  }
  g.imageSmoothingEnabled = false;
  MAPREND.draw(g, s.pic, tab, false, [0, 0, j.x.n, j.y.n], [B.x, B.y, B.w, B.h]);
  const muted = COLOR("--muted"); g.font = `${Math.round(11 * B.z)}px ${getComputedStyle(cv).fontFamily}`; g.fillStyle = muted; g.strokeStyle = COLOR("--line"); g.lineWidth = 1;
  g.strokeRect(B.x - .5, B.y - .5, B.w + 1, B.h + 1);
  const mm = j.unit === "mm", first = (/** @type {Bag} */ a) => a.from.toFixed(mm ? 2 : 0), last = (/** @type {Bag} */ a) => (a.from + (a.n - 1) * a.step).toFixed(mm ? 2 : 0);
  g.textBaseline = "top"; g.textAlign = "left"; g.fillText(first(j.x), B.x, B.y + B.h + 4);
  if (B.w > 60 * B.z) { g.textAlign = "right"; g.fillText(last(j.x), B.x + B.w, B.y + B.h + 4); g.textAlign = "center"; g.fillText("x" + (mm ? " (mm)" : ""), B.x + B.w / 2, B.y + B.h + 4); }
  g.textAlign = "right"; g.fillText(first(j.y), B.x - 5, B.y);
  if (B.h > 44 * B.z) { g.textBaseline = "bottom"; g.fillText(last(j.y), B.x - 5, B.y + B.h); g.textBaseline = "middle"; g.fillText("y" + (mm ? " (mm)" : ""), B.x - 5, B.y + B.h / 2); }
  scale(g, j, B, tab, s.ref, muted);
  const c = current(p);
  if (c >= 0) {
    const b = cellBox(p, c), w = Math.max(b.w, 7), hh = Math.max(b.h, 7), x = b.x + (b.w - w) / 2, y = b.y + (b.h - hh) / 2;
    g.lineWidth = 3; g.strokeStyle = "#000"; g.strokeRect(x, y, w, hh); g.lineWidth = 1.5; g.strokeStyle = "#fff"; g.strokeRect(x, y, w, hh);
  }
  TDATI.describe(cv, T("img.desc", { what: what(j), file: j.name, w: j.x.n, h: j.y.n, max: value(j, j.max) }) + (c >= 0 ? " " + words(j, c) : ""));
}

/** The colour scale beside the image; its top is under the strongest pixel when a few of them outshine the rest (`MAPREND.ref`), and says so. */
function scale(/** @type {CanvasRenderingContext2D} */ g, /** @type {Bag} */ j, /** @type {ReturnType<typeof box>} */ B, /** @type {Uint8ClampedArray} */ tab, /** @type {number} */ ref, /** @type {string} */ muted) {
  const x = B.x + B.w + 12, w = Math.round(10 * B.z), hh = Math.min(B.h, Math.round(180 * B.z)), n = Math.max(2, Math.round(hh));
  if (!(j.max > 0)) return;
  for (let i = 0; i < n; i++) { const c = 4 * (1 + Math.round(254 * (1 - i / (n - 1)))); g.fillStyle = `rgb(${tab[c]},${tab[c + 1]},${tab[c + 2]})`; g.fillRect(x, B.y + i * hh / n, w, hh / n + 1); }
  g.fillStyle = muted; g.textAlign = "left"; g.textBaseline = "top"; g.fillText((ref < j.max ? "≥ " : "") + value(j, Math.min(ref, j.max)), x + w + 5, B.y);
  g.textBaseline = "bottom"; g.fillText("0", x + w + 5, B.y + hh);
}

/** The pixels as a table. @param {Bag} p */
function tableOf(p) {
  const j = p._ionImg?.map; if (!j) return null;
  const rows = []; for (let c = 0; c < j.data.length; c++) if (j.scan[c] >= 0) rows.push([...place(j, c), TDATI.num(j.data[c], j.norm === "tic" ? 6 : 1), String(j.scan[c] + 1), ...(j.raw ? [TDATI.num(j.raw[c], 1)] : [])]);
  const u = j.unit === "mm" ? " (mm)" : "";
  return { title: `${T("img.title")}: ${what(j)}`, head: ["x" + u, "y" + u, T("tdati.col.int"), "N", ...(j.raw ? [T("img.raw")] : [])], rows, note: `${j.name}. ${summary(j)}` };
}
