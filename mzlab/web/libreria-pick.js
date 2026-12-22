// @ts-strict
// «For this file» line of the Libraries window: counts the MS2 scans of the open files by polarity, asks the engine which packages fit
// (lib-default/1, mzlab_lib::pick) and offers one button for them. Nothing downloads, turns on or changes a method until the user clicks.

/** MS2 scans of the open files by polarity, as the `counts` text of lib-default/1. */
export async function countsOf() {
  const c = { files: 0, pos: 0, neg: 0, unknown: 0, gc_ei: false };
  const G = /** @type {any} */ (window);
  for (const f of (typeof E !== "undefined" && E.files) || []) {   // E is a top-level const of stato.js, not a property of window
    if (!f || f.gone || !f.file) continue;
    c.files++;
    // a GC-MS file (`EI_FILES.ask`, amdis-azione.js) has no LC library to download: the rule answers with the GC reason
    try { if (await G.EI_FILES?.ask(f.k)) c.gc_ei = true; } catch (_) { /* no scan filters: not told */ }
    let n = 0;
    try { if (G.DDA && G.DDA.ms2Item && G.DDA.ms2Item(f)) n = ((await G.DDA.get(f.k)).sid || []).length; } catch (_) { n = 0; }
    if (f.polarity === "positive") c.pos += n; else if (f.polarity === "negative") c.neg += n; else c.unknown += n;
  }
  return c;
}

/** The pick for the open files and the packages still to download. */
async function planOf(/** @type {any} */ avail, /** @type {(cmd: string, p?: any) => Promise<any>} */ call) {
  const counts = await countsOf();
  const r = JSON.parse((await call("pick", { catalog: JSON.stringify(avail.cat), counts: JSON.stringify(counts) })).text);
  const state = new Map(avail.avail.map((/** @type {any} */ a) => [a.id, a.stato]));
  const todo = (r.packages || []).filter((/** @type {any} */ p) => state.get(p.id) !== "installed");
  const transfers = new Map((avail.cat.libraries || []).filter((/** @type {any} */ p) => p.transport?.format === "mzlt/1").map((/** @type {any} */ p) => [p.id, p.transport.size]));
  return { r, counts, todo, bytes: todo.reduce((/** @type {number} */ a, /** @type {any} */ p) => a + (transfers.get(p.id) || p.size_bytes || 0), 0) };
}
const KEY = () => NOMI.KEY("lib.defaults");
const told = new Set();

/** A file opened after the one-click download: one notice if its polarity has no package yet. Nothing downloads; «Libraries» opens the window. */
export async function nudge(/** @type {(cmd: string, p?: any) => Promise<any>} */ call, /** @type {() => unknown} */ open) {
  try {
    if (!localStorage.getItem(KEY())) return;
    const avail = { ...(await call("catalog", { cached: true })) };
    const { counts, todo } = await planOf(avail, call);
    const side = counts.pos > 0 && todo.some((/** @type {any} */ p) => p.polarity === 1) ? "ESI+" : counts.neg > 0 && todo.some((/** @type {any} */ p) => p.polarity === -1) ? "ESI\u2212" : "";
    if (!side || told.has(side)) return;
    told.add(side);
    let box = document.getElementById("toast-container");
    if (!box) { box = document.createElement("div"); box.id = "toast-container"; box.className = "toast-container"; box.setAttribute("role", "status"); box.setAttribute("aria-live", "polite"); document.body.appendChild(box); }      // the one of toast() in explore.js
    const el = document.createElement("div");
    el.className = "toast-msg show"; el.setAttribute("role", "status");
    const b = document.createElement("button"); b.type = "button"; b.textContent = I18N.t("lib.pick.open"); b.onclick = () => { el.remove(); open(); };
    el.append(I18N.t("lib.pick.missing", { pol: side }) + " ", b); box.appendChild(el);
    /** @type {any} */ (window).avvisoAuto(el, { ms: 20000 });
  } catch (e) { console.info("libreria-pick", e); }      // no catalogue yet: nothing to say
}

/**
 * @param {HTMLElement} box
 * @param {{ avail: any, call: (cmd: string, p?: any) => Promise<any>, download: (ids: string[]) => unknown, mb: (n: number) => string, busy: () => boolean }} o
 */
export async function mount(box, o) {
  const t = (/** @type {string} */ k, /** @type {any} */ p = {}) => I18N.t(k, p);
  let r, todo, bytes;
  try { ({ r, todo, bytes } = await planOf(o.avail, o.call)); }
  catch (_) { box.innerHTML = ""; return; }           // the full list below still works
  const pol = r.polarity === "pos" ? "ESI+" : r.polarity === "neg" ? "ESI\u2212" : r.polarity === "both" ? "ESI+ / ESI\u2212" : "";
  // the keys, listed in full so that tools/controlla_i18n.py sees them
  const REASONS = /** @type {Record<string, string>} */ ({ positive_only: "lib.pick.reason.pos", negative_only: "lib.pick.reason.neg", mixed: "lib.pick.reason.mixed", no_file: "lib.pick.reason.noFile", no_ms2: "lib.pick.reason.noMs2", gc_ei: "lib.pick.reason.gcEi" });
  const why = t(REASONS[r.reason] || REASONS.no_ms2);
  const names = todo.map((/** @type {any} */ p) => p.name).join("\n");
  const label = r.polarity === "none" ? "" : !todo.length ? t("lib.pick.ready") : t("lib.pick.go", { mb: o.mb(bytes) });
  const mk = (/** @type {string} */ tag, /** @type {string} */ cls, /** @type {string} */ text, /** @type {string} */ title = "") => { const e = document.createElement(tag); if (cls) e.className = cls; e.textContent = text; if (title) e.title = title; return e; };
  const row = mk("div", "lib-ff", ""); row.setAttribute("role", "group"); row.setAttribute("aria-label", t("lib.pick.title"));
  const head = mk("span", "lib-ff-t", "", why); head.append(mk("b", "", t("lib.pick.title")), document.createTextNode(pol ? " \u00b7 " + pol : ""));
  row.append(head, mk("span", "sm muted", why));
  if (label && todo.length) { const g = /** @type {HTMLButtonElement} */ (mk("button", "go", label, names)); g.id = "lib-ff-go"; g.disabled = o.busy(); row.append(g); }
  else if (label) row.append(mk("span", "sm st-ok", label));
  box.replaceChildren(row);
  const b = /** @type {HTMLButtonElement | null} */ (box.querySelector("#lib-ff-go"));
  if (b) b.onclick = () => { b.disabled = true; try { localStorage.setItem(KEY(), "1"); } catch (_) { /* no storage */ } o.download(todo.map((/** @type {any} */ p) => p.id)); };
}

