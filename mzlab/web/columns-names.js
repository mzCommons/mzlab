// @ts-check
// «From file names» in the Columns dialog (columns-samples.js, COLS): the `name_preview` op (docs/agenti/role-lexicon.md; the Rust of samples/name_preview.rs, on the site the lazy .wasm `search`)
// says which fields of the file names it can read with the span that decided each. Only replicate, series, concentration and the identifiers a word labels (batch, plate, well, vial, run) are offered here: role and time have their own place in the table.
// A field is a column offer with its coverage and two examples. «Add column» fills the EMPTY cells of the files that matched (a value typed by hand is never replaced); the cells filled are
// dashed until edited (NB.sampleCols.src); «Not now» hides an offer (NB.sampleCols.dis) and «Show» brings it back; one «Undo» takes the last add back. No second parser. Lazy (loadScript("m:columns-names.js")).
// «Name pattern»: a lab writes its own template (`{series}_{plate}_t{time}min_r{replicate}`), kept in NB.sampleCols.pat; the `model` op of samples/1 (samples/model.rs, the same route on site, app and CLI)
// reads it and gives each field with its span. A field the pattern read replaces the suggestion for that file, a field it did not read keeps the suggestion, a file it did not match is listed and left as it was.
// RUOLI, EH, NB, ST... are `const`s of classic scripts: global bindings read by name, not properties of window
const t = (/** @type {string} */ k, /** @type {any} */ p) => I18N.t(k, p);
const eh = (/** @type {any} */ s) => EH(s == null ? "" : s);
/** @typedef {{ field: string, rule: string, span: [number, number] | null, status: string, unit: string | null, value: string }} Field */
/** @typedef {{ key: string, id: string, hits: { file: string, f: Field }[], unit: string, left: number }} Offer */
/** the column each offered field goes to: a preset (Replicate, Batch, Vial / position) or a custom column of this module (the id keeps the column through renames) */
const COLID = /** @type {Record<string, string>} */ ({ replicate: "rep", batch: "batch", vial: "vial", matrix: "matrix", note: "note", series: "n_series", concentration: "n_conc", plate: "n_plate", well: "n_well", run: "n_run" });
const PRESET = new Set(["rep", "batch", "vial", "matrix", "note"]);
const ORDER = ["series", "concentration", "replicate", "batch", "plate", "well", "vial", "run"];
// a pattern group the table reads elsewhere (time, role, polarity) or that is only a helper of another one (the unit, the injection order) is not offered as a column
const SKIP = new Set(["time", "time_unit", "kind", "polarity", "concentration_unit", "injection_order"]);
/** the groups of the pattern beyond the fields above, in the order they were written: each is a column named after the group */
let extra = /** @type {string[]} */ ([]);
const keys = () => [...ORDER, ...extra];
const colId = (/** @type {string} */ k) => COLID[k] || "n_" + k;
// keys are literal for the i18n check
const fname = (/** @type {string} */ k) => ({ replicate: t("load.cols.n.f.replicate"), series: t("load.cols.n.f.series"), concentration: t("load.cols.n.f.concentration"), batch: t("load.cols.n.f.batch"), plate: t("load.cols.n.f.plate"), well: t("load.cols.n.f.well"), vial: t("load.cols.n.f.vial"), run: t("load.cols.n.f.run") })[k] || (k.charAt(0).toUpperCase() + k.slice(1)).replace(/_/g, " ");
/** @type {{ file: string, fields: Field[] }[] | null} the last answer (null: none yet) */
let pv = null;
/** @type {string | null} the notebook as it was before the last add (the one undo step) */
let before = null;
let note = "";
/** @type {{ total: number, matched: number, unmatched: string[], error: boolean } | null} what the pattern did with the open files (null: no pattern) */
let pinfo = null;
/** the text in the pattern box, kept across a repaint; null: the saved pattern */
let draft = /** @type {string | null} */ (null);

