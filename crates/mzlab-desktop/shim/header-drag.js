// Desktop app: the page's header is the title bar (macOS overlay bar, Windows and Linux no system bar). Everything in it that is not a control drags the window and a double click
// zooms it: the free space of the tab strip (#nav) and of the toolbar (#stbar) too, which fill most of its width, and the text that is not a control. A control, a menu or a
// window button keeps its click. One listener each on the document, mounted at once (the header need not exist yet; a header the page builds again keeps working). Not in full screen.
// Page only, loaded by desktop-shim.js inside the app (copied by prepare.py); tests/e2e_shim_titlebar.py and the node test run it with a fake window.

const CONTROLS = "button,a,input,select,textarea,label,summary,[role=button],[role=tab],[role=menu],[role=menuitem],[role=dialog],[role=listbox],[role=tooltip],[popover],dialog,[contenteditable],#win-ctl";

/** The header, when `target` is free space of it (no control, menu or window button), else null. @param {EventTarget | null} target */
export function freeSpace(target) {
  const t = /** @type {Element | null} */ (target), h = t && t.closest ? t.closest("header") : null;
  return h && (t === h || !t.closest(CONTROLS)) ? h : null;
}

/** The header a press lands on when it may drag or zoom the window, else null. @param {MouseEvent} e @param {boolean} fullScreen */
export function headerOf(e, fullScreen) {
  return e.button !== 0 || fullScreen ? null : freeSpace(e.target);
}

/** @param {{ startDragging: () => Promise<void>, toggleMaximize: () => Promise<void> }} win @param {HTMLElement} root the <html> element (class desk-fs = full screen) */
export function mount(win, root) {
  const full = () => !!document.fullscreenElement || root.classList.contains("desk-fs");
  document.addEventListener("mousedown", e => { if (e.detail === 1 && headerOf(e, full())) win.startDragging().catch(() => {}); }, true);
  document.addEventListener("dblclick", e => { if (headerOf(e, full())) win.toggleMaximize().catch(() => {}); }, true);
}
