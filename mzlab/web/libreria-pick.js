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
    // a GC-MS file (`EI_FILES.ask`, amdis-azione.js): the rule answers with the EI package
    try { if (await G.EI_FILES?.ask(f.k)) c.gc_ei = true; } catch (_) { /* no scan filters: not told */ }
    const n = G.DDA?.ms2Item?.(f)?.ms2 || 0;      // every MS2 scan, also of a run that isolates no ion (MSe, All Ions)
    if (f.polarity === "positive") c.pos += n; else if (f.polarity === "negative") c.neg += n; else c.unknown += n;
  }
  return c;
}

/** The pick for the open files and the packages still to download. */
export async function planOf(/** @type {any} */ avail, /** @type {(cmd: string, p?: any) => Promise<any>} */ call) {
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

const drawn = new WeakMap();
/** The window draws itself two or three times while it opens: what looks the same stays in place, or a press on its button loses the click. */
function changed(/** @type {HTMLElement} */ box, /** @type {string} */ look) {
  if (box.firstElementChild && drawn.get(box) === look) return false;
  drawn.set(box, look);
  return true;
}

/**
 * @param {HTMLElement} box
 * @param {{ avail: any, call: (cmd: string, p?: any) => Promise<any>, download: (ids: string[]) => unknown, mb: (n: number) => string, busy: () => boolean, tipHtml?: (id: string, name: string, lines: string[]) => string }} o
 */
export async function mount(box, o) {
  const t = (/** @type {string} */ k, /** @type {any} */ p = {}) => I18N.t(k, p);
  let r, todo, bytes;
  try { ({ r, todo, bytes } = await planOf(o.avail, o.call)); }
  catch (_) { box.innerHTML = ""; return; }           // the full list below still works
  const fits = (r.packages || []).length > 0, ei = fits && r.reason === "gc_ei";
  const pol = ei ? "EI" : r.polarity === "pos" ? "ESI+" : r.polarity === "neg" ? "ESI\u2212" : r.polarity === "both" ? "ESI+ / ESI\u2212" : "";
  // the keys, listed in full so that tools/controlla_i18n.py sees them
  const REASONS = /** @type {Record<string, string>} */ ({ positive_only: "lib.pick.reason.pos", negative_only: "lib.pick.reason.neg", mixed: "lib.pick.reason.mixed", no_file: "lib.pick.reason.noFile", no_ms2: "lib.pick.reason.noMs2", gc_ei: "lib.pick.reason.gcEi" });
  const why = t(ei ? "lib.pick.reason.ei" : REASONS[r.reason] || REASONS.no_ms2);
  const names = todo.map((/** @type {any} */ p) => p.name).join("\n");
  const label = !fits ? "" : !todo.length ? t("lib.pick.ready") : t("lib.pick.go", { mb: o.mb(bytes) });
  const mk = (/** @type {string} */ tag, /** @type {string} */ cls, /** @type {string} */ text, /** @type {string} */ title = "") => { const e = document.createElement(tag); if (cls) e.className = cls; e.textContent = text; if (title) e.title = title; return e; };
  const row = mk("div", "lib-ff", ""); row.setAttribute("role", "group"); row.setAttribute("aria-label", t("lib.pick.title"));
  const head = mk("span", "lib-ff-t", ""); head.append(mk("b", "", t("lib.pick.title")), document.createTextNode(pol ? " " + pol : ""));
  row.append(head);
  // why these packages: in the tooltip; written out only where there is nothing to download and the reason says what to do
  if (label) { row.dataset.tiprow = ""; head.insertAdjacentHTML("beforeend", o.tipHtml ? o.tipHtml("lib-tip-ff", t("lib.pick.title"), [why]) : ""); }
  else row.append(mk("span", "sm muted", why));
  if (label && todo.length) { const g = /** @type {HTMLButtonElement} */ (mk("button", "go", label, names)); g.id = "lib-ff-go"; g.setAttribute("aria-describedby", "lib-tip-ff"); row.append(g); }
  else if (label) row.append(mk("span", "sm st-ok", label));
  if (changed(box, row.outerHTML)) box.replaceChildren(row);
  const b = /** @type {HTMLButtonElement | null} */ (box.querySelector("#lib-ff-go"));
  if (b) b.disabled = o.busy();
  if (b) b.onclick = () => { b.disabled = true; try { localStorage.setItem(KEY(), "1"); } catch (_) { /* no storage */ } o.download(todo.map((/** @type {any} */ p) => p.id)); };
}

/** Explicit selection only. MoNA contains both polarities. Keep the compact library if it is already installed. */
export function coveragePlan(/** @type {any} */ avail, /** @type {number} */ pol, /** @type {Set<string> | null} */ selection = null) {
  const state = new Map(avail.avail.map((/** @type {any} */ a) => [a.id, a.stato]));
  const libs = /** @type {any[]} */ (avail.cat.libraries);
  const expanded = new Set(libs.filter(p => p.profile === "expanded" && p.kind === "experimental" && state.get(p.id) !== "local").map(p => p.polarity));
  const todo = libs.filter(p => {
    if (selection && !selection.has(p.id)) return false;
    if (p.kind && p.kind !== "experimental") return false;
    if (state.get(p.id) === "installed" || state.get(p.id) === "local" || (pol && p.polarity !== pol)) return false;
    if (p.id === "mzlab-mona") return !pol;
    if (/^mzlab-(pos|neg)$/.test(p.id)) return !expanded.has(p.polarity);
    return p.kind === "experimental" && ["expanded", "single", "same", "best"].includes(p.profile);
  });
  return { todo, slots: todo.filter(p => !state.has(p.id) || state.get(p.id) === "new").length,
    bytes: todo.reduce((n, p) => n + (p.transport?.format === "mzlt/1" ? p.transport.size : p.size), 0),
    disk: todo.reduce((n, p) => n + (p.full?.size || p.size), 0), spectra: todo.reduce((n, p) => n + (p.spectra || 0), 0) };
}

const redraw = new WeakMap();
/** @param {HTMLElement} box
 * @param {{avail:any, count:number, download:(ids:string[])=>unknown, mb:(n:number)=>string, busy:()=>boolean, contentText?:(p:any)=>string}} o */
export function coverage(box, o) {
  const all = coveragePlan(o.avail, 0).todo;
  const previous = box.querySelector("details");
  const unchecked = new Set(Array.from(box.querySelectorAll("input[data-package]:not(:checked)"), n => n.getAttribute("data-package")));
  if (!all.length) { box.replaceChildren(); return; }
  if (!changed(box, JSON.stringify([o.count, o.avail.avail, all]))) { redraw.get(box)?.(o); return; }
  const details = document.createElement("details"), summary = document.createElement("summary");
  details.open = previous?.open || false;
  summary.textContent = I18N.t("lib.cover.title");
  const row = document.createElement("div"), info = document.createElement("span"), go = document.createElement("button");
  row.className = "lib-ff"; info.className = "sm muted"; info.setAttribute("aria-live", "polite");
  go.type = "button"; go.className = "go";
  const list = document.createElement("div");
  const checks = all.map(p => {
    const label = document.createElement("label"), input = document.createElement("input");
    input.type = "checkbox"; input.dataset.package = p.id; input.checked = !unchecked.has(p.id);
    label.style.cssText = "display:flex;align-items:center;gap:8px;min-height:44px;padding:6px 0;box-sizing:border-box;overflow-wrap:anywhere";
    const text = document.createElement("span"), name = document.createElement("span");
    name.id = "lib-pk-" + p.id; name.textContent = p.name; text.append(name);
    // the name is the label of the box, what the package holds its description; one line for each fact, no dot next to an ion mode
    const facts = [p.source, [p.polarity === 1 ? "ESI+" : p.polarity === -1 ? "ESI−" : "ESI+ / ESI−", I18N.t("lib.sum.tip", {spectra: (p.spectra || 0).toLocaleString(), mb: o.mb(p.full?.size || p.size)})].join(", "), o.contentText?.(p)];
    const ids = facts.map((fact, i) => {
      if (!fact) return "";
      const line = document.createElement("small");
      line.id = `lib-pk-${p.id}-${i}`; line.className = "muted"; line.style.display = "block"; line.textContent = fact;
      if (i === 2 && p.energies) line.title = I18N.t("lib.energy.tip");
      text.append(line);
      return line.id;
    });
    label.title = p.version || "";
    input.setAttribute("aria-labelledby", name.id); input.setAttribute("aria-describedby", ids.filter(Boolean).join(" "));
    label.append(input, text); list.append(label);
    return input;
  });
  const groups = [0, 1, -1].map(pol => {
    const b = document.createElement("button");
    b.type = "button";
    b.textContent = pol === 0 ? I18N.t("lib.cover.all") : pol === 1 ? "ESI+" : "ESI−";
    const members = checks.filter((_, i) => !pol || all[i].polarity === pol);
    b.disabled = !members.length;
    b.onclick = () => {
      checks.forEach(c => { c.checked = members.includes(c); });
      update();
    };
    row.append(b);
    return { b, members };
  });
  const selected = () => new Set(checks.filter(c => c.checked).map(c => c.dataset.package || ""));
  function update() {
    for (const { b, members } of groups) {
      b.setAttribute("aria-pressed", String(members.length > 0 && checks.every(c => c.checked === members.includes(c))));
    }
    const {todo, slots, bytes, disk, spectra} = coveragePlan(o.avail, 0, selected());
    const limit = o.count + slots > 16;
    info.textContent = limit ? I18N.t("lib.cover.limit") : I18N.t("lib.sum.tip", {spectra: spectra.toLocaleString(), mb: o.mb(disk)});
    go.textContent = I18N.t("lib.pick.go", {mb: o.mb(bytes)});
    go.disabled = !todo.length || limit || o.busy();
    go.onclick = () => {
      if (go.disabled || o.busy()) return;
      go.disabled = true;
      o.download(todo.map(p => p.id));
    };
  }
  list.onchange = update;
  row.append(info, go); details.append(summary, row, list); box.replaceChildren(details); update();
  redraw.set(box, (/** @type {typeof o} */ next) => { o = next; update(); });
}
