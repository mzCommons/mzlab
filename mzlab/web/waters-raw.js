// @ts-strict
"use strict";
// Waters MassLynx .raw folders (docs/agenti/waters.md): a folder loaded with «Load a folder» (cartella-carica.js) that holds a _FUNCnnn.DAT is one run, also when it lost its .raw. The engine reads it as it is
// through the readers module `waters` (lettore-esterno.js, docs/agenti/native-reading.md): one native sample per run, no mzML in OPFS. A Thermo .raw is a FILE and never matches.
// The pure parts (locate, group, mzmlName) have no DOM and are tested in node (tests/test_waters_raw.py).

const WatersRaw = (() => {
  const DATA = /^_func(\d+\.dat|tns\.inf)$/i;      // `runfolder::waters_run`: a shared copy may have lost the first function, or all the data
  const dirOf = (/** @type {File} */ f) => (typeof CartCarica !== "undefined" ? CartCarica.dir(f) : ((/** @type {any} */ (f)).webkitRelativePath || "").replace(/[^/]*$/, ""));

  // where a file lies in a MassLynx folder: { root: "a/x.raw/", name: "x.raw", rel: "_FUNC001.DAT" } for a file directly inside a folder called *.raw or one of the folders `bare`, else null
  function locate(/** @type {File} */ f, /** @type {Set<string> | undefined} */ bare) {
    const parts = (dirOf(f) + f.name).split("/"), i = parts.length - 2;
    if (i >= 0 && bare?.has(dirOf(f)) && !/\.raw$/i.test(parts[i])) return { root: dirOf(f), name: parts[i] + ".raw", rel: parts[i + 1] };
    return i >= 0 && /\.raw$/i.test(parts[i]) && parts[i].length > 4 ? { root: parts.slice(0, i + 1).join("/") + "/", name: parts[i], rel: parts[i + 1] } : null;
  }

  // the runs among the files (the *.raw folders with a _FUNCnnn.DAT, any function: { name, root, files: [{ rel, file }] }, hidden files left out) and the other files; the files of a *.raw folder without one pass
  function group(/** @type {File[]} */ files) {
    const found = new Map(), rest = /** @type {File[]} */ ([]), bare = new Set(files.filter(f => DATA.test(f.name)).map(dirOf));
    for (const f of files) {
      const loc = locate(f, bare);
      if (!loc) { rest.push(f); continue; }
      const w = found.get(loc.root) || { name: loc.name, root: loc.root, files: [] };
      found.set(loc.root, w);
      w.files.push({ rel: loc.rel, file: f });
    }
    const runs = [];
    for (const w of found.values()) {
      if (w.files.some((/** @type {{ rel: string }} */ x) => DATA.test(x.rel))) runs.push({ ...w, files: w.files.filter((/** @type {{ rel: string }} */ x) => x.rel[0] !== ".") });
      else rest.push(...w.files.map((/** @type {{ file: File }} */ x) => x.file));
    }
    return { runs, rest };
  }

  // name of the mzML of a run: «x.raw» → «x.mzML»; two runs of the same name in different folders take the name of the folder above (as agilent-d.js does)
  function mzmlName(/** @type {{ name: string, root: string }} */ run, /** @type {string[]} */ taken) {
    const base = plainName(run.name.replace(/\.raw$/i, "")), above = run.root.split("/").filter(Boolean).slice(0, -1).pop() || "", seen = new Set(taken.map(n => n.toLowerCase()));
    let name = base + ".mzML";
    for (let i = 1; seen.has(name.toLowerCase()); i++) name = `${base} (${above || i}${above && i > 1 ? " " + i : ""}).mzML`;
    return name;
  }

  // page part: each run becomes a native sample (nativo.js): its members are copied into OPFS as they are and the engine reads them through the `waters` module (lettore-esterno.js), no mzML
  // in between; «Download .mzML» writes it on request. Without the engine the module converts it as before (rule R of shell.js). A failure is a stand-in that the notice of the batch names.
  async function toMzml(/** @type {ReturnType<typeof group>["runs"]} */ runs) {
    const M = window.LETTORI_MOD, taken = (ST.files || []).map((/** @type {{ name: string }} */ x) => x.name), out = /** @type {File[]} */ ([]);
    if (!runs.length) return out;
    const rb = window.MZLAB_RUST_READY ? await window.MZLAB_RUST_READY : null, fail = (/** @type {string} */ nm, /** @type {string} */ msg) => { out.push(CartCarica.failed(nm, msg)); };
    for (const r of runs) {
      const mem = r.files.map((/** @type {{ rel: string, file: File }} */ x) => ({ name: r.name + "/" + x.rel, blob: x.file })), nm = mzmlName(r, [...taken, ...out.map(f => f.name)]);
      if (!rb || rb.disabled || !rb.nativeSamples) { if (M) out.push(M.stand(nm, mem, 0, "waters")); else fail(r.name, I18N.t("err.file.wiffLoad")); continue; }
      try {
        if (await NATIVO.cachedOne(rb, mem, ST.files || [])) continue;      // the same folder again (same members, its copy and index stored): its sample stays the one of the list
        const s = (await rb.nativeSamples(mem)).samples;
        out.push(NATIVO.sample(nm, NATIVO.key(r.name), mem, 0, s.length ? s[0].id : 1, false));
      } catch (e_) { const e = /** @type {Lanciato} */ (e_); fail(r.name, e.json ? I18N.err(e.json).message : e.message); }
    }
    return out;
  }

  return { locate, group, mzmlName, toMzml };
})();
if (typeof module !== "undefined") module.exports = WatersRaw;