const transfer = (/** @type {any} */ p) => p.transport?.format === "mzlt/1" ? p.transport.size : p.size;
const indexed = (/** @type {any} */ p) => p.full?.size || p.size;

/** Explicit selection only. MoNA contains both polarities. Keep the compact library if it is already installed. */
export function coveragePlan(/** @type {any} */ avail, /** @type {number} */ pol) {
  const state = new Map(avail.avail.map((/** @type {any} */ a) => [a.id, a.stato]));
  const libs = /** @type {any[]} */ (avail.cat.libraries);
  const expanded = new Set(libs.filter(p => p.profile === "expanded" && p.kind === "experimental").map(p => p.polarity));
  const packages = libs.filter(p => {
    if (pol && p.polarity !== pol) return false;
    if (p.id === "mzlab-mona") return !pol;
    if (/^mzlab-(pos|neg)$/.test(p.id)) return !expanded.has(p.polarity);
    return p.kind === "experimental" && ["expanded", "single", "same", "best"].includes(p.profile);
  });
  const todo = packages.filter(p => !["installed", "local"].includes(state.get(p.id)));
  return { packages, state, todo, slots: todo.filter(p => !state.has(p.id) || state.get(p.id) === "new").length,
    bytes: todo.reduce((n, p) => n + transfer(p), 0),
    disk: todo.reduce((n, p) => n + indexed(p), 0), spectra: todo.reduce((n, p) => n + (p.spectra || 0), 0) };
}

/** @param {HTMLElement} box
 * @param {{avail:any, count:number, download:(ids:string[])=>unknown, mb:(n:number)=>string, busy:()=>boolean}} o */
export function coverage(box, o) {
  box.replaceChildren();
  if (!o.avail.cat.libraries.some((/** @type {any} */ p) => p.profile === "expanded")) return;
  const row = document.createElement("div"), select = document.createElement("select"), info = document.createElement("span"), go = document.createElement("button");
  row.className = "lib-ff"; info.className = "sm muted"; info.setAttribute("aria-live", "polite");
  const title = document.createElement("b"); title.textContent = I18N.t("lib.cover.title");
  select.setAttribute("aria-label", title.textContent);
  select.add(new Option("ESI+ / ESI−", "0")); select.add(new Option("ESI+", "1")); select.add(new Option("ESI−", "-1"));
  const review = document.createElement("details"), summary = document.createElement("summary"), list = document.createElement("ul");
  review.className = "sm";
  review.style.overflowWrap = "anywhere";
  review.append(summary, list);
  const update = () => {
    const {packages, state, todo, slots, bytes, disk, spectra} = coveragePlan(o.avail, Number(select.value));
    const limit = o.count + slots > 16;
    info.textContent = !todo.length ? I18N.t(packages.length ? "lib.cover.kept" : "lib.cover.empty") : limit ? I18N.t("lib.cover.limit") : I18N.t("lib.cover.disk", {n: spectra.toLocaleString(), mb: o.mb(disk)});
    go.textContent = I18N.t("lib.pick.go", {mb: o.mb(bytes)});
    review.hidden = !packages.length;
    summary.textContent = I18N.t("lib.cover.review", {n: packages.length, used: o.count, add: slots});
    list.replaceChildren(...packages.map(p => {
      const item = document.createElement("li"), status = state.get(p.id) || "new";
      const pol = p.polarity === 1 ? "ESI+" : p.polarity === -1 ? "ESI−" : "ESI+ / ESI−";
      const label = [p.name, p.source !== p.name && p.source, pol];
      if (todo.includes(p)) {
        if (status !== "new") label.push(I18N.t("lib.avail.st." + status));
        label.push(I18N.t("lib.cover.transfer", {mb: o.mb(transfer(p))}),
          I18N.t("lib.cover.disk", {n: (p.spectra || 0).toLocaleString(), mb: o.mb(indexed(p))}));
      } else label.push(I18N.t(status === "local" ? "lib.cover.local" : "lib.avail.st.installed"));
      item.textContent = label.filter(Boolean).join(" · ");
      return item;
    }));
    go.disabled = !todo.length || limit || o.busy();
    go.onclick = () => { if (go.disabled || o.busy()) return; go.disabled = true; o.download(todo.map(p => p.id)); };
  };
  select.onchange = update; update();
  row.append(title, select, info, go); box.append(row, review);
}
