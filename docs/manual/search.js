/* Search box of the documentation. The index is search-data.js (window.MZ_DOCS, written by tools/build_manual.py); nothing is fetched.
   Without this script the pages work as before: the box is built here. Keys: "/" focuses it, arrows and Enter pick, Esc closes. */
(function () {
  "use strict";
  var docs = window.MZ_DOCS;
  var me = document.currentScript;
  var top = document.querySelector("header.top");
  if (!docs || !me || !top) return;
  function decode(raw) {
    var alph = "";
    for (var c = 32; c < 127; c++) {
      var ch = String.fromCharCode(c);
      if (ch !== '"' && ch !== "\\" && ch !== "~") alph += ch;
    }
    var base = alph.length, s = Array.from(raw), out = [];
    for (var i = 0; i < s.length; ) {
      if (s[i] !== "~") { out.push(s[i++]); continue; }
      if (s[i + 1] === "~") { out.push("~"); i += 2; continue; }
      var dist = alph.indexOf(s[i + 1]) * base + alph.indexOf(s[i + 2]) + 1;
      var len = alph.indexOf(s[i + 3]) + 4;
      for (var j = 0; j < len; j++) out.push(out[out.length - dist]);
      i += 4;
    }
    return JSON.parse(out.join(""));
  }
  if (docs.length && typeof docs[0] === "string") docs = decode(docs[0]);
  // the index writes the URL and the title of a page once: its other entries take them from the one before
  for (var k = 1; k < docs.length; k++) if (!docs[k][0]) { docs[k][0] = docs[k - 1][0]; docs[k][2] = docs[k - 1][2]; }
  var root = me.getAttribute("data-root") || "";
  var MAX = 10;

  var form = document.createElement("form");
  form.className = "find";
  form.setAttribute("role", "search");
  form.innerHTML = '<label class="sr" for="q">Search the documentation</label>' +
    '<input id="q" type="search" autocomplete="off" spellcheck="false" placeholder="Search the docs ( / )" role="combobox" ' +
    'aria-expanded="false" aria-controls="res" aria-autocomplete="list">' +
    '<ul id="res" role="listbox" aria-label="Results" hidden></ul><div class="sr" role="status" id="stat"></div>';
  top.insertBefore(form, top.querySelector(".sp"));
  var input = form.querySelector("#q"), list = form.querySelector("#res"), stat = form.querySelector("#stat");
  var shown = [], active = -1;

  function words(q) { return q.toLowerCase().split(/[^a-z0-9.+\-]+/).filter(Boolean); }

  function score(e, ws) {
    var h = e[3].toLowerCase(), t = e[2].toLowerCase(), b = e[4].toLowerCase(), s = 0;
    for (var i = 0; i < ws.length; i++) {
      var w = ws[i], inH = h.indexOf(w), inT = t.indexOf(w), inB = b.indexOf(w);
      if (inH < 0 && inT < 0 && inB < 0) return 0;
      if (inH >= 0) s += inH === 0 ? 40 : 25;
      if (inT >= 0) s += 8;
      if (inB >= 0) s += 3 + Math.min(b.split(w).length - 1, 5);
    }
    return s + (e[1] === "" ? 1 : 0);
  }

  function snippet(e, ws) {
    var b = e[4], low = b.toLowerCase(), at = -1;
    for (var i = 0; i < ws.length && at < 0; i++) at = low.indexOf(ws[i]);
    if (at < 0) return b.slice(0, 110);
    var from = Math.max(0, at - 40);
    return (from ? "…" : "") + b.slice(from, from + 120) + (from + 120 < b.length ? "…" : "");
  }

  function find(q) {
    var ws = words(q), hits = [];
    if (!ws.length) return hits;
    for (var i = 0; i < docs.length; i++) {
      var s = score(docs[i], ws);
      if (s) hits.push([s, docs[i]]);
    }
    hits.sort(function (a, b) { return b[0] - a[0]; });
    return hits.slice(0, MAX).map(function (h) { return { e: h[1], ws: ws }; });
  }

  function url(e) { return root + e.e[0] + (e.e[1] ? "#" + e.e[1] : ""); }

  function setActive(n) {
    var items = list.children;
    if (active >= 0 && items[active]) items[active].removeAttribute("aria-selected");
    active = n;
    if (n >= 0 && items[n]) {
      items[n].setAttribute("aria-selected", "true");
      input.setAttribute("aria-activedescendant", items[n].id);
      items[n].scrollIntoView({ block: "nearest" });
    } else input.removeAttribute("aria-activedescendant");
  }

  function close() {
    list.hidden = true;
    input.setAttribute("aria-expanded", "false");
    setActive(-1);
  }

  function render() {
    shown = find(input.value);
    list.textContent = "";
    if (!words(input.value).length) { close(); stat.textContent = ""; return; }
    if (!shown.length) {
      var none = document.createElement("li");
      none.className = "none";
      none.setAttribute("role", "presentation");
      none.textContent = "Nothing found for “" + input.value.trim() + "”.";
      list.appendChild(none);
    }
    shown.forEach(function (h, i) {
      var li = document.createElement("li"), t = document.createElement("strong"), p = document.createElement("small"), s = document.createElement("span");
      li.id = "res" + i;
      li.setAttribute("role", "option");
      t.textContent = h.e[3];
      p.textContent = h.e[1] ? h.e[2] : "Page";
      s.textContent = snippet(h.e, h.ws);
      li.appendChild(t); li.appendChild(p); li.appendChild(s);
      li.addEventListener("mousedown", function (ev) { ev.preventDefault(); go(i); });
      list.appendChild(li);
    });
    list.hidden = false;
    input.setAttribute("aria-expanded", "true");
    setActive(-1);
    stat.textContent = shown.length ? shown.length + (shown.length === 1 ? " result" : " results") : "No results";
  }

  function go(i) {
    if (shown[i]) window.location.href = url(shown[i]);
  }

  input.addEventListener("input", render);
  input.addEventListener("focus", function () { if (input.value) render(); });
  input.addEventListener("blur", close);
  form.addEventListener("submit", function (ev) { ev.preventDefault(); go(active >= 0 ? active : 0); });
  input.addEventListener("keydown", function (ev) {
    if (ev.key === "ArrowDown" || ev.key === "ArrowUp") {
      if (!shown.length) return;
      ev.preventDefault();
      var n = active + (ev.key === "ArrowDown" ? 1 : -1);
      setActive(n < 0 ? shown.length - 1 : n >= shown.length ? 0 : n);
    } else if (ev.key === "Escape") {
      if (!list.hidden) { ev.preventDefault(); close(); } else if (input.value) input.value = "";
    }
  });
  document.addEventListener("keydown", function (ev) {
    var t = ev.target, typing = t && (t.isContentEditable || /^(input|textarea|select)$/i.test(t.tagName));
    if (ev.key === "/" && !typing && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
      ev.preventDefault();
      input.focus();
      input.select();
    }
  });
})();
