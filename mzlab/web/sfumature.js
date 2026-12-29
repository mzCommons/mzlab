// @ts-check
"use strict";
// The colour and line of every file (paintFiles, fwidth, resetColors) and the shades of one file colour for the precursors of an MS2 file (shadeOf, precShade): one precursor is drawn in the file colour, several in shades of it that keep
// its hue, the same in the precursor rows of the file list, the precursor chromatogram and the split spectrum. Classic script loaded right after explore.js (isDark).
// the shades of ONE file colour, for the precursors of an MS2 file: shade 0 is the file colour itself, the others step its OKLab lightness (darker first on a light page,
// lighter first on a dark one) with the hue kept, as far apart as the range of a readable line allows (never under 0.05); chroma is cut only to stay inside sRGB
const shadeOf = (() => {
  const memoS = /** @type {Map<string, string>} */ (new Map()), cb = Math.cbrt;
  const lin = (/** @type {number} */ v) => (v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  const gam = (/** @type {number} */ v) => 255 * (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055);
  const toLab = (/** @type {string} */ h) => {
    if (!/^#[0-9a-f]{6}$/i.test(h)) return null;
    const [r, g, b] = [1, 3, 5].map(k => lin(parseInt(h.slice(k, k + 2), 16)));
    const l = cb(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b), m = cb(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b), s = cb(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
    return [0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s, 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s];
  };
  const toRgb = (/** @type {number} */ L, /** @type {number} */ a, /** @type {number} */ b) => {
    const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3, m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3, s = (L - 0.0894841775 * a - 1.2914855480 * b) ** 3;
    return [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s];
  };
  const hex = (/** @type {number} */ L, /** @type {number} */ a, /** @type {number} */ b) => {
    let k = 1, lo = 0, hi = 1; const ok = (/** @type {number} */ f) => toRgb(L, a * f, b * f).every(v => v >= -1e-4 && v <= 1 + 1e-4);
    if (!ok(1)) { for (let j = 0; j < 14; j++) { k = (lo + hi) / 2; if (ok(k)) lo = k; else hi = k; } k = lo; }
    return "#" + toRgb(L, a * k, b * k).map(v => Math.round(Math.min(255, Math.max(0, gam(Math.min(1, Math.max(0, v)))))).toString(16).padStart(2, "0")).join("");
  };
  return (/** @type {string} */ c, /** @type {number} */ i, /** @type {number} */ n) => {
    if (!(n > 1) || !(i > 0)) return c;
    const dark = isDark(), key = `${c}|${i}|${n}|${dark ? 1 : 0}`, got = memoS.get(key); if (got) return got;
    const lab = toLab(c); if (!lab) return c;
    const [lo, hi] = dark ? [0.45, 0.93] : [0.28, 0.82], sides = dark ? [1, -1] : [-1, 1];
    /** @type {number[]} */ let ls = [];
    for (let st = 0.14; ; st *= 0.85) {
      ls = []; for (let k = 1; k < 40 && ls.length < n - 1; k++) for (const sd of sides) { const L = lab[0] + sd * k * st; if (L >= lo && L <= hi && ls.length < n - 1) ls.push(L); }
      if (ls.length >= n - 1 || st < 0.06) break;
    }
    const out = ls.length ? hex(ls[(i - 1) % ls.length], lab[1], lab[2]) : c; memoS.set(key, out); return out;
  };
})();
/** the colour of the precursor `prec` of an MS2 file: the file colour when the file has one precursor, else its shade by the place of the precursor (sorted m/z);
 *  a file of more than 12 precursors (DDA) keeps the file colour: shades that close could not be told apart @param {Bag | null | undefined} f @param {unknown} prec */
const precShade = (f, prec) => {
  if (!f) return "";
  const set = [...new Set(/** @type {number[]} */ (f.precursors || []))].sort((a, b) => a - b), q = Number(String(prec ?? "").split("~")[0]), i = prec == null || prec === "" || !isFinite(q) ? -1 : set.findIndex(v => Math.abs(v - q) < 0.6);
  return set.length > 12 || i < 0 ? f.color : shadeOf(f.color, i, set.length);
};

// true while every file takes a categorical colour (palette "file", or "time" with no file that has a time)
let PLAIN = false;
// width factor of a file's line (never a dash): the second code of a file besides its colour. With the colour-blind / black-and-white palettes it follows the rank on the scale;
// `tone` stands for the place when the replicates of a time share a colour (file-tones.js);
// for the categorical colours it is the round of the palette, so files 1-8 are plain lines and file 9, which takes the first colour again, is a thicker one (4 rounds = 32 files)
const FILE_W = [1, 1.7, 2.4, 0.65];
const fround = (/** @type {FileAperto} */ f) => (f.type === "blank" || f.colorSet || f.rank != null ? 0 : Math.floor((f.tone ?? f.place ?? 0) / PAL.length) % FILE_W.length);
const fwidth = (/** @type {FileAperto} */ f) => FILE_W[!PLAIN && PALS[UIP.pal].dash && f.rank != null ? f.rank % 4 : fround(f)];
/** Gives every file its place in the palette. The parts of one physical file (Full Scan and MS2 of a DDA or DIA) share it: counted apart, eight DDA files showed only four colours. A place stays with its file
 * when others are added or removed, and is saved with the session; a new file takes the first place that no open file has. Two parts of the same kind (two MS2 levels) keep two places, they can be drawn together.
 * A blank is grey and takes none. @returns {FileAperto[][]} the entries that share a place */
function placeFiles() {
  const units = /** @type {Map<string, FileAperto[]>} */ (new Map()), seen = /** @type {Map<string, number>} */ (new Map()), used = /** @type {Set<number>} */ (new Set());
  E.files.forEach((/** @type {FileAperto} */ f) => {
    const kind = `${fileBase(f.file)}|${f.kind}`, n = seen.get(kind) || 0, key = `${fileBase(f.file)}|${n}`; seen.set(kind, n + 1);
    const u = units.get(key); if (u) u.push(f); else units.set(key, [f]);
  });
  const all = [...units.values()], open = all.filter(u => u.some(f => !f.gone && f.type !== "blank"));
  const fresh = open.filter(u => {
    const p = u.find(f => f.place != null)?.place; if (p == null || used.has(p)) return true;
    used.add(p); u.forEach(f => { f.place = p; }); return false;
  });
  let p = 0; fresh.forEach(u => { while (used.has(p)) p++; used.add(p); u.forEach(f => { f.place = p; }); });
  return all;
}
// past the end of the palette a colour comes back darker (lighter on the dark theme), so no two files of a long list look the same
function palAt(/** @type {number} */ n, /** @type {boolean} */ dark) {
  const c = PAL[n % PAL.length], turn = Math.floor(n / PAL.length);
  if (!turn || !/^#[0-9a-f]{6}$/i.test(c)) return c;
  const to = dark ? 255 : 0, part = Math.min(.6, turn * .4);
  return "#" + [1, 3, 5].map(i => Math.round(parseInt(c.slice(i, i + 2), 16) * (1 - part) + to * part).toString(16).padStart(2, "0")).join("");
}
// Full Scan files of type sample WITH a time, when the palette has a scale: one sequential scale ordered by time, spread over the n files of the tab (rank, not the real
// time, so 7 files at 0-5-10-15-30-45-60 min are as far apart as 3 files; hiding a file does not change any colour, removing one does). Blank and
// Full Scan standards are outside the scale (neutral grey); every other file has the colour of its place (placeFiles). A colour chosen by the student (colorSet) is never overwritten.
function paintFiles() {
  if (E.files.length) queueMicrotask(renderNav);
  const byTime = (/** @type {string} */ kind) => E.files.filter((/** @type {FileAperto} */ f) => !f.gone && f.kind === kind && f.type === "sample" && f.time != null && !(window.SAMPLES_DOC && SAMPLES_DOC.kindOf(f) === "dark")).sort((/** @type {FileAperto} */ a, /** @type {FileAperto} */ b) => a.time - b.time || a.k - b.k);
  const scales = [byTime("full"), byTime("mrm")], inScale = new Set(scales.flat());
  // until the student picks a palette the files are coloured by file (the soft palette): the same colours for any tint and any set of files; «By time» is a choice
  if (UIP.palAuto) UIP.pal = "file";
  setPal(UIP.pal);
  const P = PALS[UIP.pal], dark = isDark();
  const blankCol = dark && P.blankDark ? P.blankDark : P.blank;
  const stdCol = dark && P.stdDark ? P.stdDark : P.std;
  E.files.forEach((/** @type {FileAperto} */ f) => { f.rank = null; });
  const cal = E.files.filter((/** @type {FileAperto} */ f) => !f.gone && ESP.voce(f.kind)?.spettri === false && f.type === "standard" && f.conc != null).sort((/** @type {FileAperto} */ a, /** @type {FileAperto} */ b) => (concMgL(a) ?? concMol(a) ?? a.conc) - (concMgL(b) ?? concMol(b) ?? b.conc) || a.k - b.k), inCal = new Set(cal);
  PLAIN = !!P.plain || (UIP.pal === "time" && !inScale.size && !cal.length);
  const units = placeFiles();
  if (!PLAIN) {
    scales.forEach(scale => scale.forEach((/** @type {FileAperto} */ f, /** @type {number} */ i) => { f.rank = i; if (!f.colorSet) f.color = seqColor(scale.length > 1 ? i / (scale.length - 1) : 0.5); }));
    cal.forEach((/** @type {FileAperto} */ f, /** @type {number} */ i) => { if (!f.colorSet) f.color = stdColor(cal.length > 1 ? i / (cal.length - 1) : 0.6); });
  }
  units.forEach(u => {
    const onScale = PLAIN ? undefined : u.find(f => inScale.has(f) && !f.colorSet);
    u.forEach(f => {
      if (!PLAIN && (inScale.has(f) || inCal.has(f)) || f.colorSet) return;
      if (f.type === "blank") f.color = blankCol;
      else if (!PLAIN && f.type === "standard" && f.kind === ESP.full) f.color = stdCol;
      else if (onScale) { f.color = onScale.color; f.rank = onScale.rank; }      // the MS2 part of a file on the time scale: the colour of its Full Scan
      else f.color = palAt(f.tone ?? f.place ?? 0, dark);
    });
  });
}
// back to the automatic colours of the current palette (the student's own colours are dropped)
function resetColors() { E.files.forEach((/** @type {FileAperto} */ f) => { f.colorSet = false; }); paintFiles(); renderFileList(); redrawAll(); uiSave(); }
