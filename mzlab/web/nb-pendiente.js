// @ts-check
// The notebook write goes page -> engine worker -> IndexedDB, and a reload can kill it half way (the engine busy with a file): the last flush stays
// here, in localStorage, until the engine confirms it (if localStorage refuses it too, nb-non-salvato.js warns until a write lands); the next page load writes it again if it is newer than the stored copy (explore.js nbSave / nbLoad).
// Two copies of the notebook are joined field by field: `_f` holds the date of the last change of each field, the later one wins. So a write that never arrived, or one that
// another tab covered while both saved, gives back its own fields and touches no other. A notebook without `_f` (older version, or a reset) has one date for all, `_t`.
const NBLWW = {
  /** @param {Record<string, any>} nb @param {string} k @returns {number} */
  at: (nb, k) => (nb._f ? nb._f[k] ?? nb._f["*"] : nb._t) || 0,
  /** The dates of `nb` with the fields `ks` changed now. @param {Record<string, any>} nb @param {string[]} ks @param {number} now */
  stamp: (nb, ks, now) => ({ ...(nb._f || { "*": nb._t || 0 }), ...Object.fromEntries(ks.map(k => [k, now])) }),
  /** The fields that `q` changed after `stored` did. @param {Record<string, any>} stored @param {Record<string, any>} q @returns {string[]} */
  later: (stored, q) => Object.keys(q._f || {}).filter(k => k !== "*" && q._f[k] > NBLWW.at(stored, k)),
  /** `stored` with the later fields of `q`, or null when there is none. @param {Record<string, any>} stored @param {Record<string, any>} q @returns {Record<string, any> | null} */
  join(stored, q) {
    if (!q._f) return q._t && q._t > (stored._t || 0) ? q : null;
    const ks = NBLWW.later(stored, q); if (!ks.length) return null;
    const out = { ...stored, _v: q._v, _t: Math.max(q._t || 0, stored._t || 0), _f: NBLWW.stamp(stored, [], 0) };
    for (const k of ks) { if (k in q) out[k] = q[k]; else delete out[k]; out._f[k] = q._f[k]; }
    return out;
  },
};
const NBP = (() => {
  const KEY = "mzlab.nbpending";
  // View-only choices must not post a possibly stale notebook from another tab.
  // The notebook carries only the opaque slot, never a file name in localStorage.
  const prefix = NOMI.KEY("spectrumPrefs."), epochKey = NOMI.KEY("spectrumEpoch");
  const valid = (/** @type {unknown} */ id) => typeof id === "string" && /^[0-9a-f]{32}$/.test(id);
  const hex = (/** @type {Uint8Array} */ bytes) => Array.from(bytes, b => b.toString(16).padStart(2, "0")).join("");
  let own = "", epoch, warned = false, unsafe = false;       // unsafe: a flush had no copy anywhere (nb-non-salvato.js follows it until a write lands)
  const watch = (/** @type {"lost"|"safe"} */ op, /** @type {string} */ body) => { try { /** @type {any} */ (window).NBL?.[op](body); } catch (_) { /* the page without the notice: as before */ } };       // NBL: nb-non-salvato.js, loaded with errori.js
  try { epoch = localStorage.getItem(epochKey); } catch (_) { /* private mode */ }
  // An all-storage reset in a different tab also invalidates a tab opened before the first Files reset.
  if (typeof window !== "undefined") window.addEventListener("storage", e => { if (e.key === null && e.storageArea === localStorage) epoch = undefined; });
  function slot(/** @type {Record<string, any>} */ panel) {
    if (!valid(panel.spectrumSlot)) panel.spectrumSlot = hex(crypto.getRandomValues(new Uint8Array(16)));
    return panel.spectrumSlot;
  }
  function read(/** @type {string} */ name) {
    try { return JSON.parse(localStorage.getItem(name) || "null"); } catch (_) { return null; }
  }
  return {
    slot,
    cleanRows: cleanNotebookRows,
    adoptEpoch() { try { epoch = localStorage.getItem(epochKey); } catch (_) { /* private mode */ } },
    // Two tabs opening the same legacy revision must independently choose the same slot.
    async legacySlots(/** @type {Record<string, any>} */ nb) {
      await Promise.all((nb.ui?.panels || []).map(async (/** @type {Record<string, any>} */ p, /** @type {number} */ i) => {
        if (p?.type !== "spec" || p.uv || valid(p.spectrumSlot)) return;
        try {
          const key = new TextEncoder().encode(JSON.stringify([nb._v, nb._t, i]));
          p.spectrumSlot = hex(new Uint8Array(await crypto.subtle.digest("SHA-256", key), 0, 16));
        } catch (_) { slot(p); }
      }));
    },
    /** No shared read/modify/write: independent tabs can edit different panels or groups. */
    rememberSpectrum(/** @type {Record<string, any>} */ p, /** @type {"view"|"filter"} */ group) {
      try {
        if (epoch !== localStorage.getItem(epochKey)) return;
        const name = prefix + slot(p) + "." + group;
        const fresh = localStorage.getItem(name) === null;
        const value = group === "view" ? p.spectrumView : p.spectrumFilter;
        localStorage.setItem(name, JSON.stringify({at:Date.now(), epoch, value}));
        if (fresh) trimSpectrumPrefs(prefix, read);
      } catch (_) {
        if (!warned && typeof toast === "function") toast(I18N.t("error.generic", {detail:I18N.t("tabp.title")}));
        warned = true;
      }
    },
    restoreSpectrum(/** @type {Record<string, any>} */ panel) {
      if (panel?.type !== "spec" || panel.uv || !valid(panel.spectrumSlot)) return panel;
      const base = prefix + panel.spectrumSlot;
      // A stale tab may finish setItem after another tab has removed the keys.
      const view = read(base + ".view"), filter = read(base + ".filter");
      try {
        const current = localStorage.getItem(epochKey);
        return {...panel, spectrumView:view?.epoch === current ? view.value : undefined,
          spectrumFilter:filter?.epoch === current ? filter.value : undefined};
      } catch (_) { return panel; }
    },
    /** Keeps `body` (the JSON of the notebook just sent) until the engine says it has it. */
    // private mode or full storage: the engine write alone, and the page says so while it is not confirmed
    keep(/** @type {string} */ body) { own = body; try { localStorage.setItem(KEY, body); if (unsafe) watch("safe", body); } catch (_) { unsafe = true; watch("lost", body); } },
    /** `body` is in no store: the page says so until a write lands. */
    lost(/** @type {string} */ body) { unsafe = true; watch("lost", body); },
    /** The engine refused `body`. On a full disk WebKit takes the copy and drops it a moment later, without an error: look again before trusting it. */
    refused(/** @type {string} */ body) { setTimeout(() => { try { if (own === body && localStorage.getItem(KEY) === null) this.lost(body); } catch (_) { this.lost(body); } }, 1000); },
    /** The engine has `body`: nothing to keep any more. */
    done(/** @type {string} */ body) { try { if (localStorage.getItem(KEY) === body) localStorage.removeItem(KEY); } catch (_) { /* nothing */ } if (unsafe) watch("safe", body); },
    /** The same copy as `take` without removing it: the engine boot (lr.js) reopens its files before the notebook is read, and a save of another tab carries it (explore.js nbSave; the copy of this page itself does not count). */
    peek(/** @type {Record<string, any>} */ stored) {
      try { const raw = localStorage.getItem(KEY), q = raw && raw !== own ? JSON.parse(raw) : null; return q && NBLWW.join(stored || {}, q); } catch (_) { return null; }
    },
    /** The stored notebook `stored` with what the unconfirmed flush of a closed page changed after it, else null; the flush is removed either way. */
    take(/** @type {Record<string, any>} */ stored, /** @type {(j: any) => Record<string, any>} */ clean) {
      try {
        const raw = localStorage.getItem(KEY); if (!raw) return null;
        localStorage.removeItem(KEY);
        return NBLWW.join(stored, clean(JSON.parse(raw)));
      } catch (_) { return null; }
    },
  };
})();

