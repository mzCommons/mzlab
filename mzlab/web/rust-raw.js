// @ts-strict
// `api/rawinfo`, `api/rawxic`, `api/xicions`, `api/specsum`, `api/rawscan`, `api/rawms2`, `api/rawiso`, `api/rawchecks`, `api/rawcomp` and `api/specpeak` in the worker of the engine (rust-worker.js, op "route"): the .wasm `raw` (crates/mzlab-raw-wasm; `rawxic`, crates/mzlab-rawxic-wasm, for `/api/rawxic`, `/api/xicions` and `/api/specsum`; `rawscan`, crates/mzlab-rawscan-wasm, for `/api/rawscan`; `rawiso`, crates/mzlab-rawiso-wasm, for `/api/rawiso`; `rawms2`, crates/mzlab-rawms2-wasm, for `/api/rawms2`; `rawcomp`, crates/mzlab-rawcomp-wasm, for `/api/rawcomp`; `specpeak`, crates/mzlab-specpeak-wasm, for `/api/specpeak`; `specions`, crates/mzlab-specions-wasm, for `/api/specions`) of wasm-feat/manifest.json
// is fetched on the first request and reads the .mzidx of the file from OPFS itself; the members are those of `mzlab-cli raw info`, the rows those of `raw xic`.
// The engine's .wasm has no room for it (docs/agenti/raw-access.md).

import { load } from "./rust-msngrafo.js";
import * as ARCH from "./archivio.js";
import { ionFacts } from "./rust-filemethod.js";

/**
 * The answer of `Routes::raw_info_route` or, for `/api/rawxic` and `/api/rawscan`, `raw_xic_route` and `raw_scan_route` ("" = no index for the slot); a failure is thrown as the JSON string
 * `{error_key, params}` of the module.
 * @param {{slot: number, path?: string, query?: string}} m
 * `/api/rawxic?ions=1` and `/api/xicions?ions=1` also take the ion-scale values of the file's own `method/1` (`methodOf`: the `lr_metodo` answer `{info: {source, method}}`) for each value the query leaves out, as `mzlab-cli raw xic --ions` does.
 * `/api/specsum?channel=ID` first asks the engine (`channelOf`: `/api/channel_scans` of the slot) for the request with the channel resolved to scan ranges, as the app's `rawinfo::handle` does: `rawxic` carries no channel code.
 * @param {{nameOf: (slot: number) => string | undefined, polOf: (slot: number) => number, readerFor: (blob: Blob, held?: string[]) => any, methodOf?: (name: string) => Promise<any>, channelOf?: (slot: number, query: string) => string}} env
 */
export async function rawInfo(m, { nameOf, polOf, readerFor, methodOf, channelOf }) {
  const name = nameOf(m.slot), blob = name ? await ARCH.get("idx", name + ".mzidx") : null;
  if (!blob || !name) return "";
  const key = ({ "/api/rawxic": "rawxic", "/api/xicions": "rawxic", "/api/mdf": "rawxic", "/api/specsum": "rawxic", "/api/rawscan": "rawscan", "/api/rawms2": "rawms2", "/api/rawiso": "rawiso", "/api/rawchecks": "rawchecks", "/api/rawcomp": "rawcomp", "/api/specpeak": "specpeak", "/api/specions": "specions" })[m.path ?? ""] ?? "raw";
  const mod = await load(key);
  const ask = ({ raw: mod.raw_info, rawxic: m.path === "/api/specsum" ? mod.spec_sum : m.path === "/api/xicions" ? mod.xic_ions : m.path === "/api/mdf" ? mod.mdf_trace : mod.raw_xic, rawscan: mod.raw_scan, rawms2: mod.raw_ms2, rawiso: mod.raw_isotopes, rawchecks: mod.raw_checks, rawcomp: mod.raw_companions, specpeak: mod.spec_peak, specions: mod.spec_ions })[key];
  let query = m.query || "";
  if (key === "rawxic" && (m.path === "/api/rawxic" || m.path === "/api/xicions") && methodOf) query = await withMethod(query, () => methodOf(name));
  if (m.path === "/api/specsum" && channelOf && new URLSearchParams(query).get("channel")) {
    const r = channelOf(m.slot, query);
    if (!r) return "";
    query = JSON.parse(r).query;
  }
  if (key !== "raw") held.add(mod);
  // the key changes when the index is rebuilt: a module keeps the last index it opened for the next request on the same one (RAW-SIDECAR-INDEX); `raw` ignores it
  return ask(blob.size, readerFor(blob, ["idx", name + ".mzidx"]), polOf(m.slot), query, name + "|" + blob.size + "|" + (/** @type {any} */ (blob).lastModified || 0));
}

/** the lazy modules that may hold an index open (`forget` of mzlab_core::routes_held) */
const held = new Set();

/** lets every held index go: the worker calls it when a file is removed or replaced */
export function forgetRaw() { for (const mod of held) mod.forget(); }

/**
 * `raw profile` (`raw_profile` of the lazy .wasm `rawprofile`, crates/mzlab-rawprofile-wasm): the `/api/rawxic` answers of the files of a series (one mass) ordered by
 * the times of `samples/1`, with the shape class of each series; the bytes `mzlab-cli raw profile` prints (`figure=1`: the SVG of `--figure`). A failure is thrown as the JSON string `{error_key, params}`.
 * @param {{answers: string, samples: string, query?: string}} m  `[{file, answer}]` with each answer the `/api/rawxic` text of one sample, the `samples/1` text, the shape keys
 */
export async function rawProfile(m) {
  const doc = (await load("rawprofile")).raw_profile(m.answers, m.samples, m.query || "");
  // `figure=1`: the SVG is drawn by the .wasm `rawiso`, which holds the drawing primitives (the `rawprofile` module stays small)
  return new URLSearchParams(m.query || "").get("figure") === "1" ? (await load("rawiso")).raw_profile_figure(doc) : doc;
}

/** The query with the method values from `methodOf` (the `lr_metodo` answer `{info: {source, method}}`, asked only with `ions=1`) for every ion-scale value it leaves out (a value in the query wins); unchanged without `ions=1`. */
async function withMethod(query, methodOf) {
  const q = new URLSearchParams(query);
  if (q.get("ions") !== "1") return query;
  const doc = JSON.parse((await methodOf()).info).method, method = doc ? JSON.stringify(doc) : "";
  const got = JSON.parse(await ionFacts({ method, scan_type: q.get("scan_type") })).query;
  const add = got.split("&").filter(kv => kv && !q.has(kv.split("=")[0]));
  return add.length ? query + (query && query !== "?" ? "&" : "") + add.join("&") : query;
}
