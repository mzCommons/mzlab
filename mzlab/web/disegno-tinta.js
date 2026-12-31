// @ts-check
// Ketcher in the colours of the site: its active and hovered tools take the page tint (--tint) and accent (--accent) instead of Ketcher's own teal.
// The frame is a separate document, so the theme values are copied onto its root now and again whenever the page theme changes.

/** @param {Document} d the document of the Ketcher frame */
export function mountTint(d) {
  const st = d.createElement("style");
  const selected = 'button[class*="ActionButton-module_selected"]:enabled,#tp-bar button.tp-sel:enabled';
  st.textContent = '.active,[class*="ActionButton-module_selected"]{background-color:var(--k-tint,#d6ecef)!important;color:var(--k-acc,#157171)!important}' +
    '.active svg,[class*="ActionButton-module_selected"] svg{color:var(--k-acc,#157171)!important}' +
    // Darken only the pale element labels on the white toolbar and its grey selection. The drawing keeps its atom colours.
    '[data-testid="right-toolbar"]{--k-symbol-ink:color-mix(in srgb,currentColor 60%,black)}' +
    '[data-testid="right-toolbar"] :is([data-testid="O-button"],[data-testid="S-button"],[data-testid="P-button"],[data-testid="F-button"],[data-testid="Cl-button"])>span{color:var(--k-symbol-ink)}' +
    // Keep the toolbar footprint, including when its groups wrap on a tablet.
    '[class*="App-module_top"]{--k-divider:color-mix(in srgb,var(--k-muted) 65%,transparent)}' +
    '[class*="App-module_top"] hr{border-color:var(--k-divider);background:var(--k-divider);opacity:1}' +
    '[class*="App-module_top"] [data-testid="save-file-button"]{position:relative}' +
    '[class*="App-module_top"] [data-testid="save-file-button"]::after{content:"";position:absolute;right:0;top:20%;height:60%;width:1px;background:var(--k-divider);pointer-events:none}' +
    // A persistent inner edge distinguishes selection from hover without covering the focus outline.
    selected + '{box-shadow:inset 0 0 0 2px var(--k-acc)}' +
    '@media(forced-colors:active){' + selected + '{outline:2px solid Highlight;outline-offset:-3px}}' +
    // hover and press: the same grey-slate as the page (Ketcher's own hover is teal #188794 on the icon and on the selected button)
    '[class*="ActionButton-module_button"]:hover{color:var(--k-acc,#157171)!important;background-color:var(--k-tint,#d6ecef)!important}' +
    '[class*="ActionButton-module_selected"]:hover,[class*="ActionButton-module_button"]:active:hover{color:var(--k-acc,#157171)!important;background-color:var(--k-tint,#d6ecef)!important}' +
    '[class*="ToggleButtonGroup-module_button"]:hover,[class*="TextButton-module_isActive"]:hover,[class*="SpecialSymbolsButton-module_activeTextButton"]:hover{color:var(--k-acc,#157171)!important;background-color:var(--k-tint,#d6ecef)!important}' +
    // the teal tokens of Ketcher (icon hover, active menu, links, tab hover, primary button) become the accent
    ':root,.Ketcher-polymer-editor-root{--color-icon-hover:var(--k-acc,#157171)!important;--color-icon-activeMenu:var(--k-acc,#157171)!important;--color-text-secondary:var(--k-acc,#157171)!important;' +
    '--color-link-hover:var(--k-acc,#157171)!important;--color-link-active:var(--k-acc,#157171)!important;--color-tab-hover:var(--k-acc,#157171)!important;' +
    '--color-button-primary-hover:var(--k-acc,#157171)!important;--color-button-primary-active:var(--k-acc,#157171)!important;--color-button-group-active:var(--k-acc,#157171)!important}';
  d.head.appendChild(st);
  const copy = () => {
    const cs = getComputedStyle(document.documentElement), r = d.documentElement.style;
    r.setProperty("--k-muted", cs.getPropertyValue("--muted").trim());
    r.setProperty("--k-tint", cs.getPropertyValue("--tint").trim()); r.setProperty("--k-acc", cs.getPropertyValue("--accent").trim());
  };
  copy();
  new MutationObserver(copy).observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme", "data-a11y-bg", "data-pal"] });
}
