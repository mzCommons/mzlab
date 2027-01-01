// @ts-check
// «Edit an MSP library»: a window that lists the records of an MSP file with what is wrong in each, corrects, filters and cleans them, takes the duplicates out and saves a new file.
// Every number and every text comes from the engine (`msp-edit/1`, worker command `mspedit`, the same as `mzlab-cli lib edit`): here are only the choices of the user, written as a plan.
// The file chosen is never changed. «My lab» (libreria-ms1.js) opens and is saved in place.

const G = /** @type {any} */ (globalThis);
const t = (/** @type {string} */ k, /** @type {Record<string, unknown>} */ p = {}) => G.I18N.t(k, p);
const PAGE = 100;

const el = (/** @type {string} */ tag, /** @type {Record<string, any>} */ a = {}, /** @type {(Node | string)[]} */ ...kids) => {
  const n = document.createElement(tag);
  for (const [k, v] of Object.entries(a)) if (k === "text") n.textContent = v; else if (v !== false && v != null) n.setAttribute(k, v === true ? "" : String(v));
  n.append(...kids);
  return n;
};
const input = (/** @type {Record<string, any>} */ a) => /** @type {HTMLInputElement} */ (el("input", a));

// the words of the document, listed one by one so that tools/controlla_i18n.py sees the keys
const FIELDS = () => ({ name: t("lib.edit.f.name"), precursor: t("lib.edit.f.precursor"), adduct: t("lib.edit.f.adduct"), polarity: t("lib.edit.f.polarity"), ce: t("lib.edit.f.ce"), rt: t("lib.edit.f.rt"),
  formula: t("lib.edit.f.formula"), inchikey: "InChIKey", smiles: "SMILES", peaks: t("lib.edit.f.peaks") });
const ISSUES = () => ({ name: t("lib.edit.i.name"), precursor: t("lib.edit.i.precursor"), peaks: t("lib.edit.i.peaks"), count: t("lib.edit.i.count"), order: t("lib.edit.i.order"), polarity: t("lib.edit.i.polarity"),
  polarity_conflict: t("lib.edit.i.conflict"), precursor_off: t("lib.edit.i.off"), inchikey: t("lib.edit.i.inchikey") });
const REASONS = () => ({ dropped: t("lib.edit.w.dropped"), text: t("lib.edit.w.text"), polarity: t("lib.edit.w.polarity"), min_peaks: t("lib.edit.w.minPeaks"), missing: t("lib.edit.w.missing"), duplicate: t("lib.edit.w.duplicate") });
const WHY = () => ({ edit: t("lib.edit.c.edit"), decimal_comma: t("lib.edit.c.comma"), formula: t("lib.edit.c.formula"), adduct: t("lib.edit.c.adduct"), order: t("lib.edit.c.order"), count: t("lib.edit.c.count"), clean: t("lib.edit.c.clean") });
const word = (/** @type {Record<string, string>} */ list, /** @type {string} */ k) => list[k] || k;

/** What a row says of itself: why it is out, what is wrong, what changed. */
function state(/** @type {any} */ r) {
  if (r.status === "removed") return r.duplicate_of ? t("lib.edit.dupOf", { n: r.duplicate_of, score: G.I18N.num(r.similarity, 2) }) : word(REASONS(), r.why);
  const list = r.issues.map((/** @type {string} */ i) => (i === "precursor_off" ? t("lib.edit.expected", { mz: r.expected.toFixed(4) }) : word(ISSUES(), i)));
  const did = [...new Set(r.changes.map((/** @type {any} */ c) => word(WHY(), c.why)))];
  return [...list, ...(did.length ? [t("lib.edit.did", { list: did.join(", ") })] : [])].join("; ");
}

