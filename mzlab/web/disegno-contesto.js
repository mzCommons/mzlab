// @ts-check
// The two analysis tabs belong to mountSections. Move the canvas tools into
// the molecule panel before mountCards takes its snapshot of tabs and panels.
export function mountToolGroups() {
  const panel = document.getElementById("an-grp");
  const molecule = document.getElementById("draw-structure");
  const cuts = document.getElementById("cut-grp");
  const scheme = document.getElementById("mech-grp");
  const tabs = document.getElementById("draw-sections");
  if (!panel || !molecule || !cuts || !scheme || !tabs || !document.getElementById("draw-reactivity")) return;
  // In portrait, keep the full toolbar width and show the open panel below the canvas.
  const layout = document.createElement("style");
  layout.textContent = `
  #ds-properties .ds-row {min-height:23px}
  #ds-properties>.ds-identity, #ds-properties>strong {color:var(--accent);font-weight:600}
  #ds-properties>strong {display:block;border-top:1px solid var(--line);margin-top:7px;padding-top:7px}
  #ds-properties .bar {margin:8px 0}
  @media (max-width:1000px) and (orientation:portrait) {
    #v-draw:not(.noside) #kframe {height:48svh}
    #v-draw:not(.noside) aside {border-top:1px solid var(--line)}
  }
  @media (min-width:760px) and (max-width:1000px) and (orientation:portrait) {
    #v-draw:not(.noside) aside {display:grid;grid-template-columns:minmax(0,2fr) minmax(0,3fr);
      grid-template-rows:auto auto 1fr;column-gap:20px;align-items:start}
    #v-draw aside>* {grid-column:1;min-width:0}
    #v-draw #draw-sections {grid-area:1/2}
    #v-draw aside>[role=tabpanel] {grid-area:2/2/5/3}
    #v-draw #draw-footer {position:static;margin-top:8px}
  }`;
  document.head.append(layout);
  const groups = [cuts, scheme];
  const hide = (/** @type {HTMLElement} */ group) => {
    group.querySelectorAll('button[aria-pressed=true]').forEach(b => {
      if (b instanceof HTMLButtonElement && b.getAttribute("aria-pressed") === "true") b.click();
    });
    group.hidden = true;
  };
  function reveal(/** @type {HTMLElement} */ group) {
    if (panel?.hidden) molecule?.click();
    for (const other of groups) if (group !== other && !other.hidden) hide(other);
    group.hidden = false;
    const toggle = group.querySelector(".rq-tg");
    if (toggle instanceof HTMLButtonElement && toggle.getAttribute("aria-expanded") === "false") toggle.click();
  }
  for (const group of groups) {
    const trigger = document.getElementById(group.getAttribute("aria-labelledby") || "");
    if (!trigger) continue;
    trigger.removeAttribute("role");
    trigger.removeAttribute("aria-selected");
    trigger.hidden = true;
    trigger.onclick = () => reveal(group);
    group.setAttribute("role", "group");
    const close = document.createElement("button");
    close.type = "button";
    close.textContent = I18N.t("common.close");
    close.onclick = () => { hide(group); molecule.focus(); };
    group.append(close);
    panel.prepend(trigger, group);
  }
  document.addEventListener("mzlab-draw-tool", e => {
    const label = /** @type {CustomEvent<string>} */ (e).detail;
    if (label === "draw.cut.heading") reveal(cuts);
    else if (label === "draw.mech.heading" || label === "draw.palette.scheme") reveal(scheme);
  });
  document.addEventListener("mzlab-card-open", e => {
    const card = /** @type {CustomEvent<Element>} */ (e).detail;
    for (const group of groups) if (card && group.contains(card)) reveal(group);
  });
  new MutationObserver(() => {
    if (panel.hidden) for (const group of groups) if (!group.hidden) hide(group);
  }).observe(panel, {attributes:true, attributeFilter:["hidden"]});
}
