// @ts-check
// @ts-strict
// The peptide search (`peptide-search/1`, docs/agenti/peptide-search.md) and the protein study (`protein-quant/1`, docs/agenti/proteins.md) in the worker of the engine
// (rust-worker.js, ops "lr_pepsearch*" and "lr_proteins*"), with the peptides of DIA runs (`peptide-dia/1`, docs/agenti/peptide-dia.md, ops "lr_dia*"): one at a time, each in a
// worker of its own (pepsearch-worker.js). Same bytes as the app and as `mzlab-cli search peptides`, `quant proteins` and `quant dia`.

/** @typedef {{ done: number, all: number, run?: number, runs?: number }} PepStep */
/** @typedef {{ text: string, files?: Record<string, Blob> }} PepAnswer */
/** @type {{ worker: Worker, stop: () => void } | null} */ let running = null;
/** the mzIdentML and the mzTab of the last study: the browser may keep them on the disk @type {Record<string, Blob>} */ let files = {};

/** ends the search that runs, if any: its answer is `err.load.cancelled` */
export function stopPepSearch() { running?.stop(); }

/** @param {string} name */
const missing = name => Promise.reject(JSON.stringify({ error_key: "err.engine.index", params: { name } }));

/** @param {object} job @param {(p: PepStep) => void} tell @returns {Promise<PepAnswer>} */
function start(job, tell) {
  stopPepSearch();
  return new Promise((resolve, reject) => {
    const worker = new Worker(new URL("./pepsearch-worker.js", import.meta.url), { type: "module" });
    /** @param {() => void} then */
    const end = then => { worker.terminate(); if (running && running.worker === worker) running = null; then(); };
    running = { worker, stop: () => end(() => reject('{"error_key":"err.load.cancelled","params":{}}')) };
    worker.onmessage = ev => {
      const m = ev.data;
      if (m.text !== undefined) end(() => resolve(m));
      else if (m.error) end(() => reject(m.error));
      else tell(m);
    };
    worker.onerror = () => end(() => reject('{"error_key":"error.memoryBudget","params":{}}'));
    worker.postMessage(job);
  });
}

/** the answer over the index of the file `name`; `tell` hears the spectra done @param {{ name: string, blob: File, query?: string }} asked @param {Blob | null | undefined} index
 * @param {(p: PepStep) => void} tell @returns {Promise<string>} */
export async function pepSearch({ name, blob: fasta, query = "" }, index, tell) {
  if (!index) return missing(name);
  return (await start({ index, fasta, query }, tell)).text;
}

/** @typedef {(name: string) => Promise<Blob | null | undefined>} PepIndex finds the index of a run */
/** @param {string[]} names @param {PepIndex} get */
async function indexes(names, get) {
  /** @type {{ name: string, index: Blob }[]} */ const runs = [];
  for (const name of names) {
    const index = await get(name);
    if (!index) return missing(name);
    runs.push({ name, index });
  }
  return runs;
}

/** the peptides of a library or of a FASTA file in the DIA runs `names`; `tell` hears thousandths of the work @param {{ names: string[], blob: File, query?: string }} asked @param {PepIndex} get
 * @param {(p: PepStep) => void} tell @returns {Promise<string>} */
export async function diaPeptides({ names, blob: fasta, query = "" }, get, tell) {
  return (await start({ runs: await indexes(names, get), fasta, query, dia: true }, tell)).text;
}

/** the study of the runs `names` @param {{ names: string[], blob: File, query?: string }} asked @param {PepIndex} get @param {(p: PepStep) => void} tell @returns {Promise<string>} */
export async function proteinStudy({ names, blob: fasta, query = "" }, get, tell) {
  const m = await start({ runs: await indexes(names, get), fasta, query }, tell);
  files = m.files || {};
  return m.text;
}

/** an export of the last study, `mzid` or `mztab` @param {string} format @returns {Promise<any>} */
export async function proteinFile(format) {
  if (!files[format]) throw JSON.stringify({ error_key: "err.request.badValue", params: { name: "format", value: format } });
  return files[format];
}
