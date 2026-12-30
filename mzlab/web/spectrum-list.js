// Display only. The shared peak table owns filtering, ranking and formatting.
// Link by source object and original index, including peaks with identical printed m/z.
const t = (id, params) => I18N.t(`slist.${id}`, params);
function add(parent, type, text = "") {
  const node = document.createElement(type);
  node.textContent = text;
  parent.append(node);
  return node;
}
function button(parent, text, action) {
  const b = add(parent, "button", text);
  b.type = "button";
  b.onclick = action;
  return b;
}

// Only numeric cells change decimal separator. Text annotations stay in a single
// cell and must not become spreadsheet formulas when the TSV is pasted.
function sheetCell(text, comma, annotation = false) {
  if (!annotation) return comma ? text.replace(".", ",") : text;
  const clean = text.replace(/[\t\r\n]/g, " ");
  return /^\s*[=+@-]/.test(clean) ? "'" + clean : clean;
}
// The list shows 3 decimals of the intensity; what is copied keeps the 5 of the CSV (`data-full` of the cell)
const cellText = cell => cell.dataset.full ?? cell.textContent;
function currentTSV(headers, body, comma) {
  const columns = Array.from(headers.cells).filter(h => !h.hidden);
  const head = columns.map(h => h.textContent);
  const lines = Array.from(body.rows, row => columns.map(h =>
    sheetCell(cellText(row.cells[h.cellIndex]), comma, h.hasAttribute("data-candidate"))));
  return TABPICCHI.tsv({head, body:lines});
}

// A private drawing object drops the zoom-specific base peak. TABPICCHI keeps
// the panel's resolution and original y0 values. No source array is modified.
function fullTSV(p, comma) {
  const a = p._a, d = a.data[0].d;
  const full = {level:p.level, prec:p.prec, zoom:null,
    _a:{...a, _ptop:null}, _tp:{sort:"mz", thr:0, max:d.mz.length, lab:false}};
  const r = TABPICCHI.indexedRows(full);
  r.head[2] = t("rel");
  if (comma) for (const row of r.body) {
    for (let i=0; i<row.length; i++) row[i] = sheetCell(row[i], true);
  }
  return r.body.length ? TABPICCHI.tsv(r) : "";
}

function manualCopy(host, text) {
  const dialog = add(host, "dialog");
  dialog.className = "sl-manual";
  dialog.setAttribute("aria-label", t("manual"));
  const label = add(dialog, "label", t("manual"));
  const area = add(label, "textarea");
  area.readOnly = true;
  area.wrap = "off";
  area.value = text;
  button(dialog, I18N.t("tabp.close"), () => dialog.close());
  dialog.onclose = () => dialog.remove();
  dialog.showModal();
  area.focus();
  area.select();
}

function buildList(layout, options) {
  const list = add(layout, "section");
  list.className = "sl-list";
  const scroll = add(list, "div");
  scroll.className = "sl-scroll";
  scroll.tabIndex = 0;
  scroll.setAttribute("role", "region");
  scroll.setAttribute("aria-label", t("measured"));
  const reference = add(scroll, "div");
  reference.className = "sl-reference";
  const table = add(scroll, "table");
  add(table, "caption", t("measured")).className = "sr-only";
  const headers = add(add(table, "thead"), "tr");
  const body = add(table, "tbody");
  const footer = add(list, "footer");
  const count = add(footer, "span");
  count.setAttribute("role", "status");
  const live = add(footer, "span");
  live.className = "sr-only";
  live.setAttribute("role", "status");
  const cols = add(options, "div");
  cols.className = "sl-options";
  return {list, scroll, headers, body, footer, count, reference, live, cols};
}

