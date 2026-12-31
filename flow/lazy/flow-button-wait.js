// @ts-check
// The Flow page while a run goes on: how far it is, the step at work in words, Cancel, and the five cards as a list to read.
// Every number comes from the events of the engine: the jobs that ended and the part of a file already read. A step that gives no count leaves the percentage where it is.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node, button } = U;
  /** @type {Record<string, string>} */
  const STATES = { waiting: "flow.step.waiting", running: "flow.step.running", done: "flow.step.done" };
  /** A bounded, read-only sample outside the result model. A slower read cannot
   * replace a newer stage or restore a cancelled preview. @param {any} F */
  function preview(F) {
    const host = node("div");
    let version = 0;
    function clear() { version++; host.replaceChildren(); host.hidden = true; }
    clear();
    /** @param {any} item */
    async function stage(item) {
      clear();
      const ticket = version;
      try {
        const bytes = await item.read();
        if (!bytes || ticket !== version) return;
        const data = /** @type {any} */ (window).PIPEV.readFeat(bytes);
        const table = node("table"), head = node("tr"), shown = Math.min(10, data.rows);
        const step = item.stage === "products" ? "tp.link" : "features.gapfill";
        const label = [F.nameOf(step)[0], I18N.t(STATES.running), I18N.t("flow.dig.rows", { shown, total: data.rows })];
        head.append(node("th", "#"), node("th", "m/z"), node("th", I18N.t("flow.one.rt")));
        table.append(node("caption", label.join(", ")), head);
        for (let i = 0; i < shown; i++) {
          const row = node("tr");
          row.append(node("th", String(i + 1)), node("td", data.mz[i].toFixed(5)), node("td", data.rt[i].toFixed(2)));
          table.append(row);
        }
        host.replaceChildren(table);
        host.hidden = false;
      } catch { /* A missing preview must never interrupt a run. */ }
    }
    return { host, stage, clear };
  }
  const ENDED = /^(done|reused|skipped|error|refused|cancelled)$/;
  /** How long each step takes against the others, from runs of DDA files in the app and in the browser (docs/agenti/flow-wait-drawing.md). The first match counts.
   * @type {[RegExp, number][]} */
  const TIMES = [
    [/^quant\.targets/, 14], [/^tp\.link/, 12], [/^quant\.kinetics/, 6], [/^table\.kinetic_class/, 3], [/^(table|spectra)\.match/, 4], [/^features\.(detect|mrm|table)/, 3], [/^features\.group/, 2],
    [/^(features\.(estimate|align|gapfill)|spectra\.centroid|index\.|import\.|convert\.|tp\.(pillars|dig))/, 1],
  ];
  const timeOf = (/** @type {string} */ step) => TIMES.find(([name]) => name.test(step))?.[1] ?? .2;
  /** The files of a plan: a large group moves the percentage more than a small one. @param {any} plan */
  const filesOf = plan => (plan.inputs || []).filter((/** @type {any} */ i) => i.type === "raw" || i.type === "mzml").length || 1;

  /** The state of a run from its events. No DOM.
   * @param {any[]} plans @param {(step: string) => string} stage the card of a step */
  function track(plans, stage) {
    const all = plans.flatMap(p => p.plan.steps.map((/** @type {any} */ s) => ({
      group: p.id, id: s.id, step: s.step.split("@")[0], card: stage(s.step), weight: timeOf(s.step) * filesOf(p.plan), state: "waiting", reported: 0, part: 0, of: 0, share: 0, counted: false,
    })));
    let percent = 0;
    /** The step to name, of the ones at work: one that says how far it is before one that may still wait for its files, then the longest. @param {any[]} list */
    const lead = list => list.filter(s => s.state === "running").sort((a, b) => Number(b.share > 0) - Number(a.share > 0) || b.weight - a.weight)[0];
    const share = (/** @type {any[]} */ list) => list.reduce((n, s) => n + s.weight * s.share, 0) / (list.reduce((n, s) => n + s.weight, 0) || 1);
    /** @param {string} id */
    const card = id => {
      const mine = all.filter(s => s.card === id), ended = mine.filter(s => ENDED.test(s.state)).length, now = lead(mine);
      let state = !mine.length ? "none" : ended === mine.length ? "done" : ended || now || mine.some(s => s.part) ? "running" : "waiting";
      // the table is written before the searches end: Export is done after all the others
      if (id === "export" && ended && !now && all.some(s => s.card !== id && !ENDED.test(s.state))) state = "waiting";
      return { state, share: share(mine), now, counted: !now || now.counted };
    };
    return {
      card,
      none: (/** @type {string} */ id) => U.steps.absent(id, all)[0],
      percent: () => percent,
      over: () => all.every(s => ENDED.test(s.state)),
      now: () => lead(all),
      stopped: () => all.find(s => /^(error|refused|cancelled)$/.test(s.state))?.state,
      /** @param {any} ev */
      event(ev) {
        const s = all.find(x => x.group === ev.group && x.id === ev.passo);
        if (!s) return;
        const files = ev.di > 1;
        Object.assign(s, { reported: performance.now(), state: ev.stato, part: ev.parte || 0, of: ev.di || 0, counted: files || typeof ev.frac === "number" });
        if (/^(error|refused|cancelled)$/.test(s.state)) return;
        s.share = ENDED.test(s.state) ? 1 : Math.min(1, Math.max(files ? s.part / s.of : 0, ev.frac || 0));      // between two files a step waits: what it read stays
        percent = Math.max(percent, Math.min(99, Math.floor(100 * share(all) + 1e-9)));      // a pass made again without a bad file does not go back
      },
    };
  }

  const counted = (/** @type {any} */ s) => s.of > 1 ? I18N.t("flow.wait.files", { k: s.part, n: s.of }) : "";

  /** The five cards as a list to read, not to open: the cards of the settings, with what each step found. @param {any} F @param {any} run from `track` @param {number} files
   * @param {(id: string) => string} found what a card found so far, "" when nothing says it */
  function board(F, run, files, found) {
    const host = node("div"), row = node("div"), list = node("ol"), cards = new Map(), names = U.steps.names;
    list.className = "flow-steps";
    list.setAttribute("aria-label", I18N.t("flow.step.list"));
    for (const id of Object.keys(names)) {
      const card = node("li"), strip = node("i");
      strip.append(node("b"));
      card.append(node("span", I18N.t(names[id])), node("strong"), node("small"), strip);
      cards.set(id, card);
      list.append(card);
    }
    const first = cards.get("files");
    first.children[1].textContent = I18N.t(files === 1 ? "flow.step.count.one" : "flow.step.count", { n: files });
    first.dataset.state = "done";
    host.className = "flow-setup";
    row.className = "flow-row";
    row.append(list);
    host.append(row);
    cards.delete("files");
    // the bar names the longest step at work: a card names its own only when it is another one
    const draw = () => {
      for (const [id, card] of cards) {
        const c = run.card(id), [, value, note, strip] = card.children, busy = c.state === "running" && c.now;
        card.dataset.state = c.state;
        value.textContent = c.state !== "waiting" && found(id) || I18N.t(STATES[c.state] || run.none(id));
        note.textContent = busy && c.now !== run.now() ? [F.nameOf(c.now.step)[0], counted(c.now)].filter(Boolean).join(", ") : "";
        strip.hidden = c.state === "none";
        strip.classList.toggle("uncounted", c.state === "running" && !c.counted);
        strip.firstElementChild.style.transform = c.state === "running" ? c.counted ? `scaleX(${c.share})` : "" : `scaleX(${c.state === "done" ? 1 : 0})`;
      }
    };
    return { host, draw };
  }

  /** Some steps give no count and can work for a minute or more: only a silence well beyond that is worth a word. */
  const SILENT = 180000;

  /** Time is not progress. Only worker events change the meter or refresh the last report.
   * @param {HTMLElement} bar @param {HTMLElement} stamp @param {any} run */
  function activity(bar, stamp, run) {
    const start = performance.now();
    let finished = false, latest = start;
    /** @param {number} ms */
    const duration = ms => Math.floor(ms / 60000) + ":" + String(Math.floor(ms / 1000) % 60).padStart(2, "0");
    function tick() {
      if (finished) return;
      const now = performance.now(), silence = now - (run.now()?.reported ?? latest);
      const stale = silence >= SILENT;
      bar.dataset.activity = stale ? "stale" : "live";
      stamp.textContent = " " + I18N.t(stale ? "flow.wait.quiet" : "flow.wait.elapsed", {
        time: duration(now - start), age: duration(silence),
      });
    }
    const timer = setInterval(tick, 1000);
    tick();
    function end() {
      finished = true;
      clearInterval(timer);
      delete bar.dataset.activity;
      stamp.textContent = "";
    }
    return { end, report() { latest = performance.now(); if (run.over()) end(); else tick(); } };
  }

  /** @param {any} guide the page @param {any} F @param {any} choice what the settings gave @param {() => void} cancel */
  function show(guide, F, choice, cancel) {
    const run = track(choice.plans, U.steps.stage), box = node("div"), drawing = U.signals(F, choice, () => cards.draw()), cards = board(F, run, choice.request.files.length, id => id === "find" ? drawing?.found() || "" : "");
    box.className = "flow-wait";
    const sample = preview(F);
    box.append(cards.host, ...(drawing ? [drawing.box] : []), sample.host);

    const bar = node("aside"), number = node("output"), words = node("p"), live = node("strong", I18N.t("flow.start.starting.flow")), part = node("span"), why = node("small");
    const progress = document.createElement("progress");
    bar.id = "flow-running";
    progress.value = 0;
    progress.setAttribute("aria-label", "Flow");
    number.setAttribute("aria-live", "off");      // the bar has the value; only the name of the step is read out
    live.setAttribute("aria-live", "polite");
    const stamp = node("span");
    stamp.className = "flow-clock";
    words.append(live, part, stamp, why);
    const clock = activity(bar, stamp, run);
    const stop = button(I18N.t("flow.start.cancel"), () => {
      stop.disabled = true;
      sample.clear();
      clock.end();
      box.classList.add("flow-stopped");
      say(I18N.t("flow.start.stopping.flow"));
      cancel();
    });
    bar.append(number, words, stop, progress);

    /** @param {string} text @param {string} [count] @param {string} [reason] */
    function say(text, count = "", reason = "") {
      if (live.textContent !== text) live.textContent = text;      // the same text again would be read again
      part.textContent = count && " " + count;
      why.textContent = reason;
    }
    function draw() {
      const n = run.percent(), now = run.now();
      number.textContent = I18N.t("flow.wait.percent", { n });
      progress.value = n / 100;
      cards.draw();
      if (stop.disabled) return;
      if (run.over()) {
        const stopped = run.stopped();
        return say(I18N.t(stopped === "cancelled" ? "flow.wait.cancelled" : stopped ? "flow.page.failed.run" : "flow.wait.results"));
      }
      if (!now) return;      // between two steps the last one stays
      const [name, , reason] = F.nameOf(now.step), group = U.words.side(now.group, choice.plans);
      say([choice.label, group, name].filter(Boolean).join(": "), counted(now), reason);
    }
    // One bar: on the page under the cards, over the other pages while the user works there.
    const place = () => { if (guide.visible()) cards.host.after(bar); else document.body.append(bar); };
    draw();
    guide.host.append(box);
    place();
    document.addEventListener("tpview", place);
    if (guide.visible() && !choice.quiet) stop.focus();      // `quiet`: a later run of a comparison leaves the focus where the user put it
    let closed = false;
    const close = () => { document.removeEventListener("tpview", place); closed = true; sample.clear(); clock.end(); drawing?.end(); box.remove(); };
    return {
      /** Another run follows, with a bar of its own: whether Cancel had the focus. */
      next() { const had = stop === document.activeElement; close(); bar.remove(); return had; },
      /** @param {any} item */
      stage(item) { if (!closed && !stop.disabled) void (drawing ? drawing.stage(item) : sample.stage(item)); },
      /** @param {any} ev */
      event(ev) { if (!closed && !stop.disabled) { run.event(ev); clock.report(); draw(); drawing?.event(ev); } },
      /** The end: the focus goes to the results if the page is in view, else the bar says so and takes the user there.
       * @param {HTMLElement} title @param {string} text */
      end(title, text) {
        close();
        if (guide.visible()) { bar.remove(); title.focus(); return; }
        const said = node("span", text);
        said.setAttribute("role", "status");
        const leave = () => {
          if (!guide.visible()) return;
          bar.remove();
          document.removeEventListener("tpview", leave);
        };
        document.addEventListener("tpview", leave);
        bar.className = "over";
        bar.replaceChildren(said, button(I18N.t("flow.page.show"), () => { guide.show(); leave(); title.focus(); }));
      },
    };
  }
  U.wait = { show, track, preview };
})();
