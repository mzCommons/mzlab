// @ts-strict
// Consent of the assistant: what the user agreed to, per provider and class of data (localStorage `mzlab.llm.consensus`, revocable in the settings), and the dialog that asks for it.
// The public demo (`mzlab-demo`) asks once per visit: its consent (class `inspection`, the reduced facts) lives in sessionStorage and its dialog is the text of decision D4.
// Nothing leaves the computer before a consent exists for the provider and every class the request carries. Loaded by llm-impostazioni.js (profile «research») or llm-agente.js (demo).

/** the classes of data a request may carry; a class that is not in the stored consent asks again. «peaks» (the MS2 peaks of a row) is not here: it is asked on its own, when a tool first needs it, so a consent given before stays whole (and so is «rows», for the demo) */
export const CLASSES = ["plan", "summary", "names"];
const DEMO = "mzlab-demo";
const PAGES = "https://github.com/mzCommons/mzlab/blob/main/docs/users/";       // the terms and the privacy page: to be read before anything is sent
/** the demo sends the reduced facts (`inspection/1`, `context/1`) and the plan; file names are always hidden */
export const DEMO_CLASSES = ["inspection", "plan"];
const KEY = "mzlab.llm.consensus";
/** catalog keys of each class: its name and what it carries */
const WORDS = { plan: ["llm.consenso.c.plan", "llm.consenso.c.plan.d"], summary: ["llm.consenso.c.summary", "llm.consenso.c.summary.d"], names: ["llm.consenso.c.names", "llm.consenso.c.names.d"],
  inspection: ["llm.consenso.c.inspection", "llm.consenso.c.inspection.d"], peaks: ["llm.consenso.c.peaks", "llm.consenso.c.peaks.d"], rows: ["llm.consenso.c.rows", "llm.consenso.c.rows.d"] };

/** the storage of a provider's consent: one visit (sessionStorage) for the demo, this device (localStorage) for the others @param {string} provider */
const area = provider => (provider === DEMO ? "session" : "local");
/** @param {"local" | "session"} a @returns {Storage} */
const storage = a => (a === "session" ? sessionStorage : localStorage);
/** @param {"local" | "session"} a @returns {Record<string, {classes: string[]}>} */
function readArea(a) {
  try { const o = JSON.parse(storage(a).getItem(KEY) || "{}"); return o && typeof o === "object" && !Array.isArray(o) ? o : {}; } catch (_) { return {}; }
}
/** the consents kept on this device (the settings list them; the demo's of this visit are not among them) @returns {Record<string, {classes: string[]}>} */
export function readConsent() { return memory.local || readArea("local"); }
/** @param {"local" | "session"} a @param {Record<string, {classes: string[]}>} o */
function writeConsent(a, o) { try { storage(a).setItem(KEY, JSON.stringify(o)); } catch (_) { /* storage blocked: the consent lasts until the page is closed */ memory[a] = o; } }
/** @type {{local?: Record<string, {classes: string[]}>, session?: Record<string, {classes: string[]}>}} */ const memory = {};
const current = (/** @type {"local" | "session"} */ a) => memory[a] || readArea(a);

/** the classes a provider's requests carry @param {string} provider */
export const classesOf = provider => (provider === DEMO ? DEMO_CLASSES : CLASSES);
/** @param {string} provider @param {string[]} [classes] */
export function hasConsent(provider, classes = classesOf(provider)) {
  const c = current(area(provider))[provider];
  return !!c && classes.every(k => c.classes.includes(k));
}
/** @param {string} provider @param {string[]} classes */
export function grant(provider, classes) {
  const a = area(provider), o = current(a); o[provider] = { classes: [...new Set([...(o[provider] ? o[provider].classes : []), ...classes])] }; writeConsent(a, o);
}
/** @param {string} provider */
export function revoke(provider) { const a = area(provider), o = current(a); delete o[provider]; writeConsent(a, o); }

/** the price line of the model, or the words «unknown» when the program holds no price (it never invents one)
 * @param {{price?: any, price_per_mtok?: any}} model a model of the provider list, or `{price}` @param {(k: string, p?: any) => string} T */
export function costLine(model, T) {
  const p = model && (model.price || model.price_per_mtok);
  if (!p || !p.in || !p.out) return T("llm.consenso.cost.unknown");
  return T("llm.consenso.cost.price", { in: p.in, out: p.out, cur: p.currency || "USD", date: p.as_of || "?" });
}

/** The dialog. Resolves true when the user agrees (and stores the consent), false on «Cancel» or Esc. `classes`: only these, asked later on their own.
 * `preview`: the exact JSON that will be sent (shown by the demo).
 * @param {{provider: string, name?: string, host: string, model: string, local: boolean, cost: string, classes?: string[], preview?: string, T: (k: string, p?: any) => string, opener?: HTMLElement | null}} o */
