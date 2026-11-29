// A local stand-in for Cloudflare running the room code Worker: Node's own SQLite for D1 and a
// per-minute counter for the rate limits. Nothing to install (Node 22.5 or later).
//
//   node web/rooms/test/dev_server.mjs [port]     (prints "listening <port>")
import http from "node:http";
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
import worker from "../src/worker.js";

export function environment({ lookups = 20, creates = 10 } = {}) {
  const db = new DatabaseSync(":memory:");
  db.exec(readFileSync(new URL("../schema.sql", import.meta.url), "utf8"));
  const statement = (sql) => {
    const s = db.prepare(sql);
    let args = [];
    const bound = {
      bind: (...a) => { args = a; return bound; },
      run: async () => { const r = s.run(...args); return { meta: { changes: Number(r.changes) } }; },
      first: async () => s.get(...args) ?? null,
    };
    return bound;
  };
  const limiter = (limit) => {
    const counts = new Map();
    return {
      limit: async ({ key }) => {
        const slot = `${key}:${Math.floor(Date.now() / 60000)}`;
        const n = (counts.get(slot) || 0) + 1;
        counts.set(slot, n);
        return { success: n <= limit };
      },
    };
  };
  return { DB: { prepare: statement }, LOOKUPS: limiter(lookups), CREATES: limiter(creates), sqlite: db };
}

export function serve(env, port = 0) {
  const server = http.createServer(async (req, res) => {
    const chunks = [];
    for await (const c of req) chunks.push(c);
    const body = chunks.length && req.method !== "GET" && req.method !== "HEAD" ? Buffer.concat(chunks) : undefined;
    const request = new Request(`http://127.0.0.1${req.url}`, { method: req.method, headers: req.headers, body });
    const response = await worker.fetch(request, env);
    res.writeHead(response.status, Object.fromEntries(response.headers));
    res.end(Buffer.from(await response.arrayBuffer()));
  });
  return new Promise((resolve) => server.listen(port, "127.0.0.1", () => resolve(server)));
}

if (import.meta.url === `file:///${process.argv[1].replace(/\\/g, "/")}` || process.argv[1].endsWith("dev_server.mjs")) {
  const server = await serve(environment(), Number(process.argv[2] || 0));
  console.log(`listening ${server.address().port}`);
}
