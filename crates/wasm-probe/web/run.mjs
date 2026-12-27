// T77: serves the prepared site on 127.0.0.1 and plays each (match, engine) in headless Chromium, one at a time, each in a new page and
// Worker. node run.mjs SITE OUT RUNS... where a run is engine:match:repeat. What it writes holds the original's data: keep OUT ignored.
import { createServer } from "node:http";
import { readFile, writeFile, mkdir } from "node:fs/promises";
import { existsSync } from "node:fs";
import { createRequire } from "node:module";
import { join, normalize, extname } from "node:path";
import os from "node:os";

const { chromium } = createRequire(import.meta.url)("playwright");
const [site, out, ...runs] = process.argv.slice(2);
const types = { ".js": "text/javascript", ".mjs": "text/javascript", ".wasm": "application/wasm", ".json": "application/json", ".html": "text/html" };
const server = createServer(async (request, reply) => {
  const path = normalize(decodeURIComponent(new URL(request.url, "http://x").pathname));
  try {
    const body = path === "/" ? "<!doctype html><title>T77</title>" : await readFile(join(site, path));
    reply.writeHead(200, { "Content-Type": types[extname(path)] ?? (path === "/" ? "text/html" : "application/octet-stream") });
    reply.end(body);
  } catch { reply.writeHead(404); reply.end(); }
});
await new Promise(done => server.listen(0, "127.0.0.1", done));
await mkdir(out, { recursive: true });
const browser = await chromium.launch();
for (const run of runs) {
  const [engine, match, repeat] = run.split(":");
  const file = join(out, `${match}.${engine}.${repeat}.json`);
  if (existsSync(file)) continue;                      // resumable: a finished run is kept
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  const load = os.loadavg()[0];
  const answer = await page.evaluate(job => new Promise(done => {
    const worker = new Worker("/worker.js", { type: "module" });
    worker.onmessage = ({ data }) => done(data);
    worker.onerror = e => done({ failure: String(e.message ?? e) });
    worker.postMessage(job);
  }), { engine, match });
  await page.close();
  if (answer.failure) { console.log(`${run} FAILED ${answer.failure}`); process.exitCode = 1; continue; }
  await writeFile(file, JSON.stringify({ ...answer, load_before: load, browser: browser.version(), cpus: os.cpus().length }));
  console.log(`${run} ${answer.seconds.toFixed(1)} s, ${answer.ticks} ticks, load ${load.toFixed(2)}`);
}
await browser.close();
server.close();
