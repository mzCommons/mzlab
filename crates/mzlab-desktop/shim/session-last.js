// Desktop app: on the start page, «Reopen last session» sits under the examples, with the names of its files. The app still starts empty: nothing reopens by itself.
// The engine keeps the files and the work of the run at every cold start (`session_last.rs`, `session_work.rs`) and gives only the names
// of the files, and of those that are gone. When none is left the page opens as the first time, with no message; when some are, the tooltip of the button names the others. One click puts both back and loads the page again, so the session opens as after a reload: integrations, notes, panels. A last session of an older
// version has only the paths: its files are registered like a dialog. The button leaves with the start page once any file is open.
// The drawing of a run that held no file (the app closed or stopped before it was saved to a file) has a button of its own, «Reopen last drawing».
// Page only, loaded by desktop-shim.js inside the app (copied by prepare.py); the site restores its session from the browser's storage.

const CHOICES = "mzlab.last.choices";                 // what reset.js put aside at the cold start: the choices kept in localStorage
const ROWS = 12;                                      // file names listed at once: up to here all of them, a longer session shows ten and «Show all N»
const FIRST = 10;
const ICONS = {
  session: '<path d="M2.6 5.4A6 6 0 1 1 2 8M2.4 2.2v3.4h3.4"/><path d="M8 4.8V8l2.3 1.6"/>',
  drawing: '<path d="M8 1.8l5.4 3.1v6.2L8 14.2l-5.4-3.1V4.9z"/><path d="M8 4.6l3 1.7v3.4"/>',
};
const NAMES = 3;                                      // names of missing files written in the tooltip, the others as a number
const read = () => { try { return JSON.parse(localStorage.getItem(CHOICES) || "{}") || {}; } catch (_) { return {}; } };

/** The files and the work of the last session in the engine's store again, then the page once more. @param {any} g window @returns {Promise<boolean>} false = only paths were kept */
async function workBack(g) {
  if (typeof g.nbSave === "function") await g.nbSave(true);                        // a drawing of this run is in the store first: it wins over the kept one
  const last = read(), pending = last["mzlab.nbpending"] || "";
  if (!JSON.parse((await g.MZLAB_RUST.rpc({ op: "lr_session_back", pending })).info).n) return false;
  g.QQ_RESETTING = true;                                                           // from here this page saves nothing: its empty session would replace the one just put back
  try {
    localStorage.removeItem("mzlab.nbpending"); localStorage.removeItem(CHOICES);
    // Older snapshots included device preferences. Never undo a revoked consent or a lower cap.
    for (const [k, v] of Object.entries(last)) {
      if (k === "mzlab.nbpending" || k === "mzlab.llm" || k === "mzlab.llm.consensus") continue;
      if (typeof v === "string") localStorage.setItem(k, v);
    }
  } catch (_) { /* storage blocked: only the choices are lost */ }
  location.reload();
  return true;
}

const drawn = (/** @type {any} */ ket) => { try { return Object.values(JSON.parse(ket || "{}")).some((/** @type {any} */ m) => m?.atoms?.length > 0); } catch (_) { return false; } };
/** The drawing of the last run without files in the notebook of this one, then Draw. @param {any} g window @returns {Promise<boolean>} false = Draw holds a structure already */
async function drawingBack(g) {
  await g.nbEnsure(); if (drawn(NB.ket)) return false;
  Object.assign(NB, JSON.parse((await g.MZLAB_RUST.rpc({ op: "lr_drawing_back" })).info).drawing);
  await g.nbSave(true); g.QQ_RESETTING = true;                                      // the page that closes has an empty editor: it saves nothing more
  location.hash = "#/draw"; location.reload();
  return true;
}

