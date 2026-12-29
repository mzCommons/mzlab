// @ts-check
// @ts-strict
// The peptide search (`peptide-search/1`, docs/agenti/peptide-search.md) in the worker of the engine (rust-worker.js, ops "lr_pepsearch" and "lr_pepsearch_stop"): one search at a
// time, each in a worker of its own (pepsearch-worker.js). Same bytes as the app and `mzlab-cli search peptides`.

/** @type {{ worker: Worker, stop: () => void } | null} */ let running = null;

/** ends the search that runs, if any: its answer is `err.load.cancelled` */
export function stopPepSearch() { running?.stop(); }

/** the answer over the index of the file `name`; `tell` hears the spectra done @param {{ name: string, blob: File, query?: string }} asked @param {Blob | null | undefined} index
 * @param {(p: { done: number, all: number }) => void} tell @returns {Promise<string>} */
export function pepSearch({ name, blob: fasta, query = "" }, index, tell) {
  if (!index) return Promise.reject(JSON.stringify({ error_key: "err.engine.index", params: { name } }));
  stopPepSearch();
  return new Promise((resolve, reject) => {
    const worker = new Worker(new URL("./pepsearch-worker.js", import.meta.url), { type: "module" });
    /** @param {() => void} then */
    const end = then => { worker.terminate(); if (running && running.worker === worker) running = null; then(); };
    running = { worker, stop: () => end(() => reject('{"error_key":"err.load.cancelled","params":{}}')) };
    worker.onmessage = ev => {
      const m = ev.data;
      if (m.text !== undefined) end(() => resolve(m.text));
      else if (m.error) end(() => reject(m.error));
      else tell(m);
    };
    worker.onerror = () => end(() => reject('{"error_key":"error.memoryBudget","params":{}}'));
    worker.postMessage({ index, fasta, query });
  });
}
