// @ts-strict
"use strict";
// Context help: every <button class="hq" data-help="key"> opens a short explanation (HELP[key]) next to it.
// Texts for students, in the catalogs (keys help.<key>.title / .body). To add one: a key here and a "?" button where it is needed. Classic script.
const HELP = {
  "convert": [I18N.t("help.convert.title"), I18N.t("help.convert.body")],
  "start": [I18N.t("help.start.title"), I18N.t("help.start.body")],
  "compressione": [I18N.t("help.compressione.title"), I18N.t("help.compressione.body")],
  "filegrandi": [I18N.t("help.filegrandi.title"), I18N.t("help.filegrandi.body")],
  "files": [I18N.t("help.files.title"), I18N.t("help.files.body")],
  "toolbar": [I18N.t("help.toolbar.title"), I18N.t("help.toolbar.body")],
  "nav": [I18N.t("help.nav.title"), I18N.t("help.nav.body")],
  "tools": [I18N.t("help.tools.title"), I18N.t("help.tools.body")],
  "prop": [I18N.t("help.prop.title"), I18N.t("help.prop.body")],
  "scorrimento": [I18N.t("help.scorrimento.title"), I18N.t("help.scorrimento.body")],
  "pnl-chrom": [I18N.t("help.pnlChrom.title"), I18N.t("help.pnlChrom.body")],
  "pnl-spec": [I18N.t("help.pnlSpec.title"), I18N.t("help.pnlSpec.body")],
  "pnl-xic": [I18N.t("help.pnlXic.title"), I18N.t("help.pnlXic.body")],
  "pnl-mrm": [I18N.t("help.pnlMrm.title"), I18N.t("help.pnlMrm.body")],
  "sn": [I18N.t("help.sn.title"), I18N.t("help.sn.body")],
  "pnl-map": [I18N.t("help.pnlMap.title"), I18N.t("help.pnlMap.body")],
  "mappa": [I18N.t("help.mappa.title"), I18N.t("help.mappa.body")],
  "origine": [I18N.t("help.origine.title"), I18N.t("help.origine.body")],
  "liste": [I18N.t("help.liste.title"), I18N.t("help.liste.body")],
  "losses": [I18N.t("help.losses.title"), I18N.t("help.losses.body")],

};