function bindCopy(p, state, {footer, scroll, list, headers, body}) {
  const {rows} = state;
  const commands = add(footer, "div");
  commands.className = "sl-commands";
  const copyList = button(commands, t("copy"), () => copy());
  const copyAll = button(commands, t("copyAll"), () => copy(true));
  copyList.title = t("copyTip");
  copyAll.title = t("allTip");
  const feedback = add(commands, "span");
  feedback.setAttribute("role", "status");
  let timer, request = 0;
  function report(message) {
    clearTimeout(timer);
    feedback.textContent = message;
    timer = setTimeout(() => { feedback.textContent = ""; }, 3000);
  }
  async function copy(all = false) {
    const id = ++request;
    if (!state.data || state.data !== p._a?.data?.[0]?.d || state.mode === "plot") return false;
    const text = all ? fullTSV(p, state.comma) : rows.size && currentTSV(headers, body, state.comma);
    if (!text) { report(t("none")); return false; }
    try {
      await clipboardCopy({"text/plain":text});
      if (id === request) report(I18N.t("tabp.copied"));
      return true;
    } catch {
      if (id === request && list.isConnected && !list.hidden) manualCopy(list,text);
      return false;
    }
  }
  scroll.addEventListener("keydown", e => {
    if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey &&
        (e.key || "").toLowerCase() === "c" && getSelection()?.isCollapsed && !copyList.disabled) {
      e.preventDefault();
      copy();
    }
  });
  return {copy, copyList, copyAll};
}

function bindColumns(p, state, {headers, body, cols, list, live, scroll}) {
  const {hidden, candidate} = state;
  let sort, ascending, schema, customSort = false, popoverSort;
  function check(name, value, update) {
    const label = add(cols, "label");
    const box = add(label, "input");
    box.type = "checkbox";
    box.checked = value;
    label.append(name);
    box.onchange = () => { update(box.checked); remember(p,state,list); };
    return label;
  }
  function markSort() {
    for (const th of headers.cells) th.removeAttribute("aria-sort");
    headers.cells[sort].setAttribute("aria-sort", ascending ? "ascending" : "descending");
  }
  function reorder(col, restore = false) {
    customSort = true;
    if (!restore) ascending = sort === col ? !ascending : true;
    sort = col;
    const values = col === 0 ? state.data.mz : state.data.y0 || state.data.y;
    const order = Array.from(body.rows);
    order.sort((a,b) => (values[a.dataset.j] - values[b.dataset.j]) * (ascending ? 1 : -1));
    for (const row of order) body.append(row);
    markSort();
    const header = headers.cells[col];
    if (!restore) live.textContent = t("order", {name:header.textContent,order:t(ascending ? "asc":"desc")});
    if (!restore) scroll.scrollTop = 0;
  }
  function columns(names) {
    headers.replaceChildren();
    cols.replaceChildren();
    check(t("bars"), !list.classList.contains("sl-plain"), v => list.classList.toggle("sl-plain", !v));
    check(t("comma"), state.comma, v => { state.comma = v; });
    names.forEach((name, i) => {
      const th = add(headers, "th");
      th.scope = "col";
      if (candidate && i === names.length-1) th.dataset.candidate = "";
      if (i < 3) button(th, name, () => reorder(i)).setAttribute("aria-description", t("sort"));      // m/z, Intensity and Rel. (%) (the same order as Intensity, but people try it)
      else th.textContent = name;
      if (i < 2) return;
      th.hidden = hidden.has(i);
      check(name, !th.hidden, show => {
        if (show) hidden.delete(i); else hidden.add(i);
        th.hidden = !show;
        // Relative and absolute intensity share the same order. Keep the indicator visible.
        if (!show && i === 2 && sort === i) {
          sort = 1;
          markSort();
        }
        for (const tr of body.rows) tr.cells[i].hidden = !show;
      });
    });
  }
  function update(head) {
    const names = head.slice();
    if (names.length) {
      names[2] = t("rel");
      if (candidate) names.push(t("candidate"));
    }
    const signature = JSON.stringify(names);
    if (schema !== signature) { columns(names); schema = signature; }
  }
  function restore() {
    if (popoverSort !== p._tp?.sort) customSort = false;
    popoverSort = p._tp?.sort;
    if (headers.cells.length && customSort) reorder(sort, true);
    else if (headers.cells.length) {
      sort = p._tp.sort === "mz" ? 0 : 1;
      ascending = sort === 0;
      markSort();
    }
  }
  return {update, restore};
}

