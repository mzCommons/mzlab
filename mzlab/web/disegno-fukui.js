// @ts-check
// Reactivity tab of Draw (docs/agenti/reactivity.md): the Fukui indices of the drawn molecule, computed on this computer when the tab is open. reactivity.js asks the
// engine (`fukui-view/1`), disegno-fukui-map.js draws the picture. A new molecule, a change of solvent or leaving the tab stops the run in progress; to switch index
// nothing is computed again. Only the first 3D request needs a volume. The user's own 3D file can take the place of the shape that mzLab builds.
import { ask } from "./disegno-verifica.js";
import { fukuiView, cancelFukui, closeFukui } from "./reactivity.js";
import { INDICES, pictureSvg, scaleOf, scaleCss, highest, covered, signed, nameValue } from "./disegno-fukui-map.js";
import { shownPiece } from "./disegno-riepilogo.js";
import { copyNow } from "./compat.js";

/** @typedef {import("./disegno-fukui-map.js").View} View */
/** @typedef {import("./disegno-fukui-map.js").Index} Index */
/** @typedef {import("./disegno-fukui-map.js").Mode} Mode */

const t = (/** @type {string} */ k, /** @type {Record<string, string | number>} */ p = {}) => I18N.t(k, p);
const esc = (/** @type {string} */ s) => s.replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c] || c);
const TIP = { f_minus: "draw.fukui.minusTip", f_plus: "draw.fukui.plusTip", f_zero: "draw.fukui.zeroTip" };
const SITES = { f_minus: "draw.fukui.sitesMinus", f_plus: "draw.fukui.sitesPlus", f_zero: "draw.fukui.sitesZero" };
const SIGN = { f_minus: "f\u207B", f_plus: "f\u207A", f_zero: "f\u2070" };
/** Above this many heavy atoms a run takes tens of seconds: it waits for a click. */
const LARGE = 45;

const S = { index: /** @type {Index} */ ("f_minus"), mode: /** @type {Mode} */ ("atoms"), flat: /** @type {View | null} */ (null), water: false, open: false,
  own: /** @type {{ name: string, text: string } | null} */ (null), answer: /** @type {View | null} */ (null), key: "" };
let box = /** @type {HTMLElement | null} */ (null), timer = 0;

/** The export: how it was computed, then one line per atom, hydrogens included; plain numbers, the sign kept. @param {View} v */
export function fukuiCsv(v) {
  const shape = v.geometry === "file" ? "3D file of the user" : `3D shape made by mzLab (lowest GFN2-xTB energy of ${v.conformers} conformers)`;
  const head = `# mzLab ${v.schema}; ${v.method}; ${v.engine}; ${v.solvent === "water" ? "implicit water" : "gas phase"}; ${shape}; vertical N, N+1, N-1${unbound(v) ? "; the ion with one more electron is not stable" : ""}`;
  return [head, "atom,element,f_minus,f_plus,f_zero,charge,x_angstrom,y_angstrom,z_angstrom",
    ...v.atoms.map(a => [a.i + 1, a.el, a.f_minus, a.f_plus, a.f_zero, a.q, a.x, a.y, a.z].join(","))].join("\n") + "\n";
}

const heavyAtoms = (/** @type {string} */ molfile) => { const n = parseInt((molfile.split("\n")[3] || "").slice(0, 3), 10); return n || Number(/V30 COUNTS (\d+)/.exec(molfile)?.[1]) || 0; };
const phase = (/** @type {View} */ v) => t(v.solvent === "water" ? "draw.fukui.inWater" : "draw.fukui.inGas", { method: v.method });
const shapeText = (/** @type {View} */ v) => (v.geometry === "file" ? t("draw.fukui.shapeFile", { name: S.own?.name || "" }) : t("draw.fukui.shapeMade", { n: v.conformers }));
/** the three energies are of N, N-1 and N+1 electrons */
const unbound = (/** @type {View} */ v) => v.energy_eh[2] > v.energy_eh[0];
const $ = (/** @type {string} */ s) => /** @type {HTMLElement} */ (/** @type {HTMLElement} */ (box).querySelector(s));

