// [T84] The GitHub Pages test copy of goal2's web app reads GOAL.DAT from the owner's bucket through this Worker (`goal2rust-data`); the app's own
// Worker, `goal2`, is not touched. It answers only that page's origin. That keeps a casual visitor out and is no secret: a request can claim any
// origin. Delete the Worker to withdraw the file.
const PAGE = "https://diegoami.github.io";

export default {
  async fetch(request, env) {
    const missing = () => new Response("Not found", { status: 404, headers: { "Content-Type": "text/plain", "Vary": "Origin" } });
    if (request.method !== "GET" || new URL(request.url).pathname !== "/GOAL.DAT" || request.headers.get("Origin") !== PAGE) return missing();
    const file = await env.DATA.get("GOAL.DAT");
    if (!file) return missing();
    return new Response(file.body, { headers: { "Content-Type": "application/octet-stream", "Cache-Control": "no-cache", "ETag": file.httpEtag,
      "Access-Control-Allow-Origin": PAGE, "Vary": "Origin" } });
  },
};
