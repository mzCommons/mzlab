// Desktop app on macOS: the three window buttons (the traffic lights) sit on the line of the header's own controls, whatever makes the header: text size, zoom, a new toolbar.
// The page measures that line and tells the app (src/lights_mac.rs), which moves the lights there and answers where they end; the header starts after them (--mac-room, desktop-titlebar.css).
// Page only, loaded by desktop-shim.js inside the app (copied by prepare.py); tests/e2e_shim_titlebar.py runs it with a fake window, e2e_smoke.py checks the real one.

/** The free space between the lights and the first control, in CSS pixels. */
export const GAP = 32;

/** The centre of the first control on show, in CSS pixels from the top of the header; null while the header shows none. @param {Element | null} header */
export function line(header) {
  if (!header) return null;
  const top = header.getBoundingClientRect().top;
  let best = null;
  for (const e of header.querySelectorAll("button,select,input,a")) {
    const r = e.getBoundingClientRect();
    if (!r.width || !r.height || e.closest("[popover],[role=menu],dialog")) continue;
    // a narrow window puts the header on more lines: the lights belong to the first one, and there to the control beside them
    if (!best || r.bottom <= best.top || (r.top < best.bottom && r.left < best.left)) best = r;
  }
  return best && (best.top + best.bottom) / 2 - top;
}

/** @param {(cmd: string, args: object) => Promise<any>} invoke @param {HTMLElement} root the <html> element (class desk-fs = full screen, where the system hides the lights) */
export function mount(invoke, root) {
  let told = "", due = 0;
  const tell = async () => {
    due = 0;
    if (root.classList.contains("desk-fs")) { told = ""; return; }
    const y = line(document.querySelector("header"));
    // the width of the page changes with its zoom, and the lights do not scale with it
    const now = `${y} ${innerWidth}`;
    if (y === null || now === told) return;
    told = now;
    try {
      const right = await invoke("mac_lights", { y });
      if (typeof right === "number") root.style.setProperty("--mac-room", `${Math.round(right + GAP)}px`);
    } catch (_) { told = ""; }      // the next change tries again; the lights stay on the line of the usual header
  };
  const soon = () => { due = due || requestAnimationFrame(tell); };
  const start = () => {
    const header = document.querySelector("header");
    if (!header) return;
    const size = new ResizeObserver(soon);
    size.observe(header);
    for (const e of header.children) size.observe(e);
    new MutationObserver(soon).observe(header, { childList: true, subtree: true, attributes: true, attributeFilter: ["class", "hidden", "style"] });
    new MutationObserver(soon).observe(root, { attributes: true, attributeFilter: ["class", "style"] });
    addEventListener("resize", soon);
    soon();
  };
  if (document.readyState === "loading") addEventListener("DOMContentLoaded", start); else start();
}