function segment(/** @type {string} */ name, /** @type {string} */ label, /** @type {[string, string, string][]} */ items, /** @type {string} */ on) {
  return `<fieldset class="fk-seg"><legend class="sr-only">${esc(label)}</legend>${items.map(([v, text, title]) =>
    `<label${title ? ` title="${esc(title)}"` : ""}><input type="radio" name="${name}" value="${v}"${v === on ? " checked" : ""}><span>${text}</span></label>`).join("")}</fieldset>`;
}

/** @type {typeof import("./disegno-fukui-3d.js") | undefined} */
let renderer;
/** @type {View | null} */
let spatial = null;
let in3d = false;
/** @type {symbol | null} */
let loading3d = null;

function setModeRadio() {
  const mode = in3d || loading3d ? "volume" : S.mode;
  /** @type {HTMLInputElement} */ ($(`input[name=fk-mode][value=${mode}]`)).checked = true;
}

/** what a screen reader says of the picture @param {View} v */
const spoken = v => t("draw.fukui.picture", { index: SIGN[S.index], atoms: highest(v, S.index).map(a => nameValue(a, S.index, 3)).join(", ") });

function redraw() {
  if (!renderer || !spatial || !in3d) return;
  const svg = renderer.volumeSvg(spatial, S.index, spoken(spatial));
  if (svg) $("#fk-pic").innerHTML = svg;
  else { in3d = false; setModeRadio(); say(t("draw.fukui.noVolume")); paint(); }
}

async function enterVolume() {
  if (spatial) { in3d = true; say(""); paint(); return; }
  const answer = S.answer, piece = shownPiece();
  const source = S.own ? { molfile: S.own.text } : piece ? { drawn: piece.molfile } : null;
  if (!answer || !source || JSON.stringify([source, S.water]) !== S.key) { setModeRadio(); return; }
  const request = Symbol();
  loading3d = request;
  say(t("draw.fukui.running")); $("#fk-cancel").hidden = false;
  try {
    const [module, result] = await Promise.all([import("./disegno-fukui-3d.js"), fukuiView(source, { water: S.water, volume: true })]);
    if ("stale" in result || answer !== S.answer || loading3d !== request || !S.open) return;
    if (result.ok === false) { say(t(result.key, result.params), true); return; }
    const next = /** @type {View} */ (JSON.parse(result.text));
    // Never combine a new field with a previous conformer or silently reorder the CSV.
    if (next.atoms.length !== answer.atoms.length || !next.atoms.every((a,i) => {
      const b = answer.atoms[i];
      return a.i === b.i && a.el === b.el && Math.hypot(a.x-b.x,a.y-b.y,a.z-b.z) < 1e-5;
    })) { say(t("draw.fukui.noVolume")); return; }
    if (!renderer) {
      renderer = module;
      const keys = renderer.controls($("#fk-pic"), redraw);
      $("#fk-reset").onclick = keys.reset;
      $("#fk-zoom-in").onclick = keys.zoomIn || null;
      $("#fk-zoom-out").onclick = keys.zoomOut || null;
    }
    renderer.resetCamera();
    spatial = next; in3d = true; say(""); paint();
  } catch { if (answer === S.answer && loading3d === request) say(t("draw.fukui.noVolume")); }
  finally {
    if (answer === S.answer && loading3d === request) {
      loading3d = null; $("#fk-cancel").hidden = true; setModeRadio();
    }
  }
}