function bindSelection(p, state, ui, copies) {
  const {list, body, scroll, headers} = ui;
  bindListMenu(p, ui, state, copies);
  const {rows} = state;
  function select(source, j, reveal = true) {
    if (state.mode === "plot") return;
    const row = source === state.data && state.data === p._a?.data?.[0]?.d ? rows.get(j) : null;
    if (row === state.active) return;
    if (state.active) state.active.querySelector("button").setAttribute("aria-pressed", "false");
    state.active = row;
    if (!row) return;
    row.querySelector("button").setAttribute("aria-pressed", "true");
    if (reveal && !list.hidden) row.scrollIntoView({block:"nearest",inline:"nearest"});
  }
  function mark(row) {
    if (!state.data || state.data !== p._a?.data?.[0]?.d) return;
    const j = Number(row.dataset.j);
    select(state.data,j,false);
    if (state.mode === "both") {
      const x = p._a.data[0];
      const h = p._a.tipOf({m:state.data.mz[j], y:state.data.y[j], y0:(state.data.y0 || state.data.y)[j], f:x.f, multi:x.multi, prec:x.prec});
      PEAKINFO.stick(p, {px:h.px, ...h.stick});
      state.marker = {index:j, node:p._pkhi, geometry:p._pkhi.style.cssText};
    }
  }
  // mouseover, not pointerover: Chrome sends the pointer events first, so coming from the plot the plot's mouseleave
  // (which clears its peak marker) would run after the row had marked its peak and wipe it.
  body.onmouseover = e => {
    // Closing a table command can uncover a row under a stationary pointer.
    if (e.relatedTarget?.closest?.("#ctx")) return;
    const tr = e.target.closest("tr");
    if (tr && !tr.contains(e.relatedTarget)) mark(tr);
  };
  // A click also copies what it hit, as a click on a peak of the chart does: a number cell its value, the m/z cell the whole row (tab-separated, for Excel).
  function copyHit(e, tr) {
    const cell = e.target.closest("th,td");
    if (!cell || !window.AREACOPY) return;
    const wanted = Array.from(headers.cells).filter(h => !h.hidden);
    const text = n => sheetCell(cellText(tr.cells[n]), state.comma, headers.cells[n].hasAttribute("data-candidate"));
    const r = cell.getBoundingClientRect();
    AREACOPY.put(cell.tagName === "TH" ? wanted.map(h => text(h.cellIndex)).join("\t") : text(cell.cellIndex), r.left + r.width / 2, r.bottom);
  }
  body.onclick = e => {
    const tr = e.target.closest("tr");
    if (!tr) return;
    mark(tr);
    copyHit(e, tr);
  };
  body.addEventListener("focusin", e => {
    const row = e.target.closest("tr");
    if (e.target.tagName !== "BUTTON") {      // a value cell: the row stays the one that is marked, the tab stop stays on its button
      const own = row.querySelector("th button");      // a zoom redraw rebuilds the rows and refocuses the anchor: it follows the row
      if (own && own !== state.anchor) { if (state.anchor) state.anchor.tabIndex = -1; state.anchor = own; own.tabIndex = 0; }
      scroll.style.scrollPaddingLeft = row.cells[0].offsetWidth + "px";      // the sticky first column must not cover the cell
      e.target.scrollIntoView({block:"nearest",inline:"nearest"});
      mark(row);
      return;
    }
    if (state.anchor) state.anchor.tabIndex = -1;
    state.anchor = e.target;
    state.anchor.tabIndex = 0;
    // In a stacked view the available space can be just one row below the sticky header.
    scroll.style.scrollPaddingTop = headers.offsetHeight + "px";
    row.scrollIntoView({block:"nearest",inline:"nearest"});
    mark(row);
  });
  bindKeys(body, copyHit);
  return select;
}

