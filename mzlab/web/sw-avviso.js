// @ts-check
// Browser only (sw.js). `?nav=cache`: a newer version of the site is complete in its cache and takes over at the next page load. Always: the open page
// needed a file of its own version that is no longer there. One polite line says so and offers the reload; it stays until then (no timer). Imported by browser.js only when the service worker announces it.

/** Shows the line once per page. @param {string} key the text */
export function mostra(key = "update.siteNew") {
  if (document.getElementById("sw-nuova")) return;
  const el = document.createElement("div");
  el.id = "sw-nuova"; el.setAttribute("role", "status"); el.setAttribute("aria-live", "polite");
  el.style.cssText = "position:fixed;left:12px;bottom:12px;z-index:7000;display:flex;gap:10px;align-items:center;background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:6px;padding:6px 10px;font:14px system-ui,sans-serif";
  const t = document.createElement("span"), b = document.createElement("button");
  t.setAttribute("data-i18n", key); t.textContent = I18N.t(key);
  b.type = "button"; b.setAttribute("data-i18n", "update.siteReload"); b.textContent = I18N.t("update.siteReload");
  b.style.cssText = "min-height:24px;min-width:24px";
  // the worker announces the version at the end of its install, a moment before it is «waiting»: a reload in that moment would still get the
  // old page from the active worker (sw.js `navegar` hands over to a waiting worker only), so the click waits for the install to end
  b.onclick = async () => {
    try {
      const r = await navigator.serviceWorker.getRegistration(), w = r && r.installing;
      const next = w || r?.waiting;
      if (next) await new Promise(ok => {
        const timer = setTimeout(done, 10000);
        function done() { clearTimeout(timer); next?.removeEventListener("statechange", changed); ok(0); }
        function changed() {
          if (next?.state === "installed") next.postMessage({ op: "sw-attiva" });
          if (next?.state === "activated" || next?.state === "redundant") done();
        }
        next.addEventListener("statechange", changed); changed();
      });
    } catch (_) { /* no registration: a plain reload */ }
    location.reload();
  };
  el.append(t, b);
  document.body.appendChild(el);
}
