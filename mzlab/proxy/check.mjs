// Asks the published server of the assistant one tiny question (Sonnet, about 1 cent) and says in plain words how it answers. Run by the workflow
// assistant-server.yml. Usage: node check.mjs <https://host> [--want-off]. Exit 0 = as wanted, 1 = not. It holds no key and prints no secret.
import { readFileSync } from "node:fs";

const MEANING = {
  "err.llm.proxy.off": "The server is published but the assistant is OFF: there is no key yet, the key is refused, or ASSIST_OFF is 1.",
  "err.llm.proxy.closed": "The server answers only its owner (PHASE is not 1).",
  "err.llm.proxy.budget": "The server works, but its budget is used up.",
  "err.llm.proxy.region": "The server refuses the country of this test machine.",
};

/** The request: the real system prompt (any other text is refused), a one-word answer and no tools. */
export function question() {
  const prompt = readFileSync(new URL("../../crates/mzlab-llm/data/assist/01_sistema.md", import.meta.url), "utf-8");
  return { model: "claude-sonnet-5-6", max_tokens: 400, stream: true, output_config: { effort: "low" }, system: prompt, messages: [{ role: "user", content: "Reply with the single word: ready" }] };
}

/** What an answer means: {state: "on" | "off" | "other", text} @param {number} status @param {string} body @param {string | null} spend */
export function verdict(status, body, spend) {
  if (status === 200) {
    const cap = Number((spend || "").split("/")[1]) / 1e6;
    return body.includes("message_stop") ? { state: "on", text: `The assistant is ON and Claude answered. Limit of one conversation: $${cap.toFixed(2)}.` } : { state: "other", text: "Claude started to answer but the answer was cut." };
  }
  let key = "";
  try {
    key = JSON.parse(body).error_key || "";
  } catch {
    // not the server of mzLab: the status speaks
  }
  return { state: key === "err.llm.proxy.off" ? "off" : "other", text: MEANING[key] || `Unexpected answer: HTTP ${status} ${key || body.slice(0, 300)}` };
}

if (process.argv[1] && import.meta.url.endsWith("/check.mjs") && process.argv[1].endsWith("check.mjs")) {
  const [host, want] = process.argv.slice(2);
  const r = await fetch(`${host}/v1/messages`, {
    method: "POST",
    headers: { "content-type": "application/json", origin: "https://mzcommons.github.io", "x-mzlab-session": `check-${Date.now()}` },
    body: JSON.stringify(question()),
  });
  const v = verdict(r.status, await r.text(), r.headers.get("x-mzlab-spend"));
  console.log(v.text);
  process.exitCode = v.state === "on" || (want === "--want-off" && v.state === "off") ? 0 : 1;
}
