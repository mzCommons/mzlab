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
  // no pointer event reaches the page during a native drag: one that does means the drag is over and its drag-leave was missed
  addEventListener("pointermove", () => { if (held) set(false); }, true);
}
