// Snapshot the selected plot before opening the dialog. Never redraw the live panel.
// Supply only identifier-free pixels and scientific labels. Pass identifiers separately.
// Keep the captured units, zoom and values. Only the export can hide labels and axes.
import { captionLines, captureSpectrum, checkDesktopFormats, desktopFigure, desktopTiff, paintScene, svgScene, VECTOR } from "./figure-scene.js";
import { pngWithMeta, softwareFields } from "./png-meta.js";

/** @param {string} key
 * @param {Record<string, number>} [values] */
const t = (key, values) => I18N.t(`figure.${key}`, values);
const areaLimit = 16777216;
// Journals ask for 300 dpi at the printed size, which stays the size of the panel on screen (96 CSS px an inch).
const printDpi = 300;
class PdfTextError extends Error {}

/** @param {number} width
 * @param {number} height */
function surface(width, height) {
  if (!width || !height || width * height > areaLimit) throw new RangeError(t("limit"));
  const c = document.createElement("canvas");
  c.width = width;
  c.height = height;
  const g = c.getContext("2d");
  if (!g) throw new Error(t("error"));
  return g;
}

/** @typedef {{color:string, label:string, file?:string, sample?:string}} TraceKey */
/** @param {{cv:HTMLCanvasElement, anns?:unknown[], _a?:{lbls?:{ann?:unknown}[]}}} panel
 * @param {{details?:string, legend?:string, annotation?:string, file?:string, sample?:string, keys?:TraceKey[]}} [fields] */
export function snapshotPanel({ cv, anns, _a }, fields = {}) {
  // Captions cannot redact text already painted into the pixels, including a stale frame.
  if (anns?.length || _a?.lbls?.some(label => label.ann)) throw new Error(t("annotated"));
  const { details, legend, annotation, file, sample } = fields;
  const g = surface(cv.width, cv.height);
  g.drawImage(cv, 0, 0);
  const css = getComputedStyle(document.documentElement), color = (/** @type {string} */ name) => typeof ecss === "function" ? ecss(name) : css.getPropertyValue(name);          // ecss: the light palette while a panel is drawn for a file
  const captions = Object.freeze({ details, legend, annotation, file, sample });
  return Object.freeze({
    fields: captions, keys: fields.keys?.map(key => Object.freeze({...key})), ink: color("--ink"), paper: color("--panel"),
    ratio: Math.max(1, cv.width / (cv.clientWidth || cv.width)),
    width: cv.width, height: cv.height,
    paint(/** @type {CanvasRenderingContext2D} */ target, /** @type {number} */ y) { target.drawImage(g.canvas, 0, y); },
    release() { g.canvas.width = g.canvas.height = 1; }
  });
}

