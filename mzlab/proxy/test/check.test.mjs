// The question of check.mjs passes the closed body of the server, and its verdict names what the owner sees: on, off, spent.
import { test } from "node:test";
import assert from "node:assert/strict";
import { question, verdict } from "../check.mjs";
import { setup, post, drain } from "./helpers.mjs";

test("the check of the published server: on with a key, off without it, spent", async (t) => {
  const ask = async (over) => {
    const s = await setup(over);
    if (!s) return null;
    const r = await drain(await s.handle(post(question()), "192.0.2.44"));
    return verdict(r.status, r.text, r.headers["x-mzlab-spend"]);
  };
  const on = await ask({});
  if (!on) return t.skip("no wasm");
  assert.equal(on.state, "on");
  assert.match(on.text, /\$1\.00/);
  assert.equal((await ask({ secrets: { ANTHROPIC_KEY: "" } })).state, "off");
  const none = { session: 1, ip: 1, day: 1, month: 1 };
  assert.match((await ask({ caps: { public: none, owner: none } })).text, /budget is used up/);
  assert.equal(verdict(502, "<html>", null).state, "other");
});