const CSS = `#mspedit[open]{display:flex;flex-direction:column;gap:10px;box-sizing:border-box;width:min(1180px,96vw);max-width:none;height:min(980px,94dvh)}
#mspedit h3{margin:0;flex:1;font-size:calc(16px*var(--tz,1))}#mspedit .top,#mspedit .bar{display:flex;flex-wrap:wrap;gap:6px 14px;align-items:center}
#mspedit .bar label{display:inline-flex;align-items:center;gap:6px;font-size:calc(13px*var(--tz,1))}#mspedit .bar input:not([type=checkbox]){width:auto;margin:0}#mspedit .bar input[type=number]{width:5.5em}
#mspedit .tbl{flex:1 1 200px;min-height:140px;overflow:auto;overscroll-behavior:contain;border:1px solid var(--line);border-radius:6px}#mspedit table{border-collapse:collapse;width:100%;font-size:calc(12.5px*var(--tz,1))}
#mspedit thead th{position:sticky;top:0;background:var(--panel);z-index:1}#mspedit :is(td,th){padding:4px 8px;border-bottom:1px solid var(--line);text-align:left;white-space:nowrap}
#mspedit .num{text-align:right;font-variant-numeric:tabular-nums}#mspedit td.st{white-space:normal;min-width:16em}#mspedit tr.out td{color:var(--muted)}#mspedit tr.sel{background:var(--sel)}
#mspedit td button{max-width:28em;overflow:hidden;text-overflow:ellipsis;text-align:left;border:0;background:none;color:var(--accent);padding:3px 0;cursor:pointer}
#mspedit form{display:grid;grid-template-columns:repeat(auto-fill,minmax(190px,1fr));gap:6px 12px;border-top:1px solid var(--line);padding-top:8px}#mspedit form label{font-size:calc(12px*var(--tz,1))}
#mspedit form input{margin:2px 0 0}#mspedit form .bar{grid-column:1/-1}#mspedit [hidden]{display:none!important}#mspedit p{margin:0}#mspedit .sum{min-height:1.4em}
@media(pointer:coarse){#mspedit :is(button,select,input){min-height:40px}}`;

/** The window: its elements, by the names the functions below use. @param {number} saved the spectra in «My lab» */
function build(saved) {
  const fields = FIELDS(), d = /** @type {HTMLDialogElement} */ (el("dialog", { id: "mspedit", "aria-labelledby": "mspedit-t" }, el("style", { text: CSS })));
  const pick = el("button", { type: "button", class: "go", text: t("lib.edit.pick"), autofocus: true }), lab = el("button", { type: "button", text: t("lib.edit.lab", { n: saved }), hidden: !saved });
  const chooser = input({ type: "file", accept: ".msp,.txt", hidden: true }), name = el("strong", {}), close = el("button", { type: "button", class: "x", title: t("common.close"), "aria-label": t("common.close"), text: "×" });
  const fix = input({ type: "checkbox", id: "mspedit-fix", checked: true }), dup = input({ type: "checkbox", id: "mspedit-dup" });
  const choice = (/** @type {string} */ id, /** @type {string[][]} */ list) => { const s = /** @type {HTMLSelectElement} */ (el("select", { id })); for (const [v, label] of list) s.add(new Option(label, v)); return s; };
  const pol = choice("mspedit-pol", [["", t("lib.edit.any")], ["positive", "ESI+"], ["negative", "ESI−"]]);
  const show = choice("mspedit-show", [["all", t("lib.edit.show.all")], ["issues", t("lib.edit.show.issues")], ["changed", t("lib.edit.show.changed")], ["removed", t("lib.edit.show.removed")]]);
  const least = input({ type: "number", id: "mspedit-min", min: 0, max: 1000, step: 1, value: 0 }), rel = input({ type: "number", id: "mspedit-rel", min: 0, max: 100, step: "any", value: 0 });
  const find = input({ type: "search", id: "mspedit-find", placeholder: t("lib.edit.find"), "aria-label": t("lib.edit.find"), autocomplete: "off" });
  const sum = el("p", { class: "sm sum", role: "status" }), body = el("tbody"), form = /** @type {HTMLFormElement} */ (el("form", { hidden: true }));
  const box = el("div", { class: "tbl", tabindex: 0, role: "region", "aria-label": t("lib.edit.records") }, el("table", {}, el("thead", {}, el("tr", {},
    ...["#", fields.name, "m/z", fields.adduct, fields.polarity, fields.formula, fields.ce, fields.peaks, t("lib.edit.state")].map((text, i) => el("th", { scope: "col", class: i === 0 || i === 2 || i === 7 ? "num" : false, text })))), body));
  const prev = el("button", { type: "button", text: t("lib.edit.prev") }), next = el("button", { type: "button", text: t("lib.edit.next") }), where = el("span", { class: "sm" });
  const save = el("button", { type: "button", class: "go", text: t("lib.edit.save") }), add = el("button", { type: "button", text: t("lib.edit.add"), title: t("lib.edit.add.tip") });
  const copy = el("button", { type: "button", text: t("lib.edit.save"), hidden: true });
  const label = (/** @type {string} */ text, /** @type {Node} */ field, tip = "") => el("label", { title: tip || false }, field, " ", text);
  const work = el("div", { hidden: true, style: "display:contents" }, el("div", { class: "bar" }, label(t("lib.edit.fix"), fix, t("lib.edit.fix.tip")), label(t("lib.edit.dup"), dup, t("lib.edit.dup.tip")),
    el("label", {}, `${fields.polarity} `, pol), el("label", {}, `${t("lib.edit.minPeaks")} `, least), el("label", {}, `${t("lib.edit.minRel")} `, rel)),
  el("div", { class: "bar" }, el("label", {}, `${t("lib.edit.show")} `, show), find, sum), box, form, el("div", { class: "bar" }, prev, where, next, el("span", { style: "flex:1" }), add, copy, save));
  d.append(el("div", { class: "top" }, el("h3", { id: "mspedit-t", text: t("lib.edit.title") }), close), el("div", { class: "bar" }, pick, lab, chooser, name), el("p", { class: "sm muted", id: "mspedit-note", text: t("lib.edit.note") }), work);
  return { d, fields, pick, lab, chooser, name, close, fix, dup, pol, show, least, rel, find, sum, body, form, prev, next, where, save, add, copy, work };
}