// One worker per open vector preview. Reuse its verified Rust module across edits.
// An in-flight job must be cancelled before the next request can own its reply.
function vectorRenderer(desktop = false) {
  /** @type {Worker | null} */ let worker = null;
  /** @type {(() => void) | null} */ let cancel = null;
  function dispose() {
    worker?.terminate(); worker = null;
    cancel?.(); cancel = null;
  }
  /** The SVG shown as preview and, for another format, its file.
   * @param {ReturnType<typeof svgScene>} scene @param {string} format @param {number} dpi @returns {Promise<{blob:Blob, file:Blob|null}>} */
  async function render(scene, format, dpi) {
    const input = JSON.stringify({dpi, scene});
    if (desktop) {
      const controller = new AbortController(), stop = () => controller.abort();
      cancel = stop;
      try {
        const blob = await desktopFigure(input, "svg", controller.signal);
        const file = format === "svg" ? null : await desktopFigure(input, format, controller.signal);
        return {blob, file};
      } finally {
        if (cancel === stop) cancel = null;
      }
    }
    return new Promise((resolve, reject) => {
      const w = worker ||= new Worker(new URL("./figure-scene.js", import.meta.url), {type:"module"});
      cancel = () => reject(new Error());
      w.onerror = w.onmessageerror = dispose;
      w.onmessage = ({ data }) => {
        if (w !== worker) return;
        if (!(data?.blob instanceof Blob) || data.blob.type !== VECTOR.svg.type) return dispose();
        if (format !== "svg" && (!(data.file instanceof Blob) || data.file.type !== VECTOR[format].type)) return dispose();
        cancel = null;
        resolve(data);
      };
      w.postMessage({format, input});
    });
  }
  // TIFF keeps its own worker. Ending it returns the WASM memory the 64 MiB raster needed.
  /** @param {ArrayBuffer} rgba @param {number} width @param {number} height @param {number} dpi @returns {Promise<Blob>} */
  async function tiff(rgba, width, height, dpi) {
    if (desktop) {
      const controller = new AbortController(), stop = () => controller.abort();
      cancel = stop;
      try {
        return await desktopTiff(new Uint8Array(rgba), width, height, dpi, controller.signal);
      } finally {
        if (cancel === stop) cancel = null;
      }
    }
    return new Promise((resolve, reject) => {
      const w = new Worker(new URL("./figure-scene.js", import.meta.url), {type:"module"});
      const end = (/** @type {Blob | null} */ blob) => {
        w.terminate();
        if (cancel === stop) cancel = null;
        blob ? resolve(blob) : reject(new Error());
      };
      const stop = () => end(null);
      cancel = stop;
      w.onerror = w.onmessageerror = stop;
      w.onmessage = ({ data }) => end(data?.tiff instanceof Blob && data.tiff.type === "image/tiff" ? data.tiff : null);
      w.postMessage({tiff: {rgba, width, height, dpi}}, [rgba]);
    });
  }
  return {render, tiff, dispose, interrupt() { if (cancel) dispose(); }};
}

/** @param {ReturnType<typeof snapshotPanel>} snap
 * @param {{scale?:number, transparent?:boolean} & Record<string, number|boolean>} [options]
 * @param {{source:NonNullable<ReturnType<typeof captureSpectrum>>, encoder:ReturnType<typeof vectorRenderer>, format:string}} [vector]
 * @param {{encoder:ReturnType<typeof vectorRenderer>, source:ReturnType<typeof captureSpectrum>}} [raster] also encode the same pixels as TIFF.
 *   At 300 dpi the plot is drawn again from its source. Without one the panel pixels are enlarged. */
