// mzlab/web/dirty-registry.js with a fake Tauri: the guard follows the sum of the areas, one dirty area asks its own question, two ask one shared question. See tests/test_dirty_registry.py.
const calls = [], listeners = {};
let jobs = false, onClose;
globalThis.window = {
  I18N: { t: k => k }, addEventListener(n) { calls.push("add:" + n); }, removeEventListener(n) { calls.push("remove:" + n); },
  __TAURI__: {
    core: { invoke: async (c, a) => { calls.push(a && "on" in a ? `${c}:${a.on}` : c); return c === "quit_jobs_ask" ? jobs : null; } },
    window: { getCurrentWindow: () => ({ onCloseRequested(f) { onClose = f; }, destroy: async () => { calls.push("destroy"); } }) },
    event: { listen: (n, f) => { listeners[n] = f; } },
  },
};
const R = await import("../mzlab/web/dirty-registry.js");
const state = { a: false, b: false, c: false }, saved = [];
const area = (id) => ({ id, label: id.toUpperCase(), refresh: async () => state[id], save: async () => { saved.push(id); state[id] = false; return true; }, confirm: async () => { calls.push("own:" + id); return true; } });
R.register(area("a")); R.register(area("b"));
const plain = { id: "c", label: "C", refresh: async () => state.c, save: async () => true };        // no own question: the shared one lists it
R.register(plain);
let slow = false, cancel = false;
R.mountQuit(globalThis.window.__TAURI__, async list => { calls.push("many:" + list.map(x => x.id).join("+")); if (slow) await new Promise(r => setTimeout(r, 10)); return !cancel; });
const out = [];
const flush = () => new Promise(r => setTimeout(r, 20));
const step = async (f) => { calls.length = 0; await f(); await flush(); out.push(calls.slice()); };
await step(async () => { state.a = true; R.setDirty("a", true); R.setDirty("b", false); });      // one dirty: guard armed once
await step(async () => { state.b = true; R.setDirty("b", true); });                                  // a second: no second arming
await step(async () => { await listeners["quit-requested"](); });                                    // Cmd+Q with two dirty: one shared question
await step(async () => { state.b = false; R.setDirty("b", false); await listeners["quit-requested"](); });  // only a: its own question
await step(async () => { state.a = false; state.b = false; state.c = true; R.setDirty("a", false); R.setDirty("c", true); await listeners["quit-requested"](); });    // an area without its own question: the shared one
await step(async () => { state.a = false; state.c = false; R.setDirty("c", false); });                                // all clean: released
await step(async () => { await listeners["quit-requested"](); });                                    // clean quit: no question
// a second quit request while the shared question is open is refused, not stacked
slow = true; state.a = true; state.b = true; R.setDirty("a", true); R.setDirty("b", true);
await step(async () => { await Promise.all([listeners["quit-requested"](), listeners["quit-requested"]()]); });
// the close button: with jobs running the window stays and no other question opens (theirs is quit-jobs.js); without, a clean page lets it go
slow = false; const ev = { preventDefault: () => calls.push("stay") };
jobs = true; await step(() => onClose(ev));
state.a = state.b = false; R.setDirty("a", false); R.setDirty("b", false); jobs = false; await step(() => onClose(ev));
// A job warning was accepted, but the subsequent unsaved-work question kept the window open.
cancel = true; state.c = true; R.setDirty("c", true);
await step(() => onClose(ev));
await step(() => listeners["quit-requested"]());
console.log(JSON.stringify(out));
process.exit(0);
