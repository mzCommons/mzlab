// @ts-check
// The common notice of a function this browser cannot run (capacita.js): the command gets aria-disabled and a short note with the link to the app next to it;
// one summary line per session goes to a polite live region. Colors only from the CSS variables of the page.
const APP = "https://github.com/mzCommons/mzlab/releases/latest";
const g = /** @type {any} */ (globalThis);
/** @type {Set<string>} */ const told = g.__capacitaTold || (g.__capacitaTold = new Set());

const t = (/** @type {string} */ k, /** @type {Record<string, string>} */ p = {}) => (g.I18N ? g.I18N.t(k, p) : k);
const ESC = (/** @type {string} */ s) => s.replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c] || c);

function css() {
  if (document.getElementById("cap-css")) return;
  const s = document.createElement("style"); s.id = "cap-css";
  s.textContent = ".cap-note{display:block;margin:4px 0;padding:4px 8px;border:1px solid var(--line);border-left:3px solid var(--accent);border-radius:4px;background:var(--panel);color:var(--ink);font-size:.9em}"
    + ".cap-note a{color:var(--accent);display:inline-block;min-height:24px;min-width:24px;line-height:24px}"
    + "#cap-live{display:flex;align-items:center;gap:8px;margin:4px 12px;overflow-wrap:anywhere}"
    + "#cap-live button{margin-left:auto;flex:none;min-width:32px;min-height:32px;cursor:pointer}"
    + "[aria-disabled=true].cap-off{opacity:var(--off)}";
  document.head.appendChild(s);
}

// the line for one function: "{function}: not available in this browser. Use the app" + the link
const line = (/** @type {string} */ funzione) => `${ESC(t("cap.missing", { funzione: t(`cap.fn.${funzione}`) }))} <a href="${APP}" target="_blank" rel="noopener noreferrer">${ESC(t("cap.app"))}</a>`;

/** The closable browser notice (avviso-browser.js, lazy): loaded only when the engine or the folder picker is missing or the computer is under the minimum, never in the app.
 * Called at load by capacita.js and by `segnala` (a capacity a worker reports later). */
export function aviso(/** @type {any} */ cap) {
  if (!g.MZLAB_DESKTOP && cap && (cap.stato("motore") === "no" || cap.stato("cartella") === "no" || g.navigator.hardwareConcurrency < 2 || g.navigator.deviceMemory < 4)) import("./avviso-browser.js").then(m => m.valuta(cap)).catch(() => {});
}

/** Shows the notice for `funzione`; `comando` (if any) is marked aria-disabled and gets the note right after it. */
export function segnala(/** @type {string} */ funzione, /** @type {HTMLElement | null} */ comando = null) {
  if (typeof document === "undefined" || !document.body) return;
  aviso(g.CAPACITA);
  css();
  const id = "cap-note-" + funzione;
  if (comando) {
    comando.setAttribute("aria-disabled", "true"); comando.classList.add("cap-off");
    if (!document.getElementById(id)) {
      const n = document.createElement("div"); n.id = id; n.className = "cap-note"; n.setAttribute("role", "note"); n.innerHTML = line(funzione);
      comando.insertAdjacentElement("afterend", n); comando.setAttribute("aria-describedby", id);
    }
  }
  if (told.has(funzione)) return;
  told.add(funzione);
  let live = document.getElementById("cap-live");
  if (!live) {
    // Reserve space in normal flow. A fixed overlay can hide the last command
    // even after the user has scrolled all the way to the bottom.
    live = document.createElement("div");
    live.id = "cap-live";
    live.className = "cap-note";
    live.setAttribute("role", "status");
    live.setAttribute("aria-live", "polite");
    const close = document.createElement("button");
    close.type = "button";
    close.textContent = "×";
    close.setAttribute("aria-label", t("cap.browser.close"));
    close.onclick = () => { close.parentElement?.remove(); document.documentElement.style.removeProperty("--note-h"); };
    live.append(document.createElement("div"), close);
    const header = document.querySelector("body > header");
    if (header) header.after(live); else document.body.prepend(live);
    // The side bar is as tall as the window: it gives this line its room, or its last button ends below the window.
    const box = live, root = document.documentElement.style;
    if (typeof FRAME !== "undefined") FRAME.ro(box, () => { if (box.offsetHeight) root.setProperty("--note-h", box.offsetHeight + 8 + "px"); });
  }
  // Dismissal removes the visible lines only. A later notice must not replay them.
  const item = document.createElement("div");
  item.innerHTML = line(funzione);
  live.firstElementChild?.append(item);
}