export async function renderFigure(snap, { scale = 1, transparent = false, ...include } = {}, vector, raster) {
  const print = !!raster && scale === printDpi;
  if (print) scale = printDpi / (96 * snap.ratio);
  else if (![1, 2].includes(scale)) throw new RangeError(t("limit"));
  const keys = include.legend ? snap.keys : undefined;
  const pdf = vector?.format === "pdf", separator = pdf ? " | " : "  ·  ";
  const header = Object.entries(snap.fields).filter(([k, v]) =>
    include[k] && v && !(keys && ["legend", "file", "sample"].includes(k))).map(([k, v]) => pdf && k === "details" ? String(v).replaceAll(" · ", " | ").replaceAll("–", "-") : v).join(separator);
  const labels = keys?.map(key => [key.label, include.file && key.file, include.sample && key.sample]
    .filter(Boolean).join(" · ")) || [];
  const text = [header, ...labels].filter(Boolean).join("  ·  ");
  const font = Math.round(14 * snap.ratio);
  const pad = Math.round(12 * snap.ratio);
  const g = surface(1, 1);
  const face = "500 " + font + "px system-ui";
  g.font = face;
  const available = snap.width - 2 * pad;
  const lines = captionLines(g, header, available);
  const indent = 2 * font;
  const legend = labels.map(label => captionLines(g, label, available - indent));
  const step = Math.ceil(font * 1.5);
  const count = legend.reduce((n, entry) => n + entry.length, lines.length);
  const top = count ? count * step + pad * 2 : 0;
  const redraw = print && !vector ? raster.source : null;
  const width = Math.round(snap.width * scale), height = Math.round((snap.height + top + (redraw?.extra || 0)) * scale);
  if (width * height > areaLimit) throw new RangeError(t("limit"));
  const drawn = vector?.source || redraw;
  const keyLines = keys ? keys.flatMap((key, i) => legend[i].map(text => ({text, color:key.color}))) : [];
  const scene = drawn && svgScene(drawn, {scale, top, lines, pad, step, font, paper:snap.paper, transparent, keys:keyLines}, include);
  if (vector && scene) {
    if (pdf && scene.primitives.some(p => p.Label && /[^ -~]/.test(p.Label.text))) throw new PdfTextError();
    const dpi = pdf ? Math.round(96 * snap.ratio) : 96;
    const {blob, file} = await vector.encoder.render(scene, vector.format, dpi);
    return {blob, file, dpi, width:scene.width, height:scene.height, text};
  }
  const c = g.canvas;
  try {
    c.width = width;
    c.height = height;
    if (scene) paintScene(g, scene);
    else {
      if (!transparent) {
        g.fillStyle = snap.paper;
        g.fillRect(0, 0, width, height);
      }
      g.scale(scale, scale);
      g.font = face;
      g.fillStyle = snap.ink;
      g.textBaseline = "middle";
      lines.forEach((s, i) => g.fillText(s, pad, pad + step * (i + 0.5)));
      let y = pad + step * (lines.length + 0.5);
      keys?.forEach((key, i) => {
        g.fillStyle = key.color;
        g.fillRect(pad, y - font / 4, font * 1.5, font / 2);
        g.fillStyle = snap.ink;
        for (const line of legend[i]) {
          g.fillText(line, pad + indent, y);
          y += step;
        }
      });
      snap.paint(g, top);
    }
    // The TIFF takes the pixels the PNG is made from. The canvas hands back straight alpha.
    // The resolution tag keeps the size the panel has on screen: scale 2 doubles pixels, not inches.
    const dpi = Math.round(96 * snap.ratio * scale);
    const tiff = raster && await raster.encoder.tiff(g.getImageData(0, 0, width, height).data.buffer,
      width, height, dpi);
    const raw = await new Promise(resolve => c.toBlob(resolve, "image/png"));
    if (!raw) throw new Error(t("error"));
    const blob = await pngWithMeta(raw, [...softwareFields(), ["Description", text]]);
    return { blob, tiff, dpi, enlarged: print && !scene, width, height, text };
  } finally {
    c.width = c.height = 1;
  }
}

/** @param {HTMLElement} parent
 * @param {string} name
 * @param {string[][]} [items] */
function control(parent, name, items) {
  const label = document.createElement("label");
  const input = items ? document.createElement("select") : document.createElement("input");
  input.name = name;
  if (items && input instanceof HTMLSelectElement) {
    for (const [value, title] of items) input.add(new Option(title, value));
    label.append(t(name), input);
  } else if (input instanceof HTMLInputElement) {
    input.type = "checkbox";
    input.checked = ["details", "annotation"].includes(name);
    label.append(input, t(name));
  }
  parent.append(label);
  return input;
}

/** @param {HTMLElement} fields @param {ReturnType<typeof captureSpectrum>} source */
function plotOptions(fields, source) {
  const group = document.createElement("fieldset"), fixed = document.createElement("p");
  fixed.className = "figure-fixed";
  fixed.textContent = t("fixed");
  group.className = "figure-layers";
  group.setAttribute("aria-label", t("layers"));
  if (source) {
    const names = ["axes", "axisTitles"];
    if (source.peakCount) names.push("peakLabels");
    for (const name of names) {
      const input = control(group, name);
      if (input instanceof HTMLInputElement) input.checked = true;
    }
  }
  group.hidden = fixed.hidden = true;
  fields.prepend(group, fixed);
  return (/** @type {boolean} */ editable) => {
    group.disabled = group.hidden = !editable;
    fixed.hidden = editable;
  };
}

