// @ts-check
// "Add study" while a run goes on: each study keeps its own files, molecule and parameters and runs after the ones before it; one at a time, for the memory.
// A study that fails or is cancelled does not stop the next ones. The first is the last batch, the others are the kept runs `queue-N`. Docs: docs/agenti/flow-queue.md
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, button } = U;
  const ui = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.queue.${key}`, params);
  /** the kept run of an added study, `queue-2` the second; the first is "" */
  const RUN = "queue-";
  const dec = new TextDecoder();

  /** the name of a study: its molecule, its first file and how many more @param {string[]} files @param {string} [molecule] */
  function nameOf(files, molecule = "") {
    const first = (files[0] || "").replace(/\.[^.]+$/, "");
    return [molecule, first + (files.length > 1 ? " +" + (files.length - 1) : "")].filter(Boolean).join(", ");
  }
  /** how a run ended, from its flowbatch/1 @param {any} doc */
  const stateOf = doc => {
    const all = doc.groups.map((/** @type {any} */ g) => g.state);
    if (all.includes("stopped")) return "stopped";
    if (all.every((/** @type {string} */ s) => s === "complete")) return "complete";
    return all.every((/** @type {string} */ s) => s === "failed" || s === "invalid") ? "failed" : "partial";
  };
  const words = (/** @type {string} */ state) => ["waiting", "running", "cancelled"].includes(state) ? ui(state) : U.words.state(state);

  /** one line for each study, with what `act` puts beside it @param {any[]} jobs @param {(job: any, k: number) => Node | null} act */
  function table(jobs, act) {
    const box = node("div"), all = node("table"), top = node("thead"), head = node("tr"), rows = node("tbody");
    box.className = "flow-amounts flow-queue-table";
    box.tabIndex = 0;
    box.setAttribute("role", "region");
    box.setAttribute("aria-label", ui("title"));
    for (const [text, hidden] of /** @type {[string, boolean][]} */ ([[ui("study"), false], [ui("state"), false], [ui("actions"), true]])) {
      const th = node("th"), label = node("span", text);
      th.scope = "col";
      if (hidden) label.className = "sr-only";
      th.append(label);
      head.append(th);
    }
    jobs.forEach((job, k) => {
      const row = node("tr"), name = node("th", `${k + 1}. ${job.label}`), state = node("td", words(job.state)), last = node("td"), what = act(job, k);
      name.scope = "row";
      if (job.error) state.append(node("small", U.reason(job.error)));
      if (what) last.append(what);
      row.append(name, state, last);
      rows.append(row);
    });
    top.append(head);
    all.append(top, rows);
    box.append(all);
    return box;
  }

  /** The studies of a run: the one of the settings, and the ones added while it goes on.
   * @param {any} guide @param {any} F @param {any} choice what the settings gave @param {{ d: HTMLDialogElement, title: HTMLElement, body: HTMLElement, lists: any }} page */
  U.queue = (guide, F, choice, { d, title, body, lists }) => {
    /** a study of the list; its name says the parameters the first one does not have, to tell two studies of the same files apart */
    const job = (/** @type {any} */ of, /** @type {string} */ run) => {
      const name = nameOf(of.request.files.map((/** @type {any} */ f) => f.name), of.request.tp?.query), own = of.request.sets.filter((/** @type {string} */ s) => !choice.request.sets.includes(s));
      return { request: of.request, plans: of.plans, mass: of.mass, run, state: "waiting", label: [name, ...own].join(", "), result: /** @type {any} */ (null), error: /** @type {any} */ (null), skip: false };
    };
    const jobs = [job(choice, "")];
    const panel = node("section"), list = node("div"), said = node("p"), add = button(ui("add"), () => { adding = open(); });
    let wait = /** @type {any} */ (null), stopped = false, adding = /** @type {Promise<void> | null} */ (null), drop = /** @type {(() => void) | null} */ (null);
    panel.className = "flow-queue";
    said.className = "sr-only";
    said.setAttribute("role", "status");
    add.title = ui("add.tip");
    panel.append(add, list, said);

    /** the button that takes one study out: a waiting one does not run, the running one stops and the next starts @param {any} one @param {number} k */
    function cancelOne(one, k) {
      if (one.state !== "waiting" && one.state !== "running") return null;
      const b = button(ui("cancel"), () => {
        if (one.state === "running") { one.skip = true; F.batch.cancel(); } else one.state = "cancelled";
        draw();
      });
      b.disabled = one.skip;
      b.dataset.study = String(k);
      b.setAttribute("aria-label", ui("cancel.one", { name: `${k + 1}. ${one.label}` }));
      return b;
    }
    /** a list of one says nothing: it shows from the second study on */
    function draw() {
      const at = /** @type {HTMLElement | null} */ (document.activeElement), had = at && list.contains(at) ? at.dataset.study : undefined;
      list.replaceChildren(...(jobs.length > 1 ? [table(jobs, cancelOne)] : []));
      if (had !== undefined) /** @type {HTMLElement} */ (list.querySelector(`[data-study="${had}"]:not(:disabled)`) || add).focus();
    }

    /** the settings of one more study, above the running ones */
    async function open() {
      add.disabled = true;
      let named = /** @type {(() => void) | null} */ (null);
      said.textContent = "";
      try {
        title.textContent = ui("add");
        body.replaceChildren(node("p", I18N.t("flow.start.reading.the.selected.files")));
        d.open = true;
        title.focus();
        const q = await F.batch.fromData();
        if (stopped) return;
        named = () => { if (F.batch.roles(q.files)) body.dispatchEvent(new Event("input")); };
        document.addEventListener("samples", named);
        const made = /** @type {any} */ (await new Promise((resolve, reject) => {
          drop = () => resolve(null);
          U.configure(d, body, F, lists, q, true).then(resolve, reject);
        }));
        if (made) {
          jobs.push(job(made, RUN + (jobs.length + 1)));
          said.textContent = ui("added", { name: jobs[jobs.length - 1].label });
          draw();
        }
      } catch (error) {
        console.error("Flow queue:", error);
        said.className = "";
        said.textContent = U.reason(error);
      } finally {
        drop = null;
        if (named) document.removeEventListener("samples", named);
        U.leave?.();      // settings closed by Cancel are kept for the next ones
        const at = document.activeElement, lost = !at || at === document.body || d.contains(at);      // the bar with the buttons is already gone
        await new Promise(done => { d.addEventListener("close", done, { once: true }); d.close(); });
        for (const bar of d.querySelectorAll(":scope > .flow-actions")) bar.remove();
        body.oninput = null;
        body.replaceChildren();
        add.disabled = stopped;
        if (lost && guide.visible()) add.focus();
      }
    }

    /** @param {any} one @param {number} k */
    async function start(one, k) {
      one.state = "running";
      draw();
      const had = wait?.next();
      wait = U.wait.show(guide, F, { request: one.request, plans: one.plans, label: jobs.length > 1 ? ui("now", { k: k + 1, n: jobs.length }) : "", quiet: k > 0 && !had }, () => {
        stopped = true;
        drop?.();
        F.batch.cancel();
      });
      try {
        one.result = await F.batch.start(one.request, { onEvent: wait.event, onStage: wait.stage, ...(one.run ? { run: one.run, label: one.label } : {}) });
        one.state = one.skip ? "cancelled" : stateOf(one.result.doc);
      } catch (error) {
        if (jobs.length === 1 && !adding) throw error;
        console.error("Flow queue:", error);
        one.state = one.skip ? "cancelled" : "failed";
        if (!one.skip) one.error = error;
      }
      said.textContent = jobs.length > 1 ? `${k + 1}. ${one.label}: ${words(one.state)}` : "";
      draw();
    }

    return {
      /** Runs the studies one after the other, also the ones added meanwhile. */
      async run() {
        d.after(panel);
        for (let k = 0; k < jobs.length; k++) {
          const one = jobs[k];
          if (stopped && one.state === "waiting") one.state = "cancelled";
          if (one.state === "waiting") await start(one, k);
          if (!k && (one.result || jobs.length > 1 || adding)) await U.clearCompared(F);      // the last results are these now
          if (k === jobs.length - 1) {
            add.disabled = add.disabled || stopped;
            await adding;      // a study being written joins before the end
          }
        }
        add.disabled = true;
        // a single study that failed while another was being written, and none was added
        if (jobs.length === 1 && jobs[0].error) throw jobs[0].error;
        return { jobs, stopped };
      },
      /** @param {HTMLElement} heading @param {string} text */
      end(heading, text) { panel.remove(); wait?.end(heading, text); },
    };
  };

  /** The studies of a queue, and the results of one in the place of the list when the user opens it. @param {HTMLElement} host @param {any[]} jobs @param {any} F */
  U.queue.results = async (host, jobs, F) => {
    await G.TPLAZY.load("flow-button-package.js");
    const box = node("section"), one = node("section");
    one.hidden = true;
    /** @param {any} study @param {string} name @param {HTMLElement} from */
    async function open(study, name, from) {
      const back = button(ui("back"), () => { F.batch.use(""); one.replaceChildren(); one.hidden = true; box.hidden = false; from.focus(); });
      const made = node("div", I18N.t("flow.package.opening"));
      one.replaceChildren(back, node("h3", name), made);
      box.hidden = true; one.hidden = false;
      back.focus();
      try {
        F.batch.use(study.run);
        const { result, plans } = await U.package.last(F);
        if (!made.isConnected) return;
        U.mass = study.mass || 0;
        made.replaceChildren();
        await U.results(made, result, F, plans);
      } catch (error) { made.replaceChildren(node("p", U.reason(error))); }
    }
    box.append(table(jobs, (study, k) => {
      const name = `${k + 1}. ${study.label}`, go = button(ui("open"), () => open(study, name, go));
      go.disabled = !study.result && !study.done;
      go.setAttribute("aria-label", ui("open.one", { name }));
      return go;
    }));
    host.append(box, one);
  };

  /** The studies of the last queue, as its runs in the storage tell them; null when the last results are not of a queue. @param {any} F */
  U.queue.last = async F => {
    const kept = (await F.batch.runs()).filter((/** @type {any} */ r) => /^queue-\d+$/.test(r.run)).sort((/** @type {any} */ a, /** @type {any} */ b) => Number(a.run.slice(RUN.length)) - Number(b.run.slice(RUN.length)));
    if (!kept.length) return null;
    const read = async (/** @type {string} */ run) => {
      try {
        F.batch.use(run);
        return JSON.parse(dec.decode(await F.batch.read("batch.json")));
      } catch (_) { return null; } finally { F.batch.use(""); }
    };
    const jobs = [], first = await read("");
    if (first) jobs.push({ run: "", label: nameOf(first.groups.flatMap((/** @type {any} */ g) => g.files.map((/** @type {any} */ f) => f.file || f))), done: true, state: stateOf(first) });
    for (const r of kept) {
      const doc = r.done ? await read(r.run) : null;
      jobs.push({ run: r.run, label: r.label, done: !!doc, state: doc ? stateOf(doc) : "failed" });
    }
    return jobs;
  };
})();
