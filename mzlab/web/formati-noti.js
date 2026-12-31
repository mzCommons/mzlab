// @ts-check
// The one table of the instrument file formats mzLab recognises by name (vendor, format, can we read it): the load notice (shell.js, reportLoad) tells
// a known format we cannot open from an unknown file with it. Lazy (loadScript), shared by the site and the desktop; checked against order.rs and
// converti.py by tests/test_formati_noti.py. Facts per format: docs/agenti/native-reading.md.

/** st: "read" = a reader opens it (the notice appears only where that reader could not run), "unsupported" = recognised, no reader and no converter yet; `why` = the error that says what to do in place of it.
 * @typedef {{ re: RegExp, ext: string, vendors: string[], fmt: string, st: "read" | "unsupported", why?: string }} Formato */
/** @type {Formato[]} */
export const FORMATI = [
  { re: /\.raw$/i, ext: ".raw", vendors: ["Thermo", "Waters"], fmt: ".raw", st: "read" },
  { re: /\.meth$/i, ext: ".meth", vendors: ["Thermo"], fmt: ".meth", st: "read" },
  { re: /\.wiff\.scan$/i, ext: ".wiff.scan", vendors: ["SCIEX"], fmt: ".wiff.scan", st: "read" },
  { re: /\.wiff$/i, ext: ".wiff", vendors: ["SCIEX"], fmt: ".wiff", st: "read" },
  // encrypted, no public specification (docs/studies/ROSINA.md)
  { re: /\.wiff2$/i, ext: ".wiff2", vendors: ["SCIEX"], fmt: ".wiff2", st: "unsupported" },
  { re: /\.d$/i, ext: ".d", vendors: ["Agilent", "Bruker"], fmt: ".d", st: "read" },
  { re: /\.(tdf|tsf)$/i, ext: ".tdf", vendors: ["Bruker"], fmt: ".tdf / .tsf", st: "read" },
  { re: /\.baf$/i, ext: ".baf", vendors: ["Bruker"], fmt: ".baf", st: "read" },
  { re: /\.yep$/i, ext: ".yep", vendors: ["Bruker"], fmt: ".yep", st: "read" },
  { re: /\.(lcd|qgd|gcd)$/i, ext: ".lcd", vendors: ["Shimadzu"], fmt: ".lcd / .qgd / .gcd", st: "read" },
  { re: /\.lcdx$/i, ext: ".lcdx", vendors: ["Shimadzu"], fmt: ".lcdx", st: "unsupported" },
  { re: /\.(peg|smp)$/i, ext: ".peg", vendors: ["LECO"], fmt: ".peg / .smp", st: "read" },
  { re: /\.mzdata(\.xml)?$/i, ext: ".mzdata", vendors: ["PSI"], fmt: "mzData", st: "read" },
  { re: /\.cdf$/i, ext: ".cdf", vendors: ["ANDI"], fmt: ".cdf", st: "read" },
  { re: /\.mzml\.gz$/i, ext: ".mzml.gz", vendors: ["PSI"], fmt: "mzML (gzip)", st: "read" },
  { re: /\.mzmlb$/i, ext: ".mzmlb", vendors: ["PSI"], fmt: "mzMLb", st: "read" },
  { re: /\.mzpeak$/i, ext: ".mzpeak", vendors: ["PSI"], fmt: "mzPeak", st: "read" },
  { re: /\.t2d$/i, ext: ".t2d", vendors: ["SCIEX"], fmt: ".t2d", st: "read" },
  { re: /\.jpf$/i, ext: ".jpf", vendors: ["JEOL"], fmt: ".jpf", st: "read" },
  { re: /\.jsp$/i, ext: ".jsp", vendors: ["JEOL"], fmt: ".jsp", st: "read" },
  { re: /\.(jdx|jcamp)$/i, ext: ".jdx", vendors: ["IUPAC"], fmt: "JCAMP-DX", st: "read" },
  { re: /\.(mgf|ms[12]|dta|pkl|xy)$/i, ext: ".mgf", vendors: ["Text"], fmt: "MGF, MS2, DTA, PKL, XY", st: "read" },
  { re: /\.spc$/i, ext: ".spc", vendors: ["GRAMS"], fmt: ".spc", st: "read" },
  { re: /\.gaml$/i, ext: ".gaml", vendors: ["Thermo"], fmt: "GAML", st: "read" },
  { re: /\.animl$/i, ext: ".animl", vendors: ["ASTM"], fmt: "AnIML", st: "read" },
  { re: /\.mea(\.gz)?$/i, ext: ".mea", vendors: ["G.A.S."], fmt: ".mea", st: "read" },
  { re: /\.qmp$/i, ext: ".qmp", vendors: ["Pfeiffer Vacuum"], fmt: "Quadera", st: "read" },
  { re: /\.(ffc|fft)$/i, ext: ".ffc", vendors: ["JEOL"], fmt: "AccuTOF FastFlight", st: "read" },
  { re: /\.mzdb$/i, ext: ".mzdb", vendors: ["ProFI"], fmt: "mzDB", st: "read" },
  { re: /\.run$/i, ext: ".run", vendors: ["Shimadzu"], fmt: "Axima .run", st: "read" },
  { re: /\.xms$/i, ext: ".xms", vendors: ["Bruker", "Varian"], fmt: ".xms", st: "read" },
  { re: /\.sms$/i, ext: ".sms", vendors: ["Varian"], fmt: ".sms", st: "read" },
  { re: /\.(dxf|cf|did|caf|scn)$/i, ext: ".dxf", vendors: ["Thermo"], fmt: "Isodat", st: "read" },
  { re: /\.dx$/i, ext: ".dx", vendors: ["Agilent", "IUPAC"], fmt: ".dx", st: "read" },
  { re: /\.(ch|uv)$/i, ext: ".ch", vendors: ["Agilent"], fmt: ".ch / .uv", st: "read" },
  { re: /\.(unt|u2)$/i, ext: ".unt", vendors: ["Bruker"], fmt: ".unt / .u2", st: "read" },
  { re: /\.uep$/i, ext: ".uep", vendors: ["Waters"], fmt: ".uep", st: "read" },
  { re: /\.arw$/i, ext: ".arw", vendors: ["Waters"], fmt: ".arw", st: "read" },
  { re: /\.cmbx$/i, ext: ".cmbx", vendors: ["Thermo"], fmt: ".cmbx", st: "read" },
  { re: /\.prm$/i, ext: ".prm", vendors: ["DataApex"], fmt: "Clarity .prm", st: "read" },
  { re: /\.dat$/i, ext: ".dat", vendors: ["Agilent", "Thermo", "Hiden Analytical"], fmt: "EZChrom / ELEMENT / MASsoft", st: "read" },
  { re: /\.asc$/i, ext: ".asc", vendors: ["Agilent", "Thermo"], fmt: "EZChrom / ELEMENT", st: "read" },
  { re: /\.(res|result)$/i, ext: ".res", vendors: ["Cytiva"], fmt: "UNICORN", st: "read" },
  { re: /\.uimf$/i, ext: ".uimf", vendors: ["PNNL"], fmt: "UIMF", st: "read" },
  { re: /\.mbi$/i, ext: ".mbi", vendors: ["MOBILion"], fmt: "MBI", st: "read" },
  { re: /\.h5$/i, ext: ".h5", vendors: ["TOFWERK"], fmt: "TofDaq", st: "read" },
  { re: /\.iarc$/i, ext: ".iarc", vendors: ["Elementar", "Isoprime"], fmt: ".iarc", st: "read" },
  { re: /\.itm$/i, ext: ".itm", vendors: ["IONTOF"], fmt: ".itm", st: "read" },
  { re: /\.ita$/i, ext: ".ita", vendors: ["IONTOF"], fmt: ".ita", st: "read" },
  { re: /\.itmx$/i, ext: ".itmx", vendors: ["IONTOF"], fmt: ".itmx", st: "read" },
  { re: /\.itax$/i, ext: ".itax", vendors: ["IONTOF"], fmt: ".itax", st: "read" },
  { re: /\.epos$/i, ext: ".epos", vendors: ["CAMECA"], fmt: ".epos", st: "read" },
  { re: /\.rhit$/i, ext: ".rhit", vendors: ["CAMECA"], fmt: ".RHIT", st: "read" },
  // the raw words of the timing electronics: no mass, no public description (docs/agenti/rare.md)
  { re: /\.hits$/i, ext: ".hits", vendors: ["CAMECA"], fmt: ".HITS", st: "unsupported", why: "err.file.atomHits" },
  { re: /\.pos$/i, ext: ".pos", vendors: ["CAMECA"], fmt: ".pos", st: "read" },
  { re: /\.mcd$/i, ext: ".mcd", vendors: ["Standard BioTools"], fmt: ".mcd", st: "read" },
  { re: /\.im$/i, ext: ".im", vendors: ["CAMECA"], fmt: ".im", st: "read" },
  { re: /\.sac$/i, ext: ".sac", vendors: ["Pfeiffer Vacuum"], fmt: ".sac", st: "read" },
  { re: /\.datx$/i, ext: ".datx", vendors: ["Advion"], fmt: ".datx", st: "read" },
  { re: /\.icp$/i, ext: ".icp", vendors: ["Agilent"], fmt: "ICP-MS ChemStation", st: "read" },
  // encrypted: only Qtegra opens it, and exports it
  { re: /\.imexp$/i, ext: ".imexp", vendors: ["Thermo"], fmt: "Qtegra", st: "unsupported", why: "err.file.qtegra" },
  { re: /\.op$/i, ext: ".op", vendors: ["SHRIMP"], fmt: ".op", st: "read" },
  { re: /\.mz5$/i, ext: ".mz5", vendors: ["PSI"], fmt: "mz5", st: "read" },
  { re: /\.imzml$/i, ext: ".imzml", vendors: ["Imaging"], fmt: "imzML", st: "read" },
  { re: /\.ibd$/i, ext: ".ibd", vendors: ["Imaging"], fmt: "imzML (.ibd)", st: "read" },
  { re: /\.mzxml$/i, ext: ".mzxml", vendors: ["ISB"], fmt: "mzXML", st: "read" },
];

