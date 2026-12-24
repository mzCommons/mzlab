// Desktop app: every export (figure, table, report, drawing, mzML copy) ends in a line that says where the file went, with «Show in folder». The engine lets the
// download go to the Downloads folder and sends `export-saved` {ok, name, folder} (`export_saved.rs`); the path stays in the engine, the page never sees it.
// Page only, loaded by desktop-shim.js inside the app (copied by prepare.py); the site's downloads are the browser's.

/** @param {{ ok?: boolean, name?: string, folder?: string, id?: number }} p @param {() => void} reveal */
export function notice(p, reveal) {
  const t = (/** @type {string} */ k, /** @type {Record<string, unknown>} */ q = {}) => /** @type {any} */ (window).I18N.t(k, q);
  const g = /** @type {any} */ (window);
  const box = document.createElement("div");
  box.className = "toast-msg show"; box.setAttribute("role", p.ok ? "status" : "alert"); box.style.pointerEvents = "auto";      // the toast container passes clicks through; this notice has a button
  const text = document.createElement("span"); text.textContent = p.ok ? t("export.saved", { name: p.name || "", folder: p.folder || "" }) : t("err.export.failed", { name: p.name || "", reason: t("err.export.failed.why") });
  const b = document.createElement("button"); b.type = "button"; b.className = "bt"; b.textContent = t("export.saved.show");
  box.append(text); if (p.ok) box.append(" ", b);
  let host = document.getElementById("toast-container");
  if (!host) { host = document.createElement("div"); host.id = "toast-container"; host.className = "toast-container"; host.setAttribute("aria-live", "polite"); document.body.appendChild(host); }
  host.appendChild(box);
  const close = typeof g.avvisoAuto === "function" ? g.avvisoAuto(box, { ms: p.ok ? 8000 : 20000 }) : () => box.remove();
  b.onclick = () => { reveal(); close(); };
}

/** @param {any} tau window.__TAURI__ @param {typeof notice} [show] the notice (a test gives its own) */
export function mount(tau, show = notice) {
  if (!tau || !tau.event || typeof tau.event.listen !== "function") return;
  tau.event.listen("export-saved", (/** @type {{ payload?: { ok?: boolean, name?: string, folder?: string, id?: number } }} */ ev) => {
    show((ev && ev.payload) || {}, () => { tau.core.invoke("export_reveal", { id: (ev.payload || {}).id }).catch(() => { /* the file manager did not open: nothing to undo */ }); });
  });
}
