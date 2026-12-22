// @ts-strict
// @ts-check
// The smartphone card (index.html, #phone). Loaded only for the forced viewer (?telefono=1) (telefono.js sets window.MZLAB_PHONE): the Dati and Disegno scripts,
// the page shell and the engine are never fetched there. Shows the card and wires "info", "Open anyway" and "View tables".
(function () {
  const $ = s => document.querySelector(s);
  $("#phone").hidden = false;

  const hd = $("header"), nav = $("#nav");
  nav.insertAdjacentHTML("afterend", '<button id="phinfo" type="button" aria-label="' + I18N.t("phone.info") + '" title="' + I18N.t("phone.info") + '">i</button>');
  $("#phinfo").onclick = () => { const m = $("#phmore"); m.hidden = !m.hidden; if (!m.hidden) m.scrollIntoView({ behavior: FRAME.behavior(), block: "nearest" }); };
  // "Apri comunque": the choice is kept for this tab (same key as telefono.js) and the page starts again as the full program
  $("#phopen").onclick = () => { try { sessionStorage.setItem(NOMI.KEY("phone"), "0"); } catch (_) { /* storage blocked: the URL decides */ } location.replace(location.pathname + "?telefono=0"); };
  // "View tables": the read-only viewer (telefono-tabelle.js, a module read on this press); nothing runs on the phone
  const card = $("#phone"), view = $("#phview");
  $("#phtables").onclick = () => {
    card.classList.add("view"); view.hidden = false;
    view.addEventListener("phview:close", () => { card.classList.remove("view"); view.hidden = true; view.replaceChildren(); scrollTo(0, 0); $("#phtables").focus(); }, { once: true });
    loadScript("m:telefono-tabelle.js").then(() => /** @type {any} */ (window).PHONE_TABLES.open(view)).catch(e => { view.textContent = I18N.t("phone.tables.fail") + " " + I18N.why(e); });
  };
  let y0 = scrollY;
  // the header goes away scrolling down, comes back scrolling up
  addEventListener("scroll", () => { const y = scrollY; hd.classList.toggle("away", y > y0 && y > 60); y0 = y; }, { passive: true });

})();