/** @typedef {{ call: (cmd: string, payload?: Record<string, any>) => Promise<any>, saveBlob: (b: Blob, name: string) => void, lab: { count: () => number, file: () => File, save: (texts: string[], rows: any[]) => Promise<void> }, changed: () => void }} Host
 *  the call of the library window to its worker, the download of the page, the «My lab» library, what to do when a library was added */
/** @typedef {{ h: Host, ui: ReturnType<typeof build>, cur: { file: File, id: number, lab: boolean } | null, from: number, serial: number, picked: number, dirty: boolean | "warned", sets: Map<number, Map<string, string>>, drop: Set<number> }} Editor
 *  the file open, the first row shown, the number of the last request, the record in the form, edits not saved, the edits and the records left out */

const number = (/** @type {HTMLInputElement} */ i) => (i.validity.valid ? i.valueAsNumber || 0 : 0);
/** Asks the engine for the rows `rows` of the library as the choices leave it; `text` also for its text. */
const ask = (/** @type {Editor} */ e, /** @type {Record<string, any>} */ rows, text = false) => {
  const { fix, dup, pol, least, rel } = e.ui;
  const plan = JSON.stringify({ fix: fix.checked, duplicates: dup.checked, drop: [...e.drop], set: [...e.sets].flatMap(([record, m]) => [...m].map(([field, value]) => ({ record, field, value }))),
    filter: { polarity: pol.value, min_peaks: Math.round(number(least)) }, peaks: { min_rel: number(rel) }, rows });
  return e.h.call("mspedit", { file: e.cur?.file, id: e.cur?.id, plan, text });
};
const failed = (/** @type {Editor} */ e, /** @type {any} */ x) => { e.ui.sum.textContent = x?.message || String(x); };

async function run(/** @type {Editor} */ e) {
  if (!e.cur) return;
  const mine = ++e.serial;
  try {
    const doc = JSON.parse((await ask(e, { from: e.from, n: PAGE, show: e.ui.show.value, text: e.ui.find.value })).doc);
    if (mine !== e.serial || !e.ui.d.isConnected) return;
    if (e.from && e.from >= doc.matching) { e.from = 0; run(e); return; }
    draw(e, doc);
  } catch (x) { if (mine === e.serial) failed(e, x); }
}

