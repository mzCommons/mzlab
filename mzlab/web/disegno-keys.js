// @ts-strict
// @ts-noany
// Keyboard commands shared by the drawing frame and the surrounding page.
/** @param {Document} d @param {() => boolean} removePicked @param {(x: number, y: number) => void} menu */
export function mountKeys(d, removePicked, menu) {
  d.addEventListener("keydown", ev => {
    if (ev.key === "Escape") {
      const m = document.getElementById("ctx");
      if (m) m.hidden = true;
      return;
    }
    if ((ev.key === "Delete" || ev.key === "Backspace") && removePicked()) {
      ev.preventDefault();
      ev.stopPropagation();
      return;
    }
    if (ev.key === "ContextMenu" || (ev.key === "F10" && ev.shiftKey)) {
      ev.preventDefault();
      const w = d.defaultView;
      if (w) menu(w.innerWidth / 2, w.innerHeight / 2);
    }
  }, true);
  // Keys do not bubble out of the editor. Only pass on a search shortcut the editor left unused.
  d.defaultView?.addEventListener("keydown", ev => {
    if (ev.defaultPrevented || ev.isComposing || !(ev.ctrlKey || ev.metaKey) || ev.altKey || ev.shiftKey || (ev.key || "").toLowerCase() !== "k") return;
    const search = new KeyboardEvent("keydown", { key: ev.key, ctrlKey: ev.ctrlKey, metaKey: ev.metaKey, cancelable: true });
    if (!document.dispatchEvent(search)) ev.preventDefault();
  });
}