// Only scan when a new key appears. Retain both groups for the last 128 panels.
function trimSpectrumPrefs(/** @type {string} */ prefix, /** @type {(name:string) => any} */ read) {
  const keys = Object.keys(localStorage).filter(k => k.startsWith(prefix));
  if (keys.length <= 128) return;
  const latest = new Map();
  for (const k of keys) {
    const id = k.slice(prefix.length, prefix.length + 32);
    latest.set(id, Math.max(latest.get(id) || 0, Number(read(k)?.at) || 0));
  }
  const drop = new Set([...latest].sort((a,b) => b[1] - a[1]).slice(128).map(([id]) => id));
  for (const k of keys) if (drop.has(k.slice(prefix.length, prefix.length + 32))) localStorage.removeItem(k);
}

/** Recover readable notebook records without shifting a saved selection or a link onto another record. */
function cleanNotebookRows(/** @type {Record<string, any>} */ ui) {
  const files = Array.isArray(ui.files) ? ui.files : [];
  const fileRow = (/** @type {any} */ f) => typeof f?.file === "string";
  ui.files = files.filter(fileRow);
  const damaged = files.length !== ui.files.length;
  if (damaged) ui.cur = Math.max(0, ui.files.indexOf(files[ui.cur]));
  const away = ui.away;
  if (Array.isArray(away?.files)) away.files = away.files.filter(fileRow);
  // Panel links count the open panels followed by those waiting for missing files.
  const open = Array.isArray(ui.panels) ? ui.panels : [], waiting = Array.isArray(away?.panels) ? away.panels : [];
  const panelRow = (/** @type {any} */ p) => typeof p?.type === "string";
  ui.panels = open.filter(panelRow);
  if (damaged) {
    const names = files.map(f => fileRow(f) ? f.file : "");
    for (const p of ui.panels) p.names ??= names;
  }
  const kept = waiting.filter(panelRow);
  if (waiting.length) away.panels = kept;
  if (open.length === ui.panels.length && waiting.length === kept.length) return;
  const positions = new Map();
  [...open, ...waiting].forEach((p, i) => { if (panelRow(p)) positions.set(i, positions.size); });
  for (const p of [...ui.panels, ...kept]) {
    for (const key of PANEL_REL) if (p[key] != null && p[key] >= 0) p[key] = positions.get(p[key]) ?? -1;
  }
}
