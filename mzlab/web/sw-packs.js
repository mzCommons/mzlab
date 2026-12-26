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
    return (/** @type {Uint8Array} */ z, /** @type {number} */ size, /** @type {Uint8Array[]} */ prefix = []) => {
      const parts = prefix.length ? [z.subarray(0, HEAD), ...prefix.flatMap(stored), z.subarray(HEAD)] : [z];
      const before = prefix.reduce((s, b) => s + b.length, 0), len = parts.reduce((s, b) => s + b.length, 0);
      let at = x.__wbindgen_malloc(len, 1) >>> 0;
      const from = at, mem = new Uint8Array(x.memory.buffer);
      for (const b of parts) { mem.set(b, at); at += b.length; }
      const [ptr, n, , bad] = x.zstd_decode(from, len, before + size);
      if (bad || n !== before + size) throw new Error("pack");
      return { out: new Uint8Array(x.memory.buffer, (ptr >>> 0) + before, size), libre: () => x.__wbindgen_free(ptr, n, 1) };
    };
  };
  // A pack with a `prefix` holds the frame header and only the blocks that come after those files (tools/site_packs.py): they go in between as stored blocks.
  const HEAD = 6, BLOCK = 1 << 17;
  /** `b` in stored zstd blocks. @returns {Uint8Array[]} */
  const stored = (/** @type {Uint8Array} */ b) => {
    const out = [];
    for (let i = 0; i < b.length; i += BLOCK) {
      const part = b.subarray(i, i + BLOCK), h = part.length << 3;
      out.push(new Uint8Array([h & 255, h >> 8 & 255, h >> 16]), part);
    }
    return out;
  };
  /** The decoder, from the module `zstd` of the manifest; null when it cannot be had. */
  const decodificadorDe = async (/** @type {Record<string, string>} */ man, /** @type {Cache | null} */ cache = null) => {
    const hit = cache && await cache.match(kit.dirDe(ZSTD)), m = hit ? { res: hit, ok: true } : await kit.traerFill(new Request(kit.dirDe(ZSTD)), man[ZSTD]);
    return m.ok ? decodificador(await m.res.arrayBuffer()) : null;
  };
  /** The scripts the page ran from the start-up packs (tools/startup_packs.py), stored as the files they are too: they are in the cache already. */
  const llenarInicio = async (/** @type {Cache} */ cache, /** @type {Record<string, string>} */ man, /** @type {Set<string>} */ have) => {
    for (const p of Object.keys(man)) {
      const hit = p.startsWith("static/startup-pack-") && have.has(kit.dirDe(p)) && await cache.match(new Request(kit.dirDe(p)));
      if (!hit) continue;
      for (const [name, text] of /** @type {[string, string][]} */ (await hit.json())) {
        const q = "static/" + name, f = new Response(text.replace(/\n\/\/# sourceURL=[^\n]*\n$/, ""), { headers: { "Content-Type": MIME.js } });
        if (kit.stop()) return;
        if (have.has(kit.dirDe(q)) || await kit.shaDe(f) !== man[q]) continue;
        await kit.guardarFill(cache, q, f);
        have.add(kit.dirDe(q));
      }
    }
  };
  /** The bytes of a file the pack starts from: from the cache, else from the network (it belongs in the cache anyway). */
  const deCache = async (/** @type {Cache} */ cache, /** @type {string} */ p, /** @type {Record<string, string>} */ man, /** @type {Set<string>} */ have) => {
    const req = new Request(kit.dirDe(p)), hit = await cache.match(req);
    if (hit) return new Uint8Array(await hit.arrayBuffer());
    const { res, ok } = await kit.traerFill(req, man[p]);
    if (!ok) return null;
    await kit.guardarFill(cache, p, res.clone());
    have.add(req.url);
    return new Uint8Array(await res.arrayBuffer());
  };
  /** After a deploy: a file that did not change is copied from the earlier caches. A module that did comes as its difference from the copy there, when the
   * site has one for those bytes (`delta.json`: a pack of one file whose prefix is that copy); else, or if it is wrong, it is left to the packs. */
  const llenarPrevias = async (/** @type {Cache} */ cache, /** @type {Record<string, string>} */ man, /** @type {Set<string>} */ have, /** @type {string[]} */ todo, /** @type {string[]} */ names) => {
    const queue = todo.filter(p => !have.has(kit.dirDe(p))), changed = /** @type {string[]} */ ([]);
    const put = async (/** @type {string} */ p, /** @type {Response} */ f) => { await kit.guardarFill(cache, p, f); have.add(kit.dirDe(p)); };
    await Promise.all(Array.from({ length: 6 }, async () => {
      for (let p = queue.pop(); p !== undefined && !kit.stop(); p = queue.pop()) {
        const prev = await kit.heredado(new Request(kit.dirDe(p)), man[p]);
        if (prev) await put(p, prev); else if (p.endsWith(".wasm")) changed.push(p);
      }
    }));
    const r = changed.length ? await fetch(kit.dirDe("static/packs/delta.json"), kit.NC) : null;
    if (!r?.ok) return;
    const delta = /** @type {Record<string, { size: number, from: Record<string, [string, string]> }>} */ (await r.json());
    /** @type {Awaited<ReturnType<typeof decodificadorDe>>} */
    let dec = null;
    for (const p of changed.sort()) for (const n of delta[p] ? names : []) {
      try {
        // the page has just taken some from the network while the earlier worker was active: the browser still holds those
        const near = await fetch(new Request(kit.dirDe(p), { mode: "same-origin" }), { cache: "only-if-cached" }).catch(() => null);
        if (near?.ok && await kit.shaDe(near) === man[p]) { await put(p, near); break; }
        const hit = await caches.match(kit.dirDe(p), { cacheName: n }), way = hit && delta[p].from[await kit.shaDe(hit)];
        if (!hit || !way) continue;
        const { res, ok } = await kit.traerFill(new Request(kit.dirDe(way[0])), way[1]);
        dec = dec || await decodificadorDe(man, cache);
        if (!ok || !dec) continue;
        const z = new Uint8Array(await res.arrayBuffer()), before = new Uint8Array(await hit.arrayBuffer());
        await kit.quieto();
        if (kit.stop()) return;
        const { out, libre } = dec(z, delta[p].size, [before]), f = new Response(out.slice(), { headers: { "Content-Type": MIME.wasm } });
        libre();
        if (await kit.shaDe(f) !== man[p]) continue;
        await put(p, f);
        break;
      } catch (err) { dec = null; console.warn("[mzLab] sw: difference not used", p, String(err)); }      // a decoder that failed is not used again
    }
  };
  /** Fills from the packs what is not in `have` (and adds it there). A pack is at most 4 MB unpacked: the decoder holds the worker, and with it the
   * requests of the page, for about 0.05 s a MB on a slow PC, so it runs only when the page is quiet. */
  const llenarPacks = async (/** @type {Cache} */ cache, /** @type {Record<string, string>} */ man, /** @type {Set<string>} */ have, /** @type {string[]} */ todo) => {
    if (!kit.packs()) return;
    await kit.quieto();
    await llenarInicio(cache, man, have);
    const names = await kit.previas();
    if (names.length) await llenarPrevias(cache, man, have, todo, names).catch(err => console.warn("[mzLab] sw: earlier copies not used", String(err)));
    if (kit.stop() || !todo.some(p => MIME[p.slice(p.lastIndexOf(".") + 1)] && !have.has(kit.dirDe(p)))) return;
    const r = await fetch(kit.dirDe("static/packs/index.json"), kit.NC);
    if (!r.ok) return;
    /** @type {Awaited<ReturnType<typeof decodificador>> | null} */
    let dec = null;
    for (const pk of /** @type {{ file: string, sha256: string, files: [string, number][], prefix?: [string, number][] }[]} */ (await r.json())) {
      const size = pk.files.reduce((s, f) => s + f[1], 0);
      if (pk.files.reduce((s, f) => s + (have.has(kit.dirDe(f[0])) ? 0 : f[1]), 0) * 2 < size) continue;     // mostly here already: one by one is less
      const { res, ok } = await kit.traerFill(new Request(kit.dirDe(pk.file)), pk.sha256);
      if (!ok) continue;
      dec = dec || await decodificadorDe(man, cache);
      if (!dec) return;
      const z = new Uint8Array(await res.arrayBuffer()), prefix = [];
      for (const [p] of pk.prefix || []) prefix.push(await deCache(cache, p, man, have));
      await kit.quieto();
      if (kit.stop()) return;
      if (prefix.includes(null)) continue;
      const { out, libre } = dec(z, size, /** @type {Uint8Array[]} */ (prefix));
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
  /** The answer for a text file of the site whose text is at hand. */
  const texto = (/** @type {string} */ p, /** @type {string} */ t) => new Response(t, { headers: { "Content-Type": MIME[p.slice(p.lastIndexOf(".") + 1)] } });
  return { llenarPacks, delDraw, texto };
};
