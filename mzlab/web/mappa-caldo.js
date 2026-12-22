// @ts-check
// The first time a 2D map is opened, each open file builds its per-scan cells (`api/map?warm=1`, one file at a time while the browser is idle): the first map and
// the zooms then read a table, not the peaks. Classic script, loaded before mappa.js, which calls `MAPPA_WARM`; the engine ignores the call where it has no table to build.
// A very long file gives its table in steps (`steps=1`, `mapsteps.rs`): the map fills from the low m/z up while the engine also serves other requests (`MAPPA_PARTI`).
(() => {
  let started = false;
  const idle = () => new Promise(ok => (/** @type {any} */ (window).requestIdleCallback ? /** @type {any} */ (window).requestIdleCallback(ok, { timeout: 4000 }) : setTimeout(ok, 500)));
  /** @type {any} */ (window).MAPPA_WARM = async function () {
    if (started || /** @type {any} */ (window).LEGGERA?.on()) return; started = true;      // Light mode: each map reads its own table when drawn
    await idle();
    for (const f of ((typeof E !== "undefined" && E && E.files) || []).slice()) {
      if (!f || f.lv === "pda") continue;
      await idle();
      try { while ((await (await fetch(`api/map?k=${f.k}&level=${f.lv || 1}&warm=1&steps=1`)).json()).share) await idle(); } catch (e) { /* the map asks for the table itself */ }
    }
  };

  // key of a map being read -> its last part and the panels that show it
  /** @typedef {{ part: any, on: Set<(part: any) => void> }} Going */
  const going = /** @type {Map<string, Going>} */ (new Map());
  const at = (/** @type {string} */ key) => { let e = going.get(key); if (!e) going.set(key, e = { part: null, on: new Set() }); return e; };
  /** @type {any} */ (window).MAPPA_PARTI = {
    // the whole answer of `url`; each part on the way goes to the panels that watch `key`
    async read(/** @type {string} */ key, /** @type {string} */ url, /** @type {(u: string) => Promise<any>} */ ask) {
      try {
        for (;;) {
          const j = await ask(url + "&steps=1"); if (!j.share) return j;
          const e = at(key); e.part = j; e.on.forEach(f => f(j));
        }
      } finally { going.delete(key); }
    },
    // `run` while panel `p` shows the parts of `key`: the image and the axes, no reading under the cursor, and the share read so far in the note
    async show(/** @type {any} */ p, /** @type {string} */ key, /** @type {Promise<any>} */ run, /** @type {(j: any) => void} */ paint) {
      // the note of a slow drawing appears after half a second (`withWait`): a part that comes before is written when it is there
      const note = (/** @type {any} */ j, again = true) => {
        const w = p.el.querySelector(".mapwait"); if (!w) { if (again) setTimeout(() => { if (e.part === j) note(j, false); }, 600); return; }
        const n = w.querySelector("span") || w.appendChild(document.createElement("span")); n.setAttribute("aria-hidden", "true"); n.textContent = ` ${Math.round(j.share * 100)}%`;
      };
      const e = at(key), f = (/** @type {any} */ j) => { if (p._part === key) { paint(j); note(j); } };
      p._part = key;                                                      // a newer drawing of the panel, of another file, takes it over
      e.on.add(f); if (e.part) f(e.part);
      try { return await run; } finally { e.on.delete(f); if (!e.on.size && !e.part) going.delete(key); }
    }
  };
})();