function draw(/** @type {Editor} */ e, /** @type {any} */ doc) {
  const { body, form, sum, where, prev, next, save, add, copy } = e.ui;
  const n = (/** @type {number} */ v) => G.I18N.num(v), out = doc.records - doc.kept, wrong = Object.entries(doc.issues).map(([k, v]) => `${word(ISSUES(), k)} ${n(/** @type {number} */ (v))}`);
  sum.textContent = [t("lib.edit.sum", { n: n(doc.records), kept: n(doc.kept), changed: n(doc.changed), out: n(out) }), wrong.length ? t("lib.edit.wrong", { list: wrong.join(", ") }) : ""].join(" ");
  body.replaceChildren(...doc.rows.map((/** @type {any} */ r) => {
    const b = el("button", { type: "button", text: r.name || t("lib.edit.noName"), title: r.name });
    b.onclick = () => { edit(e, r); form.querySelector("input")?.focus(); };
    const tr = el("tr", { class: [r.status === "removed" ? "out" : "", r.record === e.picked ? "sel" : ""].join(" ").trim() || false, "data-record": r.record }, el("td", { class: "num", text: String(r.record) }), el("td", {}, b),
      el("td", { class: "num", text: r.precursor == null ? "" : r.precursor.toFixed(4) }), ...[r.adduct, r.polarity === "positive" ? "+" : r.polarity === "negative" ? "−" : "", r.formula, r.ce].map(text => el("td", { text })),
      el("td", { class: "num", text: String(r.peaks) }), el("td", { class: "st", text: state(r) }));
    if (r.record === e.picked && !form.contains(document.activeElement)) edit(e, r);
    return tr;
  }));
  where.textContent = doc.matching ? t("lib.edit.range", { a: n(e.from + 1), b: n(e.from + doc.rows.length), n: n(doc.matching) }) : t("lib.edit.none");
  prev.toggleAttribute("disabled", e.from === 0); next.toggleAttribute("disabled", e.from + PAGE >= doc.matching);
  for (const b of [save, add, copy]) b.toggleAttribute("disabled", doc.kept === 0);
}

/** The fields of one record under the table. */
function edit(/** @type {Editor} */ e, /** @type {any} */ r) {
  const { body, form, fields } = e.ui, record = r.record;
  e.picked = record;
  body.querySelectorAll("tr").forEach(tr => tr.classList.toggle("sel", tr.dataset.record === String(record)));
  const own = /** @type {Record<string, string>} */ ({ ...r, precursor: r.precursor ?? "", rt: r.rt ?? "", polarity: r.polarity });
  const inputs = Object.entries(fields).filter(([k]) => k !== "peaks").map(([k, text]) => {
    const i = input({ name: k, value: own[k] ?? "", autocomplete: "off", spellcheck: "false", placeholder: k === "precursor" && r.expected ? r.expected.toFixed(5) : false });
    return { k, i, node: el("label", {}, text, i) };
  });
  const ok = el("button", { type: "submit", class: "go", text: t("lib.edit.apply") }), kill = el("button", { type: "button", text: e.drop.has(record) ? t("lib.edit.restore") : t("lib.edit.drop") });
  const undo = el("button", { type: "button", text: t("lib.edit.undo"), hidden: !e.sets.has(record) }), hide = el("button", { type: "button", text: t("lib.edit.done") });
  form.replaceChildren(...inputs.map(x => x.node), el("div", { class: "bar" }, ok, kill, undo, hide));
  form.hidden = false;
  form.onsubmit = x => {
    x.preventDefault();
    const m = e.sets.get(record) || new Map();
    for (const { k, i } of inputs) if (i.value !== String(own[k] ?? "")) m.set(k, i.value);
    if (m.size) { e.sets.set(record, m); e.dirty = true; }
    body.querySelector("tr.sel button")?.scrollIntoView({ block: "nearest" }); refresh(e);
  };
  kill.onclick = () => { if (!e.drop.delete(record)) e.drop.add(record); e.dirty = true; refresh(e); };
  undo.onclick = () => { e.sets.delete(record); refresh(e); };
  hide.onclick = () => { const b = /** @type {HTMLElement | null} */ (body.querySelector("tr.sel button")); stop(e); b?.focus(); };
}
const stop = (/** @type {Editor} */ e) => { e.ui.form.hidden = true; e.ui.form.replaceChildren(); e.picked = 0; };
/** After a change of one record: its form shows what the engine now says. */
const refresh = (/** @type {Editor} */ e) => {
  const form = e.ui.form; /** @type {HTMLElement | null} */ (document.activeElement)?.blur();
  run(e).then(() => { if (!form.hidden) /** @type {HTMLElement | null} */ (form.querySelector("button"))?.focus(); });
};

