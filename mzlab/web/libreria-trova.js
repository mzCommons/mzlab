// @ts-check
// «Find in installed libraries» of the Library window: a name, formula, InChIKey or precursor m/z looked up in the metadata of every installed library at once
// (the `find` command of the library worker, `lib-find/1`, the same function as `mzlab-cli lib find`). Peaks are never read. A compound that two libraries both carry
// is flagged, so a duplicate is not counted twice by mistake. Results are candidates from the libraries, never an identification.

const G = /** @type {any} */ (globalThis);
const t = (/** @type {string} */ k, /** @type {Record<string, unknown>} */ p = {}) => G.I18N.t(k, p);

const el = (/** @type {string} */ tag, /** @type {Record<string, any>} */ a = {}, /** @type {(Node | string)[]} */ ...kids) => {
  const n = document.createElement(tag);
  for (const [k, v] of Object.entries(a)) if (k === "text") n.textContent = v; else if (v !== false && v != null) n.setAttribute(k, v === true ? "" : String(v));
  n.append(...kids);
  return n;
};

/** The fields that can be searched, with their words (listed one by one so that tools/controlla_i18n.py sees the keys). */
const BY = () => ({ auto: t("lib.find.by.auto"), name: t("lib.find.by.name"), formula: t("lib.find.by.formula"), inchikey: t("lib.find.by.inchikey"), mz: t("lib.find.by.mz") });
const COL = () => ({ name: t("lib.find.col.name"), formula: t("lib.find.col.formula"), charge: t("lib.find.col.charge"), adduct: t("lib.find.col.adduct"), mz: t("lib.find.col.mz"), inchikey: t("lib.find.col.inchikey"), library: t("lib.find.col.library"), accession: t("lib.find.col.accession") });

/** Workers attach a key and parameters directly. Engine replies may encode them as JSON. */
function failure(/** @type {any} */ e) {
  let key = e?.key, params = e?.params;
  if (!key) {
    try {
      const reply = JSON.parse(String(e?.message || e));
      key = reply.error_key;
      params = reply.params;
    } catch (_) { /* plain error */ }
  }
  if ((key === "lib.err.engineStopped" || key === "lib.err.needWasm") && !String(params?.detail ?? "").trim()) {
    return t("lib.err.engineUnavailable");
  }
  return t(key || "lib.err.io", params || {});
}

/** @param {HTMLElement} box @param {(cmd: string, payload?: Record<string, any>) => Promise<any>} call the call of the library window to its worker */
export function mount(box, call) {
  box.replaceChildren();
  const q = /** @type {HTMLInputElement} */ (el("input", { type: "search", id: "lib-find-q", autocomplete: "off", spellcheck: "false", maxlength: "200", required: true }));
  const by = /** @type {HTMLSelectElement} */ (el("select", { id: "lib-find-by" }));
  for (const [k, label] of Object.entries(BY())) by.add(new Option(label, k));
  const go = el("button", { type: "submit", class: "go", text: t("lib.find.go") });
  const out = el("div", { "aria-live": "polite" });
  const form = el("form", { class: "lib-row", style: "display:flex;flex-wrap:wrap;gap:8px;align-items:end" },
    el("label", {}, t("lib.find.what"), " ", q), el("label", {}, t("lib.find.in"), " ", by), go);
  box.append(el("p", { class: "sm muted", text: t("lib.find.note") }), form, out, listTools(call));
  let serial = 0;
  window.addEventListener("mzlab-libs", () => {
    ++serial;
    out.replaceChildren();
    go.removeAttribute("disabled");
  });
  form.onsubmit = async e => {
    e.preventDefault();
    const mine = ++serial;
    go.setAttribute("disabled", "");
    out.textContent = t("lib.find.wait");
    try {
      const r = JSON.parse((await call("find", { request: JSON.stringify({ value: q.value.trim(), by: by.value, top_n: 100 }) })).text);
      if (mine === serial) show(out, r);
    } catch (e_) { if (mine === serial) out.textContent = failure(e_); }
    finally { if (mine === serial) go.removeAttribute("disabled"); }
  };
}

