// What a study costs, with a fake model that counts tokens and caches as the real one does (no paid call): a conversation with every tool of mzLab,
// one tool call per turn, sent through the real proxy. The two sizes are the ends of what was measured on the MCP route with real agents (25 to 75 calls).
// The cost is printed for the documentation; the test proves that a middle study fits the cap of one visitor and that a runaway one is stopped by it.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { CAPS } from "../assist-proxy.js";
import { setup, post, drain, orchestratorBody } from "./helpers.mjs";

const BYTES_PER_TOKEN = 3.5;
const tokens = (x) => Math.ceil(Buffer.byteLength(JSON.stringify(x)) / BYTES_PER_TOKEN);

/** The fake model: tools and system prompt written to the 1-hour cache once, the conversation read from the cache up to the last turn, `out` tokens a turn. */
function meteredModel(out) {
  let prefix = 0;
  let cached = 0;
  return async (_url, init) => {
    const b = JSON.parse(Buffer.from(init.body).toString("utf-8"));
    const first = tokens([b.tools, b.system]);
    const tail = tokens(b.messages);
    const usage = {
      input_tokens: 5,
      cache_read_input_tokens: prefix + cached,
      cache_creation: { ephemeral_1h_input_tokens: first - prefix, ephemeral_5m_input_tokens: Math.max(0, tail - cached) },
      output_tokens: 1,
    };
    prefix = first;
    cached = tail;
    const frames = [{ type: "message_start", message: { usage } }, { type: "message_delta", delta: { stop_reason: "tool_use" }, usage: { output_tokens: out } }, { type: "message_stop" }];
    return new Response(frames.map((f) => `event: ${f.type}\ndata: ${JSON.stringify(f)}\n\n`).join(""), { status: 200, headers: { "content-type": "text/event-stream" } });
  };
}

async function study({ calls, resultBytes, out }) {
  const s = await setup({ provider: { upstream: meteredModel(out), seen: [] }, rate: { limit: 1e9, period: 60_000 } });
  if (!s) return null;
  const llm = new s.rust.Llm(readFileSync(new URL("../../../docs/schemi/tools-1.json", import.meta.url), "utf-8"));
  const conv = { schema: "llm-conv/1", provider: "mzlab-demo", model: "claude-sonnet-5-5", system: "x", max_output_tokens: 1, messages: [{ role: "user", parts: [{ text: "x" }] }] };
  const req = JSON.parse(llm.request(JSON.stringify(conv)));
  llm.free();
  const tools = (typeof req.body === "string" ? JSON.parse(req.body) : req.body).tools;
  const messages = [{ role: "user", content: "Find the products of this compound" }];
  let done = 0;
  let stopped = null;
  for (; done < calls && !stopped; done++) {
    const r = await drain(await s.handle(post(orchestratorBody({ tools, messages })), "192.0.2.70"));
    if (r.status !== 200) {
      stopped = JSON.parse(r.text);
      break;
    }
    messages.push({ role: "assistant", content: [{ type: "tool_use", id: `t${done}`, name: "table_rows", input: {} }] });
    messages.push({ role: "user", content: [{ type: "tool_result", tool_use_id: `t${done}`, content: "r".repeat(resultBytes) }] });
  }
  return { done, stopped, dollars: JSON.parse(s.state()).c["s:session-0001"][0] / 1e6 };
}

test("the cost of a study: short, middle and runaway", async (t) => {
  const short = await study({ calls: 25, resultBytes: 6_000, out: 300 });
  if (!short) return t.skip("no wasm");
  const middle = await study({ calls: 50, resultBytes: 5_000, out: 300 });
  const long = await study({ calls: 74, resultBytes: 4_000, out: 300 });
  const runaway = await study({ calls: 70, resultBytes: 4_500, out: 1500 });
  const line = `cost of a study at Sonnet prices (fake model): ${[short, middle, long, runaway].map((x) => `${x.done} calls $${x.dollars.toFixed(2)}${x.stopped ? ` stopped (${x.stopped.params.limit || x.stopped.params.field})` : ""}`).join(", ")}`;
  process.stdout.write(`# ${line}\n`);
  t.diagnostic(line);
  assert.equal(short.stopped, null);
  assert.equal(middle.stopped, null);
  assert.equal(runaway.stopped?.error_key, "err.llm.proxy.budget");
  for (const x of [short, middle, long, runaway]) assert.ok(x.dollars * 1e6 <= CAPS.public.session, `${x.dollars}`);
});
