// @ts-check
// Optional guided reports. Display engine evidence only. Keep the table usable during a request.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, button, save } = U;
  const t = (/** @type {string} */ key) => I18N.t(`flow.report.${key}`);
  const names = ["blank", "quality", "occurrence", "paired", "coverage", "emerging", "mixtures", "fingerprint", "campaigns", "follow_up", "libraries", "agreement"];
  // the reports with a view of their own, by the file that adds it to U.reportViews; the others show the fields of the engine
  const TABLES = "flow-report-tables.js", STUDIES = "flow-report-studies.js", EMERGING = "flow-report-emerging.js", COUNTS = "flow-report-counts.js";
  const VIEWS = /** @type {Record<string, string>} */ ({ blank: TABLES, quality: TABLES, coverage: STUDIES, paired: STUDIES, fingerprint: STUDIES, campaigns: STUDIES, agreement: STUDIES, occurrence: COUNTS, mixtures: COUNTS, follow_up: "flow-report-follow.js", emerging: EMERGING });
  /** @param {HTMLElement} area @param {Set<string>} selected @param {any} data */
  U.mountReports = (area, selected, data) => {
    area.replaceChildren(node("p", t("optional")));
    for (const id of names) {
      const label = node("label"), box = document.createElement("input");
      label.className = "flow-check";
      box.type = "checkbox";
      box.checked = selected.has(id);
      box.onchange = () => { if (box.checked) selected.add(id); else selected.delete(id); };
      label.append(box, node("span", t(id)));
      area.append(label);
    }
    const output = node("div"), reopen = saved(output);
    if (data) actions(area, selected, data, output, reopen);
    else area.append(reopen.label, reopen.status, output);
  };

  /** A report saved with "Full report JSON" shows again as it was, without the run: nothing is computed. @param {HTMLElement} output */
  function saved(output) {
    const label = node("label", t("reopen")), pick = document.createElement("input"), status = node("p");
    pick.type = "file";
    pick.accept = ".json";
    label.append(pick);
    status.setAttribute("role", "status");
    pick.onchange = async () => {
      const file = pick.files?.[0];
      pick.value = "";      // the same file can be chosen again
      if (!file) return;
      const doc = await file.text().then(JSON.parse).catch(() => null);
      if (!savedReport(doc)) { status.textContent = t("notReport"); return; }
      const { places, ...result } = doc;
      show(output, result, null, null, { doc: { rows: Array.isArray(places) ? places : [] } });
      status.textContent = t("reopened") + file.name;
    };
    return { label, pick, status };
  }
  /** @param {any} doc */
  const savedReport = doc => doc?.schema === "flow-reports/1" && Array.isArray(doc.nodes) && doc.nodes.every((/** @type {any} */ n) => n && names.includes(n.id))
    && [doc.inputs?.rows, doc.inputs?.files].every(Array.isArray) && doc.inputs.rows.every((/** @type {any} */ r) => Array.isArray(r?.cells));

  /** A local supplement cannot replace the table or the run record. @param {HTMLElement} area */
  function supplement(area) {
    const label = node("label", t("supply")), file = document.createElement("input");
    file.type = "file";
    file.accept = ".json";
    label.append(file);
    area.append(label);
    return file;
  }

  /** @param {HTMLElement} area @param {Set<string>} selected @param {any} data @param {HTMLElement} output @param {ReturnType<typeof saved>} reopen */
  function actions(area, selected, data, output, reopen) {
    const status = reopen.status, run = button(t("run"), start);
    const cancel = button(I18N.t("flow.start.cancel"), () => { abort(t("cancelled")); run.focus(); });
    const record = data.group?.record, provenance = record?.run_report || record?.prov;
    const file = supplement(area);
    let worker = /** @type {Worker | null} */ (null);
    let idle = 0;
    area.append(reopen.label, run, cancel, status, output);
    cancel.hidden = true;
    area.closest("dialog")?.addEventListener("close", stop, { once: true });
    function stop() {
      clearTimeout(idle);
      worker?.terminate();
      worker = null;
    }
    function abort(/** @type {string} */ message) {
      stop();
      finish(message);
    }
    function finish(/** @type {string} */ message) {
      if (worker) idle = window.setTimeout(stop, 60000);
      run.disabled = reopen.pick.disabled = false;
      if (document.activeElement === cancel) run.focus();
      cancel.hidden = true;
      status.textContent = message;
    }
    async function start() {
      if (!selected.size) { abort(t("pick")); return; }
      if (!provenance || !data.samples) { abort(t("noManifest")); return; }
      const reports = Object.fromEntries([...selected].map(id => [id, {}]));
      status.textContent = t("loading");
      cancel.hidden = false;
      // A report may start automatically while the user is reading another part of the dialog.
      if (document.activeElement === run) cancel.focus();
      run.disabled = reopen.pick.disabled = true;
      try {
        clearTimeout(idle);
        // in the app the native engine answers over `flow/reports`, with the same message in and out, so the package carries no report module (#7518)
        const w = worker ?? (G.MZLAB_DESKTOP
          ? (await import(/* webpackIgnore: true */ new URL("mzfinder/lazy/flow-reports-desktop.js", G.QTOOLS.ctx.base).href)).createReportWorker()
          : new Worker(new URL("mzfinder/lazy/worker-flow-reports.js", G.QTOOLS.ctx.base), { type: "module" }));
        worker = w;
        w.onerror = () => { if (worker === w) abort(t("failed")); };
        w.onmessage = e => {
          if (worker !== w) return;
          const result = e.data.result;
          // the tracks the worker proposed travel with the payload: they are saved with the report and shown beside it
          const emerging = result?.nodes?.find((/** @type {any} */ n) => n.id === "emerging");
          const kept = emerging && (emerging.result ?? emerging.payload ?? emerging.data);
          if (e.data.map && kept) kept.proposal = e.data.map;
          if (!result?.nodes || !result.inputs) { abort(because(e.data.failed)); return; }
          finish(t("complete"));
          show(output, result, provenance, file, { ...data, doc: { ...data.doc, rows: [...(e.data.places || []), ...(data.doc?.rows || [])] } });
        };
        w.postMessage({ reports, provenance, samples: data.samples, attrib: data.doc, supplement: file.files?.[0] });
      } catch (_) { abort(t("failed")); }
    }
    if (selected.size) start();
  }

  /** why a run gave no report: the words of the engine's error when there is one @param {string} [error] */
  function because(error) {
    let e = null;
    try { e = JSON.parse(error || ""); } catch (_) { /* not an error of the engine */ }
    // the browser stops a request or an engine that does not fit in its memory with an error of its own
    if (!e && /RangeError|unreachable|memory/i.test(error || "")) e = { error_key: "error.memoryBudget" };
    return e?.error_key ? t("failed") + ": " + U.reason({ key: e.error_key, params: e.params, message: "" }) : t("failed");
  }

  /** the words of the reason of a report that did not run @param {string} code */
  const stopped = code => ["engine_error", "invalid_settings"].includes(code) ? t(code) : /^err/.test(code) ? U.reason({ key: code, message: code }) : code;

  // Report payloads vary by method. Preserve the engine's labels, units and denominators.
  /** @param {HTMLElement} host @param {any} value */
  function fields(host, value) {
    if (!value || typeof value !== "object") { host.textContent = String(value ?? "—"); return; }
    const keys = Object.keys(value);
    const more = button(I18N.t("flow.start.show.more"), append);
    host.append(more);
    let offset = 0;
    function append() {
      for (const key of keys.slice(offset, offset + 25)) {
        const v = value[key], name = key.replaceAll("_", " ");
        if (v !== null && typeof v === "object") {
          const group = node("details"), body = node("div");
          group.append(node("summary", name), body);
          group.ontoggle = () => { if (group.open && !body.childNodes.length) fields(body, v); };
          more.before(group);
        } else more.before(node("div", name + ": " + (v ?? "—")));
      }
      offset += 25;
      more.hidden = offset >= keys.length;
    }
    append();
  }

  /** @param {HTMLElement} out @param {any} result @param {any} provenance @param {HTMLInputElement | null} file the input of a supplement, none for a saved report @param {any} data `doc`: the rows of the tables, m/z and RT of each; `saved` gives its package */
  function show(out, result, provenance, file, data) {
    const { prefix = "", doc = null } = data;
    // the engine's result with the m/z and the RT of its rows, so that the evidence opens also from the saved file
    const places = (doc?.rows || []).map((/** @type {any} */ { row_uid, mz, q3, rt, adduct }) => ({ row_uid, mz, q3, rt, adduct }));
    out.replaceChildren(button(t("json"), () => save(prefix + "flow-reports.json", JSON.stringify({ ...result, places }))));
    if (provenance) out.append(button(t("manifest"), () => save(prefix + "run.json", typeof provenance === "string" ? provenance : JSON.stringify(provenance))));
    for (const report of result.nodes) {
      const block = node("section");
      const summary = report.summary, level = summary?.evidence;
      const known = ["complete", "partial", "missing"].includes(level);
      // a new library is a file of the user, not a report input
      const revision = report.id === "libraries" && data.saved;
      block.append(node("h4", revision ? t(report.id) : t(report.id) + ": " + t(known ? "evidence." + level : report.status)));
      if (known && !revision && Array.isArray(summary.guidance)) {
        for (const note of summary.guidance) {
          if (!note || typeof note.action !== "string") continue;
          const { action, ...context } = note;
          const details = node("details"), body = node("div");
          details.append(node("summary", action), body);
          details.ontoggle = () => { if (details.open && !body.childNodes.length) fields(body, context); };
          block.append(details);
        }
      }
      if (revision) {
        const place = node("div");
        block.append(place);
        G.TPLAZY.load("flow-evidence.js", TABLES, "flow-button-library.js").then(() => U.library(place, result.inputs, data)).catch(() => { place.textContent = t("failed"); });
      }
      for (const need of revision ? [] : report.missing || []) {
        const help = node("details");
        help.append(node("summary", t("missing") + need), node("p", t("supply." + need)));
        if (file) help.append(button(t("supply"), () => file.click()));
        block.append(help);
      }
      if (report.no_measurements) block.append(node("p", t("empty")));
      if (report.reason) block.append(node("p", stopped(report.reason)));
      const payload = report.result ?? report.payload ?? report.data;
      if (payload != null && VIEWS[report.id]) {
        const place = node("div");
        block.append(place);
        part(place, [...new Set(["flow-evidence.js", TABLES, VIEWS[report.id]])], () => U.reportTables(place, report.id, payload, result.inputs, doc));
      }
      // without its analytes the engine has nothing to compare and gives no payload
      if (payload == null && ["campaigns", "agreement", "occurrence", "mixtures"].includes(report.id) && ["ready", "partial"].includes(report.status)) block.append(node("p", t("chooseTargets")));
      if (payload != null && !revision) {
        const evidence = node("details"), text = node("div");
        evidence.append(node("summary", t("method")), text);
        evidence.ontoggle = () => { if (evidence.open && !text.childNodes.length) fields(text, payload); };
        block.append(evidence);
      }
      out.append(block);
    }
    rows(out, result, prefix, new Map((doc?.rows || []).map((/** @type {any} */ r) => [r.row_uid, r])));
  }

  /** A part of the page that needs scripts not loaded yet: it says so while they come, and offers another try when the network fails.
   * @param {HTMLElement} host @param {string[]} files @param {() => void} fill */
  async function part(host, files, fill) {
    host.replaceChildren(node("p", t("loading")));
    try { await G.TPLAZY.load(...files); } catch (_) {
      const said = node("p", t("noNetwork"));
      said.setAttribute("role", "alert");
      host.replaceChildren(said, button(t("retry"), () => part(host, files, fill)));
      return;
    }
    host.replaceChildren();
    try { fill(); } catch (e) { console.error(e); host.textContent = t("failed"); }
  }

  /** @param {HTMLElement} out @param {any} result @param {string} prefix @param {Map<string, any>} at the attrib row of each row key */
  function rows(out, result, prefix, at) {
    const search = document.createElement("input"), list = node("div"), count = node("p");
    const back = button(t("previous"), () => turn(-size));
    const next = button(t("next"), () => turn(size));
    const sort = button(t("order"), () => { reversed = !reversed; toSelected(); draw(); });
    const size = 25, all = result.inputs.rows;
    let offset = 0, reversed = false, selected = "", shown = all;
    function turn(/** @type {number} */ step) {
      // The new rows precede the pager, and a page change can disable the focused button.
      const keyboard = (step < 0 ? back : next).matches(":focus-visible");
      offset += step;
      draw();
      if (keyboard) list.querySelector("button")?.focus();
    }
    search.type = "search";
    search.setAttribute("aria-label", t("filter"));
    search.placeholder = t("filter");
    count.setAttribute("role", "status");
    search.oninput = () => {
      const q = search.value.toLowerCase().trim();
      shown = all.filter((/** @type {any} */ r) => [r.name, r.row_uid].some(v => String(v ?? "").toLowerCase().includes(q)));
      toSelected();
      draw();
    };
    /** the page of the selected row, or the first one: a new order or filter does not lose the open row */
    function toSelected() {
      const i = selected ? shown.findIndex((/** @type {any} */ r) => r.row_uid === selected) : -1;
      offset = i < 0 ? 0 : Math.floor((reversed ? shown.length - 1 - i : i) / size) * size;
    }
    const exportRows = button(t("export"), () => save(prefix + "flow-evidence.json", JSON.stringify({
      schema: result.schema, scope: { filter: search.value, total: all.length, included: shown.length, reversed },
      provenance: result.inputs.provenance, files: result.inputs.files, rows: reversed ? shown.slice().reverse() : shown
    })));
    out.append(node("h4", t("evidence")), search, sort, exportRows, count, list, back, next);
    function draw() {
      list.replaceChildren();
      sort.setAttribute("aria-pressed", String(reversed));
      count.textContent = shown.length + " / " + all.length;
      back.disabled = offset === 0;
      next.disabled = offset + size >= shown.length;
      for (let i = offset; i < Math.min(offset + size, shown.length); i++) {
        const r = shown[reversed ? shown.length - 1 - i : i], detail = node("div");
        const pick = button([r.name, r.row_uid].filter(Boolean).join(", "), () => {
          selected = selected === r.row_uid ? "" : r.row_uid;
          draw();
          list.querySelectorAll("button[data-row]")[i - offset].focus();
        });
        pick.dataset.row = r.row_uid;
        pick.setAttribute("aria-expanded", String(selected === r.row_uid));
        list.append(pick, detail);
        if (selected === r.row_uid) part(detail, ["flow-evidence.js"], () => injections(detail, r, result.inputs.files, at.get(r.row_uid)));
      }
    }
    draw();
  }

  /** @param {HTMLElement} host @param {any} row @param {any[]} files @param {any} [place] the attrib row: m/z and RT */
  function injections(host, row, files, place) {
    const grid = document.createElement("table"), head = grid.createTHead().insertRow();
    const index = new Map(files.map(f => [f.file_uid, f]));
    grid.createCaption().textContent = row.row_uid;
    for (const key of ["file", "methodName", "signal", "area", "excluded", "open"]) {
      const th = node("th", t(key));
      th.scope = "col";
      head.append(th);
    }
    const body = grid.createTBody();
    for (const cell of row.cells) {
      const f = index.get(cell.file_uid);
      if (!f) continue;
      const tr = body.insertRow(), label = tr.insertCell(), live = () => U.evidence.find(f.file, place?.adduct).file;
      if (live() && G.goToFileTab) label.append(button(f.file, () => {
        const file = live();
        if (!file) return;
        setView("data");
        G.goToFileTab(file);
      }));
      else label.textContent = f.file;
      for (const v of [f.method, cell.signal, cell.area, [f.sample_exclusion, cell.detection_exclusion].filter(Boolean).join(", ")])
        tr.insertCell().textContent = v === 0 ? "0" : v || "—";
      evidence(tr.insertCell(), f.file, place);
    }
    host.append(grid);
  }

  /** The buttons that open the evidence of one injection of this row; the shared opener lives in flow-evidence.js. @param {HTMLElement} cell @param {string} name @param {any} [place] */
  const LABEL = /** @type {Record<string, string>} */ ({ xic: "openXic", spectrum: "openSpectrum", qc: "openQc" });
  function evidence(cell, name, place) {
    const status = node("span");
    status.setAttribute("role", "status");
    const at = U.evidence.at(name, place), can = U.evidence.kinds(at);
    if (!can.length) { cell.textContent = "—"; return; }
    for (const kind of can) cell.append(button(t(LABEL[kind]), async () => {
      status.textContent = (await U.evidence.open({ kind, ...at })) ? "" : t("openFailed");
    }));
    cell.append(status);
  }
})();
