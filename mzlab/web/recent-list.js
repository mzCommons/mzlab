// @ts-strict
// Desktop app: the «Recent» list before the examples on the start page. The engine keeps the list (`recent.rs`, `recent_cmd.rs`) and gives only names,
// the number of files, the parent folder's name and a `missing` flag; a click asks it to open the entry again and the files arrive as the stubs of the dialog.
// Page only, loaded by desktop-shim.js inside the app; the site keeps its files in the browser and has no such list.

/** @typedef {{ i: number, name: string, n: number, parent: string, folders?: number, kind: "file" | "folder", opened: number, missing: boolean }} RecentView */

const t = (/** @type {string} */ k, /** @type {Record<string, unknown>} */ p = {}) => /** @type {any} */ (window).I18N.t(k, p);

/** the words of an entry: the file name, `N files from <folder>` for a group, `Folder <name>` for a dataset folder @param {RecentView} r */
export const label = r => r.n > 1 ? ((r.folders || 1) > 1 ? t("recent.group.folders", { n: r.n, folders: r.folders }) : t("recent.group", { n: r.n, parent: r.parent })) : r.kind === "folder" ? t("recent.folder", { name: r.name }) : r.name;

/** @param {any} tau window.__TAURI__ @param {(f: { id: number, name: string, size: number }) => File} toFile @param {(files: File[]) => void} give hands the files to the page */
export function mount(tau, toFile, give) {
  if (!tau || !tau.core) return;
  const box = document.createElement("div");
  box.id = "recent"; box.className = "sm"; box.hidden = true;
  const anchor = document.getElementById("demo");
  if (!anchor || !anchor.parentNode) return;
  anchor.before(box);
  const demo = document.getElementById("demobtn");
  // The landing may expand examples programmatically. Only a user choice owns the disclosure.
  demo?.addEventListener("click", e => { if (e.isTrusted) box.dataset.seen = "1"; });
  const el = (/** @type {string} */ tag, /** @type {string} */ text = "", /** @type {string} */ cls = "") => { const e = document.createElement(tag); if (text) e.textContent = text; if (cls) e.className = cls; return e; };
  const btn = (/** @type {string} */ text, /** @type {string} */ cls) => { const e = document.createElement("button"); e.type = "button"; e.textContent = text; e.className = cls; return e; };
  // the texts of the list are not in the first part of the catalog: wait for the rest (I18N.rest is empty once it is in) so no key is asked for too early
  const catalogIn = async () => { for (let i = 0; i < 200 && /** @type {any} */ (window).I18N.rest; i++) await new Promise(r => setTimeout(r, 50)); };
  /** the place `r` has in the engine's list now: opening an entry moves it to the top, so the place it was drawn with can belong to another one. @param {RecentView} r */
  const place = async r => {
    const now = /** @type {RecentView[]} */ (await tau.core.invoke("recent_list")), key = (/** @type {RecentView} */ x) => JSON.stringify([x.name, x.n, x.parent, x.folders, x.kind, x.opened]);
    const x = now.find(y => key(y) === key(r));
    if (!x) throw new Error("no such entry");
    return x.i;
  };
  async function draw() {
    await catalogIn();
    /** @type {RecentView[]} */ let list = [];
    try { list = await tau.core.invoke("recent_list"); } catch (_) { /* no list: nothing shown */ }
    box.replaceChildren();
    box.hidden = !list.length;
    if (!list.length) return;
    if (!box.dataset.seen) {
      box.dataset.seen = "1";
      if (demo?.getAttribute("aria-expanded") === "true") demo.click();
    }
    const head = el("div", "", "recent-head"), ul = el("ul");
    head.append(el("b", t("recent.title")));
    const clear = btn(t("recent.clear"), "linkbtn");
    clear.onclick = async () => { await tau.core.invoke("recent_clear"); await draw(); };
    head.append(clear);
    for (const r of list) {
      const li = el("li"), name = label(r);
      const b = btn(name, "recent-open linkbtn"); b.disabled = r.missing;
      b.title = t("recent.open", { name }); b.setAttribute("aria-label", t("recent.open", { name }));
      b.onclick = async () => {
        try { give((await tau.core.invoke("recent_open", { i: await place(r) })).map(toFile)); } catch (_) { b.title = t("recent.failed", { name }); }
        await draw();
      };
      li.append(b);
      li.append(el("span", r.missing ? t("recent.missing") : new Date(r.opened * 1000).toLocaleDateString(), "muted recent-note"));
      if (r.missing) {
        const x = btn("×", "recent-x linkbtn"); x.setAttribute("aria-label", t("recent.remove", { name })); x.title = t("recent.remove", { name });
        x.onclick = async () => { try { await tau.core.invoke("recent_remove", { i: await place(r) }); } catch (_) { /* gone already: the new list says so */ } await draw(); };
        li.append(x);
      }
      ul.append(li);
    }
    box.append(head, ul);
  }
  draw();
  // File > Open Recent of the macOS menu: the engine registered the files and sends them like a drop
  if (tau.event && typeof tau.event.listen === "function") tau.event.listen("recent-opened", (/** @type {{ payload?: { id: number, name: string, size: number }[] }} */ ev) => { give(((ev && ev.payload) || []).map(toFile)); draw(); });
  // a drop or a dialog just noted what it opened (`recent_cmd.rs`): New session shows this list again without a change of focus
  if (tau.event && typeof tau.event.listen === "function") tau.event.listen("recent-changed", () => { draw(); });
  addEventListener("focus", draw);          // a file opened from outside or removed meanwhile
  return draw;
}
