// @ts-check
// The «Contaminants» tab of the Library window: the Contaminants panel (liste.js, where each built-in list of contaminants and background ions is a filter
// and the laboratory list lives), and the published tables that cannot be reproduced as links. Also the shared reader of contaminanti.json (the file the window and the
// mass-accuracy check read). A match is a candidate, never an identification.

const G = /** @type {any} */ (globalThis);
const t = (/** @type {string} */ k, /** @type {Record<string, unknown>} */ p = {}) => G.I18N.t(k, p);

const el = (/** @type {string} */ tag, /** @type {Record<string, any>} */ a = {}, /** @type {(Node | string)[]} */ ...kids) => {
  const n = document.createElement(tag);
  for (const [k, v] of Object.entries(a)) if (k === "text") n.textContent = v; else if (v !== false && v != null) n.setAttribute(k, v === true ? "" : String(v));
  n.append(...kids);
  return n;
};

/** Share idle preparation with a foreground open. Retain only the summaries, never all ion records. */
let pending = /** @type {Promise<any> | null} */ (null);
export function prepare() {
  if (!pending) pending = fetch(new URL("contaminanti.json", import.meta.url)).then(async r => {
    if (!r.ok) throw new Error(String(r.status));
    const doc = await r.json();
    for (const l of doc.lists || []) { l.count = (l.items || []).length; delete l.items; }
    return doc;
  }).catch(e => { pending = null; throw e; });
  return pending;
}

/** The tab is the Contaminants panel itself (liste.js), where the sources are filters; the published tables that cannot be copied stay below it as links. */
export async function mount(/** @type {HTMLElement} */ box) {
  const panel = el("div");
  box.replaceChildren(panel);
  if (G.LISTE) G.LISTE.mount(panel);
  let doc;
  try { doc = await prepare(); } catch (_) { box.append(el("p", { class: "sm", text: t("lib.cont.err") })); return; }
  if (panel.parentElement !== box) return;      // drawn again or closed meanwhile
  const links = (doc.links || []).map((/** @type {any} */ x) => el("li", {}, el("a", { href: x.url, target: "_blank", rel: "noopener noreferrer", text: x.name }), " ", el("span", { class: "sm muted", text: t("lib.cont.link.note", { license: x.license }) })));
  if (links.length) box.append(el("details", {}, el("summary", { text: t("lib.cont.sources") }), el("div", { class: "sm", text: t("lib.cont.links") }), el("ul", { class: "sm" }, ...links)));
}
