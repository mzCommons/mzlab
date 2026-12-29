// @ts-check
// The bench and Flow share one virtual scan list. Its keyboard cursor and selected
// scan are separate: only Enter, Space or a click changes the spectrum.
const style = document.createElement("style");
style.textContent = `
:is(#hri-body,.hri-body):has(>.hri-list){display:flex;flex-direction:column;min-height:0}
.hri-list{flex:1;min-height:96px;overflow:auto;position:relative;overflow-anchor:none;font-variant-numeric:tabular-nums}
.hri-list table[role=grid]{display:block;min-width:var(--scan-min);outline:none;font:inherit;font-variant-numeric:tabular-nums}
.hri-list thead{display:block;position:sticky;top:0;z-index:2;background:var(--panel);border-bottom:1px solid var(--line)}
.hri-list tbody{display:block;position:relative}
.hri-list tr{display:grid;grid-template-columns:var(--scan-cols);align-items:center}
:is(#hri-body,.hri-body) .hri-list :is(td,th){padding:0 4px;text-align:right;border:0;height:100%;line-height:var(--scan-row)}
:is(#hri-body,.hri-body) .hri-list tr>:first-child{position:sticky;left:0;background:inherit;text-align:left;z-index:1;padding-left:7px}
.hri-list .hd,.hri-list .r{background:var(--panel)}
.hri-list .r{position:absolute;inset-inline:0;height:var(--scan-row);cursor:pointer}
.hri-list .r:hover,.hri-list .r.cur{background:var(--sel)}
.hri-list .r.cur{font-weight:600}
.hri-list .r.cur,.hri-list .r:hover{border-radius:6px}.hri-list .r>:first-child{border-radius:6px 0 0 6px}
.hri-list .r.cur>:first-child::before{content:"";position:absolute;pointer-events:none;inset:0 auto 0 0;width:6px;border-left:2px solid var(--accent);border-radius:6px 0 0 6px}
.hri-list table:focus-visible .r.active,.hri-list button:focus-visible,.hri-foot summary:focus-visible{outline:2px solid var(--accent);outline-offset:-2px}
:is(#hri-body,.hri-body) .hri-list button{display:block;min-height:var(--scan-row);width:100%;padding:0;border:0;background:none;color:inherit;text-align:inherit;font:inherit;line-height:1.2;cursor:pointer}
.hri-list th[aria-sort] button{color:var(--accent)}
.hri-list [aria-sort=ascending] i::after{content:"↑"}
.hri-list [aria-sort=descending] i::after{content:"↓"}
.hri-foot{display:flex;align-items:center;gap:6px;border-top:1px solid var(--line);padding-top:4px;position:relative}
.hri-foot dl{display:flex;justify-content:space-between;flex:1;flex-wrap:wrap;gap:4px;margin:0;font-variant-numeric:tabular-nums}
.hri-foot dt{color:var(--muted)}.hri-foot dd{margin:2px 0 0}
.hri-foot summary{display:grid;place-items:center;cursor:pointer;color:var(--accent);width:34px;height:34px;border-radius:6px}
.hri-foot summary::-webkit-details-marker{display:none}
.hri-foot summary:hover,.hri-foot details[open] summary{background:var(--sel)}
.hri-foot .opts{position:absolute;bottom:100%;right:0;z-index:3;max-height:min(210px,35vh);overflow:auto;background:var(--panel);border:1px solid var(--line);border-radius:6px;padding:4px 10px}
.hri-foot .opts label{display:flex;align-items:center;gap:6px;min-height:32px;cursor:pointer}
@media(pointer:coarse){.hri-foot summary,.hri-foot .opts label{min-width:44px;min-height:44px}}
`;
document.head.appendChild(style);

let serial = 0;
const column = (key, title, size, format) => ({key, title, size, format});
const fields = [
  column("no", "N", 4, v => v), column("rt", "RT (min)", 5.5, v => v == null ? "" : (+v).toFixed(3)),
  column("prec", I18N.t("bn.l.prec") + " m/z", 7, v => v == null ? "" : (+v).toFixed(3)),
  column("tic", "TIC", 6, v => (+v).toExponential(2)),
  column("bpmz", I18N.t("bn.l.bp") + " m/z", 9, v => (+v).toFixed(4)),
  column("bpint", I18N.t("bn.l.int"), 6, v => (+v).toExponential(2))
];

