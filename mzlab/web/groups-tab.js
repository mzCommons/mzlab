// @ts-check
// Groups in the loading table (renderFiles in shell.js): the header rows (name, count, fold), the grip and the «Move to group» button of every row, the «Group by» menu and the drag of a row
// onto a header. Lazy (loadScript("groups-tab.js")): the labels are the `ugrp` of the ST.files rows, written by GROUPS (groups.js) together with the side list; the drag itself is groups-dnd.js.
window.GROUPSTAB = (() => {
  const folded = new Set(), t = (/** @type {string} */ k, /** @type {any} */ p) => I18N.t(k, p);
  /** The labels in display order: the order of `E.ugOrder` first, then the rest as they arrive; the ungrouped rows ("") come last. @param {string[]} seen */
  const order = seen => {
    const o = E.ugOrder || [], at = (/** @type {string} */ g) => { const i = o.indexOf(g); return i < 0 ? 1e9 : i; };
    return [...seen].sort((a, b) => at(a) - at(b));
  };
  /** A row's HTML with its name, grip and «Move to group» button. @param {{ f: any }} x @param {string} h @param {boolean} shut */
  const deco = (x, h, shut) => h.replace("<tr ", () => `<tr data-nm="${EH(x.f.name)}"${shut ? " hidden" : ""} `).replace("<td>", () => `<td><span class="tg-grip" draggable="true" title="${EH(t("groups.tab.grip"))}" aria-hidden="true">⠿</span>`)
    .replace("<button data-rm=", () => `<button type="button" class="sec sm" data-mv="${EH(x.f.name)}" aria-label="${EH(t("groups.move.menu") + " " + x.f.name)}" title="${EH(t("groups.move.menu"))}">⇄</button> <button data-rm=`);
  let held = false, back = "";      // a repaint that waits for the open rename; the control of the table that had the focus before a repaint
  const FOCUS = /** @type {[string, string][]} */ ([["gn", ".tg-name"], ["fold", ".tg-fold"], ["mv", "[data-mv]"]]);
  /** A selector that finds the focused control again once the table is drawn anew. */
  const focused = () => {
    const a = /** @type {HTMLElement | null} */ (document.activeElement); if (!a || !a.closest("#flist")) return "";
    if (a.id) return "#" + CSS.escape(a.id);
    const k = FOCUS.find(([d]) => a.dataset[d] != null); return k ? `${k[1]}[data-${k[0]}="${CSS.escape(/** @type {string} */ (a.dataset[k[0]]))}"]` : "";
  };
  const api = {
    /** Before renderFiles builds its rows: true = a drag or an open rename holds the table (the repaint waits); dropped files take their label, a running «Group by» key reaches the new rows. */
    pre() {
      if (window.GDND && GDND.busy()) { GDND.defer(); return true; }
      if (document.querySelector("#flist .tg-edit")) { held = true; return true; }      // a repaint would throw away the name being typed
      back = focused();
      window.GROUPS?.arrive();
      if (E.ugBy && E.ugBy.by !== "custom" && E.ugBy.by !== "flat") window.GROUPS?.follow();
      return false;
    },
    /** The rename is closed: the repaint that waited for it runs. */
    free() { if (held) { held = false; renderFiles(); } },
    /** The rows of the table body: `ents` = [{ f, i, h }] in table order (`h` = the row's HTML): every row of a table of two or more gets its grip and «Move» button, the headers come with the first label. @param {{ f: any, i: number, h: string }[]} ents @param {number} ncol */
    rows(ents, ncol) {
      const lab = (/** @type {{ f: any, h: string }} */ x) => x.h.replace('data-k="use"', () => `data-k="use" aria-label="${EH(x.f.name)}"`);
      if (ents.length < 2) return ents.map(lab);
      if (!ents.some(x => x.f.ugrp)) return ents.map(x => deco(x, lab(x), false));
      const by = /** @type {Map<string, typeof ents>} */ (new Map());
      ents.forEach(x => { const g = x.f.ugrp || ""; (by.get(g) || by.set(g, []).get(g))?.push(x); });
      const named = order([...by.keys()].filter(Boolean)), keys = by.has("") ? [...named, ""] : named, out = /** @type {string[]} */ ([]);
      keys.forEach(g => {
        const rs = by.get(g) || [], shut = folded.has(g), name = g || (window.GROUPS ? GROUPS.noneName() : t("groups.move.none"));
        out.push(`<tr class="tg-head" data-ug="${EH(g)}"><th scope="colgroup" colspan="${ncol}"><button type="button" class="tg-fold" data-fold="${EH(g)}" aria-expanded="${!shut}" aria-label="${EH(t(shut ? "groups.tab.open" : "groups.tab.fold", { g: name }))}">${shut ? "▸" : "▾"}</button> <b class="tg-name" data-gn="${EH(g)}" tabindex="0" role="button" aria-label="${EH(t("groups.tab.rename", { g: name }))}" title="${EH(t("groups.tab.rename.tip"))}">${EH(name)}</b> <span class="muted sm">${t("groups.tab.count", { n: rs.length })}</span></th></tr>`);
        rs.forEach(x => out.push(deco(x, lab(x), shut)));
      });
      return out;
    },
    /** The handlers of the table, once: fold, «Move to group», the grip's drag; the table takes the room of the grip while it has groups. @param {HTMLElement} el */
    wire(el) {
      el.querySelector(".ldtab")?.classList.toggle("tg-on", !!el.querySelector("tr[data-nm]"));
      // «Group by ▾» sits at the end of the sample heading
      const head = el.querySelector(".samphead");
      filterSeries(el, head);
      if (head && !head.querySelector("#tb-by")) {
        const b = document.createElement("button"); b.type = "button"; b.className = "sec sm"; b.id = "tb-by"; b.setAttribute("aria-haspopup", "menu"); b.setAttribute("aria-expanded", "false"); b.textContent = t("groups.by.btn") + " \u25be";
        b.onclick = () => api.by(); head.append(b);
      }
      // files dragged in from the desktop onto a header (and the grips) need groups-dnd.js: it is there as soon as the table has headers
      if (el.querySelector(".tg-head")) loadScript("groups-dnd.js");
      if (back && document.activeElement === document.body) /** @type {HTMLElement | null} */ (el.querySelector(back))?.focus();
      back = "";
      if (el.dataset.tg) return; el.dataset.tg = "1";
      el.addEventListener("click", e => {
        const b = /** @type {HTMLElement | null} */ (/** @type {Element} */ (e.target).closest("[data-fold],[data-mv]"));
        if (!b) return;
        // the second click of a double click (the rename) must not fold the group again
        if (b.dataset.fold != null) { if (e.detail > 1) return; const g = b.dataset.fold; if (folded.has(g)) folded.delete(g); else folded.add(g); renderFiles(); /** @type {HTMLElement | null} */ (el.querySelector(`[data-fold="${CSS.escape(g)}"]`))?.focus(); return; }
        // the menu opens after the click has reached the document (its handler would close it at once)
        const name = /** @type {string} */ (b.dataset.mv); setTimeout(() => loadScript("groups-dnd.js").then(() => GDND.moveMenuT(e, name)), 0);
      });
      // rename in place: double click on the header (not the fold button), F2 or Enter on the focused name
      el.addEventListener("dblclick", e => {
        const th = /** @type {Element} */ (e.target).closest(".tg-head th");
        if (th && !/** @type {Element} */ (e.target).closest("button.tg-fold")) { e.preventDefault(); loadScript("groups-name.js").then(() => GRUNOME.edit(/** @type {HTMLElement} */ (th))); }
      });
      // Alt+↑/↓ on a row moves the file one place (the keyboard way of the drag; not inside a text field, where the keys belong to the caret)
      el.addEventListener("keydown", e => {
        const tr = /** @type {HTMLElement | null} */ (/** @type {Element} */ (e.target).closest?.("tr[data-nm]"));
        if (!tr || !e.altKey || e.ctrlKey || e.metaKey || e.shiftKey || (e.key !== "ArrowUp" && e.key !== "ArrowDown") || /** @type {Element} */ (e.target).closest("input:not([type=checkbox]),select,textarea")) return;
        e.preventDefault(); loadScript("groups-dnd.js").then(() => GDND.stepRow(tr, e.key === "ArrowDown" ? 1 : -1));
      });
      el.addEventListener("keydown", e => {
        const n = /** @type {Element} */ (e.target).closest?.(".tg-name");
        if (n && (e.key === "F2" || e.key === "Enter")) { e.preventDefault(); loadScript("groups-name.js").then(() => GRUNOME.edit(/** @type {HTMLElement} */ (n.closest("th")))); }
      });
      el.addEventListener("pointerover", e => { if (/** @type {Element} */ (e.target).closest(".tg-grip")) loadScript("groups-dnd.js"); });
      el.addEventListener("dragstart", e => {
        const g = /** @type {Element} */ (e.target).closest?.(".tg-grip"), tr = /** @type {HTMLElement | null} */ (g?.closest("tr[data-nm]"));
        if (!g || !tr || !e.dataTransfer) return;
        e.dataTransfer.setData("text/plain", /** @type {string} */ (tr.dataset.nm)); e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setDragImage(tr, 8, 8);
        tr.classList.add("fl-dragging"); const n = /** @type {string} */ (tr.dataset.nm); loadScript("groups-dnd.js").then(() => GDND.startT(n));
      });
    },
    /** «Group by ▾» of the table: the menu of the side list, anchored to the button above the table. */
    async by() { await loadScript("groups.js"); await loadScript("groups-for.js"); GROUPSFOR.open("tb-by"); },
  };
  let series = "";
  /** Keep folded groups and file indices intact when narrowing the view. @param {HTMLElement} el @param {Element | null} head */
  function filterSeries(el, head) {
    const rows = Array.from(el.querySelectorAll("tr[data-nm]"));
    if (!head || !rows.length) { series = ""; return; }
    const samples = openRows();
    const names = rows.map(row => samples.get(row.getAttribute("data-nm"))?.cx?.series || "");
    const choices = new Set(names);
    if (choices.size < 2) { series = ""; return; }
    const pick = document.createElement("select");
    pick.id = "sample-series";
    pick.setAttribute("aria-label", t("load.samples.filter"));
    pick.add(new Option(t("load.samples.allSeries"), ""));
    for (const name of choices) if (name) pick.add(new Option(name, name));
    pick.value = choices.has(series) ? series : "";
    const collapsed = rows.map(row => row.hasAttribute("hidden"));
    const headers = el.querySelectorAll(".tg-head");
    const groups = new Map();
    let header;
    for (const row of el.querySelectorAll(".tg-head, tr[data-nm]")) {
      if (row.classList.contains("tg-head")) header = row;
      else if (header) groups.set(row, header);
    }
    function apply() {
      series = pick.value;
      headers.forEach(h => h.toggleAttribute("hidden", !!series));
      rows.forEach((row, i) => {
        const match = !series || names[i] === series;
        row.toggleAttribute("hidden", collapsed[i] || !match);
        // A matching group must remain reachable even when all its rows are folded.
        if (match) groups.get(row)?.removeAttribute("hidden");
      });
    }
    pick.onchange = apply;
    head.append(pick);
    apply();
  }
  return api;
})();
