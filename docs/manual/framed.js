/* The pages in the side panel of mzLab: a short header, the theme of the program (not that of the computer), and every address outside
   the documentation opens in a new tab (other sites refuse a frame). Loaded in the head and not deferred: the first paint is already right. */
(function () {
  "use strict";
  if (window.parent === window) return;
  var root = document.documentElement;
  root.classList.add("framed");
  try { if (/dark/.test(getComputedStyle(window.parent.document.documentElement).colorScheme)) root.classList.add("dark"); } catch (e) { /* another origin: light */ }
  var home = new URL(document.currentScript.getAttribute("data-root") || ".", window.location.href).href;
  document.addEventListener("click", function (ev) {
    var a = ev.target.closest && ev.target.closest("a[href]");
    if (a && a.href.indexOf(home) !== 0) { a.target = "_blank"; a.rel = "noopener"; }
  });
})();