function markup(t, stand) {
  const hint = stand ? "" : I18N.t("bn.l.click");
  const label = I18N.t("load.cols.head");
  return h`<div class="hri-list" ${raw(stand ? "" : 'id="hri-list"')} title="${hint}" tabindex="-1">
    <table role="grid" tabindex="0" aria-label="${I18N.t("bn.scan.list")}" aria-rowcount="${t.n + 1}" aria-description="${hint}">
    <thead><tr class="hd">${fields.map(c => raw(h`<th scope="col"><button type="button" aria-description="${I18N.t("slist.sort")}"><span data-c="${c.key}">${c.title}</span><i aria-hidden="true"></i></button></th>`))}</tr></thead>
    <tbody></tbody></table></div>
    <div class="hri-foot"><dl></dl><details><summary aria-label="${label}" title="${label}"><svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><rect x="2" y="3" width="16" height="14" rx="3"/><path d="M8 3v14m5-14v14"/></svg></summary>
    <div class="opts">${fields.slice(2).map(c => raw(h`<label><input type="checkbox" value="${c.key}">${c.title}</label>`))}</div></details></div>`;
}

function render(b, t, rt, stand, select, at = -1) {
  b.innerHTML = markup(t, stand);
  const L = b.querySelector(".hri-list"), grid = L.querySelector("table"), body = grid.tBodies[0], head = grid.tHead;
  const foot = L.nextElementSibling, details = foot.querySelector("details"), options = [...details.querySelectorAll("input")];
  const prefix = "scan-row-" + (++serial) + "-", order = t.sid.map((_, i) => i);
  const selected = at >= 0 || rt == null ? at : t.rt.findIndex(v => v != null && Math.abs(v - rt) < 1e-4);
  const state = { active: Math.max(0, selected), selected, height: matchMedia("(pointer:coarse)").matches ? 44 : 30 };
  L.style.setProperty("--scan-row", state.height + "px");
  body.style.height = t.n * state.height + "px";
  let custom = false, hidden = [];
  function layout() {
    if (!custom) options.forEach((input, j) => { input.checked = j < 2 || L.clientWidth >= 40 * parseFloat(getComputedStyle(L).fontSize); });
    hidden = options.filter(input => !input.checked).map(input => input.value);
    const cols = fields.filter(c => !hidden.includes(c.key));
    L.style.setProperty("--scan-cols", cols.map(c => `minmax(${c.size}em,1fr)`).join(" "));
    L.style.setProperty("--scan-min", cols.reduce((n, c) => n + c.size, 0) + "em");
    for (const row of grid.rows) updateColumns(row);
    summary();
  }
  function updateColumns(row) {
    fields.forEach((c, i) => { row.cells[i].hidden = hidden.includes(c.key); });
  }
  function summary() {
    const i = state.selected;
    const cols = hidden.length ? fields.filter(c => c.key === "no" || hidden.includes(c.key)) : [];
    foot.querySelector("dl").innerHTML = h`${cols.map(c => raw(h`<div><dt>${c.key === "no" ? I18N.t("bn.h.scan") : c.title}</dt><dd>${i < 0 ? "—" : c.format(t[c.key][i])}</dd></div>`))}`;
  }
  details.onchange = () => { custom = true; layout(); };
  details.onkeydown = e => { if (e.key === "Escape" && details.open) { e.preventDefault(); e.stopPropagation(); details.open = false; details.querySelector("summary").focus(); } };
  details.onfocusout = e => { if (e.relatedTarget && !details.contains(e.relatedTarget)) details.open = false; };
  L.addEventListener("pointerdown", () => { details.open = false; });
  layout();
  const paint = virtualRows({L, grid, body, order, state, prefix, t, updateColumns});
  function choose(i) {
    state.selected = i;
    paint(true); summary(); select(i);
  }
  body.onclick = e => {
    const row = e.target.closest(".r"); if (!row) return;
    state.active = +row.dataset.pos; choose(+row.dataset.i);
  };
  grid.onkeydown = e => navigate(e, L, grid, order, state, choose, paint);
  for (const [j, th] of [...head.rows[0].cells].entries()) {
    th.querySelector("button").onclick = () => {
      const col = t[fields[j].key], dir = th.getAttribute("aria-sort") === "ascending" ? -1 : 1;
      head.querySelector("[aria-sort]")?.removeAttribute("aria-sort");
      th.setAttribute("aria-sort", dir > 0 ? "ascending" : "descending");
      order.sort((x, y) => dir * ((col[x] ?? -Infinity) - (col[y] ?? -Infinity)) || x - y);
      state.active = 0; L.scrollTop = 0; paint(true);
    };
  }
  L.onscroll = () => paint();
  const from = at >= 0 || rt == null ? at : t.rt.findIndex(v => v != null && v >= rt - 1e-4);
  if (from > 0) L.scrollTop = Math.max(0, from - 2) * state.height;
  paint();
  const stop = FRAME.ro(L, () => { if (!L.isConnected) return stop(); layout(); paint(); });
  return L;
}

