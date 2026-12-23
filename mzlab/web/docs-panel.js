// @ts-check
// Only loaded on demand. The installed app retains its external manual link.
const panel = document.createElement("aside");
panel.id = "docs-panel";
panel.hidden = true;
const bar = document.createElement("div");
const title = document.createElement("strong");
title.id = "docs-heading";
panel.setAttribute("aria-labelledby", title.id);
const full = document.createElement("a");
full.target = "_blank";
full.rel = "noopener";
const close = document.createElement("button");
close.type = "button";
close.textContent = "\u00d7";
full.innerHTML = '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false"><path d="M7 17 17 7M8 7h9v9"/></svg>';
bar.append(title, full, close);
panel.append(bar);
document.body.append(panel);
/** @type {HTMLElement | null} */
let trigger = null;

function dismiss() {
  panel.hidden = true;
  panel.querySelector("iframe")?.remove();
  trigger?.focus({ preventScroll: true });
  trigger = null;
}

close.onclick = dismiss;
ESC.registra({ id: "docs-panel", prio: 24, aperto: () => !panel.hidden, chiudi: dismiss });

/** @param {HTMLElement} opener */
export function openManual(opener) {
  trigger = opener;
  title.textContent = I18N.t("help.header.docs");
  close.title = I18N.t("help.close");
  close.setAttribute("aria-label", close.title);
  full.title = I18N.t("help.header.fullTab");
  full.setAttribute("aria-label", full.title);
  if (panel.hidden) {
    const frame = document.createElement("iframe");
    frame.setAttribute("aria-label", title.textContent);   // not title: it would show a tooltip over the page
    const home = new URL("docs/index.html", location.href);
    full.href = home.href;
    frame.onload = () => {
      const doc = frame.contentDocument;
      if (!doc || doc.location.origin !== location.origin) return;
      full.href = doc.location.href;
      doc.addEventListener("keydown", e => {
        if (e.key === "Escape" && !e.defaultPrevented && !e.isComposing) {
          e.preventDefault();
          dismiss();
        }
      });
    };
    frame.src = home.href;
    panel.append(frame);
    panel.hidden = false;
  }
  close.focus({ preventScroll: true });
}