// Keyboard in the rows: the arrows move between the visible cells and rows, Enter or Space on a value copies it.
function bindKeys(body, copyHit) {
  body.onkeydown = e => {
    if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    const tr = e.target.closest("tr");
    if (!tr) return;
    if (/^(Arrow|Home$|End$)/.test(e.key)) e.stopPropagation();      // the panel walks the scans with the arrows: in the list they move the focus
    const shown = row => Array.from(row.cells).filter(c => !c.hidden);
    const cells = shown(tr), at = cells.indexOf(e.target.closest("th,td"));
    const focusAt = (row, i) => {
      const cs = shown(row), c = cs[Math.min(i, cs.length - 1)];
      (c.querySelector("button") || c).focus({preventScroll:true});
    };
    if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
      const to = at + (e.key === "ArrowRight" ? 1 : -1);
      if (cells[to]) { e.preventDefault(); focusAt(tr, to); }
      return;
    }
    if ((e.key === "Enter" || e.key === " ") && e.target.tagName === "TD") {      // Enter on a value copies it, as a click does
      e.preventDefault();
      copyHit(e, tr);
      return;
    }
    const next = {ArrowDown:tr.nextElementSibling,ArrowUp:tr.previousElementSibling,
      Home:body.firstElementChild,End:body.lastElementChild}[e.key];
    if (next) { e.preventDefault(); focusAt(next, Math.max(at, 0)); }
  };
}

function renderRows({rows, hidden, candidate}, body, result, x) {
  const fragment = document.createDocumentFragment();
  rows.clear();
  result.body.forEach((line,i) => {
    const j = result.ix[i];
    const tr = add(fragment, "tr");
    tr.dataset.j = String(j);
    rows.set(j,tr);
    const th = add(tr, "th");
    th.scope = "row";
    const b = button(th,line[0],null);
    b.tabIndex = -1;
    b.setAttribute("aria-pressed","false");
    b.title = t("rowTip");
    if (candidate) line.push(candidate(x,j) ?? "");
    for (let c=1; c<line.length; c++) {
      const td = add(tr,"td",line[c]);
      td.hidden = hidden.has(c);
      td.tabIndex = -1;      // reached with the arrow keys; Enter copies the value
      if (c === 1) td.dataset.full = I18N.sciE((x.d.y0 || x.d.y)[j], 5);
      if (c === 2) td.style.setProperty("--relative", line[c]+"%");
    }
  });
  body.replaceChildren(fragment);
}

// A resize can wrap cached arrays in a new drawing. Only inputs that affect
// the list invalidate its rows. Labels matter only with the labelled filter.
function listInputs(p, x) {
  const a = p._a, d = x?.d, s = p._tp;
  return [x?.f, d?.mz, d?.y0 || d?.y, p.level, p.prec, p.si, p.r0, p.r1,
    a?.hrp, a?.dec, p.nrm, p.zoom && a?.x0, p.zoom && a?.x1,
    s?.thr, s?.max, s?.lab, s?.sort, s?.lab && a?.lbls];
}

// Save display choices only. Never serialize rows, live DOM controls or a selected peak.
function listChoices(p, list) {
  const saved = p.spectrumView;
  const hidden = new Set();
  if (saved?.relative === false) hidden.add(2);
  if (saved?.delta !== true) hidden.add(3);
  if (saved?.loss !== true) hidden.add(4);
  list.classList.toggle("sl-plain", saved?.bars === false);
  return { hidden, comma:saved?.comma === true };
}
function remember(p, {mode, hidden, comma}, list) {
  p.spectrumView = {
    mode, bars:!list.classList.contains("sl-plain"), comma,
    relative:!hidden.has(2), delta:!hidden.has(3), loss:!hidden.has(4)
  };
  NBP.rememberSpectrum(p, "view");
}

// Enter copies a single value on a cell but the whole row on its button.
function captureListFocus(body) {
  const active = document.activeElement;
  const focused = body.contains(active);
  const column = active instanceof HTMLTableCellElement ? active.cellIndex : -1;
  return (state, focusKey, scroll) => {
    if (!focused) return;
    const cell = state.rows.get(focusKey)?.cells[column];
    (cell && !cell.hidden ? cell : state.anchor || scroll).focus();
  };
}

