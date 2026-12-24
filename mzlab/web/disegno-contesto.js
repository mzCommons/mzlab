// @ts-check
// In portrait, keep the full toolbar width and show the open panel below the canvas. From 720 to 960 px the panel
// stands beside the canvas (app-panels.css) in a 284 px column, so these rules leave that range alone.
const LAYOUT = `
  #ds-properties .ds-row {min-height:23px}
  #ds-properties>.ds-identity, #ds-properties>strong {color:var(--accent);font-weight:600}
  #ds-properties>strong {display:block;border-top:1px solid var(--line);margin-top:7px;padding-top:7px}
  #ds-properties .bar {margin:8px 0;gap:12px}
  #v-draw :is(#ds-properties .bar>*,#anal-table) {color:var(--accent);border:0;background:none;
    padding:3px 0;font:inherit;text-decoration:underline;text-underline-offset:3px}
  #v-draw #draw-summary .ds-row:last-child {margin:0;justify-content:space-between}
  #v-draw #ds-mass {margin:0 auto 0 0}
  #v-draw label[for=ds-precision] {font-size:12px;color:var(--muted)}
  #v-draw #draw-summary #ds-precision {width:110px;max-width:none;min-width:88px;flex:0 1 auto;font-size:14px;padding-block:2px}
  #v-draw #anal-comp {margin-block:6px;line-height:1.6;font-variant-numeric:tabular-nums}
  #anal-comp span {white-space:nowrap}
  #v-draw .brief>:not(.card,#ds-preview.on), #v-draw .brief .rq-h, #v-draw .brief .rq-b>:not(#cut-note,#mech-list,#mech-note,#cut-card-b>.bar), #v-draw .brief .bar>:not(#ds-apply),
  #v-draw .brief:not(:has(#ds-preview.on:not([hidden]),#cut-note:not(:empty),#mech-list:not(:empty),#mech-note:not(:empty))) {display:none}
  @media (max-width:719.98px) and (orientation:portrait), (min-width:960px) and (max-width:1000px) and (orientation:portrait) {
    #v-draw:not(.noside) #kframe {height:48svh}
    #v-draw:not(.noside) aside {border-top:1px solid var(--line)}
  }
  @media (min-width:960px) and (max-width:1000px) and (orientation:portrait) {
    #v-draw:not(.noside) aside {display:grid;grid-template-columns:26% minmax(0,1fr);column-gap:10px}
    #v-draw aside>* {grid-column:1/-1;min-width:0}
    #v-draw #quick-card {grid-column:1}
    #v-draw #draw-summary {grid-column:2;display:flex;align-items:center;gap:12px;padding-inline:0}
    #draw-summary .ds-row {min-width:0;flex:1}
    #draw-summary .ds-row:last-child {flex:none}
    #v-draw label[for=ds-precision] {position:absolute;clip-path:inset(50%);width:1px}
    #v-draw #ds-formula {font-size:min(19px,var(--ds-fs,24px))}
    #v-draw #an-grp:not([hidden]) {display:grid;grid-template-columns:1fr 1fr;column-gap:24px}
    #an-grp>* {grid-column:1/-1}
    #an-grp #ds-properties {grid-column:1}
    #an-grp #anal-card {grid-column:2}
    #v-draw #draw-footer {position:static;margin-top:8px}
  }`;
// The two analysis tabs belong to mountSections. Move the canvas tools into
// the molecule panel before mountCards takes its snapshot of tabs and panels.
export function mountToolGroups() {
  const panel = document.getElementById("an-grp");
  const molecule = document.getElementById("draw-structure");
  const cuts = document.getElementById("cut-grp");
  const scheme = document.getElementById("mech-grp");
  const tabs = document.getElementById("draw-sections");
  if (!panel || !molecule || !cuts || !scheme || !tabs || !document.getElementById("draw-reactivity")) return;
  const layout = document.createElement("style");
  layout.textContent = LAYOUT;
  document.head.append(layout);
  const groups = [cuts, scheme];
  const hide = (/** @type {HTMLElement} */ group) => {
    group.querySelectorAll('button[aria-pressed=true]').forEach(b => {
      if (b instanceof HTMLButtonElement && b.getAttribute("aria-pressed") === "true") b.click();
    });
    group.hidden = true;
  };
  /** `brief`: a tool chosen from the toolbar keeps its options in its own menu, so the panel adds only what the menu cannot show (the result of a cut, the arrows drawn). */
  function reveal(/** @type {HTMLElement} */ group, brief = false) {
    if (panel?.hidden) molecule?.click();
    for (const other of groups) if (group !== other && !other.hidden) hide(other);
    group.classList.toggle("brief", brief);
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
    if (label === "draw.cut.heading") reveal(cuts, true);
    else if (label === "draw.mech.heading" || label === "draw.palette.scheme") reveal(scheme, true);
  });
  document.addEventListener("mzlab-card-open", e => {
    const card = /** @type {CustomEvent<Element>} */ (e).detail;
    for (const group of groups) if (card && group.contains(card)) reveal(group);
  });
  new MutationObserver(() => {
    if (panel.hidden) for (const group of groups) if (!group.hidden) hide(group);
  }).observe(panel, {attributes:true, attributeFilter:["hidden"]});
}