/** @param {ReturnType<typeof snapshotPanel>} snap */
function figureDialog(snap, allowSvg = false, vectorOnly = false) {
  const d = document.createElement("dialog");
  d.className = "figure-preview";
  d.setAttribute("aria-labelledby", "figure-title");
  d.innerHTML = `<form method="dialog">
    <header><h2 id="figure-title"></h2><output></output></header>
    <div class="figure-paper" tabindex="-1"><img hidden></div>
    <div class="figure-options"></div>
    <details class="figure-advanced"><summary><span></span><small></small></summary>
      <div class="figure-fields"></div>
    </details>
    <footer><button value="cancel"></button><button class="figure-copy" hidden disabled></button><button type="button" class="figure-save" disabled></button></footer>
    </form>`;
  const el = (/** @type {string} */ selector) => /** @type {HTMLElement} */ (d.querySelector(selector));
  el("h2").textContent = t("title");
  el("button").textContent = t("cancel");
  const save = /** @type {HTMLButtonElement} */ (el(".figure-save")), copy = /** @type {HTMLButtonElement} */ (el(".figure-copy")), img = /** @type {HTMLImageElement} */ (el("img")), paper = el(".figure-paper");
  save.textContent = t(vectorOnly ? "saveSvg" : "save");
  copy.textContent = t("copySvg");
  const options = el(".figure-options"), fields = el(".figure-fields");
  const flags = new URLSearchParams(location.search);
  const formats = vectorOnly ? [] : [["png", "PNG"]];
  if (allowSvg) formats.push(["svg", "SVG"], ["pptx", "PowerPoint"]);
  // Study only until Unicode and embedded font support are validated (#4900).
  if (allowSvg && flags.get("figurepdf") === "1") formats.push(["pdf", "PDF"]);
  // Study only until peak memory is measured on a physical tablet (#4901). The raster has no names beyond the caption.
  if (!vectorOnly && flags.get("figuretiff") === "1") formats.push(["tiff", "TIFF"]);
  const format = formats.length > 1 || allowSvg ? control(options, "format", formats) : null;
  const scale = control(options, "scale", [["1", "1×"], ["2", "2×"]]);
  scale.autofocus = true;
  const bg = control(options, "background", [["solid", t("solid")], ["transparent", t("transparent")]]);
  const actual = control(options, "actual");
  for (const [k, v] of Object.entries(snap.fields)) if (v) control(fields, k);

  const note = document.createElement("textarea");
  if (!snap.fields.annotation) {
    const label = document.createElement("label");
    note.name = "annotation";
    note.maxLength = 160;
    note.rows = 2;
    note.cols = 18;
    note.autocomplete = "off";
    note.spellcheck = false;
    label.append(t("annotation"), note);
    fields.append(label);
  }

  const advanced = el(".figure-advanced");
  advanced.hidden = !fields.childElementCount;
  el("summary span").textContent = t("advanced");
  const disclosure = el("summary small");
  const output = el("output");
  return { d, save, copy, img, paper, fields, scale, bg, actual, disclosure, output, note, format };
}

// A DIA window or an averaged DDA result cannot identify one selected precursor.
/** @param {{f:{acq?:string|string[]}, d:{scans?:number, scan?:{prec?:unknown, named?:unknown}}, prec?:unknown}} trace */
function tracePrecursor({ f, d, prec }) {
  if (f.acq?.includes("DIA")) return null;
  const value = d.scan ? (d.scans === 1 ? d.scan.named ?? d.scan.prec : null) : prec;
  const mz = typeof value === "string" ? Number(value) : value;
  return typeof mz === "number" && Number.isFinite(mz) && mz > 0 ? mz : null;
}

// Only numeric acquisition fields are automatic. The panel title and legends can contain names.
/** @param {PannelloSpec} p
 * @param {(blob:Blob, name:string)=>void} saveBlob
 * @param {number} step */
