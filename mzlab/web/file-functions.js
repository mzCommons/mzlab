// @ts-strict
// Lazy (loadScript("file-functions.js")) from the context menu of a file (lista-file-menu.js): how each function of a Waters file is read, lock mass or MS2, and the
// user's choice of the other reading (`api/functions`, lr-functions.js, docs/agenti/functions.md). The automatic reading stays marked beside the one in use.
/** @typedef {{ function: string, scans: number, auto: "lock" | "ms2", read: "lock" | "ms2", by_user: boolean }} Fun */
const FILEFUN = (() => {
  const held = /** @type {WeakMap<any, Fun[]>} */ (new WeakMap());      // a file of the list -> its functions, asked once (the list is made again when a file is loaded again)
  const word = (/** @type {string} */ r) => I18N.t(r === "lock" ? "files.fun.lock" : "files.fun.ms2");
  /** Files with a function that can be a lock mass: any other is not asked for. @param {any} f */
  const may = f => /\.mzml$/i.test(fileBase(f.file)) && (!!f.functions || Array.isArray(f.acq) && (f.acq.includes("LOCK") || f.acq.includes("DIA")));

  /** @param {string} name @param {Fun[]} list @param {Fun} fun @param {"lock" | "ms2"} read */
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

  /** The entry of the menu of the file `f`; [] when it has no function to correct. @param {any} f */
  async function entry(f) {
    const name = fileBase(f.file);
    if (!may(f)) return [];
    try { if (!held.has(f)) held.set(f, (await J("api/functions?name=" + encodeURIComponent(name))).functions); } catch (_) { return []; }
    const list = held.get(f) || [];
    if (!list.length) return [];
    return [{ label: I18N.t("files.fun.menu"), sub: () => list.flatMap((x, i) => [
      ...(i ? [{ sep: true }] : []),
      ...(/** @type {("ms2" | "lock")[]} */ (["ms2", "lock"])).map(r => ({
        name: I18N.t(r === x.auto ? "files.fun.auto" : "files.fun.row", { n: x.function, r: word(r) }), check: x.read === r, run: () => choose(name, list, x, r),
      })),
    ]) }];
  }
  return { entry, may };
})();
window.FILEFUN = FILEFUN;