/** The recognised format of a file name, or null for a file we do not know. `ext` is the extension to show, `label` is «SCIEX .wiff2».
 * @param {string} name */
export function classify(name) {
  const f = FORMATI.find(x => x.re.test(name));
  return f ? { ext: f.ext, label: `${f.vendors.join(" / ")} ${f.fmt}`, st: f.st, why: f.why } : null;
}

/** The steps to make an mzML of a `.wiff2`, for the computer the page runs on; text through `t`, which gets catalogue keys. */
export function wiff2How(/** @type {(k: string) => string} */ t, /** @type {string} */ platform) {
  const docker = (/** @type {string} */ extra) => `<pre class="cmd">docker run --rm ${extra}-e WINEDEBUG=-all -v "$PWD:/data" proteowizard/pwiz-skyline-i-agree-to-the-vendor-licenses wine msconvert /data/FILE.wiff2 --mzML --zlib -o /data</pre>`;
  const list = (/** @type {string[]} */ keys) => `<ol>${keys.map(k => `<li>${t(k)}</li>`).join("")}</ol>`;
  const note = (/** @type {string} */ k) => `<p class="muted">${t(k)}</p>`;
  const body = /Win/.test(platform) ? list(["wiff2.how.win.1", "wiff2.how.win.2", "wiff2.how.win.3"]) + note("wiff2.how.win.note")
    : /Mac/.test(platform) ? list(["wiff2.how.mac.1", "wiff2.how.mac.2"]) + docker("--platform linux/amd64 ") + note("wiff2.how.mac.note")
    : /Linux x86|Linux amd64/.test(platform) ? list(["wiff2.how.linux.1"]) + docker("") + note("wiff2.how.linux.note")
    : `<p>${t("wiff2.how.other")}</p>`;
  // the app can start the user's ProteoWizard; a browser cannot
  const run = /** @type {any} */ (window).MZLAB_DESKTOP ? `<div class="row"><button type="button" class="sec" data-wiff2app>${t("wiff2.app.button")}</button><button type="button" class="sec" data-wiff2stop hidden>${t("common.cancel")}</button></div><p class="muted" data-wiff2state role="status"></p>` : "";
  return `<div class="wiff2how"><p><b>${t("wiff2.how.title")}</b></p><p>${t("wiff2.how.pair")}</p>${run}${body}</div>`;
}

