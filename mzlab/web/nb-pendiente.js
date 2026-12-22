// @ts-check
// The notebook write goes page -> engine worker -> IndexedDB, and a reload can kill it half way (the engine busy with a file): the last flush stays
// here, in localStorage, until the engine confirms it (if localStorage refuses it too, nb-non-salvato.js warns until a write lands); the next page load writes it again if it is newer than the stored copy (explore.js nbSave / nbLoad).
const NBP = (() => {
  const KEY = "mzlab.nbpending";
  // View-only choices must not post a possibly stale notebook from another tab.
  // The notebook carries only the opaque slot, never a file name in localStorage.
  const prefix = NOMI.KEY("spectrumPrefs."), epochKey = NOMI.KEY("spectrumEpoch");
  const valid = (/** @type {unknown} */ id) => typeof id === "string" && /^[0-9a-f]{32}$/.test(id);
  const hex = (/** @type {Uint8Array} */ bytes) => Array.from(bytes, b => b.toString(16).padStart(2, "0")).join("");
  let epoch, warned = false, unsafe = false;       // unsafe: a flush had no copy anywhere (nb-non-salvato.js follows it until a write lands)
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
    keep(/** @type {string} */ body) { try { localStorage.setItem(KEY, body); if (unsafe) watch("safe", body); } catch (_) { unsafe = true; watch("lost", body); } },
    /** `body` is in no store: the page says so until a write lands. */
    lost(/** @type {string} */ body) { unsafe = true; watch("lost", body); },
    /** The engine has `body`: nothing to keep any more. */
    done(/** @type {string} */ body) { try { if (localStorage.getItem(KEY) === body) localStorage.removeItem(KEY); } catch (_) { /* nothing */ } if (unsafe) watch("safe", body); },
    /** The same copy as `take` (newer than `stored`, else null) without removing it: the engine boot (lr.js) reopens its files before the notebook is read. */
    peek(/** @type {Record<string, any>} */ stored) {
      try { const raw = localStorage.getItem(KEY), q = raw ? JSON.parse(raw) : null; return q && q._t && q._t > ((stored && stored._t) || 0) ? q : null; } catch (_) { return null; }
    },
    /** The unconfirmed flush of the previous page if it is newer (time stamp `_t`) than the stored notebook `stored`, else null; it is removed either way. */
    take(/** @type {Record<string, any>} */ stored, /** @type {(j: any) => Record<string, any>} */ clean) {
      try {
        const raw = localStorage.getItem(KEY); if (!raw) return null;
        localStorage.removeItem(KEY);
        const q = clean(JSON.parse(raw));
        return q._t && q._t > (stored._t || 0) ? q : null;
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
