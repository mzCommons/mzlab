// @ts-check
// The groups a cited rule links to the losses of a product's MS2, in the page of one compound (flow-button-structures.js): a closed part under the spectra where the user picks a formula
// for the product and reads what the rules say if that is its formula. An assumption of the user, never a result: no weight, no score, and the losses of water, ammonia and CO2 never name
// a group alone. Rules, groups, sources and the other ions that point to a group are the engine's (`loss_groups` of `tp-structures/1`); nothing is decided here.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.losses.${key}`, params);
  const words = (/** @type {string} */ s) => s.replace(/_/g, " ");
  const mz = (/** @type {number} */ v) => v.toFixed(4);

  /** The groups a rule needs: «a + b» for all of them, «a or b» for one of them. @param {any} r */
  function needs(r) {
    const all = r.all_groups.map(words).join(" + "), any = r.any_groups.map(words).join(` ${t("or")} `);
    return [all, any].filter(Boolean).join(` ${t("and")} `);
  }

  /** The lines of one arc of the engine's answer. @param {any} arc @returns {{ head: string, items: string[] }} */
  function lines(arc) {
    const loss = arc.report.direct[0]?.rule.loss;
    const rules = arc.report.direct.map((/** @type {any} */ x) => `${x.rule.loss}: ${needs(x.rule)} (${x.rule.refs.map((/** @type {any} */ s) => s.key).join(", ")})`);
    const groups = arc.support.map((/** @type {any} */ g) => {
      const n = g.ions.length, others = g.ions.map((/** @type {any} */ i) => `${t("lossOf", { f: i.loss })} m/z ${mz(i.mz)}`).join(", ");
      return `${words(g.group)}: ${g.weak_only ? t("weak") + ". " : ""}${n ? t("ions", { n }) + " " + others : t("alone")}`;
    });
    return { head: `m/z ${mz(arc.mz)}, ${t("lossOf", { f: loss })}`, items: [...rules, ...groups] };
  }

  /** What to show for the answer of the engine: the lines of each arc, or why there are none. @param {any} set @returns {{ head: string, items: string[] }[]} */
  function read(set) {
    if (set.skipped) return [{ head: t("skipped." + set.skipped), items: [] }];
    return set.arcs.length ? set.arcs.map(lines) : [{ head: t("none"), items: [] }];
  }

  /** The closed part. @param {{ formulas: string[], run: (formula: string) => Promise<any> }} o the formulas to pick from and the question to the engine @param {(label: string, text: () => Record<string, string>) => HTMLElement} copy */
  function block(o, copy) {
    if (!o.formulas.length) return null;
    const whole = document.createElement("details"), head = document.createElement("summary"), say = document.createElement("p"), pick = document.createElement("select"), label = document.createElement("label"), out = document.createElement("div");
    whole.className = "tp-losses flow-conditions";
    head.textContent = t("title");
    say.className = "tp-said tp-ions-status";   // not a verdict: the page tests count the verdict by `.tp-said:not(.tp-ions-status)`
    say.textContent = t("note");
    pick.append(new Option(t("choose"), ""), ...o.formulas.map(f => new Option(f, f)));
    label.className = "tp-pick";
    label.append(t("pick"), pick);
    out.setAttribute("role", "status");
    let shown = "", turn = 0;
    pick.onchange = async () => {
      const mine = ++turn, f = pick.value;
      shown = "";
      out.replaceChildren();
      if (!f) return;
      out.textContent = t("working");
      let text;
      try { text = read(await o.run(f)); } catch { text = [t("failed")]; }
      if (mine !== turn) return;
      const title = document.createElement("p"), list = document.createElement("ul");
      title.textContent = t("if", { f });
      for (const x of text) {
        const li = document.createElement("li"), inner = document.createElement("ul");
        li.append(x.head);
        for (const i of x.items) { const k = document.createElement("li"); k.textContent = i; inner.append(k); }
        list.append(li);
        if (x.items.length) li.append(inner);
      }
      shown = [title.textContent, ...text.flatMap(x => [x.head, ...x.items.map(i => "  " + i)])].join("\n");
      out.replaceChildren(title, list);
    };
    whole.append(head, say, label, out, copy(t("copy"), () => ({ "text/plain": shown })));
    return whole;
  }

  /** The lines the rules give for the ion of the product at `mzValue`: its loss, the rules and the groups; none for an ion that is no arc. @param {any} set the answer of the engine @param {number} mzValue @returns {string[]} */
  function about(set, mzValue) {
    if (!set || set.skipped || !Array.isArray(set.arcs)) return [];
    return set.arcs.filter((/** @type {any} */ a) => Math.abs(a.mz - mzValue) < 0.003).flatMap((/** @type {any} */ a) => { const x = lines(a); return [x.head, ...x.items]; });
  }

  U.losses = { block, read, about };
})();
