// @ts-strict
// Context menu of a file row (rename, colour, remove) and the quick file chooser of a graph header.
// Used by renderFileList (explore.js) and the graph headers; classic script, shares the page globals.
// right click on a file of the list: rename (only a label, the file on disk is not touched), colour, remove from the session
async function renameFile(f) { const v = await ask(I18N.t("files.rename.prompt"), f.label, { stem: true }); if (v) { fileViewDo(() => { f.label = v; }); renderFileList(); renderNav(); redrawAll(); uiSave(); } }
// distance kept from the window edges by the colour pop-up
const COLOR_MARGIN = 16;
// a pointerdown outside `d` (and not one `keep` accepts) runs `close`. Armed at once, not after a timer: on a busy page a timer fired after a quick tap, which then left the pop-up open.
// The event being dispatched when `d` opened (an opener run from a pointerdown) is skipped, so the opening touch does not close it.
function closeOutside(/** @type {HTMLElement} */ d, keep = (/** @type {any} */ _e) => false, close = () => d.remove(), cap = false) {
  const opening = window.event;
  function h(/** @type {PointerEvent} */ e) {
    if (e === opening || d.isConnected && (d.contains(/** @type {Node} */ (e.target)) || keep(e))) return;
    if (d.isConnected) close(); document.removeEventListener("pointerdown", h, cap);
  }
  document.addEventListener("pointerdown", h, cap);
  return () => document.removeEventListener("pointerdown", h, cap);
}
function colorFile(f, ev) {
  Q("#colpop")?.remove();
  const d = document.createElement("div"); d.id = "colpop";
  d.setAttribute("role", "dialog"); d.setAttribute("aria-label", I18N.t("files.color.of", { label: f.label }));
  const cur = String(f.color).toLowerCase();
  // the swatches are real buttons: h`` returns a plain string, so a nested h`` would be escaped as text; wrap it in raw()
  d.innerHTML = h`<div class="sm" style="margin-bottom:4px">${raw(I18N.t("files.color.of", { label: EH(f.label) }))}</div><div class="sw">${raw(OKABE.map(c => h`<button type="button" data-c="${c}" style="background:${c}" title="${c}" aria-label="${I18N.t("files.color.swatch", { c })}" aria-pressed="${c.toLowerCase() === cur}"></button>`).join(""))}</div><label class="sm">${raw(I18N.t("files.color.custom"))} <input type="color" value="${/^#[0-9a-f]{6}$/i.test(f.color) ? f.color : "#1f77b4"}"></label>`;
  const close = () => {
    const back = d.contains(document.activeElement);
    d.remove();
    // Applying a colour rebuilds the file list, including the original checkbox.
    if (back) Q(`#flst .fl:not(.pr) > input[data-k="${f.k}"]`)?.focus();
  };
  const set = c => { fileViewDo(() => (oneRow(f) ? sibsOf(f).filter(oneRow) : [f]).forEach(g => { g.color = c; g.colorSet = true; })); renderFileList(); renderNav(); redrawAll(); uiSave(); close(); };
  d.querySelectorAll("[data-c]").forEach(b => b.onclick = () => set(b.dataset.c));
  d.querySelector("input").onchange = e => set(e.target.value);
  d.addEventListener("keydown", e => { if (e.key === "Escape") { e.stopPropagation(); close(); } });
  document.body.appendChild(d); (d.querySelector("[aria-pressed=true]") || d.querySelector("button"))?.focus(); PLACE.at(d, ev.clientX, ev.clientY, ev.clientY, COLOR_MARGIN);
  closeOutside(d); window.CLOSABLE?.add(d, close);
}
async function fileCtx(e, f) {
  if (!f) return; e.stopPropagation(); e.preventDefault();
  await Promise.all([loadScript("groups.js"), loadScript("groups-dnd.js")]); const fun = f.functions || f.lock_mass || f.acq?.includes("LOCK") || f.acq?.includes("DIA") || f.scan_names?.some((/** @type {string} */ n) => /^Lock mass$| \(functions /.test(n)) ? await loadScript("file-functions.js").then(() => FILEFUN.entry(f), () => []) : [];      // the submenu «Move to group» is asked for while the pointer is on it
  // «Group files» with two or more ticked files, the right-clicked one among them; «Ungroup» dissolves the user group of this file
  const grp = f.vis && ugBases().size > 1, own = f.ugrp;
  const live = E.files.filter(g => !g.gone);
  // Only fixed outline paths go into the decorative icon slot of the shared menu.
  const icon = (/** @type {string} */ path, kind = "") => `<svg class="file-action ${kind}" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="${path}"/></svg>`;
  const source = fileBase(f.file);  // A DDA row names a part, but validation and export read the whole file.
  const mzml = /\.mzml$/i.test(source);
  menu(e, [
    { label: I18N.t("files.ctx.rename"), icon: icon("M14 5l5 5M4 20l5-1L21 7l-5-5L4 14z"), fn: () => renameFile(f) },
    { label: I18N.t("groups.move.menu"), icon: icon("M3 17V5h7l2 3h9v5M10 18h11m-4-4 4 4-4 4"), sub: () => GDND.moveRows(f) },
    ...(grp ? [{ label: I18N.t("files.ctx.group"), icon: icon("M3 4h7v7H3zM14 4h7v7h-7zM8 15h8v6H8z"), fn: groupFiles }] : []),
    ...(own ? [{ label: I18N.t("files.ctx.ungroup"), icon: icon("M3 3h6v6H3zM15 15h6v6h-6zM15 3h6v6M9 21H3v-6"), fn: () => loadScript("groups.js").then(() => GROUPS.ungroup(own)) }] : []),
    "-",
    { label: I18N.t("files.ctx.color"), icon: icon("M12 2Q4 12 4 15a8 8 0 0 0 16 0Q20 12 12 2zM8 15q0 3 3 3", "trace"), fn: () => colorFile(f, e) },
    { label: I18N.t("files.ctx.resetColors"), icon: icon("M3 5v6h6M3 11a9 9 0 1 1 2 7"), fn: resetColors },
    ...(mzml || fun.length ? ["-"] : []),
    ...(mzml ? [
      { label: I18N.t("files.ctx.validate"), icon: icon("M19 9V7l-5-5H5v20h9M14 2v6h5M10 15l4 4 7-8"), fn: () => /** @type {any} */ (window).VALIDA_MZML.show(source) },
      { label: I18N.t("files.ctx.mzml"), icon: icon("M4 12a8 8 0 0 1 14-5l2 2M20 4v5h-5M20 12a8 8 0 0 1-14 5l-2-2M4 20v-5h5"), tip: I18N.t("files.ctx.mzml.title"), fn: () => loadScript("m:save-mzpeak.js").then(() => /** @type {any} */ (window).MZPEAK.save([source], "mzml")) },
      { label: I18N.t("files.ctx.mgf"), icon: icon("M4 20V4M4 20h16M8 20v-7M12 20V7M16 20v-4"), tip: I18N.t("conv.fmt.mgf.title"), fn: () => loadScript("m:save-mzpeak.js").then(() => /** @type {any} */ (window).MZPEAK.save([source], "mgf")) },
      { label: I18N.t("files.ctx.mzpeak"), icon: icon("M4 4h13l3 3v13H4zM8 4v6h8V4M8 20v-6h8v6"), tip: I18N.t("conv.fmt.mzpeak.title"), fn: () => loadScript("m:save-mzpeak.js").then(() => /** @type {any} */ (window).MZPEAK.save([source])) }
    ] : []),
    ...fun.map((/** @type {Bag} */ item) => ({ ...item, icon: icon("M3 6h6m4 0h8M3 18h10m4 0h4M9 3v6m8 6v6") })),
    ...(live.length > 1 ? ["-", { label: I18N.t("files.ctx.removeAll"), icon: icon("M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0M7 12h10", "remove"), fn: () => removeAllFiles() }] : [])
  ]);
  // The shared renderer clears the children on every open, including this heading.
  const m = Q("#ctx"), head = document.createElement("span");
  head.className = "menu-title"; head.title = f.label;
  const group = fileMenuGroup(grpOf(f), [f]);
  head.innerHTML = h`<span aria-hidden="true">${raw(icon("M14 2H5v20h14V7zM14 2v6h5M9 12h6M9 16h4"))}</span><span><b>${f.label}</b><small>${group}</small></span>`;
  m.prepend(head, document.createElement("hr"));
  const dot = document.createElement("span"); dot.className = "menu-trace"; dot.style.backgroundColor = f.color;
  m.querySelector(".trace")?.closest("[role=menuitem]")?.appendChild(dot);
  const off = document.documentElement.classList.contains("touch") ? 16 : 0;
  PLACE.at(m, e.clientX + off, e.clientY + off, e.clientY);
  m.scrollTop = 0;  // The reused menu may still be scrolled to the last command.
}
function fileMenuGroup(/** @type {string} */ group, /** @type {any[]} */ files) {
  // @ts-ignore grpLabel is a classic script global outside the strict project.
  return grpLabel(group, files);
}
// quick file chooser opened from a graph header: tick/untick files (same switch as the list on the left), click a name to show only that file
function fileMenu(btn) {
  const old = /** @type {any} */ (Q("#fpop")), pnl = btn.closest(".pnl");
  if (old) { old._close(false); if (old._pnl === pnl) return; }      // the chip again closes its own list
  const source = E.panels.find((/** @type {Pannello} */ p) => p.el === pnl);
  const d = document.createElement("div"); d.id = "fpop";
  const paint = () => {
    const gs = []; tabFiles().forEach(f => { const g = grpOf(f); let G = gs.find(x => x.g === g); if (!G) gs.push(G = { g, fs: [] }); G.fs.push(f); });
    d.innerHTML = h`<div class="fpb"><button data-all="1">${raw(I18N.t("files.pop.all"))}</button><button data-all="0">${raw(I18N.t("files.pop.none"))}</button></div>` + gs.map(G => h`<div class="fgh"><span>${fileMenuGroup(G.g, G.fs)}</span></div>${raw(G.fs.map(f => h`<label><input type="checkbox" data-k="${f.k}" ${raw(f.vis ? "checked" : "")}><i style="background:${f.color}"></i><span class="fn" data-k="${f.k}">${f.label}</span></label>`).join(""))}`).join("");
    // Keep the focused control and the Close button mounted when visibility changes.
    const done = () => {
      d.querySelectorAll("input").forEach(i => { i.checked = E.files[Number(i.dataset.k)].vis; });
      renderFileList(); renderNav(); redrawAll(); uiSave();
    };
    d.querySelectorAll("[data-all]").forEach(b => b.onclick = () => { fileTicks(() => withParts(tabFiles()).forEach(f => f.vis = b.dataset.all === "1")); if (b.dataset.all === "0") cleanupOrphanPanels(); done(); });
    d.querySelectorAll("input").forEach(i => i.onchange = () => { fileTicks(() => { sibsOf(E.files[+i.dataset.k]).forEach(f => { f.vis = i.checked; }); }); if (!i.checked) cleanupOrphanPanels(); done(); });
    d.querySelectorAll(".fn").forEach(n => n.onclick = e => { e.preventDefault(); fileTicks(() => { const own = sibsOf(E.files[+n.dataset.k]); withParts(tabFiles()).forEach(f => { f.vis = own.includes(f); }); }); cleanupOrphanPanels(); done(); });
  };
  // The list lives on <body> above every panel (panels stack at E.z, which only grows): it opens under the chip, or above it when there is more room there,
  // stays inside the viewport and scrolls inside when long; Esc or a tap outside closes it and the focus goes back to the chip of the same panel.
  const M = 8;
  let ar = btn.getBoundingClientRect();
  const place = () => {
    if (btn.isConnected) ar = btn.getBoundingClientRect();
    const vw = document.documentElement.clientWidth, vh = innerHeight, below = vh - ar.bottom - M, above = ar.top - M;
    d.style.maxHeight = ""; d.style.top = "0"; d.style.left = "0";
    const w = d.offsetWidth, h = d.offsetHeight, up = h > below && above > below, room = Math.max(120, up ? above : below);
    d.style.maxHeight = Math.min(h, room) + "px";
    const hh = Math.min(h, room);
    d.style.left = Math.max(M, Math.min(ar.left, vw - M - w)) + "px";
    d.style.top = Math.max(M, up ? ar.top - 4 - hh : Math.min(ar.bottom + 4, vh - M - hh)) + "px";
  };
  const close = (/** @type {boolean} */ back = false) => {
    d.remove(); removeEventListener("resize", onResize); document.removeEventListener("keydown", esc, true);
    window.CLOSABLE?.remove(d);
    if (!back) return;
    // None removes empty panels. All can rebuild the layout with new elements.
    let target = pnl;
    if (!target?.isConnected && source) {
      const matches = E.panels.filter((/** @type {Pannello} */ p) => p.type === source.type && p.el?.isConnected);
      target = matches.length === 1 ? matches[0].el : null;
    }
    const chip = target?.querySelector('[data-o="fpop"]:not(:disabled)');
    // With no visible files the panel is gone. Files lets the user show one again.
    const files = Q("#stbar [data-cmd=file]:not(:disabled)");
    (chip || (files?.offsetWidth ? files : Q("#sb-toggle")))?.focus();
  };
  const onResize = () => close(false), esc = (/** @type {KeyboardEvent} */ e) => { if (e.key === "Escape") { e.stopPropagation(); e.preventDefault(); close(true); } };
  Object.assign(d, { _close: close, _pnl: pnl });
  d.setAttribute("role", "dialog"); d.setAttribute("aria-label", I18N.t("ctl.files.title"));
  paint(); document.body.appendChild(d); window.CLOSABLE?.add(d, () => close(true), btn); place();
  addEventListener("resize", onResize); document.addEventListener("keydown", esc, true);
  (d.querySelector("input") || d.querySelector("button"))?.focus({ preventScroll: true });
  closeOutside(d, e => !!/** @type {Element} */ (e.target).closest?.('[data-o="fpop"]'), () => close(false));      // a tap on a chip is its own toggle (the click that follows)
}