function show(/** @type {HTMLElement} */ out, /** @type {any} */ r) {
  out.replaceChildren();
  const total = r.libraries.reduce((/** @type {number} */ n, /** @type {any} */ l) => n + l.matches, 0);
  out.append(el("p", { class: "sm", text: t("lib.find.count", { n: total, libs: r.libraries.length, by: /** @type {Record<string, string>} */ (BY())[r.by] }) }));
  if (r.duplicates.length) {
    out.append(el("p", { class: "sm", role: "status", text: t("lib.find.dup", { n: r.duplicates.length }) }));
    const ul = el("ul", { class: "sm" });
    for (const d of r.duplicates) ul.append(el("li", { text: `${d.inchikey} ${d.adduct}, ${d.libraries.join(", ")}` }));
    out.append(ul);
  }
  if (!r.hits.length) return;
  const tbody = el("tbody");
  for (const h of r.hits) {
    const charge = h.charge ? Math.abs(h.charge) + (h.charge > 0 ? "+" : "−") : "";
    tbody.append(el("tr", {}, ...[h.name, h.formula, charge, h.adduct, h.precursor_mz ? String(h.precursor_mz) : "", h.inchikey, h.library, h.accession]
      .map(v => el("td", { text: v || "" }))));
  }
  const head = Object.values(COL()).map(text => el("th", { scope: "col", text }));
  out.append(el("div", { style: "overflow:auto;max-height:40vh" }, el("table", { class: "sm" }, el("thead", {}, el("tr", {}, ...head)), tbody)));
}

/** The portable list of the installed libraries: save it, or compare it with the list of another computer. */
function listTools(/** @type {(cmd: string, payload?: Record<string, any>) => Promise<any>} */ call) {
  const out = el("div", { "aria-live": "polite", class: "sm" });
  const file = /** @type {HTMLInputElement} */ (el("input", { type: "file", accept: ".json,application/json", hidden: true }));
  const make = async (/** @type {string} */ against) => JSON.parse((await call("find", { op: "manifest", against })).text);
  const save = el("button", { type: "button", text: t("lib.list.save") });
  const compare = el("button", { type: "button", text: t("lib.list.compare") });
  save.onclick = async () => {
    try {
      const a = /** @type {HTMLAnchorElement} */ (el("a", { download: "mzlab-libraries.json" }));
      a.href = URL.createObjectURL(new Blob([JSON.stringify(await make(""), null, 2)], { type: "application/json" }));
      a.click();
      out.textContent = "";
      setTimeout(() => URL.revokeObjectURL(a.href), 30000);
    } catch (e) { out.textContent = failure(e); }
  };
  compare.onclick = () => file.click();
  file.onchange = async () => {
    const f = file.files && file.files[0]; file.value = "";
    if (!f) return;
    try { showDiff(out, (await make(await f.text())).diff); } catch (e) { out.textContent = failure(e); }
  };
  return el("div", { class: "lib-row" }, el("p", { class: "sm muted", text: t("lib.list.note") }), save, " ", compare, file, out);
}

function showDiff(/** @type {HTMLElement} */ out, /** @type {any} */ d) {
  out.replaceChildren(el("p", { text: t("lib.list.summary", { same: d.same, changed: d.changed.length, here: d.only_here.length, there: d.only_there.length }) }));
  const row = (/** @type {string} */ text) => el("li", { text });
  const ul = el("ul");
  for (const c of d.changed) ul.append(row(t("lib.list.changed", { source: c.source, here: c.here || "?", there: c.there || "?" })));
  for (const x of d.only_here) ul.append(row(t("lib.list.onlyHere", { name: x.name })));
  for (const x of d.only_there) ul.append(row(t("lib.list.onlyThere", { name: x.source || x.name, version: x.version || "?" })));
  if (ul.childElementCount) out.append(ul);
}
