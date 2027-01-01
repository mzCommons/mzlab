// @ts-strict
// The popover of the peak table (tabella-picchi.js): the facts of the spectrum, the rows and four controls (threshold, max rows, sort, only labelled).
// Output: COPY (TSV + html on the clipboard, or Ctrl/Cmd+C on the table) and CSV (also in the panel download menu). Classic helpers h and raw (html-sicuro.js) build every HTML string.
const { filters, setFilters, state: st, product, zoomed, indexedRows, tsv } = /** @type {any} */ (window).TABPICCHI;
/** @param {string} k @param {any} [v] */
const T = (k, v) => I18N.t(k, v);
/** the facts of the spectrum shown: [label, value] @param {any} p */
function facts(p) {
  const a = p._a, x = a.data[0], f = x.f || {}, d = x.d, i = p.si != null ? p.si : d.i0, ms2 = p.level >= 2;
  const rt = /** @type {HTMLElement | null} */ (p.el.querySelector(".rtl")), pol = f.polarity === "negative" ? "−" : f.polarity === "positive" ? "+" : "";
  const ce = ms2 && p.prec != null ? ((f.ms2_exps || []).find((/** @type {any} */ e) => Math.abs(e.prec - p.prec) < 0.6) || {}).ce : null;
  /** @type {[string, string][]} */ const out = [[T("tabp.f.sample"), String(f.label || "")], [T("tabp.f.scan"), d.scans === 1 && i != null ? (d.no != null && d.no !== i + 1 ? `${d.no} (${i + 1}${d.n ? "/" + d.n : ""})` : String(i + 1) + (d.n ? "/" + d.n : "")) : T("spec.scanLine.avg", { n: d.scans })],
    [T("tabp.f.rt"), rt ? String(rt.textContent) : ""], [T("tabp.f.level"), "MS" + (ms2 ? p.level : 1)]];
  if (ms2 && p.prec != null) out.push([T(product(p) ? "tabp.f.prod" : "tabp.f.prec"), I18N.num(x.ion ?? p.prec, a.hrp ? a.dec : (p.dec ?? 2))]);
  if (ce != null) out.push([T("tabp.f.ce"), I18N.num(ce, 1) + " eV"]);
  if (pol) out.push([T("tabp.f.pol"), pol === "+" ? T("tabp.pos") : T("tabp.neg")]);
  const z = zoomed(p); if (z) out.push([T("tabp.f.range"), I18N.num(z[0], 2) + " – " + I18N.num(z[1], 2)]);
  return out;
}
/** What the scans of a mean spectrum say of each ion (spectrum-ions.js), read once per spectrum when the table opens or is saved. @param {any} p */
async function readIons(p) {
  const s = st(p), d = p._a?.data?.[0]?.d; if (!d || !(d.scans > 1)) return;
  try {
    const mod = await import("./spectrum-ions.js"), thr = mod.floor(s.thr);
    if (s.ions && s.ions.d === d && s.ions.thr === thr) return;
    s.ions = { d, thr, at: null }; const q = await mod.ionsOf(p, s.thr);
    if (q && s.ions.d === d && s.ions.thr === thr) { s.ions = { ...q, columns: mod.columns }; render(p); }
  } catch (e) { console.info("peak table: ions", e); }          // the table keeps the columns of the drawn peaks
}
/** Preserve the clipboard and export contract: the columns of a mean spectrum come after the others. @param {any} p */
function rows(p, followList = false) {
  const { head, body, ix } = indexedRows(p), q = st(p).ions;
  if (followList && p._spectrumList && p._spectrumList.mode !== "plot") {
    // Match by peak index, never by rounded text. Only permute a complete matching selection.
    const order = Array.from(/** @type {NodeListOf<HTMLTableRowElement>} */ (
      p.el.querySelectorAll(".sl-list tbody tr[data-j]")), row => Number(row.dataset.j));
    const selected = new Set(ix);
    if (order.length === ix.length && new Set(order).size === ix.length && order.every(j => selected.has(j))) {
      const byIndex = new Map(ix.map((/** @type {number} */ j, /** @type {number} */ i) => [j, body[i]]));
      order.forEach((j, i) => { ix[i] = j; body[i] = byIndex.get(j); });
    }
  }
  if (!q || !q.at || q.d !== p._a.data[0].d) return { head, body };
  const more = q.columns(q, ix);
  return { head: [...head, ...more.head], body: body.map((l, i) => [...l, ...more.body[i]]) };
}
/** download the peak list as CSV, named like the other downloads of the panel; header is row 1 and the provenance line closes the file (as dlc) @param {any} p */
export function save(p, followList = true) {
  if (!p._a || !p._a.data || !p._a.data[0]) return false;
  (async () => {
    await Promise.all([loadScript("xlsx.js"), readIons(p)]);      // csvBuild is not in the start-up list
    const { head, body } = rows(p, followList);
    let t = csvBuild({ head, rows: body });
    const w = await PROV.tsv(t, { p, table: "peaks" }), i = w.indexOf("\n");
    if (w !== t && i > 0) t += csvBuild({ rows: [[w.slice(0, i)]] });
    dl(plotName(p) + "_" + T("tabp.file") + ".csv", "\ufeff" + t, "text/csv;charset=utf-8", false);
  })();
  return true;
}
/** @param {{ head: string[], body: string[][] }} r */
const html = r => h`<table><thead><tr>${raw(r.head.map(x => h`<th>${x}</th>`).join(""))}</tr></thead><tbody>${raw(r.body.map(l => h`<tr>${raw(l.map(c => h`<td>${c}</td>`).join(""))}</tr>`).join(""))}</tbody></table>`;
/** @param {any} p */
export function render(p) {
  const s = st(p), pop = s.pop; if (!pop || !p._a) return;
  const options = p._spectrumList?.options;
  if (options && !pop.contains(options)) pop.querySelector(".tp-ctl").after(options);
  const r = rows(p), tb = pop.querySelector("table");
  pop.querySelector(".tp-facts").innerHTML = facts(p).map(([k, v]) => h`<div><span class="muted">${k}</span> <b>${v}</b></div>`).join("");
  tb.innerHTML = h`<caption class="sr-only">${T("tabp.title")}</caption><thead><tr>${raw(r.head.map(x => h`<th scope="col">${x}</th>`).join(""))}</tr></thead><tbody>${raw(r.body.map(l => h`<tr>${raw(l.map(c => h`<td class="num">${c}</td>`).join(""))}</tr>`).join(""))}</tbody>`;
  pop.querySelector(".tp-n").textContent = T("tabp.rows", { n: r.body.length });
  void readIons(p);
}
/** @param {any} p @param {boolean} [back] */
export function close(p, back) {
  const s = st(p); if (!s.pop) return;
  s.pop.remove(); s.pop = null;
  AZIONI.expanded(p, "tabp", false); if (back) AZIONI.btn(p, "tabp")?.focus({ preventScroll: true });
}
/** TSV + html on the clipboard; plain text alone when the browser has no ClipboardItem @param {any} p */
async function copy(p) {
  const r = rows(p), t = tsv(r), s = st(p); let ok = true;
  try { await clipboardCopy({ "text/plain": t, "text/html": html(r) }); } catch (_) { ok = false; }
  const m = s.pop && s.pop.querySelector(".tp-ok"); if (!m) return;
  m.textContent = T(ok ? "tabp.copied" : "pal.copyfail"); clearTimeout(s.tm); s.tm = setTimeout(() => { m.textContent = ""; }, ok ? 2000 : 6000);
}
/** A list always edits its own panel. Copying is explicit and targets one other list.
 * @param {any} p @param {HTMLElement} pop */
