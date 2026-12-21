// @ts-check
// Flow (administrator mode): the known background ions of a feature table as the page shows them (column, chip, map filter). The verdict is the `background/1` text of
// table.background, asked once when the table appears: `flow_background` of the `flowstat` .wasm in the page, the native `feat/table` route `background` in the app (the same
// function, the same bytes as `mzlab-cli flow run`). The lists are the file the site serves (`contaminanti.json`) or the one the program embeds. Nothing is removed from the table.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);
  /** @type {Promise<Uint8Array> | null} */ let listP = null;
  const lists = () => listP || (listP = fetch(new URL("static/contaminanti.json", document.baseURI)).then(r => (r.ok ? r.arrayBuffer() : Promise.reject(new Error("contaminanti.json")))).then(b => new Uint8Array(b)).catch(e => { listP = null; throw e; }));
  /** the error of an engine as one line (`{error_key, params}` as text, or an Error with a key) @param {any} e */
  const say = e => {
    let j = null; try { j = JSON.parse(String(e)); } catch (_) { /* not JSON */ }
    const k = (j && j.error_key) || (e && e.key) || "", p = (j && j.params) || (e && e.params) || {};
    return k && G.I18N ? G.I18N.err({ error_key: k, params: p }).message : String((e && e.message) || e);
  };

  /** the tag of the rows of a session (PIPEQC.open): `state()` busy → ready | off, `entry(id)` the `background/1` row or null, `listen(fn)` is called when the state changes
   * @param {any} session */
  F.bgTag = session => {
    /** @type {Map<number, any>} */ const rows = new Map(), subs = /** @type {(() => void)[]} */ ([]);
    let state = "busy", why = "";
    const done = (/** @type {string} */ s, /** @type {string} */ w) => { state = s; why = w; subs.forEach(f => f()); };
    const ask = async () => {
      if (G.MZLAB_DESKTOP) return (await G.ATTRIBUTIO_CORE.pool()).table("background", { samples: session.samples, sha256: session.sha });
      const pool = await F.runners.web.kit.getPool();
      return pool.ident("flowstat", "flow_background", { params: "{}", table: session.bytes, samples: new TextEncoder().encode(session.samples || ""), lists: await lists() });
    };
    // asked after the first paint of the table: the call is a search per row, never a reason to hold the page
    Promise.resolve().then(ask).then(text => { for (const r of JSON.parse(text).rows) rows.set(r.id, r); done("ready", ""); }, e => done("off", say(e)));
    return { state: () => state, why: () => why, entry: (/** @type {number} */ id) => rows.get(id) || null, listen: (/** @type {() => void} */ f) => { subs.push(f); } };
  };
})();
