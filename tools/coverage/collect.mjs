// Collects which JavaScript functions a Chromium browser ran: pages, workers and the service worker (V8 precise coverage over the DevTools port).
// Started by tools/coverage/hook/sitecustomize.py, one process per browser: node collect.mjs PORT OUT.json; a line on stdin asks for a flush, answered with "ok".
import { writeFileSync } from "node:fs";
import { createInterface } from "node:readline";

const [port, out] = process.argv.slice(2);
// pack scripts have the bare address static/NAME; a test may serve a script of its own folder or add one by path: functions.mjs knows them by name
const OURS = /^(?!.*\/(?:vendor|esempi)\/).*(?:static\/|\.js(?:$|\?))/;
const INLINE = 1000;         // characters: a shorter text is a line of the test
const POLL_MS = 700;        // a worker that ends by itself loses at most this much
const sessions = new Set(), waiting = new Map(), seen = new Map();
let id = 0, ws;

const send = (method, params = {}, sessionId) => new Promise((ok, no) => {
  waiting.set(++id, { ok, no, sessionId });
  ws.send(JSON.stringify({ id, method, params, sessionId }));
});
// a service worker is attached after its start, never paused: a paused one leaves an offline page waiting for ever (e2e13)
const attach = { autoAttach: true, waitForDebuggerOnStart: true, flatten: true, filter: [{ type: "service_worker", exclude: true }, { type: "browser", exclude: true }, { type: "tab", exclude: true }, {}] };

async function start(sessionId) {
  sessions.add(sessionId);
  try {
    await send("Profiler.enable", {}, sessionId);
    // no counts, no blocks: each function is reported once, so asking often costs little and the code stays optimised
    await send("Profiler.startPreciseCoverage", { callCount: false, detailed: false }, sessionId);
  } catch { sessions.delete(sessionId); }       // a target without V8 (the browser, a tab)
  await send("Target.setAutoAttach", attach, sessionId).catch(() => {});
  await send("Runtime.runIfWaitingForDebugger", {}, sessionId).catch(() => {});
}

async function take(sessionId) {
  const r = await send("Profiler.takePreciseCoverage", {}, sessionId).catch(() => null);
  for (const s of r?.result ?? []) {
    // a test may put the text of a script in its page: it has no address, functions.mjs knows it by the ends of its functions
    const at = OURS.test(s.url) ? s.url : !/\.m?js/.test(s.url) && s.functions.some(f => f.ranges[0].endOffset > INLINE) ? `inline/${sessionId}-${s.scriptId}` : "";
    if (!at) continue;
    if (!seen.has(at)) seen.set(at, new Set());
    for (const f of s.functions) { const g = f.ranges[0]; if (g.count > 0) seen.get(at).add(`${g.startOffset}-${g.endOffset}`); }
  }
}
// each target on its own: one that does not answer (a page that is closing) must not stop the others
const asking = new Map();
const ask = s => asking.get(s) ?? asking.set(s, take(s).finally(() => asking.delete(s))).get(s);
const poll = () => Promise.all([...sessions].map(ask));
const flush = async () => { await Promise.all(asking.values()); await poll(); };
const save = () => writeFileSync(out, JSON.stringify(Object.fromEntries([...seen].map(([u, s]) => [u, [...s]]))));

async function connect() {
  for (let k = 0; k < 100; k++) {
    try { return (await (await fetch(`http://127.0.0.1:${port}/json/version`)).json()).webSocketDebuggerUrl; } catch { await new Promise(r => setTimeout(r, 50)); }
  }
  throw new Error("no DevTools port");
}

ws = new WebSocket(await connect());
await new Promise((ok, no) => { ws.onopen = ok; ws.onerror = no; });
ws.onmessage = e => {
  const m = JSON.parse(e.data);
  if (m.id) { const w = waiting.get(m.id); waiting.delete(m.id); if (m.error) w?.no(new Error(m.error.message)); else w?.ok(m.result); }
  else if (m.method === "Target.attachedToTarget") start(m.params.sessionId);
  else if (m.method === "Target.targetCreated" && m.params.targetInfo.type === "service_worker") send("Target.attachToTarget", { targetId: m.params.targetInfo.targetId, flatten: true }).catch(() => {});
  else if (m.method === "Target.detachedFromTarget") {
    const gone = m.params.sessionId; sessions.delete(gone);
    for (const [k, w] of waiting) if (w.sessionId === gone) { waiting.delete(k); w.no(new Error("detached")); }
  }
};
ws.onclose = () => { save(); process.exit(0); };
await send("Target.setAutoAttach", attach);
await send("Target.setDiscoverTargets", { discover: true });
setInterval(poll, POLL_MS);
createInterface({ input: process.stdin }).on("line", async () => {
  await Promise.race([flush(), new Promise(r => setTimeout(r, 5000))]);
  save(); console.log("ok");
}).on("close", () => { save(); process.exit(0); });
console.log("ready");
