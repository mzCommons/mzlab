// @ts-check
"use strict";
// Only the page-wide hint is lazy. DROP.bind replays the current state, never a cancelled drag.
(() => {
  const ov = document.createElement("div");
  ov.id = "drop-all"; ov.setAttribute("role", "status"); ov.setAttribute("aria-live", "polite"); ov.hidden = true; document.body.appendChild(ov);
  let off = 0;
  DROP.bind((state, held) => {
    clearTimeout(off);
    ov.hidden = !state;
    if (!state) return;
    const bad = state === "none";
    const text = I18N.t(bad ? "drop.all.none" : state === "add" ? "drop.all.add" : "drop.all.here");
    if (ov.textContent !== text) ov.textContent = text;
    ov.classList.toggle("bad", bad);
    off = window.setTimeout(() => { ov.hidden = true; }, bad ? 3500 : held ? 600000 : 700);
  });
})();