function build(/** @type {HTMLElement} */ host) {
  box = host;
  const html = segment("fk-index", t("draw.fukui.index"), INDICES.map(k => [k, SIGN[k], t(TIP[k])]), S.index)
    + `<div id="fk-name" class="fk-name"></div><div id="fk-state" class="sm" role="status" aria-live="polite"></div>`
    + `<div class="fk-row"><button type="button" id="fk-run" hidden>${esc(t("draw.fukui.run"))}</button><button type="button" id="fk-cancel" hidden>${esc(t("draw.fukui.cancel"))}</button></div>`
    + `<div id="fk-out" hidden><div id="fk-pic"></div><div class="fk-scale" aria-hidden="true"><i id="fk-ramp"></i><span id="fk-low"></span><span id="fk-zero">0</span><span id="fk-top"></span></div>`
    + segment("fk-mode", t("draw.fukui.view"), [["atoms", esc(t("draw.fukui.atoms")), t("draw.fukui.atomsTip")], ["volume", esc(t("draw.fukui.volume")), t("draw.fukui.volumeTip")], ["density", esc(t("draw.fukui.density")), t("draw.fukui.densityTip")]], S.mode)
    + `<div id="fk-camera" class="fk-row" hidden><button type="button" id="fk-zoom-out" aria-label="${esc(t("draw.fukui.zoomOut"))}">−</button><button type="button" id="fk-zoom-in" aria-label="${esc(t("draw.fukui.zoomIn"))}">+</button><button type="button" id="fk-reset">${esc(t("draw.fukui.reset"))}</button></div>`
    + `<table class="fk-high"><caption>${esc(t("draw.fukui.highest"))}</caption><tbody id="fk-high"></tbody></table>`
    + `<div class="fk-row"><button type="button" id="fk-copy">${esc(t("draw.fukui.copy"))}</button><button type="button" data-fk="png">PNG</button><button type="button" data-fk="svg">SVG</button><button type="button" data-fk="csv">CSV</button></div></div>`
    + `<p class="fk-note"><span id="fk-meta"></span> <span class="fk-act"><button type="button" class="lnk" id="fk-water"></button> · <button type="button" class="lnk" id="fk-own"></button></span><input type="file" id="fk-file" hidden accept=".sdf,.mol,.sd,chemical/x-mdl-sdfile,chemical/x-mdl-molfile" aria-label="${esc(t("draw.fukui.useFile"))}"></p>`;
  host.innerHTML = html;
  host.addEventListener("change", e => {
    const i = /** @type {HTMLInputElement} */ (e.target);
    if (i.name === "fk-index") { S.index = /** @type {Index} */ (i.value); paint(); }
    if (i.name === "fk-mode") {
      if (i.value === "volume") { enterVolume(); return; }
      if (loading3d) stop();
      in3d = false; say(""); S.mode = /** @type {Mode} */ (i.value); setModeRadio(); paint();
    }
  });
  $("#fk-run").onclick = () => run(true);
  $("#fk-cancel").onclick = () => { stop(); say(t("draw.fukui.cancelled")); $("#fk-run").hidden = !!S.answer; };
  $("#fk-water").onclick = () => { S.water = !S.water; run(true); };
  const file = /** @type {HTMLInputElement} */ ($("#fk-file"));
  $("#fk-own").onclick = () => { if (S.own) { S.own = null; run(); } else file.click(); };
  file.onchange = async () => {
    const f = file.files && file.files[0];
    if (!f) return;
    S.own = { name: f.name, text: await f.text() }; file.value = "";
    run(true);
  };
  host.querySelectorAll("[data-fk]").forEach(b => b.addEventListener("click", () => save(/** @type {string} */ (b.getAttribute("data-fk")))));
  $("#fk-copy").onclick = () => { copyNow(window, { "image/png": picture("png") }).then(() => toast(t("draw.fukui.copied"))).catch(() => toast(t("draw.fukui.notCopied"))); };
  document.addEventListener("mzlab-piece", () => { S.own = null; if (S.open) later(); });
}

const say = (/** @type {string} */ text, bad = false) => { const s = $("#fk-state"); s.textContent = text; s.classList.toggle("bad", bad); };
function stop() { if (loading3d) { loading3d = null; setModeRadio(); say(""); } clearTimeout(timer); cancelFukui(); $("#fk-cancel").hidden = true; }
/** a drawing in progress changes at every stroke: the run starts when it rests */
function later() { stop(); clearTimeout(timer); timer = window.setTimeout(() => run(), 500); }

