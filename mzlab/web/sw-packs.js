// @ts-strict
// Packs of the service worker (loaded by sw.js, which hands over its own functions; the packs are written by tools/site_packs.py; service-worker.md).
// An empty cache takes the files in a few zstd streams, where the modules share their common code (about half the transfer). A file of a
// pack is stored only with the SHA-256 of the manifest; whatever a pack does not give is taken one by one, as without packs.
(/** @type {any} */ (self)).SWPACKS = (/** @type {SwKit} */ kit) => {
  const ZSTD = "static/wasm-lettori/zstd/mzlab_lettori_wasm_bg.wasm";
  /** @type {Record<string, string>} */
  const MIME = { js: "application/javascript; charset=utf-8", json: "application/json; charset=utf-8", css: "text/css; charset=utf-8", html: "text/html; charset=utf-8", svg: "image/svg+xml", wasm: "application/wasm" };
  /** The decoder of the module `zstd`: called without its glue, an ES module that a classic worker cannot import. The view it returns lasts until `libre`. */
  const decodificador = async (/** @type {ArrayBuffer} */ bytes) => {
    const mod = await WebAssembly.compile(bytes);
    /** @type {Record<string, Record<string, () => undefined>>} */
    const imp = {};
    for (const i of WebAssembly.Module.imports(mod)) (imp[i.module] = imp[i.module] || {})[i.name] = () => undefined;     // only the text of an error uses them
    const x = /** @type {any} */ ((await WebAssembly.instantiate(mod, imp)).exports);
    return (/** @type {Uint8Array} */ z, /** @type {number} */ size) => {
      const at = x.__wbindgen_malloc(z.length, 1) >>> 0;
      new Uint8Array(x.memory.buffer).set(z, at);
      const [ptr, n, , bad] = x.zstd_decode(at, z.length, size);
      if (bad || n !== size) throw new Error("pack");
      return { out: new Uint8Array(x.memory.buffer, ptr >>> 0, n), libre: () => x.__wbindgen_free(ptr, n, 1) };
    };
  };
  /** The decoder, from the module `zstd` of the manifest; null when it cannot be had. */
  const decodificadorDe = async (/** @type {Record<string, string>} */ man) => {
    const m = await kit.traerFill(new Request(kit.dirDe(ZSTD)), man[ZSTD]);
    return m.ok ? decodificador(await m.res.arrayBuffer()) : null;
  };
  /** Fills from the packs what is not in `have` (and adds it there). A pack is at most 6 MB unpacked: the decoder holds the worker, and with it the
   * requests of the page, for about 0.05 s a MB on a slow PC, so it runs only when the page is quiet. */
  const llenarPacks = async (/** @type {Cache} */ cache, /** @type {Record<string, string>} */ man, /** @type {Set<string>} */ have) => {
    if (!kit.packs() || (await kit.previas()).length) return;                    // after a deploy most files are copied from the earlier cache
    await kit.quieto();
    const r = await fetch(kit.dirDe("static/packs/index.json"), kit.NC);
    if (!r.ok) return;
    /** @type {Awaited<ReturnType<typeof decodificador>> | null} */
    let dec = null;
    for (const pk of /** @type {{ file: string, sha256: string, files: [string, number][] }[]} */ (await r.json())) {
      const size = pk.files.reduce((s, f) => s + f[1], 0);
      if (pk.files.reduce((s, f) => s + (have.has(kit.dirDe(f[0])) ? 0 : f[1]), 0) * 2 < size) continue;     // mostly here already: one by one is less
      const { res, ok } = await kit.traerFill(new Request(kit.dirDe(pk.file)), pk.sha256);
      if (!ok) continue;
      dec = dec || await decodificadorDe(man);
      if (!dec) return;
      const z = new Uint8Array(await res.arrayBuffer());
      await kit.quieto();
      if (kit.stop()) return;
      const { out, libre } = dec(z, size);
      let at = 0;
      for (const [p, n] of pk.files) {
        const body = out.slice(at, at += n), type = MIME[p.slice(p.lastIndexOf(".") + 1)];
        if (kit.stop()) return;
        if (!type || have.has(kit.dirDe(p))) continue;
        const f = new Response(body, { headers: { "Content-Type": type } });
        if (await kit.shaDe(f) !== man[p]) continue;
        await kit.guardarFill(cache, p, f);
        have.add(kit.dirDe(p));
      }
      libre();
    }
  };
  // The drawing editor in packs (static/packs/draw.json): a quarter less transfer than file by file. The page warms the editor by reading its index.html as
  // data (first-paint.js); that request, which no opening of Draw makes, starts the packs, and the files asked after it wait for theirs.
  const DRAW = "static/vendor/ketcher/";
  /** @type {"" | "travel" | "over"} */
  let drawSt = "";
  /** @type {(() => void)[]} */
  const drawWait = [];          // the requests that wait: each asks the cache again after every pack
  let drawNow = () => {};       // Draw was opened while the packs travel: they are unpacked at once, not when the page is quiet
  const llenarDraw = async (/** @type {Cache} */ cache) => {
    const now = new Promise(r => { drawNow = () => r(undefined); }), man = await kit.manifestoSw();
    if (!man || !kit.packs()) return;
    const r = await fetch(kit.dirDe("static/packs/draw.json"), kit.NC);
    if (!r.ok) return;
    const { sums, packs: list } = /** @type {{ sums: Record<string, string>, packs: { file: string, sha256: string, files: [string, number][] }[] }} */ (await r.json());
    const dec = await decodificadorDe(man);
    if (!dec) return;
    for (const pk of list) {
      const { res, ok } = await kit.traer(new Request(kit.dirDe(pk.file), { priority: "low" }), pk.sha256);
      if (!ok) continue;
      const z = new Uint8Array(await res.arrayBuffer());
      await Promise.race([kit.quieto(), now]);
      const { out, libre } = dec(z, pk.files.reduce((s, f) => s + f[1], 0));
      let at = 0;
      for (const [p, n] of pk.files) {
        const f = new Response(out.slice(at, at += n), { headers: { "Content-Type": MIME[p.slice(p.lastIndexOf(".") + 1)] } });
        if (await kit.shaDe(f) === sums[p]) await kit.guardar(cache, new Request(kit.dirDe(p)), f);
      }
      libre();
      for (const f of drawWait.splice(0)) f();
    }
  };
  /** A file of the editor from its packs: undefined when the network has to give it. */
  const delDraw = async (/** @type {Cache} */ cache, /** @type {Request} */ req) => {
    if (!drawSt && !req.destination && req.url === kit.dirDe(DRAW + "index.html")) {
      drawSt = "travel";
      llenarDraw(cache).catch(err => console.warn("[mzLab] sw: packs of Draw not used", String(err))).then(() => { drawSt = "over"; for (const f of drawWait.splice(0)) f(); });
    }
    if (drawSt !== "travel" || !req.url.startsWith(kit.dirDe(DRAW))) return undefined;
    if (req.destination) drawNow();
    while (drawSt === "travel") {
      const turn = new Promise(r => { drawWait.push(() => r(undefined)); }), hit = await cache.match(req);
      if (hit) return hit;
      await turn;
    }
    return cache.match(req);
  };
  return { llenarPacks, delDraw };
};
