// @ts-strict
// @ts-noany
// @ts-check
// Panel header row of the Dati view, split from pannelli.js (classic script, shared globals): the fit of the selectors into «⋯» and its pop-up.
// ---- one header row: what does not fit goes into «⋯» (nodes moved with their handlers, put back when there is room); nothing wraps or is cut.
// Order: the NL note, then the controls from the right. The tool buttons live in the panel bar (pbar.js): only the selectors of the header move into «⋯».
function hdRestore(/** @type {Pannello} */ p) {
  const l = p._hm || []; p._hm = [];
  l.slice().reverse().forEach((/** @type {HTMLElement & Bag} */ n) => { if (n._ph) { n._ph.replaceWith(n); n._ph = null; } n.classList.remove("hd-ov"); });
  const m = p.el && p.el.querySelector(".hmore"), b = p.el && p.el.querySelector('[data-a="more"]');
  if (m) m.hidden = true; if (b) { b.hidden = true; b.setAttribute("aria-expanded", "false"); }
  p.el?.querySelector(".hd")?.classList.remove("hd-tight", "hd-ico");
}
// over-full header: the row, .ctl or a group whose in-flow children spill (not an open absolute pop-up)
const hdSp = (/** @type {Element} */ e) => e.scrollWidth > e.clientWidth + 1;
function hdOver(/** @type {Element} */ hd, /** @type {Element | null} */ c) {
  return hdSp(hd) || !!c && (hdSp(c) || [...c.children].some(g => { const r = g.getBoundingClientRect().right + 1; return [...g.children].some(k => k instanceof HTMLElement && k.offsetWidth > 0 && k.getBoundingClientRect().right > r && getComputedStyle(k).position !== "absolute"); }));
}
function fitHd(/** @type {Pannello} */ p) {
  const el = p.el; if (!el || !el.isConnected || p._fitBusy) return;
  const hd = el.querySelector(".hd"), more = el.querySelector(".hmore"), mb = el.querySelector('[data-a="more"]'); if (!hd || !more || !mb) return;
  p._fitBusy = true;
  const top = p.cv && p.cv.offsetTop;
  const at = document.activeElement, held = at instanceof HTMLElement && at !== el && el.contains(at) ? at : null;      // a control that moves, or «⋯» hidden for the measure, loses the keyboard focus
  try {
    const open = !more.hidden;
    hdRestore(p);
    if (!hd.offsetParent && getComputedStyle(el).position !== "fixed") return;  // tab not shown
    const c = el.querySelector(".ctl");
    const over = () => hdOver(hd, c);
    if (!over()) return;
    hd.classList.add("hd-ico"); if (!over()) return;      // first the word of «Identify in library» goes (its icon stays); only then do controls move into «⋯»
    mb.hidden = false;
    const cands = [...el.querySelectorAll(".bnl, .tbs > .xbp")], kids = c ? [...c.children].slice(1).reverse() : [];   // the lens toggles of the spectrum header fold into «⋯» (touch: 44 px each)
    const list = [...cands, ...kids], w = list.map(n => n.hidden ? 0 : n.offsetWidth), gone = /** @type {HTMLElement[]} */ ([]);
    const put = (/** @type {HTMLElement & Bag} */ n) => { p._hm.push(n); if (n.classList.contains("bnl")) return n.classList.add("hd-ov"); const ph = document.createComment(""); n._ph = ph; n.replaceWith(ph); more.appendChild(n); };
    // a node frees at most its width + a gap: while the overflow is larger it moves with no reflow
    let need = hd.scrollWidth - hd.clientWidth - 1, j = 0;
    for (; j < list.length; j++) {
      const n = list[j];
      if (!w[j] || gone.some(g => g.contains(n))) continue;
      if ((need -= w[j] + 32) <= 0) break;
      gone.push(n); put(n);
    }
    for (const n of list.slice(j)) {
      if (!over()) break;
      if (!n.hidden && n.offsetWidth) put(n);
    }
    const setup = /** @type {HTMLElement | null} */ (hd.querySelector(':scope > [data-ms2-setup=""]')), whole = !!setup && !hdSp(setup);
    if (over()) hd.classList.add("hd-tight");  // last resort: title and selects shrink
    // still too wide (a long title, the ‹ i/N › of the MS2): the first control, then that group, go to «⋯» so the X is never pushed out of the panel
    // not on a header that wraps (phone, app.css): there the X has its own row and the first control must stay in reach
    const wraps = getComputedStyle(hd).flexWrap === "wrap";
    for (const n of /** @type {any[]} */ ([c?.children[0], hd.querySelector(":scope > .ddanav"), hd.querySelector(":scope > .sl-host"), hd.querySelector(":scope > [data-ms2-setup]")])) {
      if (wraps || !over()) break;
      if (n && !n.hidden && n.offsetWidth && !p._hm.includes(n)) put(n);
    }
    if (!wraps && whole && setup && hd.contains(setup) && setup.offsetWidth && hdSp(setup)) put(setup);   // its word, cut by the tight header, reads better whole in «⋯» (a formula it carries stays in sight, cut)
    if (!p._hm.some((/** @type {HTMLElement & Bag} */ n) => n._ph)) mb.hidden = true;
    else if (open) { more.hidden = false; mb.setAttribute("aria-expanded", "true"); hdMorePlace(p); }
  } finally {
    // When all controls fit again, More disappears. Keep its keyboard position on the next header action.
    if (held === mb && mb.hidden) hd.querySelector('[data-a="dl"]')?.focus({ preventScroll: true });
    else if (held && document.activeElement !== held) {
      held.focus({ preventScroll: true });
      if (document.activeElement !== held && !mb.hidden) mb.focus({ preventScroll: true });
    }
    p._fitBusy = false; FRAME.fitDrawn(p); if (p.cv && p.cv.offsetTop !== top) placeLeg(p);  // the header took or gave back a row: the legend follows the canvas
  }
}
function fitHdSoon(/** @type {Pannello} */ p) { FRAME.cancel(p._fitRaf); p._fitRaf = FRAME.next(() => fitHd(p)); clearTimeout(p._fitT); p._fitT = setTimeout(() => fitHd(p), 300); }  // second pass: late widgets (fonts, async header parts)
// Fit in the same frame as the width change (observer callbacks run after layout and before paint): no frame shows the header at the old arrangement.
function fitHdNow(/** @type {Pannello} */ p) { FRAME.cancel(p._fitRaf); fitHd(p); clearTimeout(p._fitT); p._fitT = setTimeout(() => fitHd(p), 300); }
function hdMorePlace(/** @type {Pannello} */ p) { const hd = p.el.querySelector(".hd"), m = p.el.querySelector(".hmore"); if (hd && m) { m.style.top = hd.offsetTop + hd.offsetHeight + 2 + "px"; m.style.maxHeight = Math.max(80, p.el.clientHeight - hd.offsetHeight - 16) + "px"; } }
function hdMoreInit(/** @type {Pannello} */ p) {
  const mb = p.el.querySelector('[data-a="more"]'), m = p.el.querySelector(".hmore"); if (!mb || !m) return;
  const close = (/** @type {boolean} */ back) => { m.hidden = true; mb.setAttribute("aria-expanded", "false"); if (back) mb.focus(); };
  mb.onclick = (/** @type {MouseEvent} */ e) => { e.stopPropagation(); if (m.hidden) { m.hidden = false; mb.setAttribute("aria-expanded", "true"); hdMorePlace(p); } else close(false); };
  m.addEventListener("keydown", (/** @type {KeyboardEvent} */ e) => { if (e.key === "Escape") { e.stopPropagation(); close(true); } });
  // Leaving by keyboard should preserve the new focus. A header refit can temporarily detach controls.
  const leave = (/** @type {FocusEvent} */ e) => {
    const next = e.relatedTarget;
    if (m.hidden || !(next instanceof Element) || mb.contains(next) || m.contains(next)) return;
    if (!next.closest(".corrbar,.corrm,.cpop,#fpop,#ctx,#subpop")) close(false);
  };
  mb.addEventListener("focusout", leave);
  m.addEventListener("focusout", leave);
  p._moreAway = (/** @type {Event} */ e) => { if (!m.hidden && p.el.isConnected && !/** @type {Element} */ (e.target).closest(".hmore") && !/** @type {Element} */ (e.target).closest('[data-a="more"]') && !/** @type {Element} */ (e.target).closest(".corrm,.cpop,#fpop,#ctx")) close(false); };
  document.addEventListener("pointerdown", p._moreAway, { capture: true, signal: p._ac.signal });
  document.addEventListener("keydown", e => { if (e.key === "Escape" && !m.hidden && p.el.isConnected) { close(true); } }, { signal: p._ac.signal });
}
