// Exercise the page's actual notebook persistence with an in-memory endpoint.
const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const vm = require("node:vm");
const src = readFileSync(join(__dirname, "../mzlab/web/explore.js"), "utf8");
const notebook = src.slice(src.indexOf("let nbTimer"), src.indexOf('document.addEventListener("visibilitychange", () => { if (document.visibilityState === "visible") nbSync()'));
const run = new vm.Script(notebook + '\n;({ nbLoad, nbSave, nbSync, drain: () => nbQueue, base: () => nbBase })');

async function page(store) {
  let timer;
  const env = {
    NB: {}, window: {}, structuredClone, Event, document: { dispatchEvent() {} },
    NBP: { legacySlots() {}, keep() {}, done() {}, take() {} },
    setTimeout(fn) { timer = fn; }, clearTimeout() { timer = null; },
    async fetch(url, opts) {
      assert.equal(url, "api/notebook");
      if (!opts) return { json: async () => structuredClone(store.data) };
      store.posts++;
      if (store.fail === "reject") throw new Error("offline");
      if (store.fail === "status") return { ok: false };
      store.data = JSON.parse(opts.body);
      if (store.hold) return new Promise(resolve => { store.ack = () => resolve({ ok: true }); });
      return { ok: true };
    },
  };
  const api = run.runInNewContext(env);
  await api.nbLoad();
  return { ...api, ...env, async save() { api.nbSave(); timer(); await api.drain(); } };
}

async function retry(fail, remove) {
  const store = { data: { ket: "old" }, posts: 0, fail };
  const tab = await page(store);
  if (remove) delete tab.NB.ket;
  else tab.NB.ket = "new";
  await tab.save();
  if (fail) {
    assert.equal(store.data.ket, "old");
    store.fail = null;
    store.data.drawName = "another tab";
    await tab.nbSync();
    await tab.save();
    assert.equal(store.data.drawName, "another tab");
  }
  await tab.save();
  assert.equal(store.posts, fail ? 2 : 1);
  const reopened = await page(store);
  assert.equal(reopened.NB.ket, remove ? undefined : "new");
}

async function stale() {
  const store = { data: { ket: "old" }, posts: 0, hold: true };
  const tab = await page(store);
  tab.NB.ket = "pending";
  const slow = tab.nbSave(true);
  store.hold = false;
  tab.NB.ket = "latest";
  await tab.nbSave(true);
  store.ack();
  await slow;
  assert.equal(tab.base().ket, "latest");
  await tab.save();
  assert.equal(store.posts, 2);
}

async function reset() {
  const store = { data: { ket: "old" }, posts: 0, hold: true };
  const tab = await page(store);
  tab.NB.ket = "pending";
  const slow = tab.nbSave(true);
  tab.NB.ket = "queued";
  const queued = tab.save();
  await Promise.resolve();
  tab.window.QQ_RESETTING = true;
  store.data = {};
  store.ack();
  await Promise.all([slow, queued]);
  assert.equal(store.posts, 1);
  assert.equal(store.data.ket, undefined);
  assert.equal(tab.base().ket, "old");
}

(async () => {
  for (const fail of [null, "reject", "status"]) for (const remove of [true, false]) await retry(fail, remove);
  await stale();
  await reset();
})().catch(err => { console.error(err); process.exitCode = 1; });
