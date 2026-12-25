// @ts-check
// A start whose page did not get one of its own scripts is made again. The window asks the app for ~170 files at once; seen on Windows (WebView2, 25 Dec 2026):
// some never came, the texts among them, and the window stayed empty for good. The app gives this script to the web view by itself (startup.rs,
// `initialization_script`), so it runs before the page and needs none of its files. After the start it does nothing: later scripts have their own second try (carica.js).
(function () {
  const w = /** @type {any} */ (window), KEY = "mzlab.again", WAITS = [200, 1000, 3000];
  if (w.top !== w || !/^(tauri|https?):$/.test(location.protocol)) return;      // a frame, a blank page
  const own = new URL("static/", location.href).href;
  let over = false;
  /** @param {string} what the file that is missing */
  function again(what) {
    if (over) return;
    over = w.QQ_RESETTING = true;      // the files from outside stay in the queue (predefinito.js)
    let n = WAITS.length;      // no storage, no count: then no second try, or it could go on for ever
    try { n = Number(sessionStorage.getItem(KEY)) || 0; sessionStorage.setItem(KEY, String(n + 1)); } catch (e) { /* none */ }
    console.error("mzLab: the page did not get " + what + (n < WAITS.length ? ", it starts again" : ""));
    // the file first, past the memory of the web view: WebKit gives a preloaded file with a bad answer again at every reload. An answer that never comes does not hold the start
    if (n < WAITS.length) setTimeout(() => {
      const ready = [fetch(what, { cache: "reload" }), w.__TAURI__.core.invoke("page_again")];
      Promise.race([Promise.allSettled(ready), new Promise(ok => setTimeout(ok, 2000))]).then(() => location.reload());
    }, WAITS[n]);
    else w.__TAURI__.core.invoke("page_missing", { what });
  }
  // a script or a style sheet that did not load says so only on its own element: the capture sees it
  addEventListener("error", e => {
    const el = /** @type {any} */ (e.target), url = el && (el.tagName === "SCRIPT" ? el.src : el.tagName === "LINK" && el.rel === "stylesheet" ? el.href : "");
    if (url && url.startsWith(own)) again("static/" + url.slice(own.length));
  }, true);
  addEventListener("load", () => {
    // the texts are the first file every other one needs: without them the page is dead, however the file was lost
    if (!w.I18N) { again("static/i18n.js"); return; }
    Promise.resolve(w.scriptsListed).then(() => {
      if (over) return;
      over = true;
      try { sessionStorage.removeItem(KEY); } catch (e) { /* none */ }
    });
  });
})();
