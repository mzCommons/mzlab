// @ts-strict
// Lazy (loadScript("file-functions.js")) from the context menu of a file (lista-file-menu.js): how each function of a Waters file is read, lock mass or scans of the sample (MS2, or MS1 beside the main survey), and the
// user's choice of the other reading (and, for a file whose reader corrects the m/z by a lock mass, that correction on or off, `api/lock-mass`) (`api/functions`, lr-functions.js, docs/agenti/functions.md). The automatic reading stays marked beside the one in use.
/** @typedef {"lock" | "ms1" | "ms2"} Read */
/** @typedef {{ function: string, scans: number, level: 1 | 2, auto: Read, read: Read, by_user: boolean }} Fun */
const FILEFUN = (() => {
  const held = /** @type {WeakMap<any, Fun[]>} */ (new WeakMap());      // a file of the list -> its functions, asked once (the list is made again when a file is loaded again)
  const word = (/** @type {string} */ r) => I18N.t(r === "lock" ? "files.fun.lock" : r === "ms1" ? "files.fun.ms1" : "files.fun.ms2");
  /** A Full Scan with a lock mass, or made of several functions (the names the engine gives, scan_names). @param {any} f */
  const several = f => (f.scan_names || []).some((/** @type {string} */ n) => n === "Lock mass" || / \(functions /.test(n));
  /** Files with a function that can be a lock mass: any other is not asked for. @param {any} f */
  const may = f => !!f.lock_mass || /\.mzml$/i.test(fileBase(f.file)) && (!!f.functions || Array.isArray(f.acq) && (f.acq.includes("LOCK") || f.acq.includes("DIA") || several(f)));

  /** @param {string} name @param {Fun[]} list @param {Fun} fun @param {Read} read */
  async function choose(name, list, fun, read) {
    if (fun.read === read) return;
    const set = list.map(x => ({ ...x, read: x === fun ? read : x.read })).filter(x => x.read !== x.auto).map(x => `${x.function}=${x.read}`).join(",");
    try {
      await post("api/functions", { name, set });
      E.key = "";      // the same names can stand for other facts: the list is made again
      await bootSession();
      toast(I18N.t(read === fun.auto ? "files.fun.back" : "files.fun.done", { n: fun.function, r: word(read) }));
    } catch (e) { toast(String(/** @type {any} */ (e)?.message || e)); }
  }

  /** The lock mass correction of the reader (a Waters UNIFI package): left out, or back. The file is read again. @param {string} name @param {boolean} off */
  async function correct(name, off) {
    toast(I18N.t("files.lock.wait"));
    try {
      await post("api/lock-mass", { name, off });
      E.key = "";
      await bootSession();
      toast(I18N.t(off ? "files.lock.off" : "files.lock.on"));
    } catch (e) { toast(String(/** @type {any} */ (e)?.message || e)); }
  }

  /** The entry of the menu of the file `f`; [] when it has no function to correct. @param {any} f */
  async function entry(f) {
    const name = fileBase(f.file);
    if (!may(f)) return [];
    try { if (!held.has(f)) held.set(f, (await J("api/functions?name=" + encodeURIComponent(name))).functions); } catch (_) { return []; }
    const list = held.get(f) || [];
    const lock = f.lock_mass ? [{ name: I18N.t("files.lock.row"), check: f.lock_mass !== "off", run: () => correct(name, f.lock_mass !== "off") }] : [];
    if (!list.length && !lock.length) return [];
    return [{ label: I18N.t("files.fun.menu"), sub: () => [...list.flatMap((x, i) => [
      ...(i ? [{ sep: true }] : []),
      ...(/** @type {Read[]} */ ([x.level === 1 ? "ms1" : "ms2", "lock"])).map(r => ({
        name: I18N.t(r === x.auto ? "files.fun.auto" : "files.fun.row", { n: x.function, r: word(r) }), check: x.read === r, run: () => choose(name, list, x, r),
      })),
    ]), ...(lock.length && list.length ? [{ sep: true }] : []), ...lock] }];
  }
  return { entry, may };
})();
window.FILEFUN = FILEFUN;