/** «Convert with ProteoWizard» of the app: the native side picks the `.wiff2`, runs the converter and hands the mzML to the page like files opened
 * from outside (`predefinito.js`). `core` is `window.__TAURI__.core`. */
export async function wiff2Convert(/** @type {HTMLElement} */ box, /** @type {{ invoke: (c: string) => Promise<string> }} */ core, /** @type {(k: string, p?: unknown) => string} */ t) {
  const go = /** @type {HTMLButtonElement} */ (box.querySelector("[data-wiff2app]"));
  const stop = /** @type {HTMLButtonElement} */ (box.querySelector("[data-wiff2stop]"));
  const state = /** @type {HTMLElement} */ (box.querySelector("[data-wiff2state]"));
  go.disabled = true; stop.hidden = false; state.textContent = t("wiff2.app.working");
  let said;
  try { said = await core.invoke("wiff2_convert"); } catch (e) { said = String(e); }
  go.disabled = false; stop.hidden = true;
  state.textContent = !said ? "" : said === "missing" || said === "cancelled" ? t(`wiff2.app.${said}`) : t("wiff2.app.failed", { why: said });
}

if (typeof document !== "undefined") document.addEventListener("click", e => {
  const b = /** @type {Element} */ (e.target).closest("[data-wiff2app], [data-wiff2stop]"), core = /** @type {any} */ (window).__TAURI__?.core;
  const box = /** @type {HTMLElement | null | undefined} */ (b?.closest(".wiff2how"));
  if (!b || !box || !core) return;
  if (b.hasAttribute("data-wiff2stop")) core.invoke("wiff2_cancel");
  else wiff2Convert(box, core, (k, p) => /** @type {any} */ (window).I18N.t(k, p));
});

/** @type {any} */ (window).FORMATI_NOTI = { FORMATI, classify, wiff2How };
