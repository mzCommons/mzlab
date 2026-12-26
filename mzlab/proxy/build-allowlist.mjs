// The allow-list of the proxy, generated from the repository: the SHA-256 of every system prompt mzLab sends (with its role, models and the demo
// `max_tokens` cap of that role, `demo_max_tokens` of assist-roles-1.json), of the phase prompt that may come mid-conversation, of the closed answer
// schemas (from Rust) and of the demo tool catalog as the Anthropic request carries it (built by Rust from `docs/schemi/tools-demo-1.json`).
// Usage: node build-allowlist.mjs <wasm dir> > allowlist.json

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { sha256hex } from "./assist-proxy.js";
import { bindRust } from "./rust.js";

export const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../..");
const ASSIST = "crates/mzlab-llm/data/assist";
// the tool catalog the demo sends (the subset `mzlab_llm::tools::DEMO_TOOLS`)
export const CATALOGS = ["docs/schemi/tools-demo-1.json"];
const WHOLE = "docs/schemi/tools-1.json";

const read = (root, p) => readFileSync(join(root, p), "utf-8");

/** Both forms of a prompt: as the file is and with the end trimmed (`Prompts::digest`). */
async function digests(text) {
  return [...new Set([await sha256hex(text), await sha256hex(text.trimEnd())])];
}

/** The demo `max_tokens` of a role (or of the orchestrator's `demo_max_tokens_plan`): a missing one stops the build. @param {any} entry @param {string} key */
function cap(entry, key = "demo_max_tokens") {
  const n = entry[key];
  if (!Number.isInteger(n) || n < 1) throw new Error(`no ${key} for ${entry.role || "orchestrator"} (assist-roles-1.json)`);
  return n;
}

/** The demo caps per role as the allow-list holds them, read from assist-roles-1.json. */
export function demoMaxTokens(root = ROOT) {
  const roles = JSON.parse(read(root, `${ASSIST}/assist-roles-1.json`));
  const out = Object.fromEntries(roles.roles.map((r) => [r.role, cap(r)]));
  return { ...out, orchestrator: cap(roles.orchestrator), plan: cap(roles.orchestrator, "demo_max_tokens_plan") };
}