/** draw/1 preserves record order. Build the record directly from the result,
 * including explicit H, never from an independently parsed input. @param {View} v */
export async function layoutAtoms(v) {
  const { atoms, bonds } = v;
  if (!atoms.length || atoms.length > 999 || bonds.length > 999 ||
      atoms.some((a, i) => a.i !== i || !/^[A-Z][a-z]?$/.test(a.el))) return null;
  const field = (/** @type {number} */ n) => String(n).padStart(3);
  const record = ["Fukui", "  mzLab", "", field(atoms.length) + field(bonds.length) + "  0  0  0  0  0  0  0  0999 V2000",
    ...atoms.map(a => "    0.0000    0.0000    0.0000 " + a.el.padEnd(3) + " 0  0  0  0  0  0  0  0  0  0  0  0"),
    ...bonds.map(([a, b, o]) => field(a + 1) + field(b + 1) + field(o) + "  0"), "M  END", ""].join("\n");
  try {
    const scene = JSON.parse(await ask(JSON.stringify({ spec: "molfile:" + record, format: "scene", layout: "new" }), "draw"));
    if (scene.schema !== "draw/1" || scene.atoms.length !== atoms.length || scene.bonds.length !== bonds.length) return null;
    const edge = (/** @type {number} */ a, /** @type {number} */ b, /** @type {number} */ o) => [Math.min(a, b), Math.max(a, b), o].join(":");
    const expected = new Set(bonds.map(([a, b, o]) => edge(a, b, o)));
    // draw/1 may write aromatic edges as alternating single and double bonds.
    for (const { a, b, o } of scene.bonds) {
      if (expected.delete(edge(a, b, o))) continue;
      if ((o !== 1 && o !== 2) || !expected.delete(edge(a, b, 4))) return null;
    }
    const points = new Set();
    for (const [i, { i: id, el, x_a, y_a }] of scene.atoms.entries()) {
      if (id !== i || el !== atoms[i].el || !Number.isFinite(x_a) || !Number.isFinite(y_a)) return null;
      points.add([x_a, y_a].join(":"));
    }
    if (points.size !== atoms.length) return null;
    if (expected.size) return null;
    // the alternating bonds of the scene read as an ordinary drawing
    return { ...v, bonds: scene.bonds.map((/** @type {{ a: number, b: number, o: number }} */ e) => /** @type {[number, number, number]} */ ([e.a, e.b, e.o])), atoms: atoms.map(a => ({ ...a, x: scene.atoms[a.i].x_a, y: scene.atoms[a.i].y_a })) };
  } catch { return null; }
}

const displayed = () => S.mode === "atoms" && S.flat ? S.flat : S.answer;

function paint() {
  const v = displayed();
  $("#fk-name").textContent = t(SITES[S.index]);
  $("#fk-out").hidden = !v;
  $("#fk-water").textContent = t(S.water ? "draw.fukui.useGas" : "draw.fukui.useWater");
  $("#fk-own").textContent = t(S.own ? "draw.fukui.useDrawing" : "draw.fukui.useFile");
  $("#fk-meta").textContent = v ? [phase(v), shapeText(v), v.open_stereo ? t("draw.fukui.openStereo", { n: v.open_stereo }) : "", in3d ? t("draw.fukui.noCH") : v !== S.flat && covered(v) ? t("draw.fukui.covered") : "", S.index !== "f_minus" && unbound(v) ? t("draw.fukui.unbound") : ""].filter(Boolean).join(" ") : "";
  if (!v) return;
  const pic = $("#fk-pic");
  $("#fk-camera").hidden = !in3d;
  if (in3d) {
    pic.tabIndex = 0;
    pic.setAttribute("aria-label", t("draw.fukui.rotate"));
    pic.setAttribute("role", "group");
  } else {
    pic.removeAttribute("tabindex"); pic.removeAttribute("aria-label"); pic.removeAttribute("role");
  }
  const top = highest(v, S.index);
  $("#fk-high").innerHTML = top.map(a => h`<tr><th scope="row">${a.el}${a.i + 1}</th><td>${signed(a[S.index], 3)}</td></tr>`).join("");
  const mode = in3d ? "atoms" : S.mode, scale = scaleOf(v, mode, S.index), css = scaleCss(scale);
  $("#fk-ramp").style.background = css.css;
  $("#fk-low").textContent = signed(-scale.low, 2);
  $("#fk-zero").style.left = css.zero + "%";
  $("#fk-top").textContent = signed(scale.top, 2) + (mode === "density" ? " e/\u00C5\u00B2" : "");
  if (in3d) redraw();
  else pic.innerHTML = pictureSvg(v, S.index, S.mode, { label: spoken(v) });
}

