// @ts-strict
// Page side of the files of a maker read as they are (rust-nativo.js is the worker side): the samples of a dataset, which files of the session are samples of a maker's file,
// and «Download .mzML» (the mzML of one sample written on request to a file of OPFS). `h` = { rpc, base, current, abort } of the bridge (rust-bridge.js).
import { ensureRoom, removeHeld } from "./archivio.js";

/** the calls of the sample chooser that copy ahead (rust-prefetch.js in the worker) */
function prefetchApi(/** @type {any} */ h) {
  return {
    /** copies the byte ranges of sample `sid` of a dataset (`key`: NATIVO.key of its stem) to the browser storage ahead of its opening (rust-prefetch.js); `ranges`/`tag` are the engine's plan of that one sample (`nativePlan`);
     *  `onProgress(frac)`; `c`: the position of the sample in the dataset, given it the index is built right after the copy (rust-index-ahead.js); resolves true when the copy (and index) is in place, false when it was stopped, refused or the engine stopped: the opening then copies as it always did */
    async nativePrefetch(/** @type {{ name: string, blob: Blob }[]} */ members, /** @type {string} */ key, /** @type {number} */ sid, /** @type {Record<string, number[][]>} */ ranges, /** @type {string} */ tag, /** @type {((f: number) => void) | undefined} */ onProgress, /** @type {number | undefined} */ c) {
      const r = await h.rpc({ op: "natprefetch", key, sid, c, members, ranges, tag }, onProgress ? (/** @type {any} */ p) => { if (p && p.wait) onProgress(-1); else if (p && typeof p.frac === "number") onProgress(p.frac); } : undefined);
      return !(r.dead || r.error);
    },
    /** stops and discards the prefetch of samples `sids` of dataset `key` (all of them when null); `end`: nothing more of this dataset is to be opened */
    async nativeUnprefetch(/** @type {string} */ key, /** @type {number[] | null} */ sids, /** @type {boolean | undefined} */ end) { await h.rpc({ op: "natunprefetch", key, sids, end: !!end }); },
  };
}

/** the mzPeak, MGF and mzML writers of the desktop app */
function mzpeakApi(/** @type {any} */ h, /** @type {(r: any, key: string, name: string) => Error} */ fail) {
  return {
    /** desktop app: the mzPeak archive (or with `fmt` "mgf" the MGF, with "mzml" the mzML written again) of the mzML number `mzml` (`mzlabId` of `nativeToMzml`), or of the opened mzML `name`; an empty Blob that carries `mzlabId`, as above. `onProgress({pc})` (the site: `LETTORI_MOD.toMzpeak`) */
    async nativeToMzpeak(/** @type {string} */ name, /** @type {string} */ title, /** @type {number | undefined} */ mzml, /** @type {((p: any) => void) | undefined} */ onProgress, /** @type {AbortSignal | undefined} */ signal, fmt = "mzpeak") {
      const w = h.current(), dest = `${title}.${fmt}`, onAbort = () => { if (w && w === h.current()) h.abort(w, dest); };
      if (signal) signal.addEventListener("abort", onAbort, { once: true });
      const r = await h.rpc({ op: "mzpeak", name: h.base(name), title, mzml, dest, fmt }, onProgress);
      if (signal) signal.removeEventListener("abort", onAbort);
      if (r.cancelled || signal && signal.aborted) throw Object.assign(new Error("cancelled"), { cancelled: true });
      if (r.dead || r.error) throw fail(r, `err.file.${fmt}Write`, h.base(name));
      return Object.assign(new Blob([]), { mzlabId: r.tid, mzlabSize: r.size, mzlabLost: r.lost || 0 });
    },
  };
}

/** the XIC of a sample that is still being indexed, read from its scans (docs/agenti/xic-before-index.md) */
function xicApi(/** @type {any} */ h, /** @type {(r: any, key: string, name: string) => Error} */ fail) {
  return {
    /** the XICs of `name`, a sample of a maker's file that is still being indexed, read from its scans as far as they have been read, every window `[mz, tol]` of
     *  `windows` in one pass (docs/agenti/xic-before-index.md): { done, read, total, traces: [{ rt, y }] }, prefixes of the whole traces with the numbers of `api/xicbin`;
     *  null when the file is not such a sample or its index is ready */
    async nativeXic(/** @type {string} */ name, /** @type {number[][]} */ windows, /** @type {number} */ level, /** @type {number} */ pol) {
      const r = await h.rpc({ op: "natxic", name: h.base(name), windows, level, pol });
      if (r.error && !r.dead) throw fail(r, "err.engine.indexWhy", name);
      if (r.dead || !r.buf || !r.len) return null;
      const v = new Float64Array(r.buf, 0, r.len), traces = [];
      for (let i = 3; i < v.length && traces.length < windows.length;) { const n = v[i]; traces.push({ rt: v.slice(i + 1, i + 1 + n), y: v.slice(i + 1 + n, i + 1 + 2 * n) }); i += 1 + 2 * n; }
      return { done: v[0] === 1, read: v[1], total: v[2], traces };
    },
  };
}

