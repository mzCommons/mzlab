// @ts-check
// Optional guided reports. Display engine evidence only. Keep the table usable during a request.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, button, save } = U;
  const t = (/** @type {string} */ key) => I18N.t(`flow.report.${key}`);
  const names = ["blank", "quality", "occurrence", "paired", "coverage", "emerging", "mixtures", "fingerprint", "campaigns", "follow_up", "libraries", "agreement"];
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
    if (data) actions(area, selected, data);
  };

  /** A local supplement cannot replace the table or the run record. @param {HTMLElement} area */
  function supplement(area) {
    const label = node("label", t("supply")), file = document.createElement("input");
    file.type = "file";
    file.accept = ".json";
    label.append(file);
    area.append(label);
    return file;
  }

  /** @param {HTMLElement} area @param {Set<string>} selected @param {any} data */
  function actions(area, selected, data) {
    const status = node("p"), output = node("div"), run = button(t("run"), start);
    const cancel = button(I18N.t("flow.start.cancel"), () => { abort(t("cancelled")); run.focus(); });
    const record = data.group?.record, provenance = record?.run_report || record?.prov;
    const file = supplement(area);
    let worker = /** @type {Worker | null} */ (null);
    let idle = 0;
    status.setAttribute("role", "status");
    area.append(run, cancel, status, output);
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
      run.disabled = false;
      cancel.hidden = true;
      status.textContent = message;
    }
    function start() {
      if (!selected.size) { abort(t("pick")); return; }
      if (!provenance || !data.samples) { abort(t("noManifest")); return; }
      const reports = Object.fromEntries([...selected].map(id => [id, {}]));
      status.textContent = t("loading");
      run.disabled = true;
      cancel.hidden = false;
      try {
        clearTimeout(idle);
        const w = worker ?? new Worker(new URL("mzfinder/lazy/worker-flow-reports.js", G.QTOOLS.ctx.base), { type: "module" });
        worker = w;
        w.onerror = () => { if (worker === w) abort(t("failed")); };
        w.onmessage = e => {
          if (worker !== w) return;
          const result = e.data.result;
          if (!result?.nodes || !result.inputs) { abort(t("failed")); return; }
          const hadFocus = document.activeElement === cancel;
          finish(t("complete"));
          show(output, result, provenance, file);
          if (hadFocus) run.focus();
        };
        w.postMessage({ reports, provenance, samples: data.samples, attrib: data.doc, supplement: file.files?.[0] });
      } catch (_) { abort(t("failed")); }
    }
    if (selected.size) start();
  }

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
        } else more.before(node("div", name + " · " + (v ?? "—")));
      }
      offset += 25;
      more.hidden = offset >= keys.length;
    }
    append();
  }

  /** @param {HTMLElement} out @param {any} result @param {any} provenance @param {HTMLInputElement} file */
  function show(out, result, provenance, file) {
    out.replaceChildren(button(t("json"), () => save("flow-reports.json", JSON.stringify(result))),
      button(t("manifest"), () => save("run.json", typeof provenance === "string" ? provenance : JSON.stringify(provenance))));
    for (const report of result.nodes) {
      const block = node("section");
      const summary = report.summary, level = summary?.evidence;
      const known = ["complete", "partial", "missing"].includes(level);
      block.append(node("h4", t(report.id) + " · " + t(known ? "evidence." + level : report.status)));
      if (known && Array.isArray(summary.guidance)) {
        for (const note of summary.guidance) {
          if (!note || typeof note.action !== "string") continue;
          const { action, ...context } = note;
          const details = node("details"), body = node("div");
          details.append(node("summary", action), body);
          details.ontoggle = () => { if (details.open && !body.childNodes.length) fields(body, context); };
          block.append(details);
        }
      }
      for (const need of report.missing || []) {
        const help = node("details");
        help.append(node("summary", t("missing") + need), node("p", t("supply." + need)), button(t("supply"), () => file.click()));
        block.append(help);
      }
      if (report.no_measurements) block.append(node("p", t("empty")));
      if (report.reason) block.append(node("p", report.reason));
      const payload = report.result ?? report.payload ?? report.data;
      if (payload != null) {
        const evidence = node("details"), text = node("div");
        evidence.append(node("summary", t("method")), text);
        evidence.ontoggle = () => { if (evidence.open && !text.childNodes.length) fields(text, payload); };
        block.append(evidence);
      }
      out.append(block);
    }
    rows(out, result);
  }

  /** @param {HTMLElement} out @param {any} result */
  function rows(out, result) {
    const search = document.createElement("input"), list = node("div"), count = node("p");
    const back = button(t("previous"), () => { offset -= size; draw(); });
    const next = button(t("next"), () => { offset += size; draw(); });
    const sort = button(t("order"), () => { reversed = !reversed; sort.setAttribute("aria-pressed", String(reversed)); draw(); });
    const size = 25, all = result.inputs.rows;
    let offset = 0, reversed = false, selected = "", shown = all;
    search.type = "search";
    search.setAttribute("aria-label", t("filter"));
    search.placeholder = t("filter");
    count.setAttribute("role", "status");
    search.oninput = () => {
      const q = search.value.toLowerCase().trim();
      shown = all.filter((/** @type {any} */ r) => [r.name, r.row_uid].some(v => String(v ?? "").toLowerCase().includes(q)));
      offset = 0;
      draw();
    };
    const exportRows = button(t("export"), () => save("flow-evidence.json", JSON.stringify({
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
        const pick = button([r.name, r.row_uid].filter(Boolean).join(" · "), () => {
          selected = selected === r.row_uid ? "" : r.row_uid;
          draw();
          list.querySelectorAll("button[data-row]")[i - offset].focus();
        });
        pick.dataset.row = r.row_uid;
        pick.setAttribute("aria-expanded", String(selected === r.row_uid));
        list.append(pick, detail);
        if (selected === r.row_uid) injections(detail, r, result.inputs.files);
      }
    }
    draw();
  }

  /** @param {HTMLElement} host @param {any} row @param {any[]} files */
  function injections(host, row, files) {
    const grid = document.createElement("table"), head = grid.createTHead().insertRow();
    const index = new Map(files.map(f => [f.file_uid, f]));
    grid.createCaption().textContent = row.row_uid;
    for (const key of ["file", "methodName", "signal", "area", "excluded"]) {
      const th = node("th", t(key));
      th.scope = "col";
      head.append(th);
    }
    const body = grid.createTBody();
    for (const cell of row.cells) {
      const f = index.get(cell.file_uid);
      if (!f) continue;
      const tr = body.insertRow(), label = tr.insertCell();
      const matches = () => G.E.files.filter((/** @type {any} */ a) => !a.gone && a.file === f.file);
      if (matches().length === 1 && G.goToFileTab) label.append(button(f.file, () => {
        const live = matches();
        if (live.length !== 1) return;
        setView("data");
        G.goToFileTab(live[0]);
      }));
      else label.textContent = f.file;
      for (const v of [f.method, cell.signal, cell.area, [f.sample_exclusion, cell.detection_exclusion].filter(Boolean).join(", ")])
        tr.insertCell().textContent = v === 0 ? "0" : v || "—";
    }
    host.append(grid);
  }
})();
