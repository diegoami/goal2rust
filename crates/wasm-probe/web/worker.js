// T77: one match in a fresh module Web Worker, by the Rust wasm or by goal2's engine under Pyodide (probe.py).
const sha = async bytes => [...new Uint8Array(await crypto.subtle.digest("SHA-256", bytes))].map(x => x.toString(16).padStart(2, "0")).join("");
const decode = bytes => new TextDecoder().decode(bytes);
const get = async url => { const reply = await fetch(url); if (!reply.ok) throw new Error(`${url}: ${reply.status}`); return reply; };
const text = async url => (await get(url)).text();

async function inputs(match) {
  const [state, options, actions] = await Promise.all(["state.json", "match.json", "actions.json"].map(f => text(`/data/${match}/${f}`)));
  const [manifest, ds, code] = await Promise.all(["manifest.json", "ds.hex", "code_data.hex"].map(f => text(`/tables/${f}`)));
  return { state, options, actions, manifest, ds, code };
}

const binary = async url => new Uint8Array(await (await get(url)).arrayBuffer());

// A career match's record (T79): the season's handoff, its memory and the answers.
async function careerInputs(match) {
  const [handoff, actions] = await Promise.all(["handoff.json", "actions.json"].map(f => text(`/data/${match}/${f}`)));
  const [header, memory] = await Promise.all(["header.bin", "memory.bin"].map(f => binary(`/data/${match}/${f}`)));
  const [manifest, ds, code] = await Promise.all(["manifest.json", "ds.hex", "code_data.hex"].map(f => text(`/tables/${f}`)));
  return { handoff, actions, header, memory, manifest, ds, code };
}

function careerRequest(given) {
  const json = new TextEncoder().encode(`{"handoff":${given.handoff},"actions":${given.actions},"header_len":${given.header.length}}`);
  const request = new Uint8Array(4 + json.length + given.header.length + given.memory.length);
  new DataView(request.buffer).setUint32(0, json.length, true);
  request.set(json, 4), request.set(given.header, 4 + json.length), request.set(given.memory, 4 + json.length + given.header.length);
  return request;
}

async function rust(match) {
  const career = match.startsWith("career-");
  const given = await (career ? careerInputs : inputs)(match), started = performance.now();
  const { instance } = await WebAssembly.instantiateStreaming(get("/probe.wasm"), {});
  const x = instance.exports, loaded = performance.now();
  const request = career ? careerRequest(given) : new TextEncoder().encode(`{"state":${given.state},"match":${given.options},"actions":${given.actions},` +
    `"manifest":${JSON.stringify(given.manifest)},"ds":${JSON.stringify(given.ds)},"code_data":${JSON.stringify(given.code)}}`);
  const ptr = x.alloc(request.length) >>> 0;
  new Uint8Array(x.memory.buffer, ptr, request.length).set(request);
  const before = performance.now();
  const failed = x.run(ptr, request.length);
  const seconds = (performance.now() - before) / 1000;
  const out = i => new Uint8Array(x.memory.buffer, x.output_ptr(i) >>> 0, x.output_len(i) >>> 0).slice();
  if (failed) throw new Error(decode(out(0)));
  return { ...JSON.parse(decode(out(0))), events: decode(out(1)), result: decode(out(2)), memory_sha256: await sha(out(3)),
           pitch_sha256: await sha(out(4)), pitch_bytes: out(4).length, seconds, load_seconds: (loaded - started) / 1000,
           heap_bytes: x.memory.buffer.byteLength };
}

async function python(match) {
  const career = match.startsWith("career-");
  const given = await (career ? careerInputs : inputs)(match), started = performance.now();
  const { loadPyodide } = await import("/pyodide/pyodide.mjs");
  const py = await loadPyodide({ indexURL: "/pyodide/" });
  py.unpackArchive(await (await get("/engine.zip")).arrayBuffer(), "zip", { extractDir: "/app" });
  py.FS.writeFile("/app/probe.py", await text("/probe.py"));
  py.FS.mkdirTree("/data/tables");
  for (const [name, value] of [["manifest.json", given.manifest], ["ds.hex", given.ds], ["code_data.hex", given.code]]) py.FS.writeFile(`/data/tables/${name}`, value);
  py.runPython("import sys\nsys.path.insert(0, '/app')\nimport probe");
  const loaded = performance.now();
  if (career) {
    py.FS.writeFile("/data/header.bin", given.header), py.FS.writeFile("/data/memory_in.bin", given.memory);
    py.globals.set("handoff", given.handoff), py.globals.set("actions", given.actions);
  } else py.globals.set("state", given.state), py.globals.set("options", given.options), py.globals.set("actions", given.actions);
  const answer = JSON.parse(py.runPython(career ? "probe.play_career(handoff, actions, '/data/tables')" : "probe.play(state, options, actions, '/data/tables')"));
  const bytes = name => py.FS.readFile(`/data/${name}`);
  return { ...answer, memory_sha256: await sha(bytes("memory.bin")), pitch_sha256: await sha(bytes("pitch.bin")),
           pitch_bytes: bytes("pitch.bin").length, load_seconds: (loaded - started) / 1000, heap_bytes: py._module.HEAPU8.length };
}

onmessage = async ({ data: { engine, match } }) => {
  try { postMessage(await (engine === "rust" ? rust : python)(match)); }
  catch (error) { postMessage({ failure: String(error.stack ?? error) }); }
};