/** The listing of a format that always holds one sample (mzXML, mzData), from the first bytes alone: the engine finds every scan before it lists, which is the whole of a big file read with nothing
 *  on the page yet. null: another format, or bytes that do not say it (the engine lists it, or tells why it cannot) @param {{ name: string, blob: Blob }[]} members */
async function oneSample(members) {
  const [, stem = "", root = ""] = members.length === 1 && /([^/\\]*)\.(mzxml|mzdata)(?:\.xml)?$/i.exec(members[0].name) || [];
  return root && (await members[0].blob.slice(0, 4096).text()).toLowerCase().includes("<" + root.toLowerCase()) ? { samples: [{ id: 1, name: stem }] } : null;
}

/** @param {{ rpc: (m: any, onp?: (p: any) => void) => Promise<any>, base: (n: string) => string, current: () => any, abort: (w: any, dest?: string) => void }} h */
export function makeNativo(h) {
  // the files of the session that are samples of a maker's file
  const names = new Set();
  // the engine's worded refusal when it gave one; else (the worker was lost, a bare error text) `key` names the file and carries the text as `detail`
  const fail = (/** @type {any} */ r, /** @type {string} */ key, /** @type {string} */ name) => {
    let e = { error_key: key, params: { name, detail: String(r.error || "–").slice(0, 300) } };
    try { const j = JSON.parse(r.error); if (j.error_key) e = j; } catch (_) { /* not a refusal of the engine */ }
    return Object.assign(new Error(e.error_key), { json: { error: e.error_key, ...e } });
  };
  // a dataset is named by its first member: the .wiff of a pair, the folder of a .D
  const dataset = (/** @type {{ name: string }[]} */ m) => (m[0] ? m[0].name.split("/")[0] : "");
  return {
    nativo: true, ...xicApi(h, fail), ...mzpeakApi(h, fail),
    markNative: (/** @type {string} */ n) => { names.add(h.base(n)); },
    unmarkNative: (/** @type {string} */ n) => { names.delete(h.base(n)); },
    clearNative: () => { names.clear(); },
    isNative: (/** @type {string} */ n) => names.has(h.base(n)),
    nativeNames: () => [...names],
    /** the samples of a dataset (`members`: [{ name, blob }], names relative to the dataset): { format, samples: [{ id, name, scans }] }, or the one of `oneSample` */
    async nativeSamples(/** @type {{ name: string, blob: Blob }[]} */ members, /** @type {boolean | undefined} */ listing) {
      const one = await oneSample(members); if (one) return one;
      const r = await h.rpc({ op: "natsamples", members, listing: !!listing });
      if (r.dead || r.error) throw fail(r, "err.file.nativeStopped", dataset(members));
      return JSON.parse(r.info);
    },
    /** the byte ranges of `members` that the samples `text` (`1,3,5`) need, `sample-select/1` plan of the engine (the same plan as `mzlab-cli sample select --ranges`): { members: [{ name, size, ranges: [[start, end], ..] }], .. } */
    async nativePlan(/** @type {{ name: string, blob: Blob }[]} */ members, /** @type {string} */ text) {
      const r = await h.rpc({ op: "natplan", members, text });
      if (r.dead || r.error) throw fail(r, "err.file.nativeStopped", dataset(members));
      return JSON.parse(r.info);
    },
    /** the engine's answer for the sample chooser: `{ op: "natdefault", ids, sizes, empty }` (the ids ticked first: all but the `empty` ones) or `{ op: "natlabels", members: [{ file, id, sample }] }` (the column labels of the samples, `sample-labels/1`); its refusal is thrown */
    async nativeAsk(/** @type {any} */ m) { const r = await h.rpc(m); if (r.dead || r.error) throw fail(r, "err.file.nativeStopped", ""); return JSON.parse(r.info); },
    ...prefetchApi(h),      // nativePrefetch / nativeUnprefetch
    /** which of `names` (files of the session) are samples of these very files (`members`: [{ name, blob }]: same names, sizes and lastModified) with their index kept: the same dataset given again (the blob: the desktop app knows a file by its number) */
    async nativeSame(/** @type {{ name: string, blob: Blob }[]} */ members, /** @type {string[]} */ names) {
      const r = await h.rpc({ op: "natsame", members: members.map(m => ({ name: m.name, size: m.blob.size, mtime: /** @type {any} */ (m.blob).lastModified || 0, blob: m.blob })), names: names.map(h.base) });
      if (r.dead || r.error) return [];
      return JSON.parse(r.info).names;
    },
    /** the SRM traces of the sample `name` as `srm::impacchetta` writes them (a Uint8Array): mzFinder integrates an MRM file from them without an mzML */
    async nativeSrm(/** @type {string} */ name) {
      const r = await h.rpc({ op: "natsrm", name: h.base(name) });
      if (r.dead || r.error) throw fail(r, "err.file.nativeStopped", h.base(name));
      return r.srm;
    },
    /** the index of the sample `name` with its scans as centroids (`<name>.cen.mzidx` of OPFS idx/, apart from the one of the Data tab), for mzFinder */
    async nativeCentroidIndex(/** @type {string} */ name) {
      const r = await h.rpc({ op: "lr_index_cen", name: h.base(name) });
      if (r.dead || r.error) throw fail(r, "err.engine.index", h.base(name));
    },
    /** desktop app: the background conversion queue (`conv_add` / `conv_list` / `conv_cancel`); `{jobs: [{name, state, error}], notice?: {key, params}}` or null */
    async convQueue(/** @type {string} */ op, /** @type {string | undefined} */ name) {
      if (!window.MZLAB_DESKTOP) return null;
      const r = await h.rpc({ op, name: name == null ? undefined : h.base(name) });
      return r.dead || r.error || !r.info ? null : JSON.parse(r.info);
    },
    /** the mzML of the sample `name` as a File of OPFS (a Blob without OPFS; in the desktop app an empty Blob that carries `mzlabId`, the number of the mzML on the disk); `onProgress({ scans, scansTotal, written })`; `signal` cancels it (the worker is stopped and started again); `centroid`: its profile scans as centroids, as the step spectra.centroid of `flow run` writes them */
    async nativeToMzml(/** @type {string} */ name, /** @type {number} */ size, /** @type {((p: any) => void) | undefined} */ onProgress, /** @type {AbortSignal | undefined} */ signal, /** @type {string | undefined} */ compression, /** @type {string | undefined} */ dadDelay, /** @type {boolean | undefined} */ centroid, /** @type {boolean | undefined} */ uvSpectra) {
      const w = h.current(), cancelled = () => Object.assign(new Error("cancelled"), { cancelled: true });
      if (signal && signal.aborted) throw cancelled();
      // the desktop app writes on the disk, not in the browser storage
      if (!window.MZLAB_DESKTOP) {
        try { await ensureRoom(size * 1.1); if (signal && signal.aborted) throw cancelled(); }      // a Cancel during the quota check starts no job
        catch (q) { if (/** @type {any} */ (q).cancelled) throw q; const j = JSON.parse(String(q)); throw Object.assign(new Error(j.error_key), { json: { error: j.error_key, ...j } }); }
      }
      // in OPFS mzlab/conv/
      const dest = `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}.mzML`;
      const onAbort = () => { if (w && w === h.current()) h.abort(w, dest); };
      if (signal) signal.addEventListener("abort", onAbort, { once: true });
      // the stopped worker may still hold the file for a moment: removeHeld tries again, so a cancelled conversion leaves no partial mzML in conv/
      const drop = () => removeHeld("conv", dest).catch(() => {});
      const r = await h.rpc({ op: "nat2mzml", name: h.base(name), dest, compression: compression || "standard", ...(dadDelay ? { dad_delay: dadDelay } : {}), ...(centroid ? { centroid } : {}), ...(uvSpectra ? { dad: true } : {}) }, onProgress);      // dad_delay: `file convert --dad-delay`, absent when off; dad: `--set conv.dad=true`
      if (signal) signal.removeEventListener("abort", onAbort);
      if (r.cancelled || signal && signal.aborted) { drop(); throw cancelled(); }
      if (r.dead || r.error) { drop(); throw fail(r, "err.file.mzmlWrite", h.base(name)); }
      // desktop app: the mzML is on the disk, saved from there (conversione.js download)
      if (r.tid != null) return Object.assign(new Blob([]), { mzlabId: r.tid, mzlabSize: r.size, mzlabDad: r.dad_delay });      // mzlabDad: the evidence `mzLab dad delay` (conv-dad.js reads it from the file on the site)
      return r.file || new Blob(r.parts, { type: "application/xml" });
    },
    /** the mzML `nativeToMzml` wrote (its File in conv/) is no longer needed; a Blob without a file has nothing to remove */
    async nativeDrop(/** @type {any} */ mzml) { if (mzml && mzml.name) await removeHeld("conv", mzml.name).catch(() => {}); },
  };
}
