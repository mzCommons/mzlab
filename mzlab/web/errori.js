// @ts-strict
// One way to show errors: an uncaught `error` or `unhandledrejection` becomes a short translated message in a role=alert box with a
// «Send report» (opens the text to read first, errore-rapporto.js) and «Copy details» buttons (version, route, stack). Nothing is hidden: the browser console still gets the original error.
import "./nb-non-salvato.js";       // the notice for a notebook that no store took (window.NBL, used by nb-pendiente.js)
const BOX = "errbox";
const seen = new Set();
let count = 0, lost = false;      // errors of the program in the open box; whether a part of the program did not download
/** @type {string[]} */
const details = [];
/** @type {string[]} one short line per error (message only, no stack) */
const brief = [];
/** @type {{where: string, message: string, stack: string}[]} the last 20 errors for the bug report (the report cuts names and URLs: bug-report-testo.js) */
const recent = [];
/** @type {string[]} the last 15 clicks, as the id of the button (never its text, never what was typed) */
const clicks = [];

/** @param {unknown} e */
function describe(e) {
  if (e instanceof Error) return (e.stack || e.name + ": " + e.message);
  try { return typeof e === "string" ? e : JSON.stringify(e); } catch (_) { return String(e); }
}

function header() {
  const w = /** @type {any} */ (window);
  return ["mzLab " + (w.MZLAB_VERSION || "?") + " (" + (w.MZLAB_COMMIT || "?") + ")", location.hash || "#/", navigator.userAgent, new Date().toISOString()].join("\n");
}

/** @param {string} k */
const tr = k => (window.I18N ? I18N.t(k) : k);

// The toast stack can appear before or after this panel. Keep its temporary offset with the panel,
// so closing it also restores the normal position, even if the toast host was replaced.
function reserveToastSpace(/** @type {HTMLElement} */ box) {
  const style = document.createElement("style");
  box.prepend(style);
  return FRAME.ro(box, (/** @type {ResizeObserverEntry} */ entry) => {
    const bottom = Math.ceil(entry.borderBoxSize[0].blockSize) + 24;
    style.textContent = `#toast-container{bottom:${bottom}px;max-height:calc(100dvh - ${bottom + 12}px);overflow:auto}
      #toast-container>.toast-msg{flex:none}`;
  });
}

/** @param {unknown} e  @param {string} [where] */
export function segnala(e, where = "") {
  const text = describe(e);
  const msg = e instanceof Error ? e.message : String(e);
  const load = !!(window.I18N && I18N.notLoaded(e));
  if (/ResizeObserver loop/.test(msg) || (seen.has(text) && !load)) return;
  seen.add(text);
  details.push((where ? "[" + where + "] " : "") + text);
  if (details.length > 20) details.shift();
  brief.push(((where ? "[" + where + "] " : "") + msg).split(/\r?\n/)[0].slice(0, 300));
  if (brief.length > 20) brief.shift();
  recent.push({ where, message: msg.split(/\r?\n/)[0].slice(0, 300), stack: e instanceof Error ? String(e.stack || "") : "" });
  if (recent.length > 20) recent.shift();
  if (load) lost = true; else count++;
  let box = document.getElementById(BOX);
  if (!box) {
    box = document.createElement("div");
    box.id = BOX;
    box.setAttribute("role", "alert");
    box.style.cssText = "position:fixed;left:12px;bottom:12px;z-index:100001;max-width:min(460px,calc(100vw - 24px));display:flex;gap:8px;align-items:center;flex-wrap:wrap;padding:8px 12px;background:var(--panel);color:var(--ink);border:1px solid var(--bad);border-left:4px solid var(--bad);border-radius:8px;box-shadow:0 6px 20px rgba(0,0,0,.22);font-size:calc(13px*var(--tz,1))";
    const m = document.createElement("span");
    m.className = "errmsg"; m.style.flex = "1 1 220px";
    const cp = document.createElement("button");
    cp.type = "button"; cp.className = "errcopy"; cp.style.minHeight = "24px";
    const x = document.createElement("button");
    x.type = "button"; x.className = "errx"; x.style.minHeight = "24px";
    cp.onclick = async () => {
      const t = header() + "\n\n" + details.join("\n\n");
      try { await clipboardCopy({ "text/plain": t }); cp.textContent = tr("errori.copied"); }
      catch (_) { window.prompt(tr("errori.copy"), t); }
    };
    box.style.maxHeight = "calc(50dvh - 12px)";
    box.style.overflow = "auto";
    const releaseSpace = reserveToastSpace(box);
    const panel = box;
    /** @type {HTMLElement | null} */
    let previous = null;
    panel.addEventListener("focusin", ev => {
      const from = ev.relatedTarget;
      if (from instanceof HTMLElement && !panel.contains(from) && !from.closest("dialog:not([open])")) previous = from;
    });
    x.onclick = () => {
      const restore = panel.contains(document.activeElement);
      releaseSpace(); panel.remove(); count = 0; lost = false;
      if (restore && previous?.isConnected) previous.focus();
    };
    // the user's own choice: the module shows the exact text first; nothing leaves the page unless the user presses the link there
    const sd = document.createElement("button");
    sd.type = "button"; sd.className = "errsend"; sd.style.minHeight = "24px";
    sd.onclick = () => { import("./errore-rapporto.js").then(mod => mod.apri(), e => console.error(e)); };
    box.append(m, sd, cp, x);
    document.body.appendChild(box);
  }
  box.querySelector(".errmsg").textContent = [count ? tr("errori.msg") + (count > 1 ? " (" + count + ")" : "") : "", lost ? tr("errori.load") : ""].filter(Boolean).join(" ");
  box.querySelector(".errcopy").textContent = tr("errori.copy");
  const sb = /** @type {HTMLElement} */ (box.querySelector(".errsend")); sb.hidden = !count; sb.textContent = tr("errori.send"); sb.setAttribute("title", tr("errori.send.tip"));
  const x = box.querySelector(".errx");
  x.textContent = "×"; x.setAttribute("aria-label", tr("errori.close"));
}

addEventListener("error", ev => segnala(ev.error || ev.message, "error"));
addEventListener("unhandledrejection", ev => segnala(ev.reason, "promise"));
// breadcrumb: the id of the control the user last pressed (or its data-v / data-a / data-tab), else its tag; capture phase, no text, nothing sent
addEventListener("click", ev => {
  const el = ev.target instanceof Element ? ev.target.closest("button,a,summary,[role=button],[role=tab],input[type=checkbox],input[type=radio]") : null;
  if (!el) return;
  const k = ["data-v", "data-a", "data-tab"].find(a => el.getAttribute(a));
  clicks.push(el.id ? "#" + el.id : k ? `${el.tagName.toLowerCase()}[${k}=${el.getAttribute(k)}]` : el.tagName.toLowerCase());
  if (clicks.length > 15) clicks.shift();
}, true);
/** @type {any} */ (window).ERRORI = { segnala, recenti: (/** @type {number} */ n) => brief.slice(-n), ultimi: (/** @type {number} */ n) => recent.slice(-n), azioni: (/** @type {number} */ n) => clicks.slice(-n) };