const api = () => /** @type {any} */ (window.COLS).api;
const hasValue = (/** @type {string} */ file, /** @type {string} */ id) => { const v = (api().values()[file] || {})[id]; return v !== undefined && v !== ""; };
/** the name with the span marked; positions are in characters of the whole name (Rust), not UTF-16 units */
function mark(/** @type {string} */ name, /** @type {[number, number] | null} */ sp) {
  if (!sp) return eh(name);
  const c = Array.from(name);
  return `${eh(c.slice(0, sp[0]).join(""))}<mark>${eh(c.slice(sp[0], sp[1]).join(""))}</mark>${eh(c.slice(sp[1]).join(""))}`;
}
/** the offers of the answer: a field read from at least half of the files (or from all of them), one unit for a concentration @returns {{ shown: Offer[], few: Offer[] }} */
function offers() {
  const N = (pv || []).length, dis = new Set(api().st().dis), shown = /** @type {Offer[]} */ ([]), few = /** @type {Offer[]} */ ([]);
  for (const key of keys()) {
    let hits = (pv || []).map(p => ({ file: p.file, f: /** @type {Field | undefined} */ (p.fields.find(x => x.field === key)) })).filter(h => h.f && h.f.value !== "");
    let unit = "", left = 0;
    if (key === "concentration" && hits.length) {
      // the most common unit; a file with another unit is left out and counted, never converted here
      const by = new Map();
      hits.forEach(h => by.set(h.f?.unit || "", (by.get(h.f?.unit || "") || 0) + 1));
      unit = [...by.entries()].sort((a, b) => b[1] - a[1] || (a[0] < b[0] ? -1 : 1))[0][0];
      const keep = hits.filter(h => (h.f?.unit || "") === unit);
      left = hits.length - keep.length; hits = keep;
    }
    if (!hits.length || dis.has(key)) continue;
    const o = /** @type {Offer} */ ({ key, id: colId(key), hits: /** @type {any} */ (hits), unit, left });
    (hits.length * 2 >= N ? shown : few).push(o);
  }
  return { shown, few };
}
/** one example: the name with the span marked, and the value read */
const example = (/** @type {Offer} */ o, /** @type {{ file: string, f: Field }} */ h) => `<span class="cn-eg"><span class="cn-name">${mark(h.file, h.f.span)}</span> → ${eh(h.f.value)}</span>`;
function offerHtml(/** @type {Offer} */ o, /** @type {boolean} */ canAdd) {
  const on = api().st().on.includes(o.id), todo = o.hits.filter(h => !hasValue(h.file, o.id)).length;
  const first = o.hits[0], other = o.hits.find(h => h.f.value !== first.f.value);
  const egs = [first, other].filter(Boolean).map(h => example(o, /** @type {any} */ (h))).join("");
  const name = fname(o.key) + (o.unit ? ` (${o.unit})` : "");
  const btn = !canAdd ? `<span class="muted sm">${eh(t("load.cols.n.few"))}</span>`
    : on && !todo ? `<span class="muted sm">${eh(t("load.cols.n.done"))}</span>`
    : `<button type="button" class="sec sm" data-cnadd="${eh(o.key)}">${eh(on ? t("load.cols.n.fill") : t("load.cols.n.add"))}</button>`;
  const left = o.left ? `<div class="muted sm">${eh(t("load.cols.n.left", { n: o.left, unit: o.unit || "—" }))}</div>` : "";
  const rule = o.hits.every(h => h.f.rule === "template") ? ` <span class="cn-rule sm">${eh(t("load.cols.n.rule"))}</span>` : "";
  return `<li class="colsname"><div class="cn-top"><b>${eh(name)}</b>${rule} <span class="muted sm">${eh(t("load.cols.n.cov", { n: o.hits.length, total: (pv || []).length }))}</span> ${btn}
<button type="button" class="sec sm" data-cndis="${eh(o.key)}" aria-label="${eh(t("load.cols.n.dismiss.of", { name: fname(o.key) }))}">${eh(t("load.cols.n.dismiss"))}</button></div>
<div class="cn-egs sm">${egs}</div>${left}</li>`;
}
const EXAMPLE = "{series}_{plate}_t{time}min_r{replicate}";
/** the pattern box, what the pattern did with the files and the files it did not match */
function patternHtml() {
  const saved = api().st().pat, val = draft === null ? saved : draft;
  const clear = saved ? ` <button type="button" class="sec sm" data-cnpatclear>${eh(t("load.cols.n.pat.clear"))}</button>` : "";
  let msg = "";
  if (pinfo && pinfo.error) msg = `<p class="sm cn-bad" id="cn-pat-msg" role="alert">${eh(t("load.cols.n.pat.bad"))}</p>`;
  else if (pinfo) {
    const miss = pinfo.unmatched.length ? ` ${eh(t("load.cols.n.pat.miss", { names: pinfo.unmatched.slice(0, 3).join(", ") + (pinfo.unmatched.length > 3 ? "…" : "") }))}` : "";
    msg = `<p class="sm" id="cn-pat-msg" role="status">${eh(t("load.cols.n.pat.matched", { n: pinfo.matched, total: pinfo.total }))}${miss}</p>`;
  }
  return `<form class="cn-pat" data-cnform><label for="cn-pat-in"><b>${eh(t("load.cols.n.pat.label"))}</b></label>
<input id="cn-pat-in" type="text" value="${eh(val)}" placeholder="${eh(EXAMPLE)}" spellcheck="false" autocomplete="off" autocapitalize="off" aria-describedby="cn-pat-hint">
<button type="submit" class="sec sm">${eh(t("load.cols.n.pat.read"))}</button>${clear}</form><p class="muted sm" id="cn-pat-hint">${eh(t("load.cols.n.pat.hint", { example: EXAMPLE }))}</p>${msg}`;
}
/** the body of the fold, from the last answer */
function html() {
  if (pv === null) return `<p class="sm" role="status">${eh(note || t("load.cols.n.wait"))}</p>`;
  const { shown, few } = offers(), dis = api().st().dis.filter((/** @type {string} */ k) => keys().includes(k)).length;
  const list = shown.map(o => offerHtml(o, true)).concat(few.map(o => offerHtml(o, false))).join("");
  const tail = [dis ? `<button type="button" class="sec sm" data-cnrestore>${eh(t("load.cols.n.restore", { n: dis }))}</button>` : "", before !== null ? `<button type="button" class="sec sm" data-cnundo>${eh(t("load.cols.n.undo"))}</button>` : ""].join(" ");
  return `<p class="sm">${eh(t("load.cols.n.intro"))}</p>${patternHtml()}${list ? `<ul class="colsnames">${list}</ul>` : `<p class="sm">${eh(t("load.cols.n.none"))}</p>`}
<div class="cn-foot">${tail}<span class="sm" id="colsn-msg" role="status">${eh(note)}</span></div>`;
}
/** the fields one `model` answer gives for one file: the text of each span, a concentration with its unit @param {string} file @param {{ field: string, start: number, end: number }[]} pos @returns {Field[]} */
function templateFields(file, pos) {
  const c = Array.from(file), text = (/** @type {{ start: number, end: number }} */ q) => c.slice(q.start, q.end).join("");
  const unit = pos.find(q => q.field === "concentration_unit");
  return pos.filter(q => !SKIP.has(q.field)).map(q => {
    const v = text(q);
    return { field: q.field, rule: "template", span: /** @type {[number, number]} */ ([q.start, q.end]), status: "rule", unit: q.field === "concentration" && unit ? text(unit) : null, value: q.field === "concentration" ? v.replace(",", ".") : v };
  });
}
/** puts the lab's pattern over the suggestions: its fields replace the suggestion of that field in the files it matched, the other fields and the other files keep theirs */
async function overlay(/** @type {string[]} */ names) {
  const pat = api().st().pat.trim();
  extra = []; pinfo = null;
  if (!pat || !pv) return;
  /** @type {any} */
  let a = null;
  try { a = await fetch("api/samples/model", { method: "POST", body: JSON.stringify({ model: pat, files: names.map(name => ({ name, sha256: "", kind: "" })) }) }).then(r => r.json()); } catch (_) { /* said below */ }
  if (!a || a.error_key || !Array.isArray(a.positions)) { pinfo = { total: names.length, matched: 0, unmatched: [], error: true }; return; }
  const un = new Set(a.unmatched || []);
  pv = pv.map((p, i) => {
    const mine = un.has(i) ? [] : templateFields(p.file, a.positions[i] || []), got = new Set(mine.map(f => f.field));
    mine.forEach(f => { if (!ORDER.includes(f.field) && !extra.includes(f.field)) extra.push(f.field); });
    return mine.length ? { file: p.file, fields: p.fields.filter(f => !got.has(f.field)).concat(mine) } : p;
  });
  pinfo = { total: names.length, matched: names.length - un.size, unmatched: [...un].map(i => names[/** @type {number} */ (i)]), error: false };
}
/** asks the engine for the open files' names and draws the fold @param {HTMLElement} body */
async function ask(body) {
  const names = ST.files.map((/** @type {{ name: string }} */ f) => f.name);
  /** @type {any} */
  let a = null;
  try { a = await fetch("api/samples/name_preview", { method: "POST", body: JSON.stringify({ names }) }).then(r => r.json()); } catch (_) { /* no answer: said below */ }
  if (!a || a.error_key || !Array.isArray(a.previews)) { pv = null; note = a && a.error_key ? I18N.err(a).message : t("load.cols.n.fail"); }
  else { pv = a.previews; note = ""; await overlay(names); }
  if (!body.dataset.cnbound) {
    body.dataset.cnbound = "1";
    body.addEventListener("input", ev => { const el = /** @type {HTMLInputElement} */ (ev.target); if (el.id === "cn-pat-in") draft = el.value; });
    body.addEventListener("submit", ev => { ev.preventDefault(); setPattern(body, draft === null ? api().st().pat : draft); });
  }
  if (body.isConnected) body.innerHTML = html();
}
/** keeps the pattern in the notebook and reads the names again; an empty text takes it away @param {HTMLElement} body @param {string} text */
function setPattern(body, text) {
  const s = api().st();
  api().save({ ...s, pat: text.trim() }); draft = null;
  const d = body.closest("dialog"), nw = d && d.querySelector("#colsnew");
  if (d && !(nw instanceof HTMLInputElement && nw.value)) delete d.dataset.dirty;          // the pattern is saved: closing does not ask
  note = ""; pv = null; body.innerHTML = html();
  void ask(body).then(() => { const m = body.querySelector("#cn-pat-in"); if (m instanceof HTMLElement && document.activeElement === document.body) m.focus(); });
}
/** @param {HTMLElement} body @param {string} key */
function add(body, key) {
  const o = offers().shown.find(x => x.key === key);
  if (!o) return;
  const s = api().st(), snap = JSON.stringify([NB.sampleCols, NB.sampleEx]);
  const isNum = key === "concentration";
  const custom = PRESET.has(o.id) || s.custom.some((/** @type {{ id: string }} */ c) => c.id === o.id) ? s.custom : [...s.custom, { id: o.id, name: fname(key), type: isNum ? "number" : "text", unit: o.unit }];
  const on = s.on.includes(o.id) ? s.on : [...s.on, o.id];
  const all = { ...api().values() }, src = { ...s.src }, mine = new Set(src[o.id] || []);
  let n = 0;
  for (const h of o.hits) {
    if (hasValue(h.file, o.id)) continue;
    all[h.file] = { ...(all[h.file] || {}), [o.id]: isNum ? Number(h.f.value) : h.f.value };
    mine.add(h.file); n++;
  }
  NB.sampleEx = all; src[o.id] = [...mine];
  api().save({ ...s, custom, on, src });
  before = snap; note = t("load.cols.n.added", { name: fname(key), n });
  body.innerHTML = html(); api().redraw();
}
/** puts the notebook back as it was before the last add @param {HTMLElement} body */
function undo(body) {
  if (before === null) return;
  const [cols, ex] = JSON.parse(before);
  NB.sampleEx = ex; api().save(cols); before = null; note = t("load.cols.n.undone");
  body.innerHTML = html(); api().redraw();
}
/** hides (or with no key, shows again) the offers @param {HTMLElement} body @param {string} [key] */
function dismiss(body, key) {
  const s = api().st();
  api().save({ ...s, dis: key ? [...s.dis, key] : s.dis.filter((/** @type {string} */ k) => !keys().includes(k)) });
  note = ""; body.innerHTML = html();
}
/** the clicks of the fold; true when one was ours @param {HTMLElement} body @param {HTMLElement} el */
function click(body, el) {
  const b = /** @type {HTMLElement | null} */ (el.closest("button"));
  if (!b) return false;
  if (b.dataset.cnadd) add(body, b.dataset.cnadd);
  else if (b.dataset.cndis) dismiss(body, b.dataset.cndis);
  else if (b.dataset.cnrestore !== undefined) dismiss(body);
  else if (b.dataset.cnundo !== undefined) undo(body);
  else if (b.dataset.cnpatclear !== undefined) setPattern(body, "");
  else return false;
  return true;
}
window.CNAMES = { ask, click, html, offers };
export {};
