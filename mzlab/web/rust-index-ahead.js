// @ts-check
// @ts-strict
// Index ahead (site only): a sample ticked in the «Choose samples» dialog gets its `.mzidx` built while the dialog is open, right after its copy (rust-prefetch.js), under a name that
// does not depend on the final selection (`nat~<key>~<id>~pre`; the stub name does, through `wiffName`/`sample_labels`). The index bytes do not depend on that name either
// (the source of the index is named after the members, `upload::set_name`), so «Open selected» only MOVES the file to the final name (`adopt`, ARCH.promote: no copy, no second read or index).
// The index is opened in an engine slot of a neutral name too (`slots`, rust-worker.js: open_index + native_attach), so the opening only RENAMES that slot to the final name and finds the index open.
// Untick and X cancel the build, close the slot and remove the file. The app and the CLI read in place and have nothing to build ahead.

/** the identity of an index: what makes two stubs the same sample of the same stores (the name of the list entry is not part of it) @param {any} st */
export const sigOf = st => JSON.stringify([st.ds, st.c, st.id, !!st.centroid, st.members.map((/** @type {any} */ m) => [m.name, m.store, m.size, m.mtime || 0])]);

/**
 * @param {{ ARCH: any, pool: () => any, conf: () => { cap: number, budget: number | undefined, isolated: boolean }, taken: Map<string, string[]>, lateJob: (job: any, isolated: boolean) => Promise<any>, storeOf: (nat: any, x: any) => string, prefix: string, magic: string, slots?: { open: (name: string, st: any, file: any) => Promise<boolean>, rename: (name: string, to: string, file: any) => boolean, close: (name: string) => Promise<void> | void } }} d
 * `slots` (the engine worker): `open(name, st, file)` opens the index file `idx/<name>.mzidx` in a slot named `name` and attaches the stub `st` to it (true when it is open; it may throw, e.g. memory refused),
 * `rename(name, to, file)` makes that slot the one of the final name `to` (`file`: the moved index; false when the slot is gone), `close(name)` frees it (idempotent).
 */
