// @ts-strict
// Desktop app on Windows and Linux: the «Recent files» menu beside «+» in the header of the Files panel (macOS has File > Open Recent). The engine keeps the list (`recent.rs`, `recent_cmd.rs`) and gives only names,
// the number of files, the parent folder's name and a `missing` flag; a click asks it to open the entry again and the files arrive as the stubs of the dialog.
// Page only, loaded by desktop-shim.js inside the app; the site keeps its files in the browser and has no such list.

/** @typedef {{ i: number, token?: string, name: string, n: number, parent: string, folders?: number, kind: "file" | "folder", opened: number, missing: boolean }} RecentView */

const t = (/** @type {string} */ k, /** @type {Record<string, unknown>} */ p = {}) => /** @type {any} */ (window).I18N.t(k, p);

/** the words of an entry: the file name, `N files from <folder>` for a group, `Folder <name>` for a dataset folder @param {RecentView} r */
export const label = r => r.n > 1 ? ((r.folders || 1) > 1 ? t("recent.group.folders", { n: r.n, folders: r.folders }) : t("recent.group", { n: r.n, parent: r.parent })) : r.kind === "folder" ? t("recent.folder", { name: r.name }) : r.name;

/** @param {any} tau window.__TAURI__ @param {(f: { id: number, name: string, size: number }) => File} toFile @param {(files: File[]) => void} give hands the files to the page */
export function mount(tau, toFile, give) {
  if (!tau || !tau.core) return;
  const box = document.createElement("button"), add = document.getElementById("addf"), demo = document.getElementById("demobtn");
  box.id = "recent"; box.type = "button"; box.hidden = true;
  box.setAttribute("aria-haspopup", "menu"); box.setAttribute("aria-expanded", "false");
  box.innerHTML = '<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="8" cy="8" r="6"/><path d="M8 4.5V8l2.5 1.5"/></svg>';
  if (add && !/Macintosh/.test(navigator.userAgent)) add.before(box);
  // The landing may expand examples programmatically. Only a user choice owns the disclosure.
  let seen = false;
  demo?.addEventListener("click", e => { if (e.isTrusted) seen = true; });
  // the texts of the list are not in the first part of the catalog: wait for the rest (I18N.rest is empty once it is in) so no key is asked for too early
  const catalogIn = async () => { for (let i = 0; i < 200 && /** @type {any} */ (window).I18N.rest; i++) await new Promise(r => setTimeout(r, 50)); };
  /** the place `r` has in the engine's list now: opening an entry moves it to the top, so the place it was drawn with can belong to another one. @param {RecentView} r */
  const place = async r => {
    const now = /** @type {RecentView[]} */ (await tau.core.invoke("recent_list")), key = (/** @type {RecentView} */ x) => JSON.stringify([x.name, x.n, x.parent, x.folders, x.kind, x.opened]);
    // Older engines expose labels only. Never guess between indistinguishable entries.
    const matches = now.filter(y => r.token ? y.token === r.token : key(y) === key(r));
    if (matches.length !== 1) throw new Error("no unique entry");
    return matches[0].i;
  };
  /** @returns {Promise<RecentView[]>} */
  const read = async () => { try { return await tau.core.invoke("recent_list"); } catch (_) { return []; } };
  async function draw() {
    await catalogIn();
    const some = (await read()).length > 0;
    box.title = t("recent.title"); box.setAttribute("aria-label", t("recent.title"));
    box.hidden = !some;
    if (some && !seen) {                     // who has opened files before finds the examples folded
      seen = true;
      if (demo?.getAttribute("aria-expanded") === "true") demo.click();
    }
  }
  box.onclick = async () => {
    const bar = /** @type {any} */ (window).BARRA;
    if (box.getAttribute("aria-expanded") === "true") return bar.closeMenu(true);
    const list = await read();
    if (!list.length) return draw();
    bar.openMenu(box, [...list.map(r => ({
      label: label(r), title: new Date(r.opened * 1000).toLocaleDateString(), dis: r.missing ? t("recent.missing") : "",
      fn: async () => {
        try { give((await tau.core.invoke("recent_open", { i: await place(r), token: r.token })).map(toFile)); } catch (_) { /** @type {any} */ (window).toast(t("recent.failed", { name: label(r) })); }
        await draw();
      }
    })), { sep: true }, { label: t("recent.clear"), fn: async () => { await tau.core.invoke("recent_clear"); await draw(); } }]);
  };
  draw();
  // File > Open Recent of the macOS menu: the engine registered the files and sends them like a drop
  if (tau.event && typeof tau.event.listen === "function") tau.event.listen("recent-opened", (/** @type {{ payload?: { id: number, name: string, size: number }[] }} */ ev) => { give(((ev && ev.payload) || []).map(toFile)); draw(); });
  // a drop or a dialog just noted what it opened (`recent_cmd.rs`): the button follows without a change of focus
  if (tau.event && typeof tau.event.listen === "function") tau.event.listen("recent-changed", () => { draw(); });
  addEventListener("focus", draw);          // a file opened from outside or removed meanwhile
  return draw;
}