export async function buildAllowlist(rust, root = ROOT) {
  const roles = JSON.parse(read(root, `${ASSIST}/assist-roles-1.json`));
  const system = {};
  const add = async (text, entry) => {
    for (const d of await digests(text)) system[d] = entry;
  };
  for (const r of roles.roles) await add(read(root, `${ASSIST}/${r.prompt}`), { role: r.role, models: [r.model], max_tokens: cap(r) });
  const o = roles.orchestrator;
  const orchestrator = { role: "orchestrator", models: [o.model], max_tokens: cap(o) };
  await add(read(root, `${ASSIST}/${o.prompt}`), orchestrator);
  const phase = {};
  for (const d of await digests(read(root, `${ASSIST}/${o.phase_prompt}`))) phase[d] = { max_tokens: cap(o, "demo_max_tokens_plan") };
  const schemas = [];
  for (const [, s] of rust.schemas()) schemas.push(await sha256hex(JSON.stringify(JSON.parse(s))));
  const tools = [];
  const digest = async (c) => {
    const llm = new rust.Llm(read(root, c));
    const conv = { schema: "llm-conv/1", provider: "mzlab-demo", model: o.model, system: "x", max_output_tokens: 1, messages: [{ role: "user", parts: [{ text: "x" }] }] };
    const req = JSON.parse(llm.request(JSON.stringify(conv)));
    const body = typeof req.body === "string" ? JSON.parse(req.body) : req.body;
    llm.free();
    return sha256hex(JSON.stringify(body.tools));
  };
  for (const c of CATALOGS) tools.push(await digest(c));
  // Accept the previous demo catalogs while open pages still send them (the re-injection setting
  // added a value to table.pca and table.stats; the origin option `keep_origin` of convert.mzml). Limit compatibility to this exact chain, even if a future catalog changes again.
  // (the input port `snapshots` and the parameter `campaign` of annot.hazard)
  // (the parameter `cell_snr` of features.align)
  // (the filter spec accepted by the nearest-feature step)
  // (the parameter `response_band` of table.compare and table.kinetic_class)
  // (the step table.background)
  // (the input ports hits and keys of table.background)
  // (the parameter `resolution` of annot.level)
  // (the parameter `adduct` of tp.generate)
  // (the parameter `mz_tol` of features.detect and the values the files give)
  // (the parameter `order` of table.filter)
  // (the parameter `functions` of index.mzidx)
  // (the parameter `area_base` of features.detect)
  // (the parameter `min_score` of tp.link on top of the area from the foot of the peak)
  // (the algorithm `fragment_tree` of spectra.insilico)
  if (tools.includes("6975af4185ebeba1ade909a62421af741e9aefef4935b608ae9f0eb9482db5f1")) {
    tools.push("4e856b18ea0bd33eac6979edd336be9ceea3a75b9cc1056bc2ae1c3ec541ddd5");
  }
  // (the text of `use_t0` of quant.kinetics)
  if (tools.includes("4e856b18ea0bd33eac6979edd336be9ceea3a75b9cc1056bc2ae1c3ec541ddd5")) {
    tools.push("21eff777f24224198cb20c4bdc3cd457f8eadba41a1ab1c4d1497a94d9feff5f");
  }
  // (the parameter `rule_network` of tp.generate)
  if (tools.includes("21eff777f24224198cb20c4bdc3cd457f8eadba41a1ab1c4d1497a94d9feff5f")) {
    tools.push("1282723a8d930d41456612efe9a4d3974cfed411ee1b58178f8a34871426f2e1");
  }
  // (the step annot.hazard was removed)
  if (tools.includes("1282723a8d930d41456612efe9a4d3974cfed411ee1b58178f8a34871426f2e1")) {
    tools.push("1b386c43e0963bd8ee60447edbae9ba9092a20752c956c8fde90d4ae63eab3fe");
  }
  // (the step tp.scheme)
  if (tools.includes("1b386c43e0963bd8ee60447edbae9ba9092a20752c956c8fde90d4ae63eab3fe")) {
    tools.push("63a9de16325e5c86f095f64355bee6a837b8a44e6592e26783e66699786e5ba4");
  }
  if (tools.includes("63a9de16325e5c86f095f64355bee6a837b8a44e6592e26783e66699786e5ba4")) {
    tools.push("defcc89ecd4afcfa3dfd89f100b3b2fcd91d71dd2d4f8e3d347053d9825b13f0");
  }
  if (tools.includes("defcc89ecd4afcfa3dfd89f100b3b2fcd91d71dd2d4f8e3d347053d9825b13f0")) {
    tools.push("154ac5e4b36d475ecac14dc42e8fbaf2960fe52816177a99bb6a1d8bf3a8e041");
  }
  // (the default `baseline` of chrom.transitions)
  if (tools.includes("154ac5e4b36d475ecac14dc42e8fbaf2960fe52816177a99bb6a1d8bf3a8e041")) {
    tools.push("cfe9f3a577e84b4561a89d02b0f7f9eb3697d78558ce828d54b1f62470dbbf5b");
  }
  // (the parameter `standards` of quant.targets)
  if (tools.includes("cfe9f3a577e84b4561a89d02b0f7f9eb3697d78558ce828d54b1f62470dbbf5b")) {
    tools.push("688e45897218db73e7779dbb163d87cf510f7f12f44383f86c9e4a0e39831fb8");
  }
  // (the parameter `min_sigma` of features.detect)
  if (tools.includes("688e45897218db73e7779dbb163d87cf510f7f12f44383f86c9e4a0e39831fb8")) {
    tools.push("b954906057f4904dd539f953cadc91112288d0ed77febd04209fbea824f9b5de");
  }
  // (the scan settings that give the ions of an ems or epi scan)
  if (tools.includes("b954906057f4904dd539f953cadc91112288d0ed77febd04209fbea824f9b5de")) {
    tools.push("1ab68f668e949bb1ab58ba30c9b57d58f85122f388857a3e5ca3cddb3a2b399f");
  }
  // (the description of the root ion of spectra.msn_graph)
  if (tools.includes("1ab68f668e949bb1ab58ba30c9b57d58f85122f388857a3e5ca3cddb3a2b399f")) {
    tools.push("8705d2d692b009fc235072816445cbb1a423afc827527bd6a1d4812ee04afec6");
  }
  // (the ions of formula.ms1)
  if (tools.includes("8705d2d692b009fc235072816445cbb1a423afc827527bd6a1d4812ee04afec6")) {
    tools.push("e4914e4aab7c63a851a3ca3a4693298482773bb0fe8ec337f28dbc9fbe18850f");
  }
  if (tools.includes("e4914e4aab7c63a851a3ca3a4693298482773bb0fe8ec337f28dbc9fbe18850f")) {
    tools.push("99e683d576579d6ded2bda571aa923496c9354ed3b4fe720339b1ca5fdaaf3ec");
  }
  if (tools.includes("99e683d576579d6ded2bda571aa923496c9354ed3b4fe720339b1ca5fdaaf3ec")) {
    tools.push("68af3f5eced704fc61db92bd1607e7bba1f12bbb1a9b886e6739333abcca6426");
  }
  if (tools.includes("68af3f5eced704fc61db92bd1607e7bba1f12bbb1a9b886e6739333abcca6426")) {
    tools.push("026de17758092af33fbaf959bd07b47873e7f51012d2f77534f0df6bcc7f5ae4");
  }
  if (tools.includes("026de17758092af33fbaf959bd07b47873e7f51012d2f77534f0df6bcc7f5ae4")) {
    tools.push("a103ecea61a840773319defb6bdccda45291480376dc2c580c9adca58b1719ef");
  }
  // (the step features.mrm)
  if (tools.includes("a103ecea61a840773319defb6bdccda45291480376dc2c580c9adca58b1719ef")) {
    tools.push("33f438c323697656f9a418bb04133fd0ab7a10bd22747ce41dc05cc924020a5c");
  }
  if (tools.includes("33f438c323697656f9a418bb04133fd0ab7a10bd22747ce41dc05cc924020a5c")) {
    tools.push("1447264e3cf26aeeaf942bf97a180722ce8cd530402fb45b78300df095c65889");
  }
  if (tools.includes("1447264e3cf26aeeaf942bf97a180722ce8cd530402fb45b78300df095c65889")) {
    tools.push("ea8bd776326634bf255a3ef7fd2f31dff0a55e1b222d66f0a15b8543a5dca4dd");
  }
  if (tools.includes("ea8bd776326634bf255a3ef7fd2f31dff0a55e1b222d66f0a15b8543a5dca4dd")) {
    tools.push("737fbf41ee8c23be7446ec4c3efd31f7057d2fa2ae1a5abc0a00b0f0850f3868");
  }
  // (the description of the centroid parameter of features.detect)
  if (tools.includes("737fbf41ee8c23be7446ec4c3efd31f7057d2fa2ae1a5abc0a00b0f0850f3868")) {
    tools.push("adf0d7e3313e23b9dee4fa5123b778044bee071d41ebf3c420c9cacd3032b6a3");
  }
  if (tools.includes("adf0d7e3313e23b9dee4fa5123b778044bee071d41ebf3c420c9cacd3032b6a3")) {
    tools.push("94165a6f8aef33a763c2e82c093dcb27fb11bca6315c7caefa5ce23cbd29c37b");
  }
  if (tools.includes("94165a6f8aef33a763c2e82c093dcb27fb11bca6315c7caefa5ce23cbd29c37b")) {
    tools.push("0477cf97055e4be0a39ee0465d24938f18c9b7c6af4f7c05eb26e93f1b79652f");
  }
  if (tools.includes("0477cf97055e4be0a39ee0465d24938f18c9b7c6af4f7c05eb26e93f1b79652f")) {
    tools.push("db23409632cc04b15c1b38180e2588bc2ef4d14c1b8cabe1b25a08349fa7724e");
  }
  if (tools.includes("db23409632cc04b15c1b38180e2588bc2ef4d14c1b8cabe1b25a08349fa7724e")) {
    tools.push("1d43d4bfbba58c0946af2c0c85e9e4b0b8fef79b3dea9ee9905f471108e774c2");
  }
  if (tools.includes("1d43d4bfbba58c0946af2c0c85e9e4b0b8fef79b3dea9ee9905f471108e774c2")) {
    tools.push("0085cd7d6ddc41e1342cceccb30d2df7b07e7a0a5d31442ae013d915008ea2da");
  }
  if (tools.includes("0085cd7d6ddc41e1342cceccb30d2df7b07e7a0a5d31442ae013d915008ea2da")) {
    tools.push("fc44d2e449336357f2ca434e27d263d2abc6a56345511658eb5991b717523193");
  }
  if (tools.includes("fc44d2e449336357f2ca434e27d263d2abc6a56345511658eb5991b717523193")) {
    tools.push("df8cde209ee2f9fef348824889182396d005979de73d252ff50f26e6f22dd2a7");
  }
  if (tools.includes("df8cde209ee2f9fef348824889182396d005979de73d252ff50f26e6f22dd2a7")) {
    tools.push("c72be960c254b917d51aff2d30bb855f3f1b3d8b9389141e135f68c25d630eff");
  }
  if (tools.includes("c72be960c254b917d51aff2d30bb855f3f1b3d8b9389141e135f68c25d630eff")) {
    tools.push("94d55dd5b4d11dd80436787d6eee9ff66082835f121817732e732b8a500214b2");
  }
  // the whole catalog, with every tool: only the current one, so the proxy is deployed before the site that sends a new one
  tools.push(await digest(WHOLE));
  return { schema: "proxy-allow/1", system, phase, schemas, tools };
}

/** The bound Rust module of a wasm-bindgen `--target web` output folder. */
export async function loadRust(dir) {
  const glue = await import(pathToFileURL(join(dir, "mzlab_llm_wasm.js")).href);
  return bindRust(glue, readFileSync(join(dir, "mzlab_llm_wasm_bg.wasm")));
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const rust = await loadRust(process.argv[2] || join(ROOT, "mzlab/proxy/wasm"));
  process.stdout.write(JSON.stringify(await buildAllowlist(rust), null, 1) + "\n");
}
