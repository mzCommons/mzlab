// @ts-check
// One result group at a time. The scheme CSV carries row IDs, the SVG does not.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided, { node, button } = U;

  /** Read quoted fields (including newlines), never interpret labels as markup or IDs.
   * @param {string} text @param {Map<string,any>} rows */
  function branches(text, rows) {
    const links = new Map();
    /** @type {string[]} */
    const fields = [];
    let quoted = false, field = "", header = true;
    for (let i = 0; i <= text.length; i++) {
      const c = text[i] ?? "\n";
      if (c === '"') {
        if (quoted && text[i + 1] === '"') { field += c; i++; }
        else quoted = !quoted;
      } else if (!quoted && (c === "," || c === "\n")) {
        fields.push(field.trimEnd());
        field = "";
        if (c === ",") continue;
        if (header) {
          if (fields[2] !== "from_row" || fields[3] !== "to_row" || fields[16] !== "main") return new Map();
          header = false;
        } else if (fields.length === 17 && fields[16] === "yes" && rows.has(fields[2]) && rows.has(fields[3])) {
          links.set(rows.get(fields[3]), rows.get(fields[2]));
        }
        fields.length = 0;
      } else field += c;
    }
    return quoted ? new Map() : links;
  }

  /** @param {any[]} files @param {string} samples @param {Map<any,any[]>} measures @param {string} [polarity] */
  function controls(files, samples, measures, polarity) {
    const meta = new Map((samples && JSON.parse(samples).samples || []).map((/** @type {any} */ s) => [s.file, s]));
    /** @type {number[][]} */
    const groups = [[], []];
    files.forEach((f, i) => {
      const s = meta.get(f.file);
      if (!s || (s.polarity && f.polarity && s.polarity !== f.polarity)) return;
      if (polarity && (s.polarity || f.polarity) && (s.polarity || f.polarity) !== polarity) return;
      if (/^blank/i.test(s.kind || "")) groups[1].push(i);
      else if (!/^dark/i.test(s.kind || "") && (s.time_min ?? s.time) === 0) groups[0].push(i);
    });
    const keys = ["t₀", I18N.t("flow.overview.blank")];
    const status = (/** @type {any} */ cell) => I18N.t(cell?.state === "absent" && cell.area === null ? "flow.report.emerging.not_detected" : "flow.trend.missing");
    const missing = groups.flatMap((indexes, k) => indexes.length ? [] : [keys[k] + " · " + I18N.t("flow.trend.missing")]);
    /** @param {any} r @param {HTMLDetailsElement} [detail] */
    function summaryOf(r, detail) {
      const cells = measures.get(r.id) || [], labels = [];
      for (const [k, indexes] of groups.entries()) {
        if (!indexes.length) continue;
        const values = indexes.map(i => cells[i]?.area).filter(Number.isFinite);
        if (!values.length && !detail) continue;
        const absent = indexes.every(i => cells[i]?.state === "absent" && cells[i].area === null);
        const value = values.length ? String(Number(Math.max(...values).toPrecision(4))) : status(absent ? cells[indexes[0]] : null);
        labels.push(keys[k] + (indexes.length > 1 ? " " + I18N.t("flow.overview.max") : "") + " " + value);
        if (detail) for (const i of indexes) detail.append(node("div", keys[k] + " · " + files[i].file + " · " + (cells[i]?.area ?? status(cells[i]))));
      }
      return labels.join(" · ");
    }
    /** @param {any} r */
    function detail(r) {
      const line = document.createElement("details"), label = summaryOf(r, line);
      if (!label) return null;
      line.className = "tp-controls";
      line.prepend(node("summary", label));
      return line;
    }
    return Object.assign(detail, { summaryOf, missing: missing.join(" · ") });
  }

  /** @param {any[]} products @param {any} parent @param {string} csv @param {(r:any)=>string} title */
  function overview(products, parent, csv, title) {
    const links = branches(csv || "", new Map(products.map(r => [String(r.id), r])));
    const box = node("section"), heading = node("strong", title(parent)), path = node("div"), choices = node("div");
    box.className = "tp-map";
    box.setAttribute("aria-label", I18N.t("flow.one.scheme"));
    const candidates = products.filter(r => r !== parent);
    box.append(heading, node("span", I18N.t("flow.goal.card", { n: candidates.length })), path, choices);
    if (!links.size) path.append(node("span", I18N.t("flow.overview.unavailable")));
    const buttons = new Map(), table = new Map();
    let expanded = false;
    function resize() {
      for (const [i, b] of [...buttons.values()].entries()) b.hidden = !expanded && i >= 5 && b.getAttribute("aria-pressed") !== "true";
      toggle.setAttribute("aria-expanded", String(expanded));
      toggle.textContent = expanded ? I18N.t("flow.overview.less") : I18N.t("flow.start.show.more");
    }
    const toggle = button("", () => { expanded = !expanded; resize(); });
    /** @param {any} row */
    function select(row) {
      for (const [r, b] of buttons) b.setAttribute("aria-pressed", String(r === row));
      for (const [r, b] of table) b.closest("tr").classList.toggle("tp-current", r === row);
      if (links.size) {
        const chain = [row];
        while (links.has(chain[0]) && !chain.includes(links.get(chain[0]))) chain.unshift(links.get(chain[0]));
        path.textContent = (chain.length === 1 && row !== parent ? I18N.t("flow.overview.unlinked") + " · " : "") + chain.map(title).join(" → ");
      }
      resize();
    }
    const bind = (/** @type {any} */ r, /** @type {HTMLElement} */ b) => {
      table.set(r, b);
      b.addEventListener("focus", () => select(r));
      b.addEventListener("click", () => select(r));
    };
    function refresh(/** @type {any[]} */ rows, /** @type {()=>void} */ more) {
      buttons.clear();
      choices.replaceChildren();
      for (const r of rows) if (r.tp === "tp" || r === parent) {
        const b = button(title(r), () => {
          while (!table.has(r)) { const n = table.size; more(); if (n === table.size) return; }
          const target = table.get(r);
          target.focus();
          target.scrollIntoView({ block: "nearest" });
        });
        b.setAttribute("aria-label", I18N.t("flow.overview.show") + " " + title(r));
        buttons.set(r, b);
        choices.append(b);
      }
      if (buttons.size > 5) choices.append(toggle);
      box.hidden = !buttons.size;
      if (buttons.size) select([...buttons.keys()].find(r => links.has(r)) || buttons.keys().next().value);
    }
    return { box, bind, refresh, clear: () => table.clear() };
  }
  U.overview = { overview, controls };
})();
