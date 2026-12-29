// @ts-strict
// Finds the files whose format version no real file verified and opens the notice that asks for one (new-file.js, loaded only then). An opened file says it in
// `method/1.warnings` (the entry with a `version`, version_guess.rs) or in the read report of a converted one; a refused file in its error (`err.file.rawVersion`).
// Loaded by shell.js with the first maker's file. A version already asked about stays quiet; the read runs after the page has drawn.
/** @typedef {{ format: string, mark: string, found: string, read_as: string, head?: string }} Version */

/** @type {any} */
const W = window;
const t = (/** @type {string} */ k, /** @type {Record<string, string>} */ p = {}) => (W.I18N ? W.I18N.t(k, p) : k);
const MAX = 20;      // files read in one visit: a batch is almost always of one instrument
const seen = new Set();
let queue = Promise.resolve();

/** the version of an answer that no real file verified, or null @param {string} file @param {any} doc the method/1 document */
export function unverified(file, doc) {
  const w = ((doc || {}).warnings || []).find((/** @type {any} */ x) => x && x.version);
  if (w) return /** @type {Version} */ (w.version);
  try { const v = JSON.parse(W.LETTORI_MOD?.report.get(file) || "null")?.version; return v && v.verified === false ? /** @type {Version} */ (v) : null; } catch (_) { return null; }
}

/** What the notice shows and sends: the version, the model, two sizes and, on request, the header without its text (head.rs); never a name of the file, of a sample or of a person.
 * @param {Version} v @param {{ opened: boolean, bytes: number, instrument?: string, scans?: number, check?: string }} f */
export function novelty(v, f) {
  const size = f.bytes ? `${W.I18N.fix(f.bytes / 1e6, 1)} MB` : "", version = `${v.mark} ${v.found}`;
  /** @type {[string, string | undefined][]} */
  const rows = [[W.APP_NAME, W.MZLAB_VERSION || "?"], [t("newfile.d.format"), `${v.format} ${version}`], [t(f.opened ? "newfile.d.readas" : "newfile.d.tried"), v.read_as],
    [t("newfile.d.check"), f.check], [t("newfile.d.instrument"), f.instrument], [t("newfile.d.scans"), f.scans ? String(f.scans) : ""], [t("newfile.d.size"), size]];
  return { format: v.format, version, opened: f.opened, size, title: `[File] ${v.format} ${version}`, details: /** @type {[string, string][]} */ (rows.filter(r => r[1])), header: v.head || "" };
}

const pending = /** @type {ReturnType<typeof novelty>[]} */ ([]);
let waiting = false;
const key = (/** @type {ReturnType<typeof novelty>} */ n) => `${n.format} ${n.version}`;
/** A version met while a dialog is open waits its turn: one question at a time, each version once. @param {ReturnType<typeof novelty>} n */
function later(n) {
  if (!pending.some(p => key(p) === key(n))) pending.push(n);
  const d = document.querySelector("dialog[open]:not([data-page])");
  if (waiting || !d) return;
  waiting = true;
  d.addEventListener("close", () => { waiting = false; setTimeout(() => { const next = pending.shift(); if (next) ask(next); }, 400); }, { once: true });
}

/** @param {ReturnType<typeof novelty>} n */
async function ask(n) {
  const M = await import("./new-file.js");
  if (M.asked(n)) return;
  if (document.querySelector("dialog[open]:not([data-page])")) return later(n);      // never over another question
  M.open(n, async level => {
    const text = M.body(n) + (level === "header" ? `\n\n${n.header}` : "");
    if (level === "file") {
      // the public form of «Donate this file», filled with the same text: the user attaches the file and submits it on GitHub
      const q = { title: n.title, format: `${n.format} ${n.version}`, message: text };
      window.open(DIAG.OFFER + Object.entries(q).map(([k, v]) => `&${k}=${encodeURIComponent(v)}`).join(""), "_blank", "noopener,noreferrer");
      return t("newfile.form");
    }
    const { FEEDBACK_URL } = await import("./bug-report-testo.js");
    try {
      const r = await fetch(FEEDBACK_URL, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ kind: "suggestion", title: n.title, body: text }) });
      if (r.ok) return t("newfile.sent", { n: String((await r.json()).number) });
    } catch (_) { /* told below */ }
    throw new Error(t("newfile.fail"));
  });
}

/** @param {any} f a file of E.files */
async function look(f) {
  const file = String(f.file).split("#")[0], r = await J(`api/metodo?k=${f.k}`).catch(() => null), doc = (r || {}).method, v = unverified(file, doc);
  if (!v) return;
  const row = ST.files.find((/** @type {any} */ x) => x.name === file) || {}, model = doc?.instrument?.model;
  await ask(novelty(v, { opened: true, bytes: +row.size || 0, instrument: typeof model === "string" ? model : "", scans: row.n_spectra || row.scans || 0 }));
}

function opened() {
  for (const f of E.files) {
    const file = String(f.file).split("#")[0];
    if (f._pre || f.gone || seen.has(file) || seen.size >= MAX) continue;
    seen.add(file); queue = queue.then(() => new Promise(go => setTimeout(go, 1500))).then(() => look(f)).catch(() => {});
  }
}

/** a file refused for its version (shell.js) @param {any} p the parameters of the error @param {number} bytes */
function refused(p, bytes) {
  return ask(novelty({ format: "thermo-raw", mark: "version", found: String(p.version), read_as: String(p.read_as || ""), head: String(p.head || "") }, { opened: false, bytes, check: p.check ? String(p.check) : "" }));
}

if (typeof document !== "undefined") { window.NEWFILE = { refused }; document.addEventListener("filelist", opened); opened(); }
