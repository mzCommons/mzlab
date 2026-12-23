// @ts-check
// A .wasm module of the package for a module worker: its bytes must have the SHA-256 that the manifest of the build states.
const base = new URL("../../wasm-feat/", self.location.href);
/** @type {Promise<Record<string, {js: string, wasm: string, sha256: string}>> | null} */ let manifest = null;

/** The module `name`, or null when this build has no such module. @param {string} name */
export async function load(name) {
  manifest ||= fetch(new URL("manifest.json", base)).then(r => r.json());
  const entry = (await manifest)[name];
  if (!entry) return null;
  const wasm = new URL(entry.wasm, base), script = new URL(entry.js, base);
  if (wasm.origin !== base.origin || script.origin !== base.origin) throw Error("origin");
  const bytes = await (await fetch(wasm, { mode: "same-origin", redirect: "error" })).arrayBuffer();
  const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  if (Array.from(hash, b => b.toString(16).padStart(2, "0")).join("") !== entry.sha256) throw Error("sha256");
  const mod = await import(script.href);
  await mod.default({ module_or_path: bytes });
  return mod;
}