const site = /** @type {any} */ (window), t = (/** @type {string} */ k, /** @type {Record<string, unknown>} */ p = {}) => site.I18N.t(k, p);
/** A row in the shape of «Try example files». @param {string} icon @param {string} text @param {number} n files, 0 = no number @param {() => Promise<unknown>} run true = the page closes, the button stays off */
function row(icon, text, n, run) {
  const b = document.createElement("button"); b.type = "button"; b.className = "ls-row";
  b.innerHTML = `<svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">${icon}</svg><span></span>`;
  /** @type {HTMLElement} */ (b.lastElementChild).textContent = text;
  if (n) {
    const m = document.createElement("span"); m.className = "muted"; m.textContent = String(n); b.append(" ", m);
    b.setAttribute("aria-label", `${text}, ${n === 1 ? t("session.files.one") : t("session.files", { n })}`);
  }
  b.onclick = async () => {
    const focused = document.activeElement === b;
    b.disabled = true;
    try { if (await run()) return; } catch (_) { if (typeof site.toast === "function") site.toast(t("session.failed")); }
    b.disabled = false;
    if (focused && document.activeElement === document.body) b.focus();
  };
  return b;
}
/** The file names under the row. @param {string[]} names */
function list(names) {
  const ul = document.createElement("ul"); ul.id = "ls-names"; ul.setAttribute("aria-label", t("session.list"));
  const rows = names.map(name => {
    const li = document.createElement("li");                                        // a long name wraps, after a «_» first: the names of a series can differ anywhere
    (name.match(/[^_]*_|[^_]+/g) || []).forEach((s, i) => li.append(...(i ? [document.createElement("wbr"), s] : [s])));
    return li;
  });
  ul.append(...rows);
  if (names.length <= ROWS) return [ul];
  const more = document.createElement("button"); more.type = "button"; more.id = "ls-more"; more.setAttribute("aria-controls", ul.id);
  const show = (/** @type {boolean} */ all) => {
    rows.forEach((li, i) => { li.hidden = !all && i >= FIRST; });
    more.setAttribute("aria-expanded", String(all)); more.textContent = all ? t("session.fewer") : t("session.all", { n: names.length });
  };
  more.onclick = () => show(more.getAttribute("aria-expanded") !== "true");
  show(false);
  return [ul, more];
}

/** @param {any} tau window.__TAURI__ @param {(f: { id: number, name: string, size: number }) => File} toFile @param {(files: File[]) => void} give hands the files to the page */
export function mount(tau, toFile, give) {
  if (!tau || !tau.core) return;
  const g = site;
  const catalogIn = async () => { for (let i = 0; i < 200 && g.I18N.rest; i++) await new Promise(r => setTimeout(r, 50)); };      // the texts are in the rest of the catalog
  const anchor = document.getElementById("demo");
  if (!anchor || !anchor.parentNode) return;
  const box = document.createElement("div");
  box.id = "last-session"; box.className = "sm"; box.hidden = true;
  anchor.after(box);
  let shown = "";
  async function draw() {
    await catalogIn();
    /** @type {{ n: number, names?: string[], missing: string[], work?: boolean, drawing?: boolean }} */ let v = { n: 0, missing: [] };
    try { v = await tau.core.invoke("session_last"); } catch (_) { /* no session: no button */ }
    const open = document.querySelectorAll("#flst > :not(#fl-up)").length > 0;          // files already open: nothing to reopen
    const gone = v.missing || [], now = JSON.stringify([v, open]);
    // A disabled row loses focus. Keep it through the startup timer and window focus refreshes.
    if (!open && shown && box.querySelector("button:disabled")) return;
    const inUse = box.contains(document.activeElement) || !!box.querySelector("[aria-expanded=true]");
    if (now === shown && inUse) return;                                                 // the open list and the keyboard focus stay; otherwise always a new button: update-restart.js waits for it
    shown = now;
    box.replaceChildren();
    box.hidden = !(v.n || v.drawing) || open;
    if (box.hidden) return;
    if (v.n) {
      const b = row(ICONS.session, t("session.reopen"), v.n, async () => {
        if (v.work && await workBack(g)) return true;
        const r = await tau.core.invoke("session_reopen");
        if (r.files.length) { await give(r.files.map(toFile)); shown = ""; return true; }     // drawn anew if the list of files is emptied later
        g.toast(t("session.failed")); shown = ""; await draw();                                     // the last file left between the drawing of the button and the click
        return false;
      });
      if (gone.length) {
        const more = gone.length - NAMES;
        b.title = t(more > 0 ? "session.missing.more" : "session.missing", { names: gone.slice(0, NAMES).join(", "), n: more });
      }
      box.append(b, ...(v.names?.length ? list(v.names) : []));                         // a program older than its pages gives no names
    }
    if (v.drawing) {
      const d = row(ICONS.drawing, t("session.drawing"), 0, async () => {
        if (await drawingBack(g)) return true;
        g.toast(t("session.drawing.busy")); return false;
      });
      d.id = "last-drawing"; box.append(d);
    }
  }
  draw();
  setTimeout(draw, 3000);                  // the engine writes the snapshot of the run that ended while it starts: ask again once it is surely done
  addEventListener("focus", draw);          // a file moved or removed meanwhile
  return draw;
}
