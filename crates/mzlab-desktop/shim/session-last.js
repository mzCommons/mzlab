// Desktop app: on the start page, one button above the Recent list reopens the files of the last session («Reopen last session (N files)»). The app still starts empty:
// nothing reopens by itself. The engine keeps the files and the work of the run at every cold start (`session_last.rs`, `session_work.rs`) and gives only a count and the names
// of files that are gone, which the box tells also when none is left. One click puts both back and loads the page again, so the session opens as after a reload: integrations, notes, panels. A last session of an older
// version has only the paths: its files are registered like a dialog. The button leaves with the start page once any file is open.
// The drawing of a run that held no file (the app closed or stopped before it was saved to a file) has a button of its own, «Reopen last drawing».
// Page only, loaded by desktop-shim.js inside the app (copied by prepare.py); the site restores its session from the browser's storage.

const CHOICES = "mzlab.last.choices";                 // what reset.js put aside at the cold start: the choices kept in localStorage
const NAMES = 3;                                      // names of missing files written out, the others as a number
const read = () => { try { return JSON.parse(localStorage.getItem(CHOICES) || "{}") || {}; } catch (_) { return {}; } };

/** The files and the work of the last session in the engine's store again, then the page once more. @param {any} g window @returns {Promise<boolean>} false = only paths were kept */
async function workBack(g) {
  if (typeof g.nbSave === "function") await g.nbSave(true);                        // a drawing of this run is in the store first: it wins over the kept one
  const last = read(), pending = last["mzlab.nbpending"] || "";
  if (!JSON.parse((await g.MZLAB_RUST.rpc({ op: "lr_session_back", pending })).info).n) return false;
  g.QQ_RESETTING = true;                                                           // from here this page saves nothing: its empty session would replace the one just put back
  try {
    localStorage.removeItem("mzlab.nbpending"); localStorage.removeItem(CHOICES);
    for (const [k, v] of Object.entries(last)) if (k !== "mzlab.nbpending" && typeof v === "string") localStorage.setItem(k, v);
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

/** @param {any} tau window.__TAURI__ @param {(f: { id: number, name: string, size: number }) => File} toFile @param {(files: File[]) => void} give hands the files to the page */
export function mount(tau, toFile, give) {
  if (!tau || !tau.core) return;
  const t = (/** @type {string} */ k, /** @type {Record<string, unknown>} */ p = {}) => /** @type {any} */ (window).I18N.t(k, p);
  const g = /** @type {any} */ (window);
  const catalogIn = async () => { for (let i = 0; i < 200 && g.I18N.rest; i++) await new Promise(r => setTimeout(r, 50)); };      // the texts are in the rest of the catalog
  const anchor = document.getElementById("recent") || document.getElementById("demo");
  if (!anchor || !anchor.parentNode) return;
  const box = document.createElement("div");
  box.id = "last-session"; box.className = "sm"; box.hidden = true;
  box.style.cssText = "margin-bottom:8px";                                          // the example files come right under it
  anchor.before(box);
  async function draw() {
    await catalogIn();
    /** @type {{ n: number, missing: string[], work?: boolean, drawing?: boolean }} */ let v = { n: 0, missing: [] };
    try { v = await tau.core.invoke("session_last"); } catch (_) { /* no session: no button */ }
    box.replaceChildren();
    const open = document.querySelectorAll("#flst > :not(#fl-up)").length > 0;          // files already open: nothing to reopen
    const gone = v.missing || [];
    box.hidden = !(v.n || v.drawing || gone.length) || open;
    if (box.hidden) return;
    if (v.drawing) {
      const d = document.createElement("button"); d.type = "button"; d.className = "bt"; d.id = "last-drawing"; d.style.cssText = "margin:2px 4px 2px 0;min-height:24px"; d.textContent = t("session.drawing");
      d.onclick = async () => {
        d.disabled = true;
        try { if (await drawingBack(g)) return; g.toast(t("session.drawing.busy")); } catch (_) { g.toast(t("session.failed")); }
        d.disabled = false;
      };
      box.append(d);
    }
    if (gone.length) {                                                                  // said before the click: the page loads again after it
      const p = document.createElement("p"), more = gone.length - NAMES; p.className = "mu"; p.id = "last-missing";
      const key = more > 0 ? (v.n ? "session.missing.more" : "session.gone.more") : (v.n ? "session.missing" : "session.gone");
      p.textContent = t(key, { names: gone.slice(0, NAMES).join(", "), n: more });
      box.append(p);
    }
    if (!v.n) return;
    const b = document.createElement("button");
    b.type = "button"; b.className = "bt"; b.textContent = v.n === 1 ? t("session.reopen.one") : t("session.reopen", { n: v.n });
    b.onclick = async () => {
      b.disabled = true;
      try {
        if (v.work && await workBack(g)) return;
        const r = await tau.core.invoke("session_reopen");
        if (r.files.length) await give(r.files.map(toFile));
        else b.disabled = false;
        if (r.missing.length && typeof g.toast === "function") g.toast(t("session.missing", { names: r.missing.join(", ") }));
      } catch (_) { b.disabled = false; if (typeof g.toast === "function") g.toast(t("session.failed")); }
    };
    box.prepend(b);
    if (v.work) { const note = document.createElement("p"); note.className = "mu"; note.textContent = t("session.reopen.note"); box.append(note); }
  }
  draw();
  setTimeout(draw, 3000);                  // the engine writes the snapshot of the run that ended while it starts: ask again once it is surely done
  addEventListener("focus", draw);          // a file moved or removed meanwhile
  return draw;
}
