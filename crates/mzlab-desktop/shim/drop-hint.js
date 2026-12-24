// Desktop app: the same page-wide overlay as the site while files are dragged over the window. The webview swallows the HTML drag events (no dragenter), so the
// native ones drive it: drag-enter shows it (only when the drag carries files), drag-leave ends it (the drop is ended by desktop-shim.js). Page only, loaded by desktop-shim.js (copied by prepare.py).

/** @param {any} T the Tauri global */
export function mount(T) {
  if (!T.event) return;
  const hint = (/** @type {boolean} */ on) => { if (typeof DROP !== "undefined") DROP.hint(on); };
  let held = false;
  const set = (/** @type {boolean} */ on) => { held = on; hint(on); };
  T.event.listen("tauri://drag-enter", (/** @type {{ payload?: { paths?: string[] } }} */ ev) => { if (ev.payload?.paths?.length) set(true); });
  T.event.listen("tauri://drag-over", () => { if (held) hint(true); });
  T.event.listen("tauri://drag-leave", () => set(false));
  // A queued move with a button down can arrive after drag-enter. Only a released move recovers a missed drag-leave.
  addEventListener("pointermove", e => { if (held && e.buttons === 0) set(false); }, true);
}
