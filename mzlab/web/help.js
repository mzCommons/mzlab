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
  const doi = "10.5281/zenodo.24946752"; // concept DOI in CITATION.cff
  const doiUrl = "https://doi.org/" + doi;
  function about() {
    const C = window.IMPCOMP;
    const name = C.esc(window.APP_NAME || "");
    const icons = {
      file: "M14 3H7Q4 3 4 6V18Q4 21 7 21H17Q20 21 20 18V9L14 3V7Q14 9 16 9H20M12 12V18M9 15H15",
      book: "M12 6Q7 3 2 5V19Q7 17 12 20Q17 17 22 19V5Q17 3 12 6V20",
      download: "M12 3V15M7 10L12 15L17 10M3 15V18Q3 21 6 21H18Q21 21 21 18V15",
      chat: "M7 18L3 21V8Q3 4 7 4H17Q21 4 21 8V14Q21 18 17 18Z M8 10H16M8 13H13",
      quote: "M9 5C5 6 3 10 3 15Q3 18 6 18H9V12H5M20 5C16 6 14 10 14 15Q14 18 17 18H20V12H16",
      go: "M6 18L18 6M7 6H18V17",
      down: "M6 9L12 15L18 9",
      mail: "M5 5H19Q22 5 22 8V16Q22 19 19 19H5Q2 19 2 16V8Q2 5 5 5ZM3 7L12 13L21 7",
    };
    function ico(/** @type {keyof typeof icons} */ k){return '<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="'+icons[k]+'"/></svg>'}
    const repo = "https://github.com/mzCommons/mzlab";
    /** @param {keyof typeof icons} icon @param {string} label @param {string} href */
    const link = (icon, label, href, tip = "") =>
      `<a class="ir" href="${href}"${tip ? ` title="${C.esc(tip)}"` : ""} ${icon === "mail" ? "" : 'target="_blank" rel="noopener"'} ${icon === "book" ? "data-docs" : ""}>${ico(icon)}<span>${label}</span>${ico("go")}</a>`;
    const build = I18N.t("help.header.build", { version: window.MZLAB_VERSION || "?", date: window.MZLAB_DATE || "?" });
    const commit = I18N.t("help.header.build.tip", { commit: (window.MZLAB_COMMIT || "dev").slice(0, 7) });
    const tour = I18N.t(typeof E !== "undefined" && E.files?.length ? "tour.settings.redo" : "tour.settings.example");
    return `<div class="identity">
      <span class="hp-logo"><img class="logo" src="static/logo-64.png" width="43" height="43" alt="${name}" title="${name}" tabindex="0" role="button"></span>
      <div><strong>${name}</strong><div class="hp-motto">${I18N.t("help.header.motto")}</div><small title="${commit}">${build}</small></div></div>
      <p class="intro">${I18N.t("help.header.body")}</p>
      <section>
        <button type="button" class="ir" id="uip-tour" title="${C.esc(I18N.t("settings.tour.tip"))}">${C.GICON.play}${tour}</button>
        ${SITO_PUBBLICO.docs ? link("book", I18N.t("help.header.docs"), "https://mzcommons.github.io/mzlab/docs/") +
          link("file", I18N.t("help.header.mrmGuide"), repo + "/blob/main/docs/users/tutorial-mrm.md") : ""}
        <details class="hp-contact"><summary class="ir">${ico("chat")}${I18N.t("help.header.contact")}${ico("down")}</summary>
          <div class="answers">
            ${link("chat", I18N.t("help.header.community"), repo+"/discussions", I18N.t("help.header.public"))}
            ${link("file", I18N.t("help.header.offer"), repo+"/discussions/new?category=offer-files", I18N.t("help.header.offerNote"))}
            ${C.bugRow(I18N.t("settings.g.bug"), I18N.t("settings.g.bug.tip"))}
            <div id="uip-bug" hidden></div>
            ${C.bugRow(I18N.t("settings.g.sug"), I18N.t("settings.g.sug.tip"), "sug")}
            <div id="uip-sug" hidden></div>
          </div>
        </details>
        <details class="hp-cite"><summary class="ir">${ico("quote")}${I18N.t("help.header.references")}${ico("down")}</summary>
          <p class="hp-reference">${C.esc(I18N.t("help.header.cite.text"))}
            <a href="${doiUrl}" target="_blank" rel="noopener">doi:${doi}</a>
          </p>
          <div class="hp-row">
            <button type="button" class="sec" data-cite="text" title="${C.esc(I18N.t("help.header.cite.tip"))}">${I18N.t("help.header.cite")}</button>
            <button type="button" class="sec" data-cite="bibtex" title="${C.esc(I18N.t("help.header.bibtex.tip"))}">${I18N.t("help.header.bibtex")}</button>
          </div>
        </details>
        ${window.MZLAB_DESKTOP ? "" : link("download", I18N.t("help.header.download"), repo+"/releases/latest")}
      </section>
      <div class="ifoot"><span>${I18N.t("help.header.legal")}</span><span>${I18N.t("help.header.licence")}</span><a href="${repo}/blob/main/LEGAL.md" target="_blank" rel="noopener">${I18N.t("help.header.legal.link")}</a></div>`;
  }
  let cur = null;
  const close = () => {
    const restore = pop.contains(document.activeElement);
    pop.hidden = true;
    if (restore) cur?.focus({ preventScroll: true });
    cur = null;
  };
  pop.addEventListener("click", async e => {
    const button = /** @type {Element} */ (e.target).closest("button[data-cite]");
    if (!(button instanceof HTMLButtonElement)) return;
    const version = window.MZLAB_VERSION || "?";
    const bibtex = button.dataset.cite === "bibtex";
    const text = bibtex
      ? I18N.t("help.header.bibtex.text", { version, lb: "{", rb: "}" })
      : `${I18N.t("help.header.cite.text")} ${doiUrl}\nmzLab ${version}`;
    try {
      await clipboardCopy({ "text/plain": text });
      button.textContent = I18N.t("help.header.copied");
      setTimeout(() => {
        button.textContent = bibtex ? I18N.t("help.header.bibtex") : I18N.t("help.header.cite");
      }, 1500);
    } catch (_) { /* The reference remains selectable if clipboard access is blocked. */ }
  });
  document.addEventListener("click", e => {
    const docs = /** @type {Element} */ (e.target).closest("#docslink, a[data-docs]");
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
    if (cur === b) return close();
    const key = /** @type {string} */ (b.dataset.help), mk = /^modo-(full|ms2|mrm)$/.exec(key);
    const h = mk && typeof QMODI !== "undefined" ? [QMODI.M[ESP.didattica(mk[1])].name, QMODI.html(ESP.didattica(mk[1]))] : key === "header" ? ["", about()] : HELP[key]; if (!h) return;
    pop.classList.toggle("newinfo", key === "header");
    pop.classList.toggle("wide", !!mk); pop.classList.remove("guide"); pop.classList.toggle("nt", !h[0]);
    // no title for the "Informazioni" box (key header)
    pop.innerHTML = `<div class="hp-t"><b>${h[0]}</b><button class="x" title="${I18N.t("help.close")}" aria-label="${I18N.t("help.close")}">&times;</button></div><div>${h[1]}</div>`;
    pop.querySelector(".x").onclick = close; pop.setAttribute("aria-label", h[0] ? String(h[0]).replace(/<[^>]+>/g, "") : (b.getAttribute("aria-label") || b.title || ""));
    pop.hidden = false; cur = b; window.CLOSABLE?.add(pop, close, b);
    if (key === "header") {
      const C = window.IMPCOMP;
      C.bugBind(pop, { bug: box => import("./bug-report.js").then(m => m.mount(box, "bug")), sug: box => import("./bug-report.js").then(m => m.mount(box, "suggestion")) });      // the form is fetched the first time its mode is chosen
      pop.querySelector("#uip-tour")?.addEventListener("click", () => {
        close();
        const files = typeof E !== "undefined" && E.files ? E.files : [];
        const hrTour = !!(window.BANCO && BANCO.on());
        if (window.TOUR && typeof S !== "undefined" && S.view === "draw") { TOUR.disegno(); return; }
        const go = () => {
          if (!window.TOUR) return;
          if (hrTour) TOUR.hr();
          else if (files.length) TOUR.inizia(1, 0);
          else TOUR.caricaEsempio();
        };
        if (typeof S !== "undefined" && S.view !== "data" && typeof setView === "function") { setView("data"); setTimeout(go, 150); } else go();
      });
    }
    const r = b.getBoundingClientRect(), w = pop.offsetWidth, hgt = pop.offsetHeight;
    let left = Math.min(innerWidth - w - 8, Math.max(8, r.left - 12)), top = r.bottom + 6;
    if (top + hgt > innerHeight - 8) top = Math.max(8, r.top - hgt - 6);
    pop.style.left = left + "px"; pop.style.top = top + "px";
    if (key === "header") {
      pop.scrollTop = 0;
      pop.querySelector("button")?.focus({ preventScroll: true });
    }
  }, true);
  document.addEventListener("keydown", e => { if (e.key !== "Escape") return; if (!pop.hidden) e.preventDefault(); close(); });      // one Esc closes only the help box, not the notice that opened it
  addEventListener("scroll", e => {
    // The header stays fixed while charts and file lists scroll behind About.
    if (!pop.classList.contains("newinfo") && !pop.contains(/** @type {Node} */ (e.target))) close();
  }, true);
})();
// the download button under the drop zone is for the site: inside the desktop app it makes no sense
{ const rm = () => { if (window.MZLAB_DESKTOP) document.getElementById("dlrow")?.remove(); if (!SITO_PUBBLICO.docs) document.getElementById("docslink")?.remove(); }; if (document.readyState === "loading") addEventListener("DOMContentLoaded", rm); else rm(); }