export function openSpectrumFigure(p, saveBlob, step) {
  // The previous canvas survives a slow or failed scan change. Its caption must not follow the new request.
  const drawn = p._a?.figureSelection;
  if (!Number.isInteger(p._tok) || p._a?.figureToken !== p._tok || !drawn ||
      Object.keys(drawn).some(key => p[key] !== drawn[key])) throw new Error(I18N.t("panel.dl.nodata"));
  const traces = p._a.data, parts = [];
  if (Number.isInteger(p.level)) parts.push("MS" + p.level);
  if (p.r0 != null && p.r1 != null && Number.isFinite(p.r0) && Number.isFinite(p.r1)) {
    const rt = p.r1 - p.r0 > 1.6 * step ? p.r0.toFixed(2) + "–" + p.r1.toFixed(2) : ((p.r0 + p.r1) / 2).toFixed(2);
    parts.push(I18N.t("hov.rt", { v: rt }));
  }
  if (traces.length === 1) {
    const d = traces[0].d, i = p.si ?? d.i0;
    const scan = d.scans === 1 ? d.scan : null;
    const own = d.scans === 1 && Number.isInteger(i) && d.no !== i + 1 ? d.no : null;      // an MS1 scan: the number the MS2 beside it calls its parent
    const no = scan?.no ?? (Number.isInteger(scan?.sid) ? scan.sid + 1 : own);
    if (Number.isInteger(no)) {
      parts.push(I18N.t("dda.scanNo", { n: no }));
    } else if (d.scans === 1 && Number.isInteger(i)) {
      parts.push(I18N.t("spec.scanLine.one", { i: i + 1, of: Number.isInteger(d.n) ? "/" + d.n : "" }));
    } else if (Number.isInteger(d.scans) && d.scans > 1) parts.push(I18N.t("spec.scanLine.avg", { n: d.scans }));
    if (p.level > 1) {
      const prec = tracePrecursor(traces[0]);
      const win = d.scan ? scan : p._win;
      const product = window.TITOLI?.fixedScan(traces[0].f) === "PREC";
      if (prec !== null) parts.push(product ? I18N.t("spec.scanLine.prod1", { prec }) : I18N.t("dda.kid.prec", { prec }));
      if (!product && d.scans === 1 && Number.isFinite(win?.lo) && Number.isFinite(win?.hi) && win.lo <= win.hi) {
        parts.push(I18N.t("spec.scanLine.win", { lo: win.lo, hi: win.hi }));
      }
    }
  }
  let details = parts.join(" · ");
  if (Number.isInteger(p._nCont) && p._nCont > 0) details += I18N.t("spec.contRemoved", { n: p._nCont });
  const names = new Set(), samples = new Set();
  // Only an overlay with the colours recorded by this exact draw has a key.
  // Never infer its colours from editable file settings or copy legend HTML.
  const colors = p._a.figureColors;
  const showKey = traces.length > 1 && colors?.length === traces.length;
  /** @type {TraceKey[]} */
  const keys = [];
  for (const trace of traces) {
    const { f } = trace;
    const basename = f.file?.split("#")[0].split(/[\\/]/).pop();
    if (basename) names.add(basename);
    if (f.label) samples.add(f.label);
    if (showKey) {
      const i = keys.length;
      const prec = p.level > 1 ? tracePrecursor(trace) : null;
      const label = "#" + (i + 1) + (prec !== null ? " · m/z " + prec : "");
      keys.push({color: colors[i], label, file: basename, sample: f.label});
    }
  }
  return openFigure({cv: p.cv, anns: p.anns, _a: p._a}, {
    details, file: [...names].join(", "), sample: [...samples].join(", "),
    legend: showKey ? t("legend") : undefined, keys: showKey ? keys : undefined
  }, saveBlob, captureSpectrum(p));
}

