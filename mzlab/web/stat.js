// @ts-check
// @ts-strict
"use strict";
// «Statistica» panel of the drawer: sections added by the modules that own them (STAT.add), in the order of the scripts.
//   { id, title (key of lang/), hr: true when the section exists only in high resolution, visible(), mount(box) } - mount gives a promise while its script is on the way
// A section is a <details> with its own box; the panel is painted again at every opening (the files may have changed).
const STAT = (() => {
  const secs = [];
  const t = k => I18N.t(k);
  const isHr = () => !!(window.HR && typeof BANCO !== "undefined" && BANCO.on());
  const add = s => { if (!secs.some(x => x.id === s.id)) secs.push(s); };
  // sections the user closed: they stay closed while the panel is painted again
  const open = {};
  // Tab may leave most of a field clipped in the table or drawer. Let native
  // navigation choose the target first, without moving a field during a tap.
  function revealTab(/** @type {KeyboardEvent} */ e) {
    if (e.key !== "Tab") return;
    const panel = e.currentTarget;
    FRAME.next(() => {
      const field = document.activeElement;
      if (field && panel instanceof HTMLElement && panel.contains(field))
        field.scrollIntoView({ block: "nearest", inline: "nearest" });
    });
  }
  function mount(box) {
    box.addEventListener("keydown", revealTab);
    const live = secs.filter(s => (!s.hr || isHr()) && (!s.visible || s.visible()));
    box.innerHTML = live.map(s => `<details class="stat-sec" data-s="${s.id}"${open[s.id] === false ? "" : " open"}><summary>${t(s.title)}</summary><div id="stat-${s.id}"></div></details>`).join("");
    const late = live.map(s => s.mount(box.querySelector("#stat-" + s.id))).filter(p => p?.then);
    box.querySelectorAll("details.stat-sec").forEach(d => { d.ontoggle = () => { open[d.dataset.s] = d.open; }; });
    return late.length ? Promise.all(late) : undefined;      // the panel shows once every section is drawn
  }
  return { add, mount, ids: () => secs.filter(s => !s.hr || isHr()).map(s => s.id) };
})();
window.STAT = STAT;
