// @ts-check
// The role words of a lab in the sample metadata table (samples-table.js, fold «Role words of the lab»; docs/agenti/role-words.md): `dark: dc, dk` per role,
// kept in the notebook (NB.roleWords). «Apply words» posts the `model` op with `roles` over the table (the Rust of role_words.rs; on the site the lazy .wasm
// `search`) and writes the role of the files a word matched; its `role_words` log is the evidence shown under the words. Below it, «Suggested from name
// words» asks the `role_suggest` op (docs/agenti/role-lexicon.md) and lists blank, QC and wash suggestions with the word marked; nothing is written until a row is accepted. Lazy (loadScript("m:samples-words.js")).
// RUOLI, EH, NB... are `const`s of classic scripts: global bindings read by name, not properties of window
const t = (/** @type {string} */ k, /** @type {any} */ p) => I18N.t(k, p);
const eh = (/** @type {any} */ s) => EH(s == null ? "" : s);
/** @type {{ before: string, end: number, file: string, role: string, start: number, word: string }[]} the last answer's log */
let log = [];
const words = () => { const w = typeof NB !== "undefined" && NB.roleWords; return w && typeof w === "object" && !Array.isArray(w) ? w : {}; };
// the label of a samples/1 kind (t0 = a sample at 0 minutes, calibration = a standard); a kind the table has no word for shows as it is
const kindLabel = (/** @type {string} */ k) => { const r = k === "calibration" ? "std" : k === "t0" ? "sample" : k; return RUOLI.OPTS.includes(r) ? RUOLI.label(r) : k; };
// the name with the word marked; positions are in characters of the whole name (Rust), not UTF-16 units
function mark(/** @type {{ file: string, start: number, end: number }} */ u) { const c = Array.from(u.file); return `${eh(c.slice(0, u.start).join(""))}<mark>${eh(c.slice(u.start, u.end).join(""))}</mark>${eh(c.slice(u.end).join(""))}`; }
/** @type {{ current: string, decision: string, end: number, file: string, level: string | null, phrase: string | null, reason: string | null, role: string | null, start: number, status: string, subtype: string | null }[] | null} the last suggestions (null: none asked yet) */
let sug = null;
let sugCand = false;
// a wash is a blank of the table (the Data view does not edit `blank_kind`)
const TABLE_ROLE = /** @type {Record<string, string>} */ ({ blank: "blank", qc: "qc", wash: "blank" });
const sugLabel = (/** @type {string} */ r) => (r === "wash" ? t("meta.suggest.wash") : kindLabel(r));
// only the files the table can edit (SAMPLES.files: no MS2-only entries)
const fileOf = (/** @type {string} */ name) => SAMPLES.files().find((/** @type {any} */ f) => f.file === name);
/** the suggestion a click can write: a clear one, for a file whose role is still the default `sample` unless `force` (a click on one row) */
const writable = (/** @type {NonNullable<typeof sug>[0]} */ u, /** @type {boolean} */ force) => { const f = fileOf(u.file); return !!(f && u.decision === "suggest" && u.role && (force || SAMPLES.kindOf(f) === "sample") && SAMPLES.kindOf(f) !== TABLE_ROLE[u.role]); };
function suggestHtml() {
  const rows = (sug || []).filter(u => u.decision !== "none").map((u, i) => {
    const note = u.decision === "suggest" ? t("meta.suggest.use", { role: sugLabel(String(u.role)), phrase: u.phrase || "" }) : t(u.decision === "review" ? "meta.suggest.review" : "meta.suggest.ambiguous");
    const go = writable(u, true) ? ` <button type="button" data-sg="${i}">${t("meta.suggest.accept")}</button>` : "";
    return `<li><span class="cmp-w-name">${mark(u)}</span> ${eh(note)}${go}</li>`;
  }).join("");
  const n = (sug || []).filter(u => writable(u, false)).length;
  const all = n ? `<button type="button" id="cmp-s-all">${eh(t("meta.suggest.all", { n }))}</button>` : "";
  const list = sug ? (rows ? `<ul id="cmp-s-list" class="sm">${rows}</ul>` : `<p class="sm">${t("meta.suggest.none")}</p>`) : "";
  return `<h4>${t("meta.suggest.title")}</h4><p class="sm">${t("meta.suggest.intro")}</p><div class="qq-form"><label><input type="checkbox" id="cmp-s-cand"${sugCand ? " checked" : ""}> ${t("meta.suggest.cand")}</label>
<button type="button" id="cmp-s-run">${t("meta.suggest.run")}</button>${all}</div><div id="cmp-s-msg" class="sm" role="status"></div>${list}`;
}
/** asks the engine for the suggestions of the open files' names @param {HTMLElement} box @param {(b: HTMLElement) => void} paint */
async function suggest(box, paint) {
  save(box); // a word typed while the answer is pending is kept before the repaint
  const names = SAMPLES.files().map((/** @type {any} */ f) => f.file);
  /** @type {any} */
  let a = null;
  try { a = await fetch("api/samples/role_suggest", { method: "POST", body: JSON.stringify({ names, candidates: sugCand }) }).then(r => r.json()); } catch (_) { /* no answer: said below */ }
  if (!a || a.error_key || !Array.isArray(a.suggestions)) { sug = null; paint(box); msg(box, a && a.error_key ? I18N.err(a).message : t("meta.words.fail"), true, "#cmp-s-msg"); return; }
  sug = a.suggestions;
  paint(box);
  const n = (sug || []).filter(u => u.decision !== "none").length;
  msg(box, n ? t("meta.suggest.found", { n }) : t("meta.suggest.none"), !n, "#cmp-s-msg");
}
/** writes the role of the suggestions given (one undo step); a manual role is never touched by «accept all» @param {HTMLElement} box @param {typeof sug} list @param {(b: HTMLElement) => void} paint */
function accept(box, list, paint) {
  const ent = (list || []).map(u => { const f = fileOf(u.file); if (!f || !u.role) return null; const x = SAMPLES_DOC.fields(f); return { file: u.file, role: TABLE_ROLE[u.role], time: x.time, tconf: x.tconf }; }).filter(Boolean);
  if (ent.length) samplesEdit(ent);
  paint(box);
  msg(box, t("meta.suggest.done", { n: ent.length }), !ent.length, "#cmp-s-msg");
}
function html() {
  const w = words();
  const rows = RUOLI.OPTS.map((/** @type {string} */ r) => `<label class="cmp-w-row"><span>${eh(RUOLI.label(r))}</span><input data-w="${r}" size="18" spellcheck="false" value="${eh((w[r] || []).join(", "))}" aria-label="${eh(t("meta.words.of", { role: RUOLI.label(r) }))}"></label>`).join("");
  const li = log.map(u => `<li><span class="cmp-w-name">${mark(u)}</span> ${eh(t("meta.words.use", { role: kindLabel(u.role), before: kindLabel(u.before) }))}</li>`).join("");
  return `<p class="sm">${t("meta.words.intro")}</p><div class="cmp-w-grid">${rows}</div><div class="qq-form"><button type="button" id="cmp-w-apply">${t("meta.words.apply")}</button></div>
<div id="cmp-w-msg" class="sm" role="status"></div><ul id="cmp-w-log" class="sm">${li}</ul>${suggestHtml()}`;
}
/** the words typed, {role: [words]} with only the roles that have some (the Rust checks each word: error.badRoleWord) @param {HTMLElement} box */
function typed(box) {
  /** @type {Record<string, string[]>} */
  const out = {};
  box.querySelectorAll("input[data-w]").forEach(el => { const i = /** @type {HTMLInputElement} */ (el), ws = i.value.split(/[\s,;]+/).filter(Boolean); if (ws.length) out[i.dataset.w || ""] = ws; });
  return out;
}
/** keeps the words with the project @param {HTMLElement} box */
function save(box) { const r = typed(box); if (typeof NB !== "undefined") { NB.roleWords = r; if (typeof nbSave === "function") nbSave(); } return r; }
function msg(/** @type {HTMLElement} */ box, /** @type {string} */ text, /** @type {boolean} */ bad, /** @type {string} */ sel = "#cmp-w-msg") { const m = box.querySelector(sel); if (m) { m.textContent = text; m.classList.toggle("bad", bad); } }
/** posts the words and writes the matched roles (one undo step); `paint` repaints the section @param {HTMLElement} box @param {(b: HTMLElement) => void} paint */
async function apply(box, paint) {
  const roles = save(box);
  if (!Object.keys(roles).length) { log = []; paint(box); msg(box, t("meta.words.none"), true); return; }
  /** @type {any} */
  let a = null;
  try { a = await fetch("api/samples/model", { method: "POST", body: JSON.stringify({ roles, samples: SAMPLES.docNow() }) }).then(r => r.json()); } catch (_) { /* no answer: said below */ }
  if (!a || a.error_key || !Array.isArray(a.role_words)) { msg(box, a && a.error_key ? I18N.err(a).message : t("meta.words.fail"), true); return; }
  const by = new Map(((a.samples && a.samples.samples) || []).map((/** @type {any} */ s) => [s.file, s]));
  const ent = a.role_words.filter((/** @type {any} */ u) => by.has(u.file)).map((/** @type {any} */ u) => { const x = SAMPLES_DOC.fields(by.get(u.file)); return { file: u.file, role: x.role, time: x.time, tconf: x.tconf }; });
  log = a.role_words;
  if (ent.length) samplesEdit(ent);
  paint(box);
  msg(box, ent.length ? t("meta.words.done", { n: ent.length }) : t("meta.words.nomatch"), !ent.length);
}
// the fields of the fold: a word typed is kept at once; «Apply words» or Enter in a field applies them (the section is the parent of the fold)
const boxOf = (/** @type {any} */ el) => { const d = el && el.closest && el.closest("#cmp-words"); return d ? /** @type {HTMLElement} */ (d.parentElement) : null; };
document.addEventListener("change", e => { const el = /** @type {any} */ (e.target), b = boxOf(el); if (b && el.dataset.w) save(b); });
document.addEventListener("click", e => {
  const el = /** @type {any} */ (e.target), b = boxOf(el); if (!b) return;
  if (el.id === "cmp-w-apply") apply(b, SAMPLES.paint);
  else if (el.id === "cmp-s-run") suggest(b, SAMPLES.paint);
  else if (el.id === "cmp-s-all") accept(b, (sug || []).filter(u => writable(u, false)), SAMPLES.paint);
  else if (el.dataset && el.dataset.sg != null && sug) { const u = sug.filter(x => x.decision !== "none")[Number(el.dataset.sg)]; if (u && writable(u, true)) accept(b, [u], SAMPLES.paint); }
});
document.addEventListener("change", e => { const el = /** @type {any} */ (e.target); if (el && el.id === "cmp-s-cand" && boxOf(el)) sugCand = !!el.checked; });
document.addEventListener("keydown", e => { const el = /** @type {any} */ (e.target), b = boxOf(el); if (b && e.key === "Enter" && el.dataset.w) { e.preventDefault(); apply(b, SAMPLES.paint); } });
window.SWORDS = { html, save, apply };
export {};
