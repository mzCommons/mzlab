// @ts-strict
// The reads of a raw file through its .mzidx (`api/rawinfo`, `api/rawxic`, `api/xicions`, `api/mdf`, `api/specsum`, `api/rawscan`, `api/rawms2`, `api/rawiso`, `api/rawchecks`,
// `api/rawcomp`, `api/specpeak`, `api/specions`, `api/injections`) in the worker of the engine (rust-worker.js, op "route"): the .wasm `raw` (crates/mzlab-raw-wasm) of wasm-feat/manifest.json holds them
// all, is fetched on the first request and reads the index from OPFS itself. The answers are the bytes `mzlab-cli` prints. The engine's .wasm has no room for them (docs/agenti/raw-access.md).

import { load } from "./rust-msngrafo.js";
import * as ARCH from "./archivio.js";
import { ionFacts } from "./rust-filemethod.js";

/** the function of the module `raw` that answers each route; any other path is `/api/rawinfo` */
const ANSWERS = /** @type {Record<string, string>} */ ({
  "/api/rawxic": "raw_xic", "/api/xicions": "xic_ions", "/api/mdf": "mdf_trace", "/api/specsum": "spec_sum", "/api/rawscan": "raw_scan", "/api/rawms2": "raw_ms2",
  "/api/rawiso": "raw_isotopes", "/api/rawchecks": "raw_checks", "/api/rawcomp": "raw_companions", "/api/specpeak": "spec_peak", "/api/specions": "spec_ions", "/api/injections": "injections", "/api/ionimage": "ion_image",
});

/**
 * The answer of the route `path` ("" = no index for the slot); a failure is thrown as the JSON string
 * `{error_key, params}` of the module.
 * @param {{slot: number, path?: string, query?: string}} m
 * `/api/rawxic?ions=1` and `/api/xicions?ions=1` also take the ion-scale values of the file's own `method/1` (`methodOf`: the `lr_metodo` answer `{info: {source, method}}`) for each value the query leaves out, as `mzlab-cli raw xic --ions` does.
 * `/api/specsum?channel=ID` first asks the engine (`channelOf`: `/api/channel_scans` of the slot) for the request with the channel resolved to scan ranges, as the app's `rawinfo::handle` does: the module carries no channel code.
 * `/api/ionimage?tr=ID|all` (a run of transitions): the traces are in the file, not in the index, so the engine reads their points (`placesOf`) and the module makes the image.
 * @param {{nameOf: (slot: number) => string | undefined, polOf: (slot: number) => number, readerFor: (blob: Blob, held?: string[]) => any, methodOf?: (name: string) => Promise<any>, channelOf?: (slot: number, query: string) => string, placesOf?: (query: string) => string}} env
 */
export async function rawInfo(m, { nameOf, polOf, readerFor, methodOf, channelOf, placesOf }) {
  const name = nameOf(m.slot), blob = name ? await ARCH.get("idx", name + ".mzidx") : null;
  if (!blob || !name) return "";
  const mod = raw = await load("raw");
  let query = m.query || "";
  if ((m.path === "/api/rawxic" || m.path === "/api/xicions") && methodOf) query = await withMethod(query, () => methodOf(name));
  if (m.path === "/api/ionimage" && placesOf && new URLSearchParams(query).get("tr")) return mod.trace_image(placesOf(query), query);
  if (m.path === "/api/specsum" && channelOf && new URLSearchParams(query).get("channel")) {
    const r = channelOf(m.slot, query);
    if (!r) return "";
    query = JSON.parse(r).query;
  }
  // the key changes when the index is rebuilt: the module keeps the last index it opened for the next request on the same one (RAW-SIDECAR-INDEX)
  return mod[ANSWERS[m.path ?? ""] ?? "raw_info"](blob.size, readerFor(blob, ["idx", name + ".mzidx"]), polOf(m.slot), query, name + "|" + blob.size + "|" + (/** @type {any} */ (blob).lastModified || 0));
}

/**
 * `api/origin` over the indexes of the session ("" = a file without index), in the .wasm `origin` (crates/mzlab-origin-wasm): the engine has no room for the report.
 * A failure is thrown as the JSON string `{error_key, params}`.
 * @param {{items: string, k: number, query: string}} m  `items` = `[{slot, label, time, full}]`
 * @param {{nameOf: (slot: number) => string | undefined, polOf: (slot: number) => number, partOf: (slot: number) => string, readerFor: (blob: Blob, held?: string[]) => any}} env
 */
export async function originOf(m, { nameOf, polOf, partOf, readerFor }) {
  const slots = /** @type {{ slot: number }[]} */ (JSON.parse(m.items)).map(i => i.slot), names = slots.map(s => nameOf(s));
  const blobs = await Promise.all(names.map(n => (n ? ARCH.get("idx", n + ".mzidx") : null)));
  const mod = await load("origin"), readers = blobs.map((b, i) => (b ? readerFor(b, ["idx", names[i] + ".mzidx"]) : null));
  return mod.origin(m.items, m.k, m.query, readers, Float64Array.from(blobs, b => (b ? b.size : -1)), Int32Array.from(slots, polOf), slots.map(partOf));
}

/** the module once a request loaded it: it may hold an index open (`forget` of mzlab_core::routes_held) @type {any} */
let raw = null;

/** lets the held index go: the worker calls it when a file is removed or replaced */
export function forgetRaw() { raw?.forget(); }

/**
 * `raw profile` (`raw_profile` of the same module): the `/api/rawxic` answers of the files of a series (one mass) ordered by
 * the times of `samples/1`, with the shape class of each series; the bytes `mzlab-cli raw profile` prints (`figure=1`: the SVG of `--figure`). A failure is thrown as the JSON string `{error_key, params}`.
 * @param {{answers: string, samples: string, query?: string}} m  `[{file, answer}]` with each answer the `/api/rawxic` text of one sample, the `samples/1` text, the shape keys
 */
export async function rawProfile(m) {
  const mod = await load("raw"), doc = mod.raw_profile(m.answers, m.samples, m.query || "");
  return new URLSearchParams(m.query || "").get("figure") === "1" ? mod.raw_profile_figure(doc) : doc;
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
