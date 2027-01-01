// @ts-check
// The columns of the table of the results: sorted by a press on a head, chosen from a menu and scrolled sideways with the first one still.
// The values are what the engine wrote on each row; here only their order and which of them show.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node } = U;
  const STORE = "mzlab.flow.columns";
  /** @typedef {{ key: string, tip?: string, head: string | HTMLElement, num?: boolean, off?: boolean, fixed?: boolean, value?: (r: any) => number | string | null | undefined, cell: (r: any) => Node }} Column */

  /** The choice of the person: a column by its key, true when shown. @type {Record<string, boolean>} */
  const chosen = (() => { try { return JSON.parse(localStorage.getItem(STORE) || "{}"); } catch { return {}; } })();
  const keep = () => { try { localStorage.setItem(STORE, JSON.stringify(chosen)); } catch { /* a private window keeps it for the page only */ } };
  /** @param {Column} c */
  const shown = c => c.fixed || (chosen[c.key] ?? !c.off);

  const NAMES = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });
  /** The rows by the values of one column; a row without a value stays at the end in both directions. @param {any[]} rows @param {(r: any) => any} value @param {1 | -1} dir */
  function sorted(rows, value, dir) {
    const keyed = rows.map(r => [value(r), r]), empty = (/** @type {any} */ v) => v == null || v === "" || Number.isNaN(v);
    keyed.sort(([a], [b]) => empty(a) || empty(b) ? Number(empty(a)) - Number(empty(b)) : dir * (typeof a === "number" && typeof b === "number" ? a - b : NAMES.compare(String(a), String(b))));
    return keyed.map(k => k[1]);
  }

  /** With a blank and no column chosen, what is at least 3 times above it comes first, and of that what has a name or an MS2; a table of products keeps the molecule's order.
   * @param {any[]} rows */
  function first(rows) {
    if (!rows.some(r => r.blank_mean != null) || rows.some(r => r.tp === "parent")) return rows;
    const rank = (/** @type {any} */ r) => ((ratio(r) ?? 0) >= 3 ? 2 + Number(U.steps.named(r) || !!r.ms2) : 0);
    return [...rows].sort((a, b) => rank(b) - rank(a));
  }

  /** @type {WeakMap<HTMLElement, ChildNode[]>} */
  const KEPT = new WeakMap();
  /** The order of one table: none until a head is pressed, then up, down, none. */
  function order() {
    let key = "", dir = /** @type {1 | -1} */ (1);
    /** @param {Column[]} columns @param {any[]} rows */
    const apply = (columns, rows) => {
      const c = columns.find(x => x.key === key);
      return c?.value ? sorted(rows, c.value, dir) : first(rows);
    };
    /** @param {HTMLTableRowElement} tr @param {Column[]} columns the shown ones @param {() => void} again */
    function head(tr, columns, again) {
      still(/** @type {HTMLTableElement} */ (tr.closest("table")));
      for (const c of columns) {
        const th = node("th");
        th.scope = "col";
        th.dataset.col = c.key;
        if (c.num) th.className = "num";
        if (c.key === "mz") th.classList.add("flow-still");
        tr.append(th);
        // a head that another file made: its nodes are kept, so the next drawing has them too
        const words = typeof c.head === "string" ? [c.head] : (KEPT.get(c.head) || KEPT.set(c.head, [...c.head.childNodes]).get(c.head) || []), sort = typeof c.head !== "string" && c.head.getAttribute("aria-sort");
        if (sort) th.setAttribute("aria-sort", sort);
        if (c.tip) th.title = c.tip;
        if (typeof c.head !== "string" && c.head.title) th.title = c.head.title;
        if (!c.value) { th.append(...words); continue; }
        const press = node("button");
        press.type = "button";
        press.className = "flow-sort";
        press.dataset.key = c.key;
        press.append(...words);
        press.onclick = () => {
          // a number starts from the largest, a text from the first letter
          const first = c.num ? -1 : 1;
          if (key !== c.key) { key = c.key; dir = /** @type {1 | -1} */ (first); }
          else if (dir === first) dir = /** @type {1 | -1} */ (-first);
          else key = "";
          again();
          document.querySelector(`#flow-review .flow-sort[data-key="${CSS.escape(c.key)}"]`)?.focus();
        };
        if (key === c.key) th.setAttribute("aria-sort", dir === 1 ? "ascending" : "descending");
        th.append(press);
      }
    }
    return { apply, head };
  }

  /** While `box` is open, Escape closes it and gives the focus to its button, and a press outside closes it. On the document: a mouse press on a summary gives it no focus in
   * WebKit, so a key never reaches the box. It listens from the press on the button: `toggle` comes a task after the menu is open, and an Escape in between was lost. @param {HTMLDetailsElement} box @param {HTMLElement} sum */
  function popup(box, sum) {
    const listen = (/** @type {boolean} */ on) => { for (const [type, fn] of /** @type {[string, (e: any) => void][]} */ ([["keydown", key], ["pointerdown", away]])) document[on ? "addEventListener" : "removeEventListener"](type, fn, true); };
    // a menu that a redraw took off the page while open: it has nothing to close
    const gone = () => { if (!box.isConnected) listen(false); return !box.isConnected; };
    const key = (/** @type {KeyboardEvent} */ e) => {
      if (gone() || !box.open || e.key !== "Escape" || e.isComposing) return;
      e.preventDefault();
      e.stopPropagation();
      box.open = false;
      sum.focus();
    };
    const away = (/** @type {PointerEvent} */ e) => { if (!gone() && !e.composedPath().includes(box)) box.open = false; };
    sum.addEventListener("click", () => listen(true));
    box.addEventListener("toggle", () => {
      listen(box.open && box.isConnected);
      if (box.open && G.PLACE) G.PLACE.fit(sum.nextElementSibling);
    });
  }
  /** The menu of the columns. @param {Column[]} columns all of them @param {() => void} again @returns {HTMLDetailsElement} */
  function menu(columns, again) {
    const box = node("details"), list = node("div"), sum = node("summary", I18N.t("flow.grid.columns"));
    box.className = "flow-columns";
    box.append(sum, list);
    for (const c of columns.filter(x => !x.fixed)) {
      const label = node("label"), tick = document.createElement("input");
      tick.type = "checkbox";
      tick.dataset.column = c.key;
      tick.checked = shown(c);
      tick.onchange = () => { chosen[c.key] = tick.checked; keep(); again(); };
      label.append(tick, typeof c.head === "string" ? c.head : c.head.textContent || c.key);
      list.append(label);
    }
    popup(box, sum);
    return box;
  }
  /** The menu in the bar of the filters (else over the table), in place of the one of the last drawing and as open as it was. @param {HTMLElement} view @param {HTMLElement | undefined} at
   * @param {Column[]} columns @param {() => void} again */
  function place(view, at, columns, again) {
    const box = menu(columns, again), last = at ? at.firstElementChild : view.previousElementSibling;
    const was = last?.matches(".flow-columns") ? /** @type {HTMLDetailsElement} */ (last) : null;
    const key = was?.querySelector("input:focus")?.getAttribute("data-column");
    box.open = !!was?.open;
    if (was) was.replaceWith(box); else if (at) at.append(box); else view.before(box);
    if (box.open && key != null) {
      const tick = box.querySelector(`input[data-column="${CSS.escape(key)}"]`);
      if (tick instanceof HTMLInputElement) tick.focus();
    }
  }
  /** A cell of a number: the short text, and the full value as its title. @param {any} text @param {any} [full] */
  function number(text, full) {
    const td = node("td", text ?? "—");
    td.className = "num";
    if (text != null && full != null && full !== "" && String(full) !== text) td.title = String(full);
    return td;
  }
  /** Decimals of a shown m/z (the first of a transition), 4 when there is none @param {any} text */
  const places = text => text ? (String(text).split(" ")[0].split(".")[1] || "").length || 4 : 4;
  /** The measured difference from the molecule with the decimals of the m/z, then the formula of the change; without a formula, the changes of the molecule that fit the nominal difference (unit resolution): one formula, or how many.
   * @param {number | null} dm @param {any} p the proposal @param {number} digits decimals of the m/z */
  function change(dm, p, digits) {
    const td = node("td", dm == null ? "—" : (dm < 0 ? "\u2212" : "+") + Math.abs(dm).toFixed(digits));
    td.className = "num";
    // The engine returns an empty string for unavailable formulas and a dash for equal compositions.
    const net = p?.formula && !p.tentative ? p.net : "";
    if (net === "\u2014") {
      td.append(" \u0394" + I18N.t("flow.grid.formula") + " = 0");
      return td;
    }
    if (net) td.append(" ", U.chem(node("span"), net, { formulas: net.split(/(?=[+\u2212])/).map((/** @type {string} */ x) => x.slice(1).trim()) }));
    else if (p?.changes?.total) {
      // a nominal difference fits several formulas: they are proposals, and the list is in the title of the cell
      const sign = p.changes.kind === "loss" ? "\u2212" : "+", all = p.changes.formulas;
      if (p.changes.total === 1) td.append(" ", U.chem(node("span"), sign + all[0], { formulas: [all[0]] }));
      else {
        td.append(" ", node("small", I18N.t("flow.grid.possible", { n: p.changes.total })));
        td.title = all.map((/** @type {string} */ f) => sign + f).join(", ") + (p.changes.total > all.length ? ", \u2026" : "");
      }
    }
    return td;
  }
  /** The columns every table of results has, after the name. `d`: what the table knows of a row.
   * @param {{ digits?: number, levels: boolean, level: (r: any) => any, mass?: (r: any) => string, area: (v: any) => string, top: (r: any) => {area: number, file: string} | null, rows: any[], trend: any, cells: (r: any) => any, delta: (r: any) => number | null, pair: (r: any) => any, side: (r: any) => string }} d
   * @returns {Column[]} */
  function base(d) {
    const t = (/** @type {string} */ key) => I18N.t(key), formula = (/** @type {any} */ r) => (!r.proposal?.tentative && r.proposal?.formula) || "";
    const pair = d.rows.map(d.pair).find(x => x), side = pair && d.side(d.rows.find(d.pair));
    return [
      { key: "mz", head: "m/z", num: true, fixed: true, value: r => r.mz, cell: r => Object.assign(number(d.mass(r), [r.mz, r.q3].filter(x => x).join(" → ")), { className: "num flow-still" }) },
      ...(d.rows.some(r => d.delta(r) != null || (formula(r) && r.proposal.net)) ? [{ key: "change", head: t("flow.grid.change"), num: true, value: d.delta, cell: (/** @type {any} */ r) => change(d.delta(r), r.proposal, d.digits ?? places(d.mass?.(r))) }] : []),
      { key: "formula", head: t("flow.grid.formula"), off: !d.rows.some(formula), value: formula, cell: r => { const td = node("td"); if (formula(r)) td.append(U.chem(node("span"), formula(r), { formulas: [formula(r)] })); return td; } },
      ...(d.levels ? [{ key: "level", head: t("flow.start.level"), value: d.level, cell: (/** @type {any} */ r) => node("td", d.level(r) ?? "—") }] : []),
      { key: "rt", head: t("flow.start.retention.time"), num: true, value: r => r.rt, cell: r => number(r.rt?.toFixed(2), r.rt) },
      // each polarity against its own blanks; the signs only when two polarities stand side by side
      ...against(d, d.rows, r => r, "", side ? (side === "negative" ? " +" : " \u2212") : ""),
      ...(side ? against(d, d.rows.map(d.pair), d.pair, "other-", side === "negative" ? " \u2212" : " +") : []),
      // the highest sample says it already
      { key: "area", head: t("flow.start.area"), num: true, off: d.rows.some(r => r.sample_max != null), value: r => d.top(r)?.area, cell: r => { const top = d.top(r); return number(top ? d.area(top.area) : null, top ? top.area + ", " + top.file : ""); } },
      ...(d.trend ? [{ key: "trend", head: d.trend.head, cell: (/** @type {any} */ r) => { const td = node("td"); td.append(d.trend.draw(d.cells(r))); return td; } }] : []),
      { key: "adduct", head: t("flow.grid.ion"), off: !d.rows.some(r => r.adduct), value: r => r.adduct, cell: r => { const td = node("td"); if (r.adduct) td.append(U.chem(node("span"), r.adduct, { ions: [r.adduct] })); return td; } },
      { key: "ms2", head: "MS²", off: !d.rows.some(r => r.ms2), value: r => (r.ms2 ? 1 : 0), cell: r => node("td", r.ms2 ? t("flow.grid.yes") : "") },
      { key: "detected", head: t("flow.start.detected"), num: true, value: r => r.detected, cell: r => number(r.detected + "/" + r.files) },
    ];
  }
  /** Samples, blank and their ratio, of the row itself or of the same compound in the other polarity (`of`); nothing without a blank.
   * @param {{ area: (v: any) => string }} d @param {any[]} rows those `of` gives @param {(r: any) => any} of @param {string} prefix @param {string} sign @returns {Column[]} */
  function against(d, rows, of, prefix, sign) {
    const t = (/** @type {string} */ key) => I18N.t(key), has = (/** @type {string} */ key) => rows.some(r => r?.[key] != null);
    /** an area of the engine: the mean of the samples or of the blanks */
    const mean = (/** @type {string} */ key, /** @type {string} */ head) => (has(key) ? [{ key: prefix + key, head: t(head) + sign, num: true, off: key === "sample_mean", value: (/** @type {any} */ r) => of(r)?.[key], cell: (/** @type {any} */ r) => { const v = of(r)?.[key]; return number(v == null ? null : key === "blank_mean" && v === 0 ? "" : d.area(v), v === 0 ? null : v); } }] : []);
    /** the ratio of the engine (highest sample to blank); a row it gives no ratio is not in the blank, which is a fact, unless there is no blank at all (blank_mean null) */
    const cell = (/** @type {any} */ r) => { const x = of(r), v = x?.sample_to_blank; return v == null ? number(x?.blank_mean === 0 ? t("flow.grid.notInBlank") : null) : number((v < 100 ? Number(v).toPrecision(2) : Math.round(v)) + "\u00d7", v); };
    return [...mean("sample_max", "flow.grid.highest"), ...mean("blank_mean", "flow.grid.blankMean"),
      ...(has("blank_mean") ? [{ key: prefix + "ratio", head: t("flow.grid.ratio") + sign, tip: t("flow.grid.ratioTip"), num: true, value: (/** @type {any} */ r) => ratio(of(r)), cell }] : []), ...mean("sample_mean", "flow.grid.samples")];
  }
  /** Above the blank first: nothing in the blank is the largest ratio there is; no ratio and a blank that has the signal is no value. @param {any} r */
  const ratio = r => (r?.blank_mean === 0 ? Number.MAX_VALUE : r?.sample_to_blank);
  /** The second column stays still too: it starts where the first one ends. @param {HTMLTableElement} grid */
  function still(grid) {
    const first = grid.tHead?.rows[0]?.cells[0];
    if (first) requestAnimationFrame(() => grid.style.setProperty("--first", first.offsetWidth + "px"));
  }
  /** One row over the table: the groups of rows, then the filters and the menus. @param {HTMLElement} tabs @param {HTMLElement | undefined} bar */
  function toolbar(tabs, bar) {
    const tools = node("div");
    tools.className = "flow-tools";
    tabs.className = "flow-tabs";
    tools.append(tabs, bar || "");
    return tools;
  }
  U.grid = { order, place, popup, shown, base, toolbar };
})();
