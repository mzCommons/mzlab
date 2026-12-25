// @ts-strict
// One shared fetch of wasm-feat/manifest.json per JS context (page or worker): every optional module asks here instead of fetching it again;
// `featModule` starts one of them after checking its bytes. Keys that name the same .wasm (`raw`, `mobility`, ...) share its instance.
// A missing manifest (404: the e2e site builds none of the modules) is answered once, quietly, as an empty table; a network error, a server
// error or an unreadable body is not remembered, so the next request fetches again.

/** @type {Promise<Record<string, any>> | null} */ let manifest = null;

/** @type {Map<string, Promise<any>>} */ const started = new Map();      // the instances of this context, by the URL of their glue

/** @param {ArrayBuffer} bytes */
const shaHex = async bytes => [...new Uint8Array(await crypto.subtle.digest("SHA-256", bytes))].map(x => x.toString(16).padStart(2, "0")).join("");

/** the parsed manifest, `{}` when it cannot be had @param {URL | string} base the wasm-feat/ folder @param {boolean} [fresh] bypass cache after a deploy */
export function featManifest(base, fresh = false) {
  if (!manifest || fresh) {
    /** @type {Promise<Record<string, any>>} */ const q = fetch(new URL("manifest.json", base), fresh ? { cache: "no-cache" } : undefined)
      .then(r => (r.ok ? r.json() : r.status === 404 ? {} : Promise.reject(new Error("manifest " + r.status))))
      .catch(() => {
        if (manifest === q) manifest = null;
        return {};
      });
    manifest = q;
  }
  return manifest;
}

/**
 * The module `key` of the manifest, started on its bytes once their SHA-256 is the one written there: `Error(key)` when the manifest lacks it, `Error("sha")` on other bytes.
 * On a SHA-256 mismatch (a tab kept open across a deploy), the cached manifest is dropped and fetched afresh once with `no-cache` and a cache-busted JS glue URL.
 * One that failed is not kept: the next request tries again.
 * `fresh`: how many instances of it a trap has broken; the glue keeps one instance per URL, so a new one needs a URL it has not seen.
 * @param {URL} base the wasm-feat/ folder @param {string} key @param {number} [fresh] @returns {Promise<any>}
 */
export async function featModule(base, key, fresh = 0) {
  const e = (await featManifest(base))[key];
  if (!e) throw new Error(key);
  const id = `${new URL(e.js, base).href} ${fresh}`;
  let mod = started.get(id);
  if (!mod) {
    started.set(id, mod = start(base, key, e, fresh));
    mod.catch(() => started.delete(id));
  }
  return mod;
}

/** @param {URL} base @param {string} key @param {any} e its entry of the manifest @param {number} fresh */
async function start(base, key, e, fresh) {
  let bytes = await (await fetch(new URL(e.wasm, base))).arrayBuffer();
  let refreshed = false;
  if (await shaHex(bytes) !== e.sha256) {
    refreshed = true;
    e = (await featManifest(base, true))[key];
    if (!e) throw new Error(key);
    bytes = await (await fetch(new URL(e.wasm, base), { cache: "no-cache" })).arrayBuffer();
    if (await shaHex(bytes) !== e.sha256) throw new Error("sha");
  }
  const js = new URL(e.js, base);
  if (refreshed) js.searchParams.set("sha", String(e.sha256).slice(0, 12));
  if (fresh) js.searchParams.set("g", String(fresh));
  const mod = await import(js.href);
  await mod.default({ module_or_path: bytes });
  return mod;
}
