// Exercise the page's actual notebook persistence with an in-memory endpoint.
const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const vm = require("node:vm");
const src = readFileSync(join(__dirname, "../mzlab/web/explore.js"), "utf8");
const notebook = src.slice(src.indexOf("let nbTimer"), src.indexOf('document.addEventListener("visibilitychange", () => { if (document.visibilityState === "visible") nbSync()'));
const pend = readFileSync(join(__dirname, "../mzlab/web/nb-pendiente.js"), "utf8");
const dates = pend.slice(pend.indexOf("const NBLWW"), pend.indexOf("const NBP"));      // the real rule of the dates, field by field
const run = new vm.Script(dates + notebook + '\n;({ nbLoad, nbSave, nbSync, drain: () => nbQueue, base: () => nbBase })');

async function page(store, early) {
  let timer;
  const env = {
    NB: {}, E: { files: [] }, window: {}, structuredClone, Event, document: { dispatchEvent() {} },
    NBP: { legacySlots() {}, keep() {}, done() {}, take() {}, peek() {}, refused() {}, lost() {} },
    setTimeout(fn) { timer = fn; }, clearTimeout() { timer = null; },
    async fetch(url, opts) {
      assert.equal(url, "api/notebook");
      if (!opts) return { ok: true, json: async () => structuredClone(store.data) };
      store.posts++;
      if (store.fail === "reject") throw new Error("offline");
      if (store.fail === "status") return { ok: false };
      store.data = JSON.parse(opts.body);
      if (store.hold) return new Promise(resolve => { store.ack = () => resolve({ ok: true }); });
      return { ok: true };
    },
  };
  const api = run.runInNewContext(env);
  const loading = api.nbLoad();
  if (early) early(env.NB);      // the page changes its notebook while the stored one is being read
  await loading;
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

// a file opened while the stored notebook is still being read: the session the page made is not taken for a stored one
async function early() {
  const store = { data: { ket: "old" }, posts: 0 };
  const tab = await page(store, nb => { nb.session = ["first"]; });
  assert.equal(tab.base().session, undefined);
  tab.NB.ui = "view";
  await tab.nbSave(true);
  assert.deepEqual(store.data.session, ["first"]);
  assert.equal(store.data.ket, "old");
  const quiet = { data: { ket: "old" }, posts: 0 }, still = await page(quiet, nb => { nb.session = null; });
  await still.nbSave(true);
  assert.equal(quiet.posts, 0);
}

process.exitCode = 1;      // a promise that never settles ends node without an error: only the last line says that every case ran
(async () => {
  for (const fail of [null, "reject", "status"]) for (const remove of [true, false]) await retry(fail, remove);
  await stale();
  await reset();
  await early();
  process.exitCode = 0;
})().catch(err => { console.error(err); process.exitCode = 1; });