async function load(/** @type {Editor} */ e, /** @type {File} */ file, own = false) {
  const { fix, dup, pol, find, least, rel, show, name, save, add, copy, work, body, sum } = e.ui;
  if (e.dirty) {
    e.dirty = true;
    if (!await G.yesno(t("lib.edit.replace"))) return;
  }
  e.cur = { file, id: Date.now(), lab: own }; e.from = 0; e.sets.clear(); e.drop.clear(); e.dirty = false; stop(e);
  // the choices made for another file do not thin out this one
  fix.checked = true; dup.checked = false; pol.value = find.value = ""; least.value = rel.value = "0"; show.value = "all";
  name.textContent = own ? t("lib.edit.labName") : file.name; save.textContent = own ? t("lib.edit.saveLab") : t("lib.edit.save"); add.hidden = own; copy.hidden = !own;
  /** @type {HTMLElement} */ (e.ui.d.querySelector("#mspedit-note")).textContent = t(own ? "lib.edit.noteLab" : "lib.edit.note");
  work.hidden = false; body.replaceChildren(); sum.textContent = t("lib.edit.reading");
  await run(e);
}

/** The buttons that write the library as the plan leaves it: a new file, «My lab» in place (or a copy of it as a file, it lives only in the browser), one more library. */
function outputs(/** @type {Editor} */ e) {
  const { h, ui: { save, add, copy, sum } } = e, outName = () => `${(e.cur?.file.name || "library").replace(/\.[^.]*$/, "")} edited.msp`;
  const result = async () => {
    const r = await ask(e, { show: "all" }, true);
    return { rows: JSON.parse(r.doc).rows.filter((/** @type {any} */ x) => x.status !== "removed"), blob: /** @type {Blob} */ (r.blob) };
  };
  save.onclick = async () => {
    try {
      const r = await result();
      if (e.cur?.lab) { await h.lab.save((await r.blob.text()).trimEnd().split("\n\n"), r.rows); h.changed(); } else h.saveBlob(r.blob, outName());
      e.dirty = false; sum.textContent = t("lib.edit.saved", { n: G.I18N.num(r.rows.length) });
    } catch (x) { failed(e, x); }
  };
  copy.onclick = async () => {
    try { h.saveBlob((await result()).blob, "My lab copy.msp"); } catch (x) { failed(e, x); }      // not the name of «My lab»: read back, it is a library of its own
  };
  add.onclick = async () => {
    try {
      const r = await result(); sum.textContent = t("lib.edit.reading");
      await h.call("add", { file: new File([r.blob], outName(), { type: "text/plain" }) });
      e.dirty = false; sum.textContent = t("lib.edit.added", { name: outName() }); h.changed();
    } catch (x) { failed(e, x); }
  };
}

/** @param {Host} h */
export function openEditor(h) {
  document.getElementById("mspedit")?.remove();
  const ui = build(h.lab.count()), { d, pick, lab, chooser, close, show, find, prev, next, sum } = ui;
  const /** @type {Editor} */ e = { h, ui, cur: null, from: 0, serial: 0, picked: 0, dirty: false, sets: new Map(), drop: new Set() };
  pick.onclick = () => chooser.click();
  chooser.onchange = () => { const f = chooser.files?.[0]; chooser.value = ""; if (f) load(e, f); };
  lab.onclick = () => load(e, h.lab.file(), true);
  for (const c of [ui.fix, ui.dup, ui.pol, ui.least, ui.rel]) c.onchange = () => { e.dirty = true; run(e); };
  let wait = 0;
  show.onchange = () => { e.from = 0; run(e); };
  find.oninput = () => { clearTimeout(wait); wait = window.setTimeout(() => { e.from = 0; run(e); }, 200); };
  prev.onclick = () => { e.from = Math.max(0, e.from - PAGE); run(e); };
  next.onclick = () => { e.from += PAGE; run(e); };
  outputs(e);
  // edits not saved: the first request to close says so, the second one closes
  const stay = () => {
    if (e.dirty !== true) return false;
    e.dirty = "warned";
    sum.textContent = t("lib.edit.unsaved");
    return true;
  };
  close.onclick = () => { if (!stay()) d.close(); };
  d.oncancel = x => { if (x.target === d && stay()) x.preventDefault(); };
  d.onclose = () => { e.serial++; h.call("mspedit").catch(() => {}); d.remove(); };
  d.ondragover = x => x.preventDefault();
  d.ondrop = x => { x.preventDefault(); x.stopPropagation(); const f = x.dataTransfer?.files[0]; if (f) load(e, f); };
  document.body.append(d);
  d.showModal();
  return d;
}
