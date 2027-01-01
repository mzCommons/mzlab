// @ts-strict
// The readers modules in the page (docs/agenti/readers-module.md): `LETTORI_MOD` opens, in a worker of its own (lettori-worker.js, started on the first request; each family's .wasm loaded when a file of it arrives), the files of a family that
// the engine does not read, and gives their mzML as a File of OPFS. `shell.js moduloToMzml` (rule R of upload0) decides which files go here. Module loaded by carica.js.

/** @typedef {{ name: string, blob: Blob }} Member */
/** @typedef {{ format: string, samples: { id: number, name: string, scans: number }[], reasons: string[] }} Probe `scans`: 0 past sample 0 of a SCIEX pair (the probe indexes sample 0 only) */

/** @type {Record<string, { ext: string[], membri: string[], errori: string[], soloModulo: string[], sonda?: boolean }>} */
const FAM = /** @type {any} */ (window).LETTORI_FAM;

/** the arrays of an mzML that only the module decodes: MS-Numpress alone (MS:1002312/13/14) and followed by zlib (MS:1002746/47/48) */
const NUMPRESS = /accession="MS:(1002312|1002313|1002314|1002746|1002747|1002748)"/;
/** the head `variante` reads first, and the most it reads on (doubling) looking for the end of the first spectrum of `LONG` points (a shorter one never has numpress arrays): the twin of np_recognize.rs */
const HEAD = 65536, HEAD_MAX = 16 << 20, LONG = 3;
/** @type {Worker | null} */ let worker = null;
let seq = 0;
/** @type {Map<number, { ok: (r: any) => void, no: (e: any) => void, tell?: (p: any) => void, msg: any }>} */
const wait = new Map();

