// @ts-strict
// «Install from file…» of the Libraries window (app only): the user picks mzLab-libraries-<version>.zip of the release page in the system dialog and the engine
// installs its packages with the same checks as a download (LIB-OFFLINE-ZIP, #5238). The page never sees the path; nothing goes over the network.

/** @param {HTMLElement | null} box @param {{ T: () => any, errText: (key: string, params?: any) => string, refresh: () => Promise<unknown>, reload: () => Promise<unknown> }} o */
export function mount(box, o) {
  const T = o.T();
  if (!box || !T) return;
  const t = (/** @type {string} */ k, /** @type {any} */ p = {}) => I18N.t(k, p);
  const go = document.createElement("button"), st = document.createElement("span");
  go.type = "button"; go.id = "lib-zip-go"; go.title = t("lib.zip.title"); go.textContent = t("lib.zip.go");
  st.id = "lib-zip-st"; st.className = "sm"; st.setAttribute("aria-live", "polite");
  box.replaceChildren(go, " ", st);
  go.onclick = async () => {
    go.disabled = true; st.textContent = "";
    let off = null;
    try {
      const bus = window.__TAURI__ && window.__TAURI__.event;      // `T` is `core`: the events are beside it
      if (bus) off = await bus.listen("lib-progress", (/** @type {{ payload: any }} */ ev) => { const p = ev.payload; st.textContent = p.phase ? `${p.id}: ${t(p.phase === "unpack" ? "lib.avail.unpack" : "lib.avail.index")}` : t("lib.zip.step", { id: p.id, i: p.piece, n: p.pieces }); });
      const j = JSON.parse(await T.invoke("lib_install_zip"));
      if (j.status === "error") st.textContent = o.errText(j.error_key, { detail: j.detail });
      else if (j.cancelled) st.textContent = "";
      else { st.textContent = t("lib.zip.done", { n: j.done.length, sha: String(j.zip_sha256 || "").slice(0, 12) }); await o.refresh(); await o.reload(); }
    } catch (e) { st.textContent = o.errText("lib.dl.err.io", { detail: String(/** @type {any} */ (e) && /** @type {any} */ (e).message || e) }); }
    finally { if (typeof off === "function") off(); go.disabled = false; }
  };
}