/** @param {Awaited<ReturnType<typeof renderFigure>>} result @param {string} key */
function sizeText(result, key) {
  const {width, height, dpi} = result, mm = (/** @type {number} */ px) => Math.round(px * 254 / dpi) / 10;
  if (key === "pdfSize") return t(key, {w: mm(width), h: mm(height)});
  return t("enlarged" in result && result.enlarged ? "tiffEnlarged" : key, {w: width, h: height, dpi});
}

/** Per format: the texts of Save, of the wait, of the preview, of the size and of a failure.
 * @type {Record<string, string[]>} */
const WORDS = {
  png:["save", "", "preview", "size", "error"],
  svg:["saveSvg", "svgLoading", "svgPreview", "svgSize", "svgError"],
  pptx:["savePptx", "pptxLoading", "svgPreview", "pptxSize", "pptxError"],
  pdf:["savePdf", "pdfLoading", "pdfPreview", "pdfSize", "pdfError"],
  tiff:["saveTiff", "tiffLoading", "tiffPreview", "tiffSize", "tiffError"]
};

// 300 dpi is for the TIFF alone and comes first with it.
/** @param {HTMLElement} scale @param {boolean} tiff */
function printScale(scale, tiff) {
  if (!(scale instanceof HTMLSelectElement)) return;
  const value = String(printDpi);
  scale.querySelector(`option[value="${value}"]`)?.remove();
  if (tiff) scale.add(new Option(t("print", {dpi:printDpi}), value, false, true));
}

/** @param {ReturnType<typeof figureDialog>} ui @param {() => Blob | undefined} current */
function copyFeedback(ui, current) {
  const { d, copy, output } = ui;
  let dimensions = "", copyRequest = 0;
  // Copy feedback belongs only to the latest attempt on the current preview.
  copy.onclick = async event => {
    event.preventDefault();
    const blob = current();
    if (!d.open || blob?.type !== "image/svg+xml") return;
    const request = ++copyRequest;
    const active = () => d.open && current() === blob && request === copyRequest;
    let message = "copied";
    try { await navigator.clipboard.writeText(await blob.text()); }
    catch { message = "copyError"; }
    if (!active()) return;
    output.textContent = t(message);
    setTimeout(() => { if (active()) output.textContent = dimensions; }, 3000);
  };
  return (/** @type {string} */ text) => { dimensions = text; output.textContent = text; };
}

/** @param {ReturnType<typeof figureDialog>} ui @param {ReturnType<typeof snapshotPanel>} snap
 * @param {ReturnType<typeof vectorRenderer>} encoder @param {ReturnType<typeof captureSpectrum>} source @param {boolean} vectorOnly */