// Retain overlapping rows so that a scroll between pointerdown and click does
// not replace the target. Positions follow the sorted order, IDs the scan.
function virtualRows({L, grid, body, order, state, prefix, t, updateColumns}) {
  let first = -1, end = -1;
  return function paint(force = false) {
    const H = state.height, top = Math.ceil(L.scrollTop / H);
    const a = Math.max(0, Math.floor(L.scrollTop / H) - 1), z = Math.min(order.length, a + Math.ceil(L.clientHeight / H) + 3);
    if (!force && a === first && z === end) return;
    first = a; end = z;
    if (state.active < a || state.active >= z) state.active = Math.min(order.length - 1, top);
    const old = new Map();
    for (const row of body.rows) old.set(+row.dataset.i, row);
    let next = body.firstElementChild;
    for (let pos = a; pos < z; pos++) {
      const i = order[pos];
      let row = old.get(i);
      if (!row) {
        row = document.createElement("tr"); row.id = prefix + i; row.dataset.i = i;
        row.innerHTML = h`${fields.map(c => raw(h`<td><span>${c.format(t[c.key][i])}</span></td>`))}`;
        updateColumns(row);
      }
      old.delete(i);
      row.dataset.pos = pos; row.style.top = pos * H + "px";
      row.className = "r" + (state.selected === i ? " cur" : "") + (state.active === pos ? " active" : "");
      row.setAttribute("aria-rowindex", pos + 2);
      row.setAttribute("aria-selected", state.selected === i);
      if (next !== row) body.insertBefore(row, next);
      next = row.nextElementSibling;
    }
    for (const row of old.values()) row.remove();
    if (order.length) grid.setAttribute("aria-activedescendant", prefix + order[state.active]);
  };
}

function navigate(e, L, grid, order, state, choose, paint) {
  if (e.target !== grid || !order.length || e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
  const H = state.height, room = L.clientHeight - grid.tHead.offsetHeight;
  const page = Math.max(1, Math.floor(room / H)), last = order.length - 1;
  let pos = state.active;
  switch (e.key) {
    case "ArrowUp": pos--; break;
    case "ArrowDown": pos++; break;
    case "Home": pos = 0; break;
    case "End": pos = last; break;
    case "PageUp": pos = Math.max(0, pos - page); break;
    case "PageDown": pos = Math.min(last, pos + page); break;
    case "Enter": case " ": e.preventDefault(); e.stopPropagation(); choose(order[pos]); return;
    default: return;
  }
  if (pos < 0 || pos > last) return;
  e.preventDefault(); e.stopPropagation();
  state.active = pos;
  if (pos * H < L.scrollTop) L.scrollTop = pos * H;
  else if ((pos + 1) * H > L.scrollTop + room) L.scrollTop = (pos + 1) * H - room;
  paint(true);
}

// ---- a file whose scans state no time: its scans are told apart by their row in the scan table (`p.sid`), since the window of time of a spectrum holds them all
const spectraOf = p => (p.type === "spec" ? [p] : E.panels.filter(s => s.type === "spec" && s.link === p.id && !s.uv && s.dda == null));
/** The row of the scan on screen in panel `p` (a spectrum, or the chromatogram it follows); null for an average. */
function shown(p) {
  const s = spectraOf(p)[0];
  return s ? s._a?.data[0]?.d.sid ?? s.sid ?? null : null;
}
function open(p, sid, k) {
  const chrom = p.type === "spec" && p.link != null ? E.panels.find(q => q.id === p.link) || p : p;
  for (const s of spectraOf(chrom)) {
    Object.assign(s, {k, kSet: false, sid, si: null, r0: -NEAR, r1: NEAR, averageWindow: undefined});
    drawSoon(s);
  }
  uiSave();
}
/** The arrow keys: `d` scans on from the one shown, in the order of the file. */
async function step(p, d) {
  const s = spectraOf(p)[0], f = s && E.files[s.k]; if (!f) return;
  const channel = s.filt ? "&filt=" + encodeURIComponent(s.filt) : "", url = `api/scanlist?k=${f.k}&level=${s.level || 1}${channel}`;
  const t = await memo("scanlist|" + url, () => J(url)), ion = s.prec == null || s.prec === "" ? null : +s.prec;
  const rows = t.sid.filter((_, i) => ion == null || Math.abs((t.named ?? t.prec)[i] - ion) <= 0.6), at = rows.indexOf(s.sid ?? shown(s));
  const to = Math.max(0, Math.min(rows.length - 1, at < 0 ? 0 : at + d));
  if (rows.length && to !== at) open(s, rows[to], f.k);
}

export {};
/** @type {any} */ (window).BENCH_SCANS = {render, shown, open, step};
