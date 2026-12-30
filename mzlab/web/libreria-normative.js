// @ts-check
// The «Regulatory lists» section of the Library window (libreria.js mounts it): one row per list of the installed package (label, jurisdiction, status, version, coverage, a
// checkbox), «Download» and «Check for updates», and the disclaimer of the report. The ticked lists are kept in localStorage as the `lists` and `include` parameters of
// screen.suspects and annot.regulatory (flow-form.js copies them into a step); the mask itself is applied only by the engine (mzlab_feat::regulatory). Site: Cache Storage
// (normative-scarica.js); app: the routes `normative/*` of the desktop engine, which keep the same catalogue bytes.

import * as dl from "./normative-scarica.js";
import * as imp from "./normative-importa.js";

/** localStorage key of the selection: `{lists, include}` as the steps take them. */
export const SEL_KEY = "mzlab.normative.sel";
/** The statuses screened when `include` is empty (the engine's DEFAULT_STATUS). */
export const DEFAULT_STATUS = ["in_force", "adopted_not_applicable"];

const G = /** @type {any} */ (globalThis);
const t = (/** @type {string} */ k, /** @type {Record<string, unknown>} */ p = {}) => G.I18N.t(k, p);
const desktop = () => !!G.MZLAB_DESKTOP;
const BASE = () => (/Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/");
const status = (/** @type {any} */ l) => String((l.tags && l.tags.status) || "in_force");
/** The lists imported by the user: OPFS in the browser, the libraries folder in the app. */
export async function importedLists() {
  if (!desktop()) return imp.imported();
  const r = await fetch(BASE() + "normative/imported");
  return r.ok ? (await r.json()).lists || [] : [];
}

/** The bytes of the imported file of list `id` (the private `.mzsus`), or null: OPFS in the browser, the libraries folder in the app. */
export async function importedBytes(/** @type {string} */ id) {
  if (!desktop()) return imp.bytes(id);
  const name = encodeURIComponent(`normative-imported-${id}.mzsus`), st = await fetch(`${BASE()}lib/stat?name=${name}`);
  if (!st.ok) return null;
  const r = await fetch(`${BASE()}lib/read?name=${name}&off=0&len=${Number((await st.json()).size)}`);
  return r.ok ? new Uint8Array(await r.arrayBuffer()) : null;
}

/** The package of lists as a file for a Flow plan, or null when there is none: the browser fetches it from the site once and then keeps it, the app gives the one it has installed. */
export async function packageFile() {
  const name = "normative.mzsus";
  if (!desktop() && !autoOk() && !(await dl.installed(OPT))) return null;      // a development server has no package
  if (!desktop()) { const { raw, catalog } = await dl.ensure(OPT); return { name, bytes: raw, sha256: catalog.sha256 }; }
  const cat = await installed(), st = cat && await fetch(`${BASE()}lib/stat?name=${name}`);
  if (!cat || !st || !st.ok) return null;
  const r = await fetch(`${BASE()}lib/read?name=${name}&off=0&len=${Number((await st.json()).size)}`);
  return r.ok ? { name, bytes: new Uint8Array(await r.arrayBuffer()), sha256: cat.sha256 } : null;
}

/** Imports the CSV `file` as `reader`; the summary comes back the same in both places. */
async function importFile(/** @type {string} */ reader, /** @type {File} */ file) {
  if (!desktop()) return imp.importFile({ reader, file });
  const date = new Date().toISOString().slice(0, 10), q = `reader=${reader}&file=${encodeURIComponent(file.name)}&date=${date}`;
  const r = await fetch(`${BASE()}normative/import-official?${q}`, { method: "POST", body: file });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw Object.assign(new Error(j.error_key || "normative.import.err.parse"), { key: j.error_key || "normative.import.err.parse", params: { detail: j.detail || j.message || "" } });
  return j;
}

/** The package next to this module (`static/normative/`), whatever page loads it. */
// the lists come by themselves on the real site and in the app; a development server has no package, so it would only log a 404 (tests set MZLAB_AUTO_CATALOGS)
const autoOk = () => !desktop() && (G.MZLAB_AUTO_CATALOGS === true || !/^(127\.0\.0\.1|localhost|\[::1\])$/.test(location.hostname));      // not in the app: a folder switch while it runs could redirect the install
let autoTried = false;
const OPT = { base: new URL("normative/", import.meta.url).href };
const count = (/** @type {any} */ l, /** @type {string} */ k) => Number((l.coverage && l.coverage[k]) || 0);

/** The `lists` and `include` parameters for the ticked ids: `include` names each status beyond the default among them; null when nothing is ticked. */
export function paramsOf(/** @type {any[]} */ lists, /** @type {Set<string>} */ ticked) {
  const on = lists.filter(l => ticked.has(l.id));
  if (!on.length) return null;
  const extra = [...new Set(on.map(status).filter(s => !DEFAULT_STATUS.includes(s)))].sort();
  return { lists: on.map(l => l.id).join(","), include: extra.join(",") };
}

/** The stored selection, or null. */
export function selection() {
  try { const v = JSON.parse(localStorage.getItem(SEL_KEY) || "null"); return v && typeof v.lists === "string" ? v : null; } catch (_) { return null; }
}

const store = (/** @type {{lists: string, include: string} | null} */ v) => { try { if (v) localStorage.setItem(SEL_KEY, JSON.stringify(v)); else localStorage.removeItem(SEL_KEY); } catch (_) { /* no storage */ } };

/** The installed catalogue (`normative/1`), or null. */
async function installed() {
  if (!desktop()) return dl.installed(OPT);
  const r = await fetch(BASE() + "normative/catalog");
  return r.ok ? dl.parseCatalog(await r.text()) : null;
}

/** «Download» (or a newer version): the site's package into the Cache Storage, or into the app's folder of the libraries. */
async function install() {
  if (!desktop()) { await dl.ensure(OPT); return; }
  const r = await fetch(BASE() + "normative/install");
  if (!r.ok) { const j = await r.json().catch(() => ({})), key = j.error_key || "normative.dl.err.io"; throw Object.assign(new Error(key), { key, params: { detail: j.detail || "", what: j.detail || "" } }); }
}

/** One automatic attempt per page. Never replace an installed version during idle preparation. */
let pending = /** @type {Promise<void> | null} */ (null);
export async function prepare() {
  if (pending) return pending;
  if (autoTried || !autoOk()) return;
  autoTried = true;
  pending = installed().then(async cat => { if (!cat) await install(); }).finally(() => { pending = null; });
  return pending;
}

async function check() {
  if (!desktop()) return (await dl.check(OPT)).state;
  const r = await fetch(BASE() + "normative/check");
  return r.ok ? (await r.json()).state : "offline";
}

const el = (/** @type {string} */ tag, /** @type {Record<string, any>} */ a = {}, /** @type {(Node | string)[]} */ ...kids) => {
  const n = document.createElement(tag);
  for (const [k, v] of Object.entries(a)) if (k === "text") n.textContent = v; else if (v !== false && v != null) n.setAttribute(k, v === true ? "" : String(v));
  n.append(...kids);
  return n;
};

/** One row: checkbox, label (the citation in its title), jurisdiction, status, version date, coverage. */
function row(/** @type {any} */ l, /** @type {boolean} */ on, /** @type {() => void} */ changed, /** @type {boolean} */ mine = false) {
  const tg = l.tags || {}, label = mine ? `${l.id} (${t("normative.lib.import.mine")})` : tg.instrument || l.id, s = status(l);
  const box = el("input", { type: "checkbox", "data-reg": l.id, "aria-label": label, checked: on });
  box.addEventListener("change", changed);
  const cov = t("normative.lib.coverage", { entries: count(l, "entries"), screenable: count(l, "screenable"), groups: count(l, "groups") + count(l, "uvcb"), inorganic: count(l, "inorganic") });
  const details = el("details", {}, el("summary", { text: label }),
    el("div", { class: "sm muted", text: [tg.citation, tg.attribution, tg.licence].filter(Boolean).join(" · ") }), el("div", { class: "sm", text: cov }));
  return el("tr", {}, el("td", {}, mine ? "" : box), el("td", { title: tg.citation || "" }, details), el("td", { text: tg.jurisdiction || "" }),
    el("td", {}, el("span", { class: `sbadge st-${s === "in_force" ? "ok" : "warn"}`, text: t(`normative.lib.status.${s}`) })), el("td", { text: tg.version_date || "" }), el("td", { class: "sm", text: String(count(l, "screenable")) }));
}

/** Filters change visibility only. Include hidden selections in the saved method. */
function filterRows(/** @type {any[]} */ lists, /** @type {HTMLElement[]} */ rows) {
  const regions = [...new Set(lists.map(l => String(l.tags?.jurisdiction || "")).filter(Boolean))].sort();
  const states = [...new Set(lists.map(status))];
  const region = /** @type {HTMLSelectElement} */ (el("select", { id: "lib-region", "aria-label": t("normative.lib.col.jurisdiction") },
    el("option", { value: "", text: t("normative.lib.allRegions") }), ...regions.map(r => el("option", { value: r, text: r }))));
  const state = /** @type {HTMLSelectElement} */ (el("select", { id: "lib-status", "aria-label": t("normative.lib.col.status") },
    el("option", { value: "", text: t("normative.lib.allStates") }), ...states.map(s => el("option", { value: s, text: t(`normative.lib.status.${s}`) }))));
  const summary = el("span", { class: "sm", "aria-live": "polite" });
  function apply() {
    let n = 0, selected = 0;
    rows.forEach((tr, i) => {
      const l = lists[i];
      tr.hidden = !!((region.value && l.tags?.jurisdiction !== region.value) || (state.value && status(l) !== state.value));
      if (!tr.hidden) n++;
      if (tr.querySelector("input[data-reg]:checked")) selected++;
    });
    summary.textContent = t("normative.lib.selected", { selected, n });
  }
  for (const x of [region, state, ...rows]) x.addEventListener("change", apply);
  apply();
  return el("div", { class: "lib-list-controls" }, region, state, summary);
}

/** Fills the fieldset of the Library window; called again after a download or an import, with `note` as the message. @param {HTMLElement} box @param {string} [note] */
export async function mount(box, note = "") {
  const say = el("div", { class: "sm", "aria-live": "polite", text: note }), body = el("div");
  const get = /** @type {HTMLButtonElement} */ (el("button", { type: "button", id: "lib-reg-get", text: t("normative.lib.download") })), upd = el("button", { type: "button", id: "lib-reg-check", text: t("normative.lib.check") });
  const kind = /** @type {HTMLSelectElement} */ (el("select", { id: "lib-reg-kind", "aria-label": t("normative.lib.import.kind") }, ...imp.READERS.map(r => el("option", { value: r, text: t(`normative.lib.import.${r}`) }))));
  const pick = /** @type {HTMLInputElement} */ (el("input", { type: "file", id: "lib-reg-file", accept: ".csv,text/csv", hidden: true })), imb = el("button", { type: "button", id: "lib-reg-import", text: t("normative.lib.import") });
  imb.addEventListener("click", () => pick.click());
  pick.addEventListener("change", async () => {
    const f = pick.files && pick.files[0];
    pick.value = "";
    if (!f) return;
    say.textContent = t("normative.lib.import.working");
    try { const r = await importFile(kind.value, f); await mount(box, t("normative.lib.import.done", { id: r.id, entries: r.entries, screenable: r.screenable, unresolved: r.unresolved })); } catch (e) { fail(e); }
  });
  // short on the page: the intro and the disclaimer are tooltips (the report carries the full disclaimer)
  box.replaceChildren(el("legend", { class: "sm", text: t("normative.lib.title"), title: t("normative.lib.intro") }),
    el("div", { class: "lib-list-controls sm" }, get, " ", upd, " ", kind, " ", imb, pick, " ", el("span", { id: "lib-reg-disclaimer", class: "sm muted", tabindex: "0", title: t("normative.lib.disclaimer"), "aria-label": t("normative.lib.disclaimer"), text: "ⓘ" })), body, say);
  const fail = (/** @type {any} */ e) => { say.textContent = e && e.key ? t(e.key, e.params || {}) : String(e && e.message || e); };
  get.addEventListener("click", async () => { get.disabled = true; say.textContent = t("normative.lib.downloading"); try { await install(); await mount(box); } catch (e) { fail(e); get.disabled = false; get.hidden = false; } });
  /** @type {any} */ let cat = null;
  upd.addEventListener("click", async () => {
    try {
      const s = await check();
      const missing = s === "offline" && !cat;
      say.textContent = t(missing ? "normative.dl.err.offline" : `normative.dl.check.${s}`);
      get.hidden = !missing && s !== "update" && s !== "none";
    } catch (e) { fail(e); }
  });
  get.hidden = true;
  try { await prepare(); cat = await installed(); } catch (e) { fail(e); }
  if (!box.contains(body)) return;
  get.hidden = !!cat;
  /** @type {any[]} */ let mine = [];
  try { mine = await importedLists(); } catch (_) { /* none */ }
  if (!cat && !mine.length) { say.textContent ||= t("normative.dl.check.none"); return; }
  const lists = cat ? cat.lists || [] : [], sel = selection(), was = new Set(sel ? sel.lists.split(",") : []);
  const ticked = (/** @type {any} */ l) => (sel ? was.has(l.id) : DEFAULT_STATUS.includes(status(l)));
  const changed = () => {
    const on = new Set([...box.querySelectorAll("input[data-reg]:checked")].map(b => /** @type {HTMLElement} */ (b).dataset.reg || ""));
    const p = paramsOf(lists, on);
    store(p);
    say.textContent = p ? "" : t("normative.lib.none");
  };
  const head = el("tr", {}, el("th", {}), ...["list", "jurisdiction", "status", "version", "coverage"].map(k => el("th", { text: t(`normative.lib.col.${k}`) })));
  const rows = [...lists.map((/** @type {any} */ l) => row(l, ticked(l), changed)), ...mine.map(l => row(l, false, changed, true))];
  body.append(filterRows([...lists, ...mine], rows), el("table", { "aria-label": t("normative.lib.title") }, head, ...rows));
}
