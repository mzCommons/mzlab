// @ts-strict
"use strict";
// Time profile of one ion («Statistica» panel, low and high resolution). This stub registers the section, in its place of the panel, and the two calls
// the other tools make; the code that measures and draws is profilo-corpo.js, read on the first use (it sets window.PROFILO: mount, run, show, measure...).
(() => {
  const real = (/** @type {string} */ f, /** @type {any[]} */ a) => loadScript("profilo-corpo.js").then(() => /** @type {any} */ (window).PROFILO[f](...a));
  const mount = (/** @type {any} */ box) => {
    const P = /** @type {any} */ (window).PROFILO;
    if (P !== stub) return P.mount(box);      // read already: painted at once, without a blink
    return real("mount", [box]).catch(console.error);
  };
  const stub = { mount, show: (/** @type {any[]} */ ...a) => real("show", a), measure: (/** @type {any[]} */ ...a) => real("measure", a) };
  /** @type {any} */ (window).PROFILO = stub;
  if (typeof STAT !== "undefined") STAT.add({ id: "profile", title: "prof.title", visible: () => true, mount });
})();