function previewController(ui, snap, encoder, source, vectorOnly) {
  const { d, save, copy, img, paper, fields, scale, bg, disclosure, output, note, format } = ui;
  const probing = format && window.MZLAB_DESKTOP ? checkDesktopFormats(format, d) : null;
  const layers = plotOptions(fields, source);
  let version = 0, timer = 0, url = "";
  /** @type {Blob | undefined} */ let current;
  const showDimensions = copyFeedback(ui, () => current);
  function invalidate() {
    clearTimeout(timer); encoder.interrupt();
    version++;
    current = undefined;
    save.disabled = copy.disabled = true;
    img.hidden = true;
    paper.tabIndex = -1;
    img.alt = "";
    img.removeAttribute("src");
    output.textContent = "";
    if (url) URL.revokeObjectURL(url);
    url = "";
  }
  async function update() {
    invalidate();
    const request = version;
    // Stacked plots carry identifiers on the canvas. Wait for the anonymous desktop
    // probe and never substitute a raster if no vector encoder remains.
    if (vectorOnly && probing) {
      await probing;
      if (request !== version || !d.open) return;
    }
    const kind = format?.value || "png", tiff = kind === "tiff", vector = source && kind in VECTOR;
    if (vectorOnly && (!vector || !format?.isConnected)) {
      copy.hidden = true;
      output.textContent = t("vectorUnavailable");
      return;
    }
    layers(!!source && (!!vector || (tiff && Number(scale.value) === printDpi)));
    const [saves, waits, shows, sizes, fails] = WORDS[kind];
    save.textContent = t(saves);
    copy.hidden = kind !== "svg";
    // The plot always fills the slide, so a scale would change nothing.
    if (scale.parentElement) scale.parentElement.hidden = kind === "pptx";
    if (!vector) encoder.dispose();
    output.textContent = waits && t(waits);
    try {
      const flags = Object.fromEntries([...fields.querySelectorAll("input")].filter(f => f.matches(":enabled")).map(f => [f.name, f.checked]));
      // Keep the text in this export only. Never copy a panel annotation into this field.
      const annotation = note.value.slice(0, note.maxLength).replace(/[\r\n]+/g, " ").trim();
      const view = annotation ? { ...snap, fields: { ...snap.fields, annotation } } : snap;
      if (annotation) flags.annotation = true;
      // Keep included identifiers visible even after collapsing the disclosure.
      disclosure.textContent = ["file", "sample", "annotation"].filter(k => flags[k]).map(k => t(k)).join(" · ");
      const result = await renderFigure(view, { ...flags, scale: Number(scale.value), transparent: bg.value === "transparent" }, vector ? {source, encoder, format:kind} : undefined, tiff ? {encoder, source} : undefined);
      if (request !== version || !d.open) return;
      url = URL.createObjectURL(result.blob);
      img.src = url;
      await img.decode();
      if (request !== version || !d.open) return;
      current = ("tiff" in result && result.tiff) || ("file" in result && result.file) || result.blob;
      img.alt = [t(shows), result.text].filter(Boolean).join(" · ");
      img.hidden = false;
      paper.tabIndex = 0;
      paper.classList.toggle("alpha", bg.value === "transparent");
      showDimensions(sizeText(result, kind === "svg" && flags.axisTitles === false ? "svgNoTitles" : sizes));
      save.disabled = false;
      copy.disabled = current.type !== "image/svg+xml";
    } catch (e) {
      if (request === version) output.textContent = t(e instanceof RangeError ? "limit" : e instanceof PdfTextError ? "pdfText" : vectorOnly ? "vectorUnavailable" : fails);
    }
  }
  // Invalidate any in-flight preview immediately, but avoid re-encoding on every keystroke.
  note.oninput = () => {
    invalidate();
    timer = window.setTimeout(update, 220);
  };
  return { update, invalidate, get current() { return current; } };
}

/** @param {Parameters<typeof snapshotPanel>[0]} panel
 * @param {Parameters<typeof snapshotPanel>[1]} labels
 * @param {(blob:Blob, name:string)=>void} saveBlob
 * @param {ReturnType<typeof captureSpectrum>} [source]
 * @param {boolean} [vectorOnly] no raster copy: the canvas pixels carry names the vector scene leaves out */
export function openFigure(panel, labels, saveBlob, source = null, vectorOnly = false) {
  const snap = snapshotPanel(panel, labels);
  const ui = figureDialog(snap, !!source, vectorOnly && !!source);
  const { d, save, paper, scale, actual, note, format } = ui;
  const encoder = vectorRenderer(!!window.MZLAB_DESKTOP);
  const preview = previewController(ui, snap, encoder, source, vectorOnly);
  d.onchange = event => {
    if (event.target === note) return;
    if (event.target === actual && actual instanceof HTMLInputElement) paper.classList.toggle("actual", actual.checked);
    else {
      if (event.target === format) printScale(scale, format?.value === "tiff");
      preview.update();
    }
  };
  save.onclick = () => {
    const { current } = preview;
    if (!d.open || !current || save.disabled) return;
    saveBlob(current, "figure." + (format?.value || "png"));
    d.close();
  };
  d.onclose = () => {
    preview.invalidate();
    encoder.dispose(); snap.release();
    d.remove();
  };
  document.body.append(d);
  d.showModal();
  preview.update();
  return d;
}
