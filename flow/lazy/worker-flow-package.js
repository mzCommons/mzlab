// @ts-check
// One saved Flow result (`flowpkg/1`), written or read off the UI thread. The package and its rules are the `flowpkg` .wasm; the attribution table comes from `table`.
//   { op: "save", body }        the packed files of a run folder: answers { bytes }
//   { op: "import", what, polarity, body }   the packed tables of another program: `report` answers { info }, a flow-import/1; `result` answers { bytes }, the package;
//       `lipids` and `lipids.csv` answer { info }, the amounts by class (the body also holds lipids/standards.csv);
//       `study.*` answer { info }, several analyses of one study (`flow_study` of `flowtab`)
//   { op: "write", body }       the packed members of a package: answers { bytes }
//   { op: "open", body, have }  a package and the SHA-256 of the files at hand: answers { info, bytes }, the packed members
//   { op: "results", body }     the packed table and files of a run with a request.json: answers { bytes }, the table of the results as CSV or workbook, or the ids a filter keeps
//   { op: "sweep", body }       the trials of a comparison (`flow_sweep_page.rs`): answers { bytes }, the packed sweep.json, sweep.csv and compare/*.csv
//   { op: "needs" | "revise", body }  a packed run (and a new library): answers { text }, what the page must bring or `library-revision/1` (docs/agenti/flow-library-revision.md)
//   { op: "sheet" | "tables", run, samples, registry, table }  a run-report/2, its samples/1, the step/1 list and, when it searched for products, the .mzfeat with them: answers { bytes }, the workbook of its methods and results, or { text }, the same sheets as JSON
import { load } from "./worker-flow-wasm.js";

/** The products of a table (`tptab/1`), empty without a table or when it carries none: the workbook is then the methods alone, as in the CLI.
 * @param {Uint8Array | undefined} t @param {Uint8Array} samples */
async function productsOf(t, samples) {
  if (!t) return new Uint8Array();
  const mod = await load("table");
  try {
    return new TextEncoder().encode(mod.tp_table((/** @type {any} */ _, /** @type {number} */ off, /** @type {number} */ len) => t.subarray(off, off + len), t.length, new TextDecoder().decode(samples), ""));
  } catch (_) { return new Uint8Array(); }
}

self.onmessage = async ({ data }) => {
  try {
    if (data.op === "needs" || data.op === "revise") {
      const mod = await load("attributio");
      self.postMessage({ text: data.op === "needs" ? mod.flow_library_needs(data.body) : mod.flow_library_revision(data.body) });
      return;
    }
    if (data.op === "sheet" || data.op === "tables") {
      const mod = await load("flowtab"), of = [data.run, data.samples, data.registry, await productsOf(data.table, data.samples)];
      self.postMessage(data.op === "sheet" ? { bytes: mod.flow_methods_sheet(...of) } : { text: mod.flow_methods_tables(...of) });
      return;
    }
    const pack = await load("flowtab");
    if (data.op === "import" && data.what.startsWith("study.")) {
      self.postMessage({ info: new TextDecoder().decode(pack.flow_study(data.what.slice(6), data.body)) });
      return;
    }
    if (data.op === "save" || data.op === "import") {
      const from = data.op === "import" ? await load("import") : null, text = data.op === "import" && data.what !== "result";
      const body = from ? from.flow_import(text ? data.what : "folder", data.polarity, data.body) : data.body;
      if (text) { self.postMessage({ info: new TextDecoder().decode(body) }); return; }
      const table = await load("table");
      const attrib = (/** @type {Uint8Array} */ t, /** @type {string} */ samples, /** @type {string} */ request) =>
        table.table_attrib((/** @type {any} */ _, /** @type {number} */ off, /** @type {number} */ len) => t.subarray(off, off + len), t.length, samples, request);
      const bytes = pack.flow_package_save(body, attrib);
      self.postMessage({ bytes }, [bytes.buffer]);
      return;
    }
    if (["write", "results", "sweep"].includes(data.op)) {
      const bytes = pack.flow_package(data.op, "{}", data.body);
      self.postMessage({ bytes }, [bytes.buffer]);
      return;
    }
    const info = new TextDecoder().decode(pack.flow_package("info", JSON.stringify({ have: data.have }), data.body));
    const bytes = pack.flow_package("read", "{}", data.body);
    self.postMessage({ info, bytes }, [bytes.buffer]);
  } catch (e) { self.postMessage({ error: String(/** @type {any} */ (e)?.message ?? e) }); }
};
