// @ts-strict
"use strict";
// Cells of the loading table: series, role and time; a value proposed from the name and not touched yet is yellow (`guess`), like the concentration.
Object.assign(RUOLI, (() => {
  const { t, eh, MENU, TIMED, shown, roleOf, label, cellLabel } = RUOLI;
  const guess = (/** @type {unknown} */ on) => on ? ` class="guess" title="${eh(t("load.guess.title"))}"` : "";
  function roleCell(/** @type {Voce} */ f, /** @type {number} */ i) {
    const v = shown(f);
    return `<td><select data-i="${i}" data-k="type"${guess(f.gR && !f.ed)} aria-label="${eh(cellLabel(f, t("load.table.type")))}">${MENU.map(o => `<option value="${o === "std" ? "standard" : o}"${o === v ? " selected" : ""}>${eh(label(o))}</option>`).join("")}</select></td>`;
  }
  function timeCell(/** @type {Voce} */ f, /** @type {number} */ i, /** @type {string} */ tu) {
    const lab = `aria-label="${eh(cellLabel(f, t("load.table.time.col")))}"`, r = roleOf(f);
    return `<td class="num"><input type="text" inputmode="decimal" autocomplete="off" style="width:80px" ${lab} data-i="${i}" data-k="time" value="${eh(timeShown(f.time, tu) ?? "")}"${TIMED.has(r) ? "" : " disabled"}${r === "dark" ? ` title="${eh(t("load.time.dark"))}"` : guess(f.gT && f.time != null)}></td>`;
  }
  // The series (the experiment) of each file, editable beside the scan type: there when the names give more than one, or once the student wrote one; else the saved one as text.
  const seriesOn = (/** @type {any[]} */ F) => F.some(f => f.sed) || new Set(F.map(f => f.ser).filter(Boolean)).size > 1;
  const series = (/** @type {any} */ f, /** @type {number} */ i, /** @type {boolean} */ on, /** @type {string | undefined} */ saved) => on ? ` <input type="text" autocomplete="off" spellcheck="false" size="7" aria-label="${eh(cellLabel(f, t("load.table.series")))}" data-i="${i}" data-k="ser" value="${eh(f.ser || "")}"${guess(!f.sed && f.ser)}>` : saved ? ` <bdi class="sm">${eh(saved)}</bdi>` : "";
  return { roleCell, timeCell, seriesOn, series };
})());