function start() {
  if (worker) return worker;
  const w = new Worker(new URL("lettori-worker.js", import.meta.url), { type: "module" });
  w.onmessage = e => {
    const { id, progress, ...r } = e.data, p = wait.get(id);
    if (!p) return;
    if (progress) { if (p.tell) p.tell(progress); return; }
    wait.delete(id);
    if (r.error) p.no(Object.assign(new Error(r.error.error_key), { json: { error: r.error.error_key, ...r.error } }));
    else p.ok(r);
  };
  w.onerror = () => fail(w);
  return (worker = w);
}
function fail(/** @type {Worker} */ w) {
  if (w !== worker) return;
  w.terminate(); worker = null;      // an error does not end a worker by itself
  const e = Object.assign(new Error("err.file.wiffLoad"), { json: { error: "err.file.wiffLoad", error_key: "err.file.wiffLoad", params: { family: "", detail: "worker" } } });
  for (const p of wait.values()) p.no(e);
  wait.clear();
}
function ask(/** @type {any} */ msg, /** @type {((p: any) => void) | undefined} */ tell = undefined, /** @type {number} */ id = ++seq) {
  const w = start();
  return new Promise((ok, no) => { wait.set(id, { ok, no, tell, msg }); w.postMessage({ ...msg, id }); });
}
/** the engine's budget in MB (rust-bridge.js), the cap of a conversion held in memory when there is no OPFS; 0 = not known yet */
const engineMb = () => { const b = /** @type {any} */ (window).MZLAB_RUST; return (b && (b.budgetMb || (b.choice && b.choice.mb))) || 0; };
/** true when the text holds the whole of a spectrum of `LONG` points or more, or of one that does not say how many */
const longSpectrum = (/** @type {string} */ text) => text.split("</spectrum>").slice(0, -1).some(s => {
  const m = /defaultArrayLength="(\d+)"/.exec(s.slice(Math.max(0, s.lastIndexOf("<spectrum"))));
  return !m || +m[1] >= LONG;
});
/** an MRM run stored as spectra (MS:1000583) with no SRM chromatogram in the end of the file: the module builds its transitions (the twin of srm_spectra.rs) */
async function srmAlone(/** @type {Blob} */ f, /** @type {string} */ text) {
  const at = text.indexOf("<spectrum ");
  if (at < 0 || !text.includes('accession="MS:1000583"', at) || text.includes("<spectrumDescription")) return false;      // a draft before mzML 1.0 stays with the engine
  return !/SRM SIC |accession="MS:1001473"/.test(await f.slice(Math.max(at, f.size - HEAD)).text());
}
const MOBILITY_ARRAY = /^MS:(1002815|1003006|1003008|1003155|1002476|1002477|1003153|1003156|1002816|1003007|1003154|1002893)$/;
/** the start tags of a piece of XML with their attributes: read, not searched, so any order, either quote and spaces around `=` are the same (the twin of `tag_di`) */
const xmlTags = (/** @type {string} */ xml) => (xml.match(/<[A-Za-z](?:[^<>"']|"[^"]*"|'[^']*')*>/g) || []).map(tag => {
  const attr = /** @type {Record<string, string>} */ ({});
  for (const m of tag.matchAll(/\s([^\s=]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g)) attr[m[1]] = m[2] ?? m[3];
  return { name: tag.slice(1).split(/[\s/>]/)[0], attr };
});
/** what telling drift bins apart needs of one spectrum, null for one whose points carry a mobility of their own (a combined one) */
function glance(/** @type {string} */ xml) {
  const at = xml.indexOf("<binaryDataArrayList"), head = at < 0 ? xml : xml.slice(0, at);
  if (at >= 0 && xmlTags(xml.slice(at)).some(t => MOBILITY_ARRAY.test(t.attr.accession || ""))) return null;
  const tags = xmlTags(head);
  const own = tags.slice(Math.max(0, tags.map(t => t.name).lastIndexOf("spectrum")));      // the first part of a file holds its header too
  const found = (/** @type {string} */ acc) => own.find(t => t.attr.accession === acc);
  const value = (/** @type {string} */ acc) => found(acc)?.attr.value || "";
  return { id: own[0]?.attr.id || "", time: value("MS:1000016"), key: [value("MS:1000511"), value("MS:1000016"), value("MS:1000827")].join("|"), drift: !!(found("MS:1002476") || found("MS:1002815")) };
}
/** the ids `function=F process=P scan=N` and `N+1` of one Waters block */
const nextInBlock = (/** @type {string} */ a, /** @type {string} */ b) => {
  const [x, y] = [a, b].map(id => /^(function=.*) scan=(\d+)$/.exec(id));
  return !!x && !!y && x[1] === y[1] && +y[2] === +x[2] + 1;
};
/** true when two spectra in a row of the text are drift bins of one scan, which the module adds; the last may be cut once its arrays have begun (the twin of mzml_bins.rs `in_head`) */
function driftBins(/** @type {string} */ text) {
  const parts = text.split("</spectrum>"), next = parts.pop() || "";
  if (!parts.length) return false;
  if (next.includes("<binaryDataArrayList")) parts.push(next);
  let before = null;
  for (const xml of parts) {
    const now = glance(xml);
    if (before && now && before.time && before.key === now.key && (before.drift && now.drift || nextInBlock(before.id, now.id))) return true;
    before = now;
  }
  return false;
}
/** true when the next spectrum may be a bin of the last whole one and the text ends before it says so: read further (the twin of mzml_bins.rs `may_open_a_frame`) */
function mayOpenAFrame(/** @type {string} */ text) {
  const parts = text.split("</spectrum>"), next = parts.pop() || "";
  if (!parts.length || next.includes("<binaryDataArrayList") || next.includes("</spectrumList>")) return false;
  const last = glance(parts[parts.length - 1]);
  return !!last && (last.drift || last.id.startsWith("function="));
}
/** true when the bytes the module looks at (`mzml_enc.rs` recognize, 64 KB) are all ASCII */
const asciiHead = async (/** @type {Blob} */ f) => new Uint8Array(await f.slice(0, HEAD).arrayBuffer()).every(b => b < 128);
const cancelled = () => Object.assign(new Error("cancelled"), { cancelled: true });

const LETTORI_MOD = {
  /** name of a converted mzML -> spectra its truncated source lacked (`toMzml`); read by `lr.js` for the row of the loading */
  missing: /** @type {Map<string, number>} */ (new Map()),
  report: /** @type {Map<string, string>} */ (new Map()),   // name -> the `read-report/1` text of a file that lacks some scans
  short: /** @type {Map<string, number>} */ (new Map()),   // name -> the scans written that are not whole, also counted by `missing`
  read: /** @type {Map<string, number>} */ (new Map()),   // name -> the scans read of a file that lacks some (the other half of `missing`)
  longSpectrum, driftBins, note: noteLoss, causes: /** @type {Map<string, string>} */ (new Map()),   // name -> why an archive with members missing or damaged is not whole, also when every scan was read
  /** true once the worker has been started (a probe is asked only then, or when it is needed) */
  get loaded() { return !!worker; },
  /** the extensions only the modules read (every family's `soloModulo`) */
  extensions: () => Object.values(FAM).flatMap(f => f.soloModulo),
  /** the family whose module takes an error of the engine (`err.file.agilent` -> "agilent"), or "" */
  retriable: (/** @type {string | undefined} */ key) => Object.keys(FAM).find(k => FAM[k].errori.includes(String(key))) || "",
  /** the family whose module takes an mzML the engine cannot decode ("aperti" for a numpress array before the end of the first long spectrum, for SRM scans without their traces, for one spectrum per drift bin), "misc" for an `.xml` that is a SHRIMP run, or "" */
  async variante(/** @type {Blob & { name?: string }} */ f) {
    if (/\.xml$/i.test(f.name || "") && !/\.mzdata\.xml$/i.test(f.name || "")) return f.slice(0, 2048).text().then(t => t.includes("<prawn_file") ? "misc" : "", () => "");
    if (!/\.mzml$/i.test(f.name || "")) return "";
    try {
      // UTF-16 (BOM or `<` with a zero byte) or a prolog that names another encoding: the module transcodes it first
      const h = new Uint8Array(await f.slice(0, 256).arrayBuffer());
      if ((h[0] === 255 && h[1] === 254) || (h[0] === 254 && h[1] === 255) || (h[0] === 60 && h[1] === 0) || (h[0] === 0 && h[1] === 60)) return "aperti";
      const enc = /^[^>]*<\?xml[^>]*encoding\s*=\s*["']([^"']+)/i.exec(String.fromCharCode(...h));
      // a Latin label over ASCII bytes (OpenMS, the first ProteoWizard) and a UTF-16 label over plain bytes stay with the engine: the module refuses them (`mzml_enc.rs`)
      if (enc && !/^(utf-?8|us-ascii|ascii|utf-16(le|be)?)$/i.test(enc[1]) && !(/^(iso[-_]8859-1|latin-?1|windows-1252|cp1252)$/i.test(enc[1]) && await asciiHead(f))) return "aperti";
      for (let n = HEAD; ; n = Math.min(n * 2, HEAD_MAX)) {
        const text = await f.slice(0, n).text();
        if (NUMPRESS.test(text) || driftBins(text) || (n === HEAD && await srmAlone(f, text))) return text.includes("<mzML") ? "aperti" : "";
        if (!text.includes("<mzML") || (longSpectrum(text) && !mayOpenAFrame(text)) || n >= f.size || n >= HEAD_MAX) return "";
      }
    } catch (_) { return ""; }
  },
  /** the family of a dataset from the names of its members (extension, or a part of the path), or "" */
  famigliaDi(/** @type {string[]} */ names) {
    const n = names.map(x => x.toLowerCase());
    const first = (/** @type {(f: { ext: string[], membri: string[] }, x: string) => boolean} */ is) => Object.keys(FAM).find(k => n.some(x => is(FAM[k], x)));
    // the members first: a `.dat` is a run of one maker, and also a part of the folder of another
    const kept = first((f, x) => f.membri.some(m => x.includes(m)));
    // and a `.dat` with the list of its scans or its cycles is a MASsoft run (imzml-pair.js)
    return kept || (n.some(x => x.endsWith(".dat")) && n.some(x => /\.(scn|exp)$/.test(x)) ? "misc" : "") || first((f, x) => f.ext.some(e => x.endsWith(e))) || "";
  },
  /** the name of the mzML made from `name`: "x.ext" -> "x.mzML", or "x.ext.mzML" when that name is taken, then "x (2).mzML" (names in any case) */
  mzmlName(/** @type {string} */ name, /** @type {string[]} */ taken) {
    const base = name.replace(/(\.mzdata)?\.[^./]+$/i, ""), used = new Set(taken.map(n => n.toLowerCase()));
    const free = (/** @type {string} */ n) => !used.has(n.toLowerCase());
    // a sample has no extension: two files with a sample of one name (`Blank`) need a number, or the second one replaces the first
    let out = [base, name].map(n => n + ".mzML").find(free) || "";
    for (let k = 2; !out; k++) if (free(`${base} (${k}).mzML`)) out = `${base} (${k}).mzML`;
    return out;
  },
  /** the File that stands for a sample the engine refused, in the list of the files until `shell.js moduloToMzml` converts it (members: [{ name, blob }]);
   *  `shown`: the file the user dropped, when the stand-in is the whole of it and not one of its samples (an error of the module is told under that name) */
  stand(/** @type {string} */ name, /** @type {Member[]} */ members, /** @type {number} */ c, /** @type {string} */ fam, /** @type {number | null | undefined} */ sampleSize = undefined, /** @type {string | undefined} */ shown = undefined) {
    const f = new File([JSON.stringify({ mzlab: "modulo1" })], name);
    const size = sampleSize != null ? sampleSize : (members.length === 1 ? members[0].blob.size : null);
    Object.defineProperty(f, "mzlabModulo", { value: { members, c, fam, size, shown } });
    return f;
  },
  /** the JSON text of `mzlab-cli file validate --json` for an mzML, from the module `valida` (loaded now, apart from the readers) */
  async valida(/** @type {Blob} */ blob, /** @type {string} */ name) { return /** @type {string} */ ((await ask({ op: "valida", fam: "valida", members: [{ name, blob }] })).text); },
  /** what the module sees in a dataset */
  async probe(/** @type {string} */ fam, /** @type {Member[]} */ members) { return /** @type {Probe} */ ((await ask({ op: "probe", fam, members })).info); },
  /** the mzML of sample `c` of a dataset as a File of OPFS (a Blob without OPFS); `signal` ends the worker, so the conversion stops at once; `opts` = {dad, compression, dadDelay}
   * of «Download .mzML» (`to_mzml_with`; dadDelay: "" off, "auto" or minutes, `file convert --dad-delay`), without it the form of the loading */
  async toMzml(/** @type {string} */ fam, /** @type {Member[]} */ members, /** @type {number} */ c, /** @type {string} */ dest, /** @type {((p: any) => void) | undefined} */ onProgress, /** @type {AbortSignal | undefined} */ signal, /** @type {{ dad: boolean, compression: string, dadDelay?: string } | undefined} */ opts) {
    const r = await written({ op: "toMzml", fam, members, c, dest, cap: engineMb(), ...opts }, onProgress, signal), out = r.file || new Blob(r.parts, { type: "application/xml" });
    // the spectra a truncated file lacked: the converted mzML is whole, so the row of the loading learns it from here (`lr.js` adds it to the index's)
    carryLoss(out, r);
    return out;
  },
  /** the mzPeak archive (or with `fmt` "mgf" the MGF, with "mzml" the mzML written again) of an mzML, called `name` in it, as `toMzml` gives an mzML (the module `valida` writes it: `mzlab-cli file mzpeak`,
   *  `file mgf`, `file mzml`); `onProgress({pc})`; `mzlabLost` of the result counts the broken spectra and chromatograms left out */
  async toMzpeak(/** @type {Blob} */ blob, /** @type {string} */ name, /** @type {string} */ dest, /** @type {((p: any) => void) | undefined} */ onProgress, /** @type {AbortSignal | undefined} */ signal, fmt = "mzpeak") {
    const r = await written({ op: "mzpeak", fmt, fam: "valida", members: [{ name, blob }], dest, cap: engineMb() }, onProgress, signal);
    const out = r.file || new Blob(r.parts, { type: { mgf: "text/plain", mzml: "application/xml" }[fmt] || "application/zip" });
    return Object.assign(out, { mzlabLost: r.lost || 0 });
  },
};
/** @type {any} */ (window).LETTORI_MOD = LETTORI_MOD;
export default LETTORI_MOD;

/** sends a message whose answer is the file `msg.dest` of OPFS (or its parts); `signal` ends the worker, so the writing stops at once and the file goes */
async function written(/** @type {any} */ msg, /** @type {((p: any) => void) | undefined} */ onProgress, /** @type {AbortSignal | undefined} */ signal) {
  if (signal && signal.aborted) throw cancelled();
  const id = ++seq, drop = async () => {
    // the terminated worker may still hold the file for a moment: try again a few times
    for (let k = 0; k < 3; k++) {
      try { const d = await (await navigator.storage.getDirectory()).getDirectoryHandle("mzlab"); await (await d.getDirectoryHandle("conv")).removeEntry(msg.dest); return; } catch (e) { if (/** @type {any} */ (e).name === "NotFoundError") return; await new Promise(r => setTimeout(r, 100 * (k + 1))); }
    }
  };
  // only this request ends: the worker is replaced, and what the others asked of it is asked again of the new one
  const onAbort = () => {
    const mine = wait.get(id), w = worker;
    if (!mine || !w) return;
    w.postMessage({ op: "cancel" }, []); w.terminate(); worker = null;
    wait.delete(id); mine.no(cancelled()); drop();
    if (wait.size) { const nw = start(); for (const [i, p] of wait) nw.postMessage({ ...p.msg, id: i }); }
  };
  if (signal) signal.addEventListener("abort", onAbort, { once: true });
  try { return await ask(msg, onProgress, id); } finally { if (signal) signal.removeEventListener("abort", onAbort); }
}

/** The report can describe damage even when the index lists every scan. */
function reportedLoss(/** @type {string} */ report) {
  try { return report ? JSON.parse(report).losses : null; } catch (_) { return null; }
}

/** what the conversion `r` lost, on the blob it made: the page keeps it with `noteLoss` once the blob has its name in the list */
function carryLoss(/** @type {Blob} */ out, /** @type {any} */ r) {
  const l = reportedLoss(r.report), cause = l && (l.members || l.cause === "warn.file.textCopy") ? String(l.cause || "") : "";
  if (!r.missing && !cause && l?.cause !== "warn.file.truncated" && !/"version":\s*\{/.test(r.report || "")) return;      // a version no real file verified (new-file-watch.js) is told as well
  const short = l && !l.unit && l.read < l.declared ? Math.max(0, (r.done || 0) - l.read) : 0;      // `done` counts every scan written, the report the whole ones
  for (const [key, value] of Object.entries({ mzlabMissing: r.missing, mzlabShort: short, mzlabRead: (r.done || 0) - short, mzlabReport: r.report || "", mzlabCause: cause })) Object.defineProperty(out, key, { value });
}

/** keeps what the conversion of `blob` lost under its name in the list; a whole copy opened under the same name clears what the damaged one left */
function noteLoss(/** @type {string} */ name, /** @type {any} */ blob) {
  for (const [map, v] of /** @type {[Map<string, any>, any][]} */ ([[LETTORI_MOD.missing, blob.mzlabMissing], [LETTORI_MOD.short, blob.mzlabShort], [LETTORI_MOD.read, blob.mzlabRead], [LETTORI_MOD.report, blob.mzlabReport], [LETTORI_MOD.causes, blob.mzlabCause]])) if (v) map.set(name, v); else map.delete(name);
}