function filterActions(p, pop) {
  const group = document.createElement("div");
  group.className = "tp-ctl tp-scope";
  group.setAttribute("role", "group");
  group.setAttribute("aria-label", T("tabp.filters"));
  const reset = document.createElement("button");
  reset.type = "button"; reset.className = "bt"; reset.textContent = T("tabp.reset");
  reset.onclick = () => COMMANDS.run("spec.filters", p, () => setFilters(p, null));
  group.append(reset);
  const controls = pop.querySelector(".tp-ctl");
  if (!controls) return;
  const settings = document.createElement("div");
  settings.className = "tp-settings";
  controls.before(settings);
  settings.append(controls, group);
  const peers = tabPanels(p.tab).filter((/** @type {any} */ q) => q !== p && q._spectrumList && !q.uv && q._a?.data?.length === 1 && !q._a.data[0].d.diff);
  if (!peers.length) return;
  const target = document.createElement("select"), apply = document.createElement("button");
  target.setAttribute("aria-label", T("tabp.target"));
  target.add(new Option(T("tabp.target"), ""));
  for (const q of peers) target.add(new Option(ptitleP(q) + " (" + q.id + ")", String(q.id)));
  apply.type = "button"; apply.className = "bt"; apply.textContent = T("tabp.apply");
  apply.disabled = true;
  target.onchange = () => { apply.disabled = !target.value; };
  apply.onclick = () => {
    const q = peers.find((/** @type {any} */ peer) => String(peer.id) === target.value);
    if (!q || !tabPanels(p.tab).includes(q)) return;
    COMMANDS.run("spec.filters", q, () => setFilters(q, st(p)));
    const status = pop.querySelector(".tp-ok");
    if (status) status.textContent = T("tabp.applied");
  };
  group.append(target, apply);
}

