// Desktop app only (prepare.py puts it before browser.js): tells the page that the engine is the native one (desktop-worker.js) and replaces
// the browser file chooser with the system dialog, so that mzML, .dam and .raw files are opened from the disk by the native engine.
// The page itself is the same as the site's. Without Tauri (a normal browser) this file does nothing.
(() => {
  const T = window.__TAURI__;
  if (!T || !T.core) return;
  window.MZLAB_DESKTOP = true;
  window.MZLAB_DISK_NAMES = true;      // the engine finds a maker's run by its name on the disk (`State::by_disk`): the first app with Flow does not, and its pages can be newer than it (`F.diskOf`)
  // the system class first of all: the header room for the macOS traffic lights (desktop-titlebar.css) must not depend on anything below
  const mac = /Macintosh/.test(navigator.userAgent), win = /Windows/.test(navigator.userAgent);
  document.documentElement.classList.add(mac ? "desk-mac" : "desk-custom");
  if (win) document.documentElement.classList.add("desk-win");
  const R = window.MZRESET || window.QQRESET;
  if (R && R.cold()) return;
  // A version installed before #7648 registered the service worker of the site in the Windows window (a trustworthy origin), which then served the program from
  // its own cache and kept it after an update. Removing the file from the package does not undo a registration a user already has: it goes here, with its caches.
  if ("serviceWorker" in navigator) {
    navigator.serviceWorker.getRegistrations().then(rs => rs.forEach(r => r.unregister())).catch(() => {});
    // only the caches of the service worker of the site (nomi.js: CACHE_APP, CACHE_BIG); the app itself puts nothing in the cache storage
    if (window.caches) caches.keys().then(ks => ks.filter(k => /^(mzlab|qqq)-(app|big)-/.test(k)).forEach(k => caches.delete(k))).catch(() => {});
  }
  const BASE = win ? "http://mzlab.localhost/" : "mzlab://localhost/";
  const tag = id => "application/x-mzlab-file;id=" + id;

  // The window's own colours: what the page shows as its background goes to the app, which builds the next window (and sets this one) with it,
  // so no first frame is white in a dark theme. Sent when a theme or tone changes (a mutation of <html>), when the system scheme changes, and once at start.
  {
    let last = "", t = 0;
    const send = () => {
      const bg = e => getComputedStyle(e).backgroundColor;
      if (!document.body) return; // The head can change theme before the body exists. The load listener retries.
      let c = bg(document.body);
      if (/(, 0\)|transparent)$/.test(c)) c = bg(document.documentElement);          // a body with no colour of its own shows the page's
      if (c && c !== last) { last = c; T.core.invoke("window_look", { css: c }).catch(() => {}); }
    };
    const soon = () => { clearTimeout(t); t = setTimeout(send, 150); };
    new MutationObserver(soon).observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme", "data-tone", "data-pal", "class"] });
    matchMedia("(prefers-color-scheme: dark)").addEventListener("change", soon);
    addEventListener("load", soon);
  }

  // Manners of an app, not of a browser: no page menu, no browser-only keys, no page zoom, no ghost of a dragged image or link. Text fields keep their own menu
  // and keys; a selection keeps its menu (Copy). The page's own menus and keys run first (their handlers sit lower in the tree), these only take away the default.
  {
    const editable = t => !!(t && t.closest && t.closest("input:not([type=button]):not([type=checkbox]):not([type=radio]):not([type=range]), textarea, [contenteditable=''], [contenteditable=true]"));
    const selected = () => { const g = getSelection && getSelection(); return !!g && !g.isCollapsed && String(g).trim() !== ""; };
    addEventListener("contextmenu", e => { if (!editable(e.target) && !selected()) e.preventDefault(); });
    addEventListener("keydown", e => {
      const k = e.key, c = e.ctrlKey || e.metaKey;
      const browserKey = k === "F5" || (c && /^[rfpu]$/i.test(k) && !e.altKey) || (e.altKey && (k === "ArrowLeft" || k === "ArrowRight")) || (k === "Backspace" && !c && !editable(e.target));
      if (browserKey) e.preventDefault();
    });
    // pinch and Ctrl + wheel: the charts zoom themselves (eventi.js); the page never does (the text size is the setting and the native zoom items)
    addEventListener("wheel", e => { if (e.ctrlKey) e.preventDefault(); }, { passive: false });
    for (const g of ["gesturestart", "gesturechange", "gestureend"]) addEventListener(g, e => e.preventDefault());
    addEventListener("dragstart", e => { if (e.target.closest && e.target.closest("img, a, svg, canvas, button")) e.preventDefault(); });
  }

  import("./export-saved.js").then(m => m.mount(T)).catch(() => { /* exports still save: only the line is lost */ }); import("./drop-hint.js").then(m => m.mount(T)).catch(() => { /* only the drag overlay is lost */ });          // every export says where the file went
  import("./view-back.js").then(m => m.mount(T)).catch(() => { /* only the notice is lost */ });
  import("./quit-jobs.js").then(m => m.mount(T)).catch(() => { /* the app still quits: only the question is lost */ });       // quitting with a job running asks first

  // A file of the disk as the page's File: an empty stub that carries its number in `type` (the native engine reads the file from the disk, the page never
  // holds its bytes) and says its real size, which is all the page looks at.
  function toFile(f) {
    // a file inflated from a .zip keeps its path from its .d folder (`S1.d/AcqData/x.bin`), as a picked folder does; a .zip that failed is a stand-in carrying the error (zip-open.js)
    const base = f.name.split("/").pop();
    const file = new File([], base, { type: tag(f.id) });
    Object.defineProperty(file, "size", { value: f.size });
    if (base !== f.name) Object.defineProperty(file, "webkitRelativePath", { value: f.name });
    if (f.err) Object.defineProperty(file, "mzlabZipError", { value: f.err });
    return file;
  }
  window.MZLAB_TOFILE = toFile;                                                       // for the files opened from outside (predefinito.js)
  // «Open link» (public-link.js): the engine of the app asks the archives, so no request leaves the page
  window.MZLAB_PUBLIC = {
    list: async link => JSON.parse(await T.core.invoke("public_list", { link })),
    look: async name => JSON.parse(await T.core.invoke("public_look", { name })),
    get: async (runs, on) => {
      /** @type {Map<string | null, string[]>} the runs of the record and the ones of each archive of it */ const by = new Map();
      for (const r of runs) by.set(r.zip || null, [...by.get(r.zip || null) || [], r.name]);
      const off = await T.event.listen("public-got", ev => on(ev.payload));
      try { return (await T.core.invoke("public_open", { asked: [...by].map(([zip, names]) => ({ zip, names })) })).map(toFile); } finally { off(); }
    },
    stop: () => { T.core.invoke("public_stop").catch(() => {}); },
  };
  // the system dialogs of the Flow parent card's reference MS2: files (an mzML, a .raw, a .wiff with its .wiff.scan) or a dataset folder (a .D),
  // as stubs the native engine reads from the disk, any size; a folder's files carry their path from the folder's parent in `webkitRelativePath`
  window.MZLAB_PICK_FILES = async () => (await T.core.invoke("pick_files", { dam: false })).map(toFile);
  window.MZLAB_PICK_FOLDER = async () => (await T.core.invoke("pick_folder")).map(f => {
    const file = toFile({ ...f, name: f.name.split("/").pop() });
    Object.defineProperty(file, "webkitRelativePath", { value: f.name });
    return file;
  });
  // files of a folder carry their path: they are grouped (a .D or a Waters .raw is one sample) as on the site; a web part older than this shim has no CartCarica.give
  const upload = (/** @type {File[]} */ files, /** @type {string} */ into) => {
    if (!files.length || typeof window.upload !== "function") return undefined;
    return typeof CartCarica !== "undefined" && CartCarica.give ? CartCarica.give(files, into) : window.upload(files, into);
  };
  // a saved Flow result (.flowpkg) opens in the Flow page, as on the site (drop-unico.js): the page reads this one itself, so it gets the bytes, not a stub
  const saved = f => /\.flowpkg$/i.test(f.name) && !f.err && !f.mzlabZipError;
  const bytesOf = (/** @type {File} */ stub, len = stub.size) => fetch(BASE + "file?id=" + stub.type.split("=")[1] + "&off=0&len=" + Math.min(len, stub.size));
  // a structure file dropped on the Draw page is drawn there (drop-unico.js): the page reads it itself too
  const forDraw = f => /\.(mol|sdf|sd|rxn|cdxml|cdx|ket|smi)$/i.test(f.name) && !f.err && !f.mzlabZipError && document.documentElement.classList.contains("in-draw") && !!window.TPDraw?.files;
  const openSaved = async (/** @type {File} */ stub) => {
    const r = await bytesOf(stub);
    if (r.ok) document.dispatchEvent(new CustomEvent("flowpkg", { detail: new File([await r.blob()], stub.name) }));
    else upload([toFile({ id: 0, name: stub.name, size: 0, err: await r.text() })], "data");      // moved or not readable: the page says so
  };
  const give = async (/** @type {File[]} */ all, /** @type {string} */ into, show = false) => {
    if (!all.length) return;
    // The drop listener is installed in the head, before the loader publishes its promise and shell.js defines upload.
    if (typeof window.upload !== "function") {
      if (!window.scriptsListed && document.readyState === "loading") {
        await new Promise(resolve => document.addEventListener("DOMContentLoaded", resolve, { once: true }));
      }
      await window.scriptsListed;
    }
    const drawn = all.filter(forDraw), real = [];
    let files = all.filter(f => !drawn.includes(f));
    for (const f of drawn) { const r = await bytesOf(f); if (r.ok) real.push(new File([await r.blob()], f.name)); else files.push(toFile({ id: 0, name: f.name, size: 0, err: await r.text() })); }
    if (real.length) window.TPDraw.files(real).catch(() => {});      // a start that failed has its own notice
    files = await import("./own-files.js").then(m => m.take(files, bytesOf, toFile)).catch(() => files);      // libraries and sequences: not samples
    if (!files.length) return;
    if (show && files.some(f => !saved(f)) && typeof window.setView === "function") window.setView("data");
    await upload(files.filter(f => !saved(f)), into);
    const result = files.find(saved);
    if (result) await openSaved(result);
  };
  const deliver = (files, into, show) => give(files.map(toFile), into, show);
  // the «Recent files» menu of the Files panel (recent-list.js): a choice opens the entry again like a file of the dialog
  addEventListener("DOMContentLoaded", () => { import("./recent-list.js").then(m => m.mount(T, toFile, files => give(files, "data"))).catch(() => { /* the app still opens files: only the list is lost */ }); });

  // «Reopen last session» on the start page (session-last.js): one click registers the files of the last run again
  addEventListener("DOMContentLoaded", () => { import("./session-last.js").then(m => m.mount(T, toFile, files => give(files, "data"))).catch(() => { /* the app still opens files: only the button is lost */ }); });

  // «Scarica mzML»: the native save dialog for a converted mzML (by its number on the disk); resolves to the chosen path or null
  window.MZLAB_SAVE_MZML = (id, name) => T.core.invoke("save_mzml", { id, name });
  // «Save the mzML files…»: the system folder dialog, then every mzML the background queue has ready is put there; resolves to how many, null if the user cancelled
  window.MZLAB_SAVE_MZML_DIR = (names) => T.core.invoke("save_mzml_folder", { names: names || {} });

  document.addEventListener("click", async e => {
    const t = e.target.closest && e.target.closest("#drop, #pick");
    if (!t) return;
    e.preventDefault(); e.stopImmediatePropagation();
    deliver(await T.core.invoke("pick_files", { dam: false }), "data");
  }, true);

  // files dropped on the window arrive as paths (the webview does not give File objects)
  if (T.event) T.event.listen("tauri://drag-drop", async ev => {
    // the webview swallows the HTML drop, so this is the only drop the app gets: anywhere in the window, as on the site (drop-ovunque.js); it ends the overlay of drop-hint.js
    if (typeof DROP !== "undefined") DROP.hint(false);
    const paths = (ev.payload && ev.payload.paths) || [];
    if (!paths.length) return;
    const files = await T.core.invoke("register_paths", { paths });
    const d = document.getElementById("drop");
    const lone = f => /\.(dam|exp|lcm)$/i.test(f.name) && !f.name.includes("/");          // a method inside a folder comes with its folder
    // A second upload clears the first report. Like the picker, keep mixed drops together.
    const methodsOnly = files.every(lone);
    await deliver(files, methodsOnly ? "dam" : "data", !methodsOnly && (!d || !d.offsetParent));
  });

  // The page's header is the title bar on every system. macOS: overlay title bar, the traffic lights sit at its left (desktop-titlebar.css), room is given back in full screen.
  // Windows and Linux: no system bar; minimise / maximise / close are drawn at the right end of the header. Everywhere the empty part of the header drags the window, a double click zooms it.
  {
    const de = document.documentElement, W = T.window && T.window.getCurrentWindow();
    if (mac) {
      const fs = async () => {
        let on = !!document.fullscreenElement;
        try { on = on || await W.isFullscreen(); } catch (_) { /* optional */ }
        de.classList.toggle("desk-fs", on);
      };
      document.addEventListener("fullscreenchange", fs);
      try { W.onResized(fs); } catch (_) { /* optional */ }
      fs();
      // the traffic lights stay level with the controls of the header (mac-lights.js)
      import("./mac-lights.js").then(m => m.mount((c, a) => T.core.invoke(c, a), de)).catch(() => { /* the lights keep the line of the usual header */ });
    }
    // the header drags the window and a double click zooms it, from the first second (header-drag.js)
    if (W) import("./header-drag.js").then(m => m.mount(W, de)).catch(() => { /* the window buttons still work: only the drag is lost */ });
    const ico = {
      min: '<path d="M2.5 8h11"/>', max: '<rect x="3" y="3" width="10" height="10" rx="1"/>',
      res: '<rect x="3" y="5.5" width="7.5" height="7.5" rx="1"/><path d="M5.5 5.5V3h7.5v7.5h-2.5"/>', cls: '<path d="M3.5 3.5l9 9M12.5 3.5l-9 9"/>'
    };
    const tr = (/** @type {string} */ k, /** @type {string} */ fb) => { try { const v = window.I18N.t(k); return v && v !== k ? v : fb; } catch (_) { return fb; } };      // names come from lang/ keys; the English literal only if the catalog is not there yet
    // Windows: the glyphs of the system's own caption buttons (its icon font, desktop-titlebar.css); elsewhere the drawings above
    if (win) Object.assign(ico, { min: "\ue921", max: "\ue922", res: "\ue923", cls: "\ue8bb" });
    const btn = (id, name, d) => win ? `<button type="button" id="win-${id}" aria-label="${name}" title="${name}"><i aria-hidden="true">${d}</i></button>`
      : `<button type="button" id="win-${id}" aria-label="${name}" title="${name}"><svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${d}</svg></button>`;
    addEventListener("DOMContentLoaded", async () => {
      for (let i = 0; i < 200 && window.I18N && window.I18N.rest; i++) await new Promise(r => setTimeout(r, 50));      // the names are in the rest of the catalog: no key is asked for too early
      const h = document.querySelector("header");
      if (!h) return;
      if (mac) return;
      const c = document.createElement("div");
      c.id = "win-ctl"; c.setAttribute("role", "group"); c.setAttribute("aria-label", tr("win.group", "Window"));
      c.innerHTML = btn("min", tr("win.min", "Minimize"), ico.min) + btn("max", tr("win.max", "Maximize"), ico.max) + btn("cls", tr("win.close", "Close"), ico.cls);
      h.appendChild(c);
      const mx = c.querySelector("#win-max");
      const paint = async () => { let m = false; try { m = await W.isMaximized(); } catch (_) { /* optional */ } mx.querySelector("svg,i").innerHTML = m ? ico.res : ico.max; const t = m ? tr("win.restore", "Restore") : tr("win.max", "Maximize"); mx.title = t; mx.setAttribute("aria-label", t); };
      c.addEventListener("click", e => {
        const b = e.target.closest && e.target.closest("button"); if (!b) return;
        if (b.id === "win-min") W.minimize().catch(() => {});
        else if (b.id === "win-max") W.toggleMaximize().then(() => setTimeout(paint, 80)).catch(() => {});
        else if (b.id === "win-cls") W.close().catch(() => {});
      });
      try { W.onResized(paint); } catch (_) { /* optional */ }
      paint();
      if (win) import("./caption.js").then(m => m.mount(T, c)).catch(() => { /* the buttons still work: only the manners of a system bar are lost */ });
    });
  }

  // the window title is the page's (the name is written only in appname.js)
  const title = () => { try { T.window.getCurrentWindow().setTitle(document.title); } catch (_) { /* optional */ } };
  addEventListener("DOMContentLoaded", () => {
    title();
    const el = document.querySelector("title");
    if (el) new MutationObserver(title).observe(el, { childList: true });
  });
  // interface zoom: Ctrl + «=» / «+», «-», «0» (Windows, Linux; on macOS the View menu owns Cmd + the same keys). The chart keys «+», «-», «0»
  // have no Ctrl, so this capture handler never takes them.
  addEventListener("keydown", e => {
    if (!e.ctrlKey || e.metaKey || e.altKey) return;
    const k = e.key, a = k === "=" || k === "+" ? "in" : k === "-" || k === "_" ? "out" : k === "0" ? "reset" : "";
    if (!a) return;
    e.preventDefault(); e.stopPropagation();
    T.core.invoke("ui_zoom", { action: a }).catch(() => {});
  }, true);
})();