/** Shows the molecule of the summary (or the user's file). @param {boolean} [asked] the user asked for this run, so a large molecule starts too */
async function run(asked = false) {
  const piece = shownPiece(), source = S.own ? { molfile: S.own.text } : piece ? { drawn: piece.molfile } : null;
  const key = JSON.stringify([source, S.water]);
  if (S.answer && key === S.key) { paint(); return; }
  stop(); spatial = null; in3d = false; setModeRadio(); S.flat = null; S.answer = null; S.key = key; paint();
  $("#fk-run").hidden = true;
  if (!source) { say(t("draw.fukui.none")); return; }
  if (!asked && heavyAtoms(source.molfile || source.drawn || "") > LARGE) { say(t("draw.fukui.large")); $("#fk-run").hidden = false; return; }
  say(t("draw.fukui.running")); $("#fk-cancel").hidden = false;
  const o = await fukuiView(source, { water: S.water });
  if ("stale" in o || S.key !== key) return;
  $("#fk-cancel").hidden = true;
  if (o.ok !== true) { say(t(o.key, o.params), true); return; }
  const original = /** @type {View} */ (JSON.parse(o.text));
  const flat = await layoutAtoms(original);
  if (S.key !== key || !S.open) return;
  S.flat = flat;
  S.answer = original;
  say(""); paint();
}

/** The picture with its title, scale and method, to leave the page. @param {"png" | "svg"} kind @returns {Promise<Blob>} */
async function picture(kind) {
  const v = /** @type {View} */ (displayed()), name = `${SIGN[S.index]}: ${t(SITES[S.index])}${!in3d && S.mode === "density" ? `, ${t("draw.fukui.density")}` : ""}`;
  const note = `${phase(v)} ${shapeText(v)}${in3d ? "\n" + t("draw.fukui.noCH") : ""}`;
  const image = in3d && renderer && spatial ? renderer.volumeSvg(spatial, S.index, name, note)
    : pictureSvg(v, S.index, S.mode, { w: 480, label: name, bar: name, note });
  const { softwareFields, svgMetadata, pngWithMeta } = await import("./png-meta.js"), fields = [["Title", name], ...softwareFields()];
  const svg = image.replace(/(<svg\b[^>]*>)/, `$1${svgMetadata(fields)}`);
  if (kind === "svg") return new Blob([svg], { type: "image/svg+xml" });
  const png = await (await import("./msngrafo-immagine.js")).pngDa(svg, 4);
  return pngWithMeta(png, fields).catch(() => png);
}

async function save(/** @type {string} */ kind) {
  if (!S.answer) return;
  const stem = "fukui-" + S.index.replace("_", "-"), mode = in3d ? "volume" : S.mode;
  try {
    if (kind === "csv") saveBlob(new Blob([fukuiCsv(S.answer)], { type: "text/csv" }), "fukui-indices.csv");
    else saveBlob(await picture(kind === "png" ? "png" : "svg"), `${stem}-${mode}.${kind}`);
  } catch (_) { toast(t("draw.fukui.notSaved")); }
}

/** The tab opens or closes: the run starts with the first, stops with the second. @param {HTMLElement} host @param {boolean} open */
export function showReactivity(host, open) {
  if (!box) { if (!open) return; build(host); }
  S.open = open;
  if (open) { run(); return; }
  stop(); closeFukui();                                 // an answer already here stays for the next visit
}