export function createIndexAhead({ ARCH, pool, conf, taken, lateJob, storeOf, prefix, magic, slots }) {
  /** @typedef {{ name: string, sig: string, state: "copy" | "index", cut: boolean, opened: boolean, job: Promise<{ missing: number, cause: string, short: number } | null>, settle: (v: any) => void }} Ahead */
  const rows = /** @type {Map<string, Ahead>} */ (new Map());         // `key#id` -> the index being built or built (from the start of the copy, so an opening in the copy phase finds it)
  const stats = { built: 0, adopted: 0, missed: 0, atOpen: 0, opened: 0, rebound: 0 };                    // read by the test hook `natstats`
  const files = (/** @type {string} */ n) => [n + ".mzidx", n + ".mzidx.part", n + ".mzidx.sp.part"];
  const wipe = async (/** @type {string} */ n) => { for (const f of files(n)) await ARCH.remove("idx", f).catch(() => {}); };

  /** a sample starts its copy: its row exists from now on, in the copy phase */
  function begin(/** @type {string} */ key, /** @type {number} */ id) {
    let settle = /** @type {(v: any) => void} */ (() => {});
    const job = /** @type {Ahead["job"]} */ (new Promise(r => { settle = r; }));
    rows.set(key + "#" + id, { name: prefix + key + "~" + id + "~pre", sig: "", state: "copy", cut: false, opened: false, job, settle });
  }
  /** the copy ended without an index (failed, stopped): a row still in the copy phase goes */
  function abort(/** @type {string} */ tag) {
    const row = rows.get(tag);
    if (row && row.state === "copy") { rows.delete(tag); row.settle(null); }
  }

  /** builds the index of sample `id` (position `c`) whose stores are in place; `tell(f)` 0..1; resolves true when the file is there, false when it was cut, refused or failed (Open then builds as it always did) */
  async function build(/** @type {any} */ nat, /** @type {number} */ c, /** @type {number} */ id, /** @type {(f: number) => void} */ tell) {
    const tag = nat.key + "#" + id, row = rows.get(tag);
    if (!row || row.cut) return false;                               // the opening took the sample during its copy (`adopt`) or it was unticked
    const name = row.name;
    const members = nat.members.map((/** @type {any} */ x) => { const store = storeOf(nat, x), o = taken.get(store); return { name: x.name, store, size: x.blob.size, mtime: x.blob.lastModified || 0, ...(o ? { sha256: o[0], sha1: o[1], probe: o[2] } : {}) }; });
    const got = await Promise.all(members.map((/** @type {any} */ m) => ARCH.get("files", m.store)));
    if (row.cut || got.some((/** @type {any} */ f, /** @type {number} */ i) => !f || f.size !== members[i].size)) { if (rows.get(tag) === row) rows.delete(tag); row.settle(null); return false; }
    const st = { mzlab: magic, ds: nat.key, c, id, centroid: false, members, size: members.reduce((/** @type {number} */ a, /** @type {any} */ m) => a + m.size, 0), dim: null };
    row.sig = sigOf(st); row.state = "index";
    row.settle((async () => {
      const k = conf(), part = name + ".mzidx.part";
      await wipe(name);
      const job = await lateJob({ st, files: got }, k.isolated);
      if (row.cut) return null;
      const res = await pool().build({ name, nat: job, part, cap: k.cap, budget: k.budget, onProgress: (/** @type {any} */ p) => tell(Math.min(1, p.frac || 0)) });
      if (!res.ok || row.cut) { await wipe(name); return null; }
      const f = await ARCH.promote("idx", part, name + ".mzidx");
      stats.built++;
      // open it in the engine now (the dialog never waits: this runs in the copy-gate slot of the sample); a refusal (memory) leaves the file and the opening does what it always did
      if (slots && !row.cut) { try { if (await slots.open(name, st, f)) { row.opened = true; stats.opened++; } } catch (_) { await slots.close(name); } }
      return { missing: (res.stats && res.stats.missing) || 0, cause: (res.stats && res.stats.cause) || "", short: (res.stats && res.stats.short) || 0, told: res.told };
    })().catch(async () => { await gone(name); return null; }));
    return !!(await row.job);
  }

  /** stops the build of sample `tag` (`key#id`) and removes its file; resolves when it is gone */
  async function drop(/** @type {string} */ tag) {
    const row = rows.get(tag);
    if (!row) return;
    row.cut = true; rows.delete(tag);
    if (row.state === "copy") row.settle(null); else pool().cancel(row.name);
    await row.job; await gone(row.name);
  }
  /** the file and the slot of a neutral name go */
  async function gone(/** @type {string} */ name) { if (slots) await slots.close(name); await wipe(name); }

  return {
    begin, abort, build, drop, stats,
    /** the tags (`key#id`) being built or built, of dataset `key` */
    tags: (/** @type {string} */ key) => [...rows.keys()].filter(t => t.startsWith(key + "#")),
    /** stops (without waiting) the builds of `tags`: an unticked sample must not wait for a long build */
    cancel: (/** @type {string[]} */ tags) => { for (const t of tags) { const r = rows.get(t); if (r) { r.cut = true; if (r.state === "index") pool().cancel(r.name); } } },
    /** the stub `st` of the final name is written: when its index was built ahead (waiting for one still running) it moves to `name` and its statistics come back, else null (the index is built now) */
    async adopt(/** @type {string} */ name, /** @type {any} */ st) {
      const tag = st.ds + "#" + st.id, row = rows.get(tag);
      if (!row) { stats.missed++; return null; }
      if (row.state === "copy") { row.cut = true; rows.delete(tag); row.settle(null); stats.missed++; return null; }      // the opening came during the copy: it indexes by itself, nothing is built ahead behind it
      if (row.sig !== sigOf(st)) { stats.missed++; await drop(tag); return null; }
      const o = await row.job;
      rows.delete(tag);
      if (!o || !(await ARCH.get("idx", row.name + ".mzidx"))) { stats.missed++; await gone(row.name); return null; }
      let moved; try { moved = await ARCH.promote("idx", row.name + ".mzidx", name + ".mzidx"); } catch (_) { stats.missed++; await gone(row.name); return null; }      // the move failed (storage full, name taken): the opening indexes by itself
      if (row.opened && slots) { if (slots.rename(row.name, name, moved)) stats.rebound++; else await slots.close(row.name); }      // the slot follows the file: the opening finds the index open
      stats.adopted++;
      return o;
    },
  };
}