// The logo of the Info box is fetched and decoded now, not at the first open (it showed up ~2 s after the text).
const LOGO_WARM = new Image(); LOGO_WARM.src = "static/logo-64.png"; if (LOGO_WARM.decode) LOGO_WARM.decode().catch(() => {});
(() => {
  const pop = document.createElement("div"); pop.id = "helppop"; pop.hidden = true; pop.setAttribute("role", "dialog");   // a named non-modal dialog: screen readers announce it and it is not loose content outside the landmarks
  document.body.appendChild(pop);
  let cur = null;
  /** @type {HTMLElement | null} */
  let previous = null;
  /** @type {{button: HTMLElement} | null} */
  let asked = null;
  // Browsers cache failed imports by URL. Share the preload and change the URL only after failure.
  let retry = 0;
  const aboutCode = () => {
    const attempt = retry;
    const module = attempt ? import(`./help-about.js?retry=${attempt}`) : import("./help-about.js");
    return Promise.all([module, loadScript("logo-piccone.js").catch(() => {})])
      .then(x => x[0], err => { retry = attempt + 1; throw err; });
  };
  const aboutBtn = document.querySelector('[data-help="header"]');
  for (const ev of ["pointerenter", "focus"]) aboutBtn?.addEventListener(ev, () => { aboutCode().catch(() => {}); }, { once: true });
  const close = () => {
    const restore = pop.contains(document.activeElement);
    pop.hidden = true;
    if (restore) (cur?.isConnected ? cur : previous)?.focus({ preventScroll: true });
    cur = previous = asked = null;
  };
  // Let Tab reach the page without covering its destination. Keep the opener toggle, nested confirmations and the hidden field of a copy (compat.js) working.
  document.addEventListener("focusin", e => {
    const target = e.target;
    if (!pop.hidden && target instanceof Element && target !== cur && !pop.contains(target) && !target.closest('dialog:modal, [aria-hidden="true"]')) close();
  });
  document.addEventListener("click", e => {
    const docs = /** @type {Element} */ (e.target).closest("a[data-docs]");
    if (docs instanceof HTMLAnchorElement && SITO_PUBBLICO.docs && !window.MZLAB_DESKTOP &&
        !e.defaultPrevented && !e.ctrlKey && !e.metaKey && !e.shiftKey && !e.altKey && e.button === 0) {
      e.preventDefault();
      const opener = pop.contains(docs) && cur ? cur : docs;
      close();
      import("./docs-panel.js").then(m => m.openManual(opener)).catch(() => location.assign(docs.href));
      return;
    }
    const b = /** @type {HTMLElement | null} */ (/** @type {HTMLElement} */ (e.target).closest("[data-help]"));
    if (!b) {
      const target = /** @type {Element} */ (e.target);
      if (!pop.contains(target) && !target.closest("#askdlg")) close();
      return;
    }
    e.preventDefault(); e.stopPropagation();
    if (cur === b || asked?.button === b) return close();
    asked = null;
    const key = /** @type {string} */ (b.dataset.help), mk = /^modo-(full|ms2|mrm)$/.exec(key);
    const h = mk && typeof QMODI !== "undefined" ? [QMODI.M[ESP.didattica(mk[1])].name, QMODI.html(ESP.didattica(mk[1]))] : HELP[key];
    if (key === "header") {
      close();
      // Escape and a later request on the same button both invalidate this load.
      const request = { button: b };
      asked = request;
      window.sayLoading(aboutCode()).then(m => {
        if (asked !== request) return;
        asked = null;
        show(b, key, ["", m.about()], false);
        m.bind(pop, close);
      }, () => {
        if (asked !== request) return;
        asked = null;
        info(EH(I18N.t("errori.load")));
      });
    } else if (h) show(b, key, h, !!mk);
  }, true);
  /** Fills the box, puts it next to its button and opens it. @param {HTMLElement} b @param {string} key @param {string[]} h @param {boolean} wide */
  function show(b, key, h, wide) {
    pop.classList.toggle("newinfo", key === "header");
    pop.classList.toggle("wide", wide); pop.classList.remove("guide"); pop.classList.toggle("nt", !h[0]);
    // no title for the "Informazioni" box (key header)
    pop.innerHTML = `<div class="hp-t"><b>${h[0]}</b><button class="x" title="${I18N.t("help.close")}" aria-label="${I18N.t("help.close")}">&times;</button></div><div>${h[1]}</div>`;
    pop.querySelector(".x").onclick = close; pop.setAttribute("aria-label", h[0] ? String(h[0]).replace(/<[^>]+>/g, "") : (b.getAttribute("aria-label") || b.title || ""));
    // A palette result can be anchored to a temporary button removed after the click.
    previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    pop.hidden = false; cur = b; window.CLOSABLE?.add(pop, close, b);
    position(b);
    pop.scrollTop = 0;
    pop.querySelector("button")?.focus({ preventScroll: true });
  }
  /** @param {HTMLElement} b */
  function position(b) {
    const r = b.getBoundingClientRect(), w = pop.offsetWidth, hgt = pop.offsetHeight;
    let left = Math.min(innerWidth - w - 8, Math.max(8, r.left - 12)), top = r.bottom + 6;
    if (top + hgt > innerHeight - 8) top = Math.max(8, r.top - hgt - 6);
    pop.style.left = left + "px"; pop.style.top = top + "px";
  }
  addEventListener("resize", () => {
    if (cur && !pop.hidden) position(cur);
  });
  document.addEventListener("keydown", e => { if (e.key !== "Escape") return; if (!pop.hidden) e.preventDefault(); close(); });      // one Esc closes only the help box, not the notice that opened it
  addEventListener("scroll", e => {
    // The header stays fixed while charts and file lists scroll behind About.
    if (!pop.classList.contains("newinfo") && !pop.contains(/** @type {Node} */ (e.target))) close();
  }, true);
})();
// the download button under the drop zone is for the site: inside the desktop app it makes no sense
{ const rm = () => { if (window.MZLAB_DESKTOP) document.getElementById("dlrow")?.remove(); }; if (document.readyState === "loading") addEventListener("DOMContentLoaded", rm); else rm(); }
