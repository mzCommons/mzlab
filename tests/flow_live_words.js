// The words of a card in Flow live (flow/lazy/flow-live-view.js without the DOM): one exact string for every state and for the card «Centroid spectra». Exit code 1 on the first failure.
const fs = require("fs"), vm = require("vm"), path = require("path"), assert = require("assert");
const ctx = vm.createContext({ document: { dispatchEvent() {} }, CustomEvent: function () {} });
ctx.FLOW = { message: p => `msg(${p.key})` };
ctx.globalThis = ctx;
vm.runInContext(fs.readFileSync(path.resolve(__dirname, "../flow/lazy/flow-live-view.js"), "utf8"), ctx);
const V = ctx.FLOW.liveView, w = e => V.look(e).word, t = e => V.look(e).title;
assert.strictEqual(w({ state: "waiting" }), "Waiting…");
// waiting for an earlier step (a file still importing) is blue «wait» with the hold mark, never the plan-error text; a real plan problem keeps its text
for (const e of [{ state: "waiting" }, { state: "blocked", blocked_by: "input.missing" }]) { const v = V.look(e); assert.deepStrictEqual([v.word, v.icon, v.tone, v.title], ["Waiting…", "hold", "wait", "Waiting for an earlier step to finish"]); }
for (const by of ["plan.problem", undefined]) { const v = V.look({ state: "blocked", blocked_by: by }); assert.deepStrictEqual([v.word, v.tone], ["Fix the plan first", "warn"]); }
assert.strictEqual(w({ state: "running", frac: 0.42, di: 6, parte: 3 }), "3 of 6 files · 42 %");
assert.strictEqual(w({ state: "running" }), "working");
assert.strictEqual(w({ state: "done", ms: 12000 }), "done in 12 s");
assert.strictEqual(w({ state: "reused" }), "Up to date"); assert.strictEqual(V.look({ state: "reused" }).title, "Up to date (nothing changed)");
// a card line is one short sentence (at most 28 characters: the card does not wrap); `title` is the whole sentence
assert.strictEqual(w({ state: "stale" }), "Settings changed: press Run");
assert.strictEqual(t({ state: "stale" }), "Settings changed: runs again on Run");
assert.strictEqual(w({ state: "blocked", blocked_by: "platform.computer" }), "Needs the desktop app");
assert.strictEqual(t({ state: "blocked", blocked_by: "platform.computer" }), "This step needs the desktop app (centroid parameters set by hand, or an input that the browser does not hold). Use the app.");
assert.strictEqual(w({ state: "blocked", blocked_by: "permission.memory" }), "Allow more memory: Run now");
assert.strictEqual(t({ state: "blocked", blocked_by: "permission.memory" }), "Large files: allow more memory with Run now");
assert.strictEqual(w({ state: "blocked" }), "Fix the plan first");
assert.strictEqual(t({ state: "blocked" }), "Fix the plan first (see Issues)");
assert.strictEqual(w({ state: "error", error: { error_key: "err.x", params: {} } }), "This step failed");
assert.strictEqual(t({ state: "error", error: { error_key: "err.x", params: {} } }), "msg(err.x)");
assert.strictEqual(t({ state: "error" }), "This step failed");
assert.strictEqual(w({ state: "refused" }), "This step was refused");
for (const st of ["waiting", "running", "done", "reused", "stale", "blocked", "error", "refused", "skipped", "paused", "cancelled"]) assert.ok(w({ state: st, ms: 900, blocked_by: "platform.computer" }).length <= 28, st);
assert.strictEqual(w({ state: "skipped" }), "skipped");
assert.strictEqual(w({ state: "paused" }), "paused");
assert.strictEqual(w({ state: "cancelled" }), "cancelled");
// live: the second card waits while the import runs, and leaves «Waiting…» by itself when the event of the import arrives
const ev = (instance, state, extra = {}) => ({ format: "flowlive/1", rev: 1, kind: "node", instance, state, ...extra });
V.ingest([ev("index", "running", { frac: 0.5 }), ev("detect", "blocked", { blocked_by: "input.missing" })]);
assert.strictEqual(V.look(V.node("detect")).word, "Waiting…");
V.ingest([ev("index", "done"), ev("detect", "running", { frac: 0.1 })]);
assert.strictEqual(V.look(V.node("detect")).word, "10 %");
V.clear();
// the card «Centroid spectra»: (files, files with a known mode, profile files with a centroid index, files that were centroid)
const c = V.centroidWords;
assert.strictEqual(c(7, 7, 0, 7), "7 files ready (already centroided)");
assert.strictEqual(c(7, 7, 7, 0), "7 files ready (centroided earlier)");
assert.strictEqual(c(7, 0, 0, 0), "Reading 7 files…");
assert.strictEqual(c(1, 1, 0, 1), "1 file ready (already centroided)");
assert.strictEqual(c(3, 3, 1, 1), "2 of 3 files ready (1 centroided earlier, 1 already centroided)");
assert.strictEqual(c(3, 3, 1, 2), "3 files ready (1 centroided earlier, 2 already centroided)");
assert.strictEqual(c(3, 3, 0, 0), "0 of 3 files ready");
assert.strictEqual(c(0, 0, 0, 0), "");
console.log("ok");