/** @param {any} p */
export function open(p) {
  const s = st(p); if (s.pop) { close(p, true); return; }
  if (!p._a || !p._a.data || !p._a.data[0]) return;
  const pop = document.createElement("div"); pop.className = "sp-pop tp-pop" + (p._a.data[0].d.scans > 1 && !p._a.data[0].d.diff && !p.uv ? " tp-wide" : ""); pop.setAttribute("role", "dialog"); pop.setAttribute("aria-label", T("tabp.title"));
  pop.innerHTML = h`<div class="tp-facts"></div>
    <div class="tp-ctl"><label>${T("tabp.thr")} <input data-f="thr" data-num="0:100" value="${s.thr}"></label>
    <label>${T("tabp.max")} <input data-f="max" data-num="1:5000 i" value="${s.max}"></label>
    <label>${T("tabp.sort")} <select data-f="sort"><option value="mz"${raw(s.sort === "mz" ? " selected" : "")}>${T("tabp.sort.mz")}</option><option value="int"${raw(s.sort === "int" ? " selected" : "")}>${T("tabp.sort.int")}</option></select></label>
    <label class="tp-chk"><input type="checkbox" data-f="lab"${raw(s.lab ? " checked" : "")}> ${T("tabp.lab")}</label></div>
    <div class="tp-sc" tabindex="0" role="region" aria-label="${T("tabp.title")}"><table></table></div>
    <div class="tp-ft"><button type="button" class="bt" data-f="copy">${T("tabp.copy")}</button><button type="button" class="bt" data-f="csv">${T("tabp.csv")}</button><button type="button" class="bt" data-f="no">${T("tabp.close")}</button><span class="sm tp-n"></span><span class="sm tp-ok" role="status" aria-live="polite"></span></div>`;
  if (p._spectrumList) filterActions(p, pop);
  p.el.appendChild(pop); s.pop = pop;
  const pr = p.el.getBoundingClientRect(), hd = p.el.querySelector(".hd"), br = (AZIONI.btn(p, "tabp") || hd || p.el).getBoundingClientRect(), hb = hd?.getBoundingClientRect().bottom || br.bottom;
  AZIONI.expanded(p, "tabp", true);
  pop.style.left = Math.max(4, Math.min(br.left - pr.left, p.el.clientWidth - pop.offsetWidth - 6)) + "px"; pop.style.top = Math.max(br.bottom, hb) - pr.top + 4 + "px";   // under the panel header, also when the opener is the bar's button
  const top = Math.max(br.bottom, hb) - pr.top + 4; pop.style.maxHeight = Math.max(120, p.el.clientHeight - top - 6) + "px";   // the panel clips what passes its bottom: the list scrolls, the buttons stay in sight
  window.CLOSABLE?.add(pop, () => close(p, true), AZIONI.btn(p, "tabp"));
  pop.addEventListener("input", e => {
    const t = /** @type {HTMLInputElement} */ (e.target), f = t.dataset.f;
    if (!f) return;
    const before = COMMANDS.begin("spec.filters", p, {merge:"list-" + f});
    const previous = s[f];
    if (f === "thr") { const v = CAMPI.num(t.value); if (v != null && isFinite(v) && v >= 0 && v <= 100) s.thr = Math.max(0, Math.min(100, v)); }
    else if (f === "max") { const n = CAMPI.num(t.value), v = n == null ? NaN : Math.floor(n); if (isFinite(v) && v >= 1 && v <= 5000) s.max = v; }
    else if (f === "sort") s.sort = t.value === "int" ? "int" : "mz";
    else if (f === "lab") s.lab = t.checked;
    if (s[f] === previous) return;
    before.end();
    p.spectrumFilter = filters(s);
    NBP.rememberSpectrum(p, "filter");
    render(p);
    p._spectrumList?.sync();
  });
  pop.addEventListener("keydown", e => { if (e.key === "Escape") { e.stopPropagation(); close(p, true); } });
  const sc = /** @type {HTMLElement} */ (pop.querySelector(".tp-sc"));
  sc.addEventListener("keydown", e => { if ((e.ctrlKey || e.metaKey) && (e.key || "").toLowerCase() === "a") { e.preventDefault(); const g = getSelection(); if (g) g.selectAllChildren(/** @type {Node} */ (sc.querySelector("table"))); } });
  pop.addEventListener("copy", e => {                                                  // select-all + Ctrl/Cmd+C on the table gives the same TSV
    const g = getSelection(), tb = sc.querySelector("table"); if (!g || g.isCollapsed || !tb || !g.containsNode(tb, true) || !e.clipboardData) return;
    const r = rows(p); e.clipboardData.setData("text/plain", tsv(r)); e.clipboardData.setData("text/html", html(r)); e.preventDefault();
  });
  /** @type {HTMLElement} */ (pop.querySelector('[data-f="copy"]')).onclick = () => { copy(p); };
  /** @type {HTMLElement} */ (pop.querySelector('[data-f="csv"]')).onclick = () => { save(p, false); };
  /** @type {HTMLElement} */ (pop.querySelector('[data-f="no"]')).onclick = () => close(p, true);
  render(p);
  /** @type {HTMLElement} */ (pop.querySelector('[data-f="thr"]')).focus();
}