export function askConsent(o) {
  const { T } = o, classes = o.classes || classesOf(o.provider), late = !!o.classes, demo = o.provider === DEMO;
  return new Promise(done => {
    const d = document.createElement("dialog");
    d.setAttribute("aria-labelledby", "llm-c-title");
    const li = classes.map(k => `<li><b>${T(WORDS[/** @type {"plan"} */ (k)][0])}</b> &mdash; ${T(WORDS[/** @type {"plan"} */ (k)][1])}</li>`).join("");
    const esc = (/** @type {string} */ s) => s.replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c] || c));
    const link = (/** @type {string} */ page, /** @type {string} */ k) => `<a href="${PAGES}${page}" target="_blank" rel="noopener noreferrer">${T(k)}</a>`;
    const sent = `<details style="margin-bottom:12px"><summary style="padding:4px 0;cursor:pointer">${T("llm.consenso.demo.sent")}</summary><pre id="llm-c-sent" tabindex="0" aria-label="${esc(T("llm.consenso.demo.sent"))}" style="white-space:pre-wrap;max-height:40vh;overflow:auto">${esc(o.preview || "")}</pre></details>`;
    const html = demo && !late ? `<h2 id="llm-c-title">${T("llm.consenso.demo.title")}</h2><p>${T("llm.consenso.demo.text")}</p><p>${T("llm.consenso.demo.visit")}</p>`
      + `<details style="margin-bottom:12px"><summary style="padding:4px 0;cursor:pointer">${T("llm.consenso.demo.more")}</summary><p>${T("llm.consenso.demo.privacy")}</p><p>${T("llm.consenso.model", { model: esc(o.model), provider: esc(o.provider) })}</p><p>${link("privacy.md", "llm.consenso.demo.page")}</p></details>${sent}`
      + `<div style="display:flex;gap:10px;align-items:center;margin-bottom:12px"><input type="checkbox" id="llm-c-adult" required style="flex:none;width:20px;height:20px;margin:0"><label for="llm-c-adult" style="padding:10px 0">${T("llm.consenso.demo.adult", { terms: link("assistant-terms.md", "llm.consenso.demo.terms") })}</label></div>`
      + `<div class="row"><button type="button" id="llm-c-no">${T("llm.consenso.demo.cancel")}</button><button type="button" id="llm-c-ok">${T("llm.consenso.accept")}</button></div>`
      : !late ? `<h2 id="llm-c-title">${T("llm.consenso.title")}</h2><p>${T(o.local ? "llm.consenso.short.local" : "llm.consenso.short", { name: esc(o.name || o.provider), host: esc(o.host) })}</p>`
      + `<p><b>${T("llm.consenso.raw")}</b></p><p>${T("llm.consenso.wrong")}</p>`
      + `<details style="margin-bottom:12px"><summary style="padding:4px 0;cursor:pointer">${T("llm.consenso.more")}</summary><p>${T("llm.consenso.classes")}</p><ul>${li}</ul><p>${T("llm.consenso.model", { model: esc(o.model), provider: esc(o.name || o.provider) })} ${esc(o.cost)}</p><p>${T("llm.consenso.preview")}</p></details>`
      + `<div class="row"><button type="button" id="llm-c-no">${T("llm.consenso.cancel")}</button><button type="button" id="llm-c-ok">${T("llm.consenso.accept")}</button></div>`
      : `<h2 id="llm-c-title">${T("llm.consenso.late.title")}</h2>`
      + `<p>${demo ? T("llm.consenso.demo.where") : T(o.local ? "llm.consenso.where.local" : "llm.consenso.where", { host: esc(o.host) })}</p>`
      + `<p>${T("llm.consenso.model", { model: esc(o.model), provider: esc(o.provider) })}</p>`
      + `<p>${T("llm.consenso.classes")}</p><ul>${li}</ul>`
      + `<p><b>${T("llm.consenso.raw")}</b></p><p>${demo ? T("llm.consenso.demo.visit") : esc(o.cost)}</p>${demo ? "" : `<p>${T("llm.consenso.preview")}</p>`}`
      + `<div class="row"><button type="button" id="llm-c-no">${T("llm.consenso.cancel")}</button><button type="button" id="llm-c-ok">${T("llm.consenso.accept")}</button></div>`;
    d.innerHTML = html;
    // the assistant paid by the project: never ticked in advance, asked at each visit
    const adult = /** @type {HTMLInputElement | null} */ (d.querySelector("#llm-c-adult"));
    if (adult) adult.onchange = () => adult.setCustomValidity("");
    const finish = (/** @type {boolean} */ ok) => { if (ok) grant(o.provider, classes); d.close(); d.remove(); if (o.opener && o.opener.isConnected) o.opener.focus(); done(ok); };
    // Esc closes only the dialog, not the settings behind it
    d.addEventListener("keydown", ev => { if (ev.key === "Escape") { ev.stopPropagation(); ev.preventDefault(); finish(false); } });
    d.addEventListener("cancel", ev => { ev.preventDefault(); finish(false); });
    /** @type {HTMLElement} */ (d.querySelector("#llm-c-no")).onclick = () => finish(false);
    /** @type {HTMLElement} */ (d.querySelector("#llm-c-ok")).onclick = () => {
      if (!adult || adult.checked) { finish(true); return; }
      adult.setCustomValidity(T("llm.consenso.demo.tick")); adult.reportValidity();       // the browser says it and moves the focus to the box
    };
    document.body.appendChild(d);
    d.showModal();
    /** @type {HTMLElement} */ (d.querySelector("#llm-c-no")).focus();
  });
}
