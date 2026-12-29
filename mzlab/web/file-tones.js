// @ts-check
"use strict";
// Replicates of a time series share one colour (paintFiles of sfumature.js reads `tone` before `place`). Lazy: shell.js loads it with the first files, so the start does not wait for it.
(() => {
  /** The colour of each file as a number in the palette. With the automatic palette, when two samples of the same kind and polarity have the same time, each time of a series takes the next colour, in the order of the
   * times, and the other files the ones after. null: every file keeps the colour of its place. The palette by file, chosen in the settings, never shares. @returns {Map<FileAperto, number> | null} */
  function tones() {
    if (!UIP.palAuto) return null;
    const groups = /** @type {Map<string, FileAperto[]>} */ (new Map()), rest = /** @type {FileAperto[]} */ ([]), seen = new Set();
    let twice = false;
    for (const f of E.files) {
      if (f.gone || f.type === "blank") continue;
      if (f.type !== "sample" || f.time == null || SAMPLES.kindOf(f) === "dark") { rest.push(f); continue; }
      const key = `${f.ugrp || ""}|${SAMPLES.repOf(f)}`, same = `${key}|${f.kind}|${f.lv || ""}|${f.polarity || ""}`;
      twice ||= seen.has(same);
      seen.add(same);
      groups.set(key, [...groups.get(key) || [], f]);
    }
    if (!twice || groups.size < 2) return null;
    const out = new Map(), order = [...groups.values()].sort((a, b) => a[0].time - b[0].time);
    order.forEach((g, i) => g.forEach(f => out.set(f, i)));
    const places = [...new Set(rest.map(f => f.place))].sort((a, b) => a - b);      // the parts of one file share their place
    for (const f of rest) out.set(f, order.length + places.indexOf(f.place));
    return out;
  }
  function follow() {
    const now = tones(), late = E.files.filter((/** @type {FileAperto} */ f) => (f.tone ?? null) !== (now?.get(f) ?? null));
    if (!late.length) return;
    for (const f of late) f.tone = now?.get(f) ?? null;
    paintFiles(); renderFileList(); redrawAll();
  }
  for (const event of ["filelist", "samples"]) document.addEventListener(event, follow);
  follow();
})();