function restoreRowState(p, state, body, same, key, focusKey) {
  // The graph shares this line with the list. Leave a newer hover and its queued move alone.
  const marker = state.marker;
  if (marker && (!same || !state.rows.has(marker.index))) {
    if (marker.index === key && marker.node === p._pkhi && marker.node.style.cssText === marker.geometry) {
      marker.node.hidden = true;
    }
    state.marker = null;
  }
  const first = state.rows.get(focusKey) || body.firstElementChild;
  state.anchor = first?.querySelector("button");
  if (state.anchor) state.anchor.tabIndex = 0;
}

// A table row is not a canvas coordinate. Offer only actions for the entire spectrum.
function bindListMenu(p, ui, state, copies) {
  const {body, footer} = ui;
  const trigger = button(footer, "⋯", open);
  trigger.style.justifySelf = "start";
  trigger.setAttribute("aria-label", t("commands"));
  trigger.setAttribute("aria-haspopup", "dialog");
  async function open(e) {
    const key = e.type === "keydown";
    if (key && !(e.key === "ContextMenu" || (e.shiftKey && e.key === "F10"))) return;
    if (state.mode !== "list" || !p._a?.data?.length) return;
    const target = e.target.closest("button, td") || e.target.closest("tr")?.querySelector("th button");
    if (!target) return;
    e.preventDefault();
    e.stopPropagation();
    target.focus({preventScroll:true});
    const {listMenu} = await import("./spectrum-list-menu.js");
    if (!window.PANELMENU) await loadScript("panel-menu.js");
    if (!target.isConnected || document.activeElement !== target || state.mode !== "list") return;
    const a = p._a;
    if (!a?.data?.length) return;
    const r = target.getBoundingClientRect();
    const ev = {preventDefault() {}, kbd:true, clientX:key || target === trigger ? r.left : e.clientX, clientY:key || target === trigger ? r.bottom : e.clientY};
    const items = AZIONI.forContext({view:"spec", panelOnly:true, p, a, e:ev, has:false, m:null, lab:"…", pol:a.data[0].f?.polarity});
    listMenu(ev, items, ui, copies, t);
  }
  body.addEventListener("contextmenu", open);
  body.addEventListener("keydown", open);
}

