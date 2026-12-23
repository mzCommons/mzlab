// @ts-check
// Flow (administrator mode): the Import data card. Files and folders are added through the loaders of the Data tab (hidden inputs #pick and #pickdir), and the metadata of the files
// (role, time, series, replicate) are generated from the files open in Data, uploaded from a CSV/TSV table or edited by hand in the table of flow-samples.js. Used by flow-inspect.js.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);
  /** the Import card's own block: the files in Data, the buttons that add files and folders, and the metadata with its table @param {any} S */
  const importBox = S => {
    const { el } = F, box = el("div", { class: "flx-imp" }), say = el("p", { class: "fl-note", role: "status" }), table = el("div");
    const input = (S.plan.inputs || []).find((/** @type {any} */ i) => i.type === "samples") || (S.metaInput = S.metaInput || { name: "metadata", sha256: "", type: "samples" });
    const drawTable = () => table.replaceChildren(F.samplesEditor ? F.samplesEditor(S, input) : "");
    const upload = el("input", { type: "file", accept: ".csv,.tsv,.txt,.xlsx,text/csv,text/tab-separated-values,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", hidden: true, "aria-label": "Metadata table (CSV, TSV or XLSX)", onchange: async (/** @type {any} */ e) => {
      const f = e.target.files && e.target.files[0]; e.target.value = ""; if (!f) return;
      let text = "";
      const readTbl = async (/** @type {File} */ x) => { const b = new Uint8Array(await x.arrayBuffer()); return b[0] === 0xFF && b[1] === 0xFE ? new TextDecoder("utf-16le", { fatal: true }).decode(b) : b[0] === 0xFE && b[1] === 0xFF ? new TextDecoder("utf-16be", { fatal: true }).decode(b) : new TextDecoder("utf-8").decode(b); };
      try { text = /\.xlsx$/i.test(f.name) ? await F.xlsxToText(await f.arrayBuffer()) : await readTbl(f); } catch (err) { say.textContent = `${f.name}: ${(/** @type {any} */ (err)).message || err}`; return; }
      try {
        const r = await F.metaImport(S, input, text);
        say.textContent = `${r.count} rows read from ${f.name}.` + (r.absent ? ` ${r.absent} not in Data.` : "");
      } catch (err) { say.textContent = `${f.name}: ${(/** @type {any} */ (err)).message || err}`; return; }
      drawTable();
    } });
    box.append(
      F.addFilesBox(S),
      el("h4", { text: "Metadata" }),
      el("p", { class: "fl-note", text: "Generate them from the files in Data, upload a CSV, TSV or XLSX table (first sheet; columns File, Role, Time, Series, Replicate), then fix what is missing in the table." }),
      el("div", { class: "fl-meta" }, F.btn("import", "Upload CSV, TSV or XLSX metadata table", () => upload.click(), "Upload table"), upload), say, table);
    drawTable();
    return box;
  };
  F.importBox = importBox;
  /** the buttons that add files and folders through the loaders of the Data tab; the plan redraws when the files in Data change @param {any} S */
  const addFilesBox = S => {
    const box = F.el("div", { class: "fl-meta" }), say = F.el("span", { class: "fl-note", role: "status" });
    // data-flow-open: the loaders of the Data tab open what they read (otherwise the files wait, unopened, in the loading table of Data and Flow sees none)
    const click = (/** @type {string} */ id) => { const n = document.getElementById(id); if (n) { n.dataset.flowOpen = "1"; n.click(); } else say.textContent = "The Data tab has no loader here."; };
    box.append(F.btn("plus", "Add data files from computer", () => click("pick"), "Add files"), F.btn("file", "Add whole folder of data files", () => click("pickdir"), "Add folder"), say);
    let seen = F.dataFiles().join("\n");   // the Data loaders tell nobody: look for a change while the box is on the page
    const timer = setInterval(() => {
      if (!box.isConnected) { clearInterval(timer); return; }
      const now = F.dataFiles().join("\n");
      if (now !== seen) { seen = now; clearInterval(timer); if (S.refresh) S.refresh(null); }
    }, 1000);
    return box;
  };
  F.addFilesBox = addFilesBox;
})();
