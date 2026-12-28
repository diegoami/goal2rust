// node --test tools/pages/data_worker.test.mjs
import assert from "node:assert/strict";
import test from "node:test";
import worker from "./data_worker.mjs";

const PAGE = "https://diegoami.github.io";
const env = { DATA: { get: async name => name === "GOAL.DAT" ? { body: "stand-in", httpEtag: '"e"' } : null } };
const ask = (path, origin, method = "GET", from = env) =>
  worker.fetch(new Request(`https://data.example${path}`, { method, headers: origin ? { Origin: origin } : {} }), from);

test("the page gets the file and may read it", async () => {
  const reply = await ask("/GOAL.DAT", PAGE);
  assert.equal(reply.status, 200);
  assert.equal(reply.headers.get("Access-Control-Allow-Origin"), PAGE);
  assert.equal(await reply.text(), "stand-in");
});

test("nothing for another origin, path or method", async () => {
  for (const [path, origin, method] of [["/GOAL.DAT", null], ["/GOAL.DAT", "https://example.org"], ["/", PAGE], ["/other", PAGE], ["/GOAL.DAT", PAGE, "POST"]]) {
    const reply = await ask(path, origin, method);
    assert.equal(reply.status, 404, `${method ?? "GET"} ${path} ${origin}`);
    assert.equal(reply.headers.get("Access-Control-Allow-Origin"), null);
  }
});

test("nothing while the bucket has no file", async () => {
  assert.equal((await ask("/GOAL.DAT", PAGE, "GET", { DATA: { get: async () => null } })).status, 404);
});