export function spectrumList(p, {toolbar, layout, plot, options, candidate = null, onMode}) {
  const views = add(toolbar, "div");
  views.className = "sl-modes";
  views.setAttribute("role", "group");
  views.setAttribute("aria-label", t("mode"));
  // Two independent switches: Plot and List. Both on is the old "both" view; at least one stays on.
  // `mode` ("plot" | "list" | "both") is the stored and public name of the pair.
  const modes = ["plot", "list", "both"];
  const toggles = {plot: button(views, t("plot"), () => flip("plot")), list: button(views, t("list"), () => flip("list"))};
  function flip(name) {
    if (state.mode === "both") setMode(name === "plot" ? "list" : "plot");
    else if (state.mode !== name) setMode("both");
  }
  const ui = buildList(layout, options);
  const {body, scroll, count, reference, cols, list} = ui;
  const state = {
    candidate, rows:new Map(), ...listChoices(p,list),
    marker: /** @type {{index:number, node:HTMLElement, geometry:string} | null} */ (null),
    data: /** @type {{mz:ArrayLike<number>, y:ArrayLike<number>, y0?:ArrayLike<number>} | null} */ (null),
    mode:null, active: /** @type {HTMLTableRowElement | null} */ (null),
    anchor: /** @type {HTMLButtonElement | null} */ (null)
  };
  const {rows} = state;
  const {copy, copyList, copyAll} = bindCopy(p, state, ui);
  const columns = bindColumns(p, state, ui);
  const select = bindSelection(p, state, ui, [copyList, copyAll]);

  let previous;
  function sync() {
    if (state.mode === "plot") {
      previous = state.data = null;
      return;
    }
    const x = p._a?.data?.[0];
    const inputs = listInputs(p,x);
    const same = state.data && state.data.mz === x?.d?.mz && (state.data.y0 || state.data.y) === (x.d.y0 || x.d.y);
    if (!same && state.active) PEAKINFO.stick(p,null);
    state.data = x?.d;
    if (!candidate && previous && inputs.every((value,i) => value === previous[i])) return;
    const restoreFocus = captureListFocus(body);
    const key = same && state.active ? Number(state.active.dataset.j) : null;
    const focusKey = same && state.anchor ? Number(state.anchor.closest("tr")?.dataset.j) : null;
    const result = state.data ? TABPICCHI.indexedRows(p, 3) : {head:[], body:[], ix:[]};
    previous = listInputs(p,x);
    columns.update(result.head);
    state.active = state.anchor = null;
    renderRows(state, body, result, x);
    columns.restore();
    restoreRowState(p, state, body, same, key, focusKey);
    copyList.disabled = !rows.size;
    copyAll.disabled = !state.data?.mz.length;
    count.textContent = rows.size ? I18N.t("tabp.rows",{n:rows.size}) : t("none");
    const inView = p.zoom && p.nrm !== "scan" && p.nrm !== "all";
    reference.textContent = rows.size ? I18N.t("axis.intensity") + " · " + t(inView ? "zoom" : "all") : "";
    if (key !== null) select(state.data,key);
    restoreFocus(state, focusKey, scroll);
  }
  function setMode(next, save = true) {
    if (!modes.includes(next) || state.mode === next) return;
    state.mode = next;
    state.marker = null;
    layout.dataset.spectrum = state.mode;
    plot.inert = state.mode === "list";
    p.el?.classList.toggle("sl-only", state.mode === "list");      // a class, not :has(): a write in the panel restyled 26 elements
    cols.hidden = list.hidden = state.mode === "plot";
    for (const [name, b] of Object.entries(toggles)) {
      const on = next === "both" || next === name;
      b.setAttribute("aria-pressed", String(on));
      const reason = next === name ? t(name === "plot" ? "keepPlot" : "keepList") : "";
      if (reason) { b.setAttribute("aria-disabled", "true"); b.dataset.tip = reason; b.setAttribute("aria-description", reason); }
      else { b.removeAttribute("aria-disabled"); delete b.dataset.tip; b.removeAttribute("aria-description"); }
    }
    PEAKINFO.stick(p,null);
    sync();
    if (save) remember(p,state,list);
    onMode?.(state.mode);
  }
  const mode = p.spectrumView?.mode;
  setMode(modes.includes(mode) ? mode : "plot", false);
  return {sync,select,setMode,copy,options:cols,get mode(){return state.mode;}};
}

// A hidden or zero-width canvas prevents draw() from reading a new scan.
// Keep the canvas measurable in List mode and share the panel resize path.
export function mountSpectrumList(p) {
  const supported = () => !p.uv && !p.iso?.only && p._a?.data?.length === 1 && !p._a.data[0].d.diff;
  const plot = p.cv, controls = p.el.querySelector(".hd .ctl");
  if (!controls || !plot || !supported()) return null;
  const toolbar = document.createElement("div"), layout = document.createElement("div");
  toolbar.className = "sl-host";
  controls.after(toolbar);
  plot.before(layout);
  layout.append(plot);
  function onMode() {
    FRAME.next(() => {
      if (p.el.isConnected && p.cv === plot) drawSized(p);
    });
  }
  const view = spectrumList(p, {toolbar, layout, plot, options:document.createDocumentFragment(), onMode});
  fitHdSoon(p);
  const refresh = view.sync;
  view.sync = () => {
    const off = p._a ? !supported() : toolbar.hidden;
    if (off) view.setMode("plot", false);
    else if (toolbar.hidden) view.setMode(p.spectrumView?.mode, false);
    if (toolbar.hidden !== off) { toolbar.hidden = off; fitHdSoon(p); }
    refresh();
  };
  return view;
}
