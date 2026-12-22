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
  close.textContent = I18N.t("help.close");
  full.textContent = I18N.t("help.header.fullTab");
  if (panel.hidden) {
    const frame = document.createElement("iframe");
    frame.title = title.textContent;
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
