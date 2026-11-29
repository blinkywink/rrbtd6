// The room code Worker's rules, against the local stand-in: node web/rooms/test/test_worker.mjs
import assert from "node:assert/strict";
import worker from "../src/worker.js";
import { environment } from "./dev_server.mjs";

const INVITE = `RR1-${"ab".repeat(32)}-${"cd".repeat(16)}`;
const call = (env, method, path, { body, auth, ip = "1.2.3.4" } = {}) => {
  const headers = { "CF-Connecting-IP": ip };
  if (auth) headers.Authorization = `Bearer ${auth}`;
  if (body !== undefined) headers["content-type"] = "application/json";
  return worker.fetch(new Request(`https://rusttd6.com${path}`, { method, headers, body }), env);
};
const create = async (env, invite = INVITE, ip) => call(env, "POST", "/api/rooms", { body: JSON.stringify({ invite }), ip });

{
  const env = environment();
  const made = await create(env);
  assert.equal(made.status, 201);
  const { code, secret, expires } = await made.json();
  assert.match(code, /^[23456789ABCDEFGHJKLMNPQRSTUVWXYZ]{8}$/);
  assert.match(secret, /^[0-9a-f]{64}$/);
  assert.ok(expires > Date.now() / 1000 + 5 * 3600);
  // Only a hash of the secret is kept.
  const row = env.sqlite.prepare("SELECT * FROM rooms").get();
  assert.notEqual(row.secret_hash, secret);
  // Looked up however it's typed.
  for (const typed of [code, code.toLowerCase(), `${code.slice(0, 4)}-${code.slice(4)}`]) {
    const found = await call(env, "GET", `/api/rooms/${typed}`);
    assert.equal(found.status, 200);
    assert.deepEqual(await found.json(), { invite: INVITE });
    assert.equal(found.headers.get("access-control-allow-origin"), null, "no cross-site reads");
  }
  assert.equal((await call(env, "GET", "/api/rooms/ZZZZZZZZ")).status, 404);
  assert.equal((await call(env, "GET", "/api/rooms/%E0%A4%A")).status, 404);
  // The wrong secret takes nothing down; the right one does.
  assert.equal((await call(env, "DELETE", `/api/rooms/${code}`, { auth: "0".repeat(64) })).status, 204);
  assert.equal((await call(env, "GET", `/api/rooms/${code}`)).status, 200);
  assert.equal((await call(env, "DELETE", `/api/rooms/${code}`, { auth: secret })).status, 204);
  assert.equal((await call(env, "GET", `/api/rooms/${code}`)).status, 404);
}
{
  // Only real invites, small bodies.
  const env = environment();
  for (const invite of ["", "RR1-x-y", `RR1-${"AB".repeat(32)}-${"cd".repeat(16)}`, `${INVITE}<script>`, 5, null]) {
    assert.equal((await create(env, invite)).status, 400, String(invite));
  }
  assert.equal((await call(env, "POST", "/api/rooms", { body: "{" })).status, 400);
  assert.equal((await call(env, "POST", "/api/rooms", { body: JSON.stringify({ invite: INVITE, pad: "x".repeat(2000) }) })).status, 413);
  assert.equal((await call(env, "GET", "/api/rooms")).status, 405);
}
{
  // Expired codes aren't found.
  const env = environment();
  const { code } = await (await create(env)).json();
  env.sqlite.prepare("UPDATE rooms SET expires = 1").run();
  assert.equal((await call(env, "GET", `/api/rooms/${code}`)).status, 404);
}
{
  // Guessing is rate limited per address; another address isn't held up.
  const env = environment({ lookups: 20, creates: 10 });
  let limited = 0;
  for (let i = 0; i < 25; i++) if ((await call(env, "GET", "/api/rooms/ABCDEFGH")).status === 429) limited++;
  assert.equal(limited, 5);
  assert.equal((await call(env, "GET", "/api/rooms/ABCDEFGH", { ip: "5.6.7.8" })).status, 404);
  for (let i = 0; i < 10; i++) assert.equal((await create(env)).status, 201);
  assert.equal((await create(env)).status, 429);
  // Without its rate limit binding it refuses rather than run unlimited.
  assert.equal((await call({ DB: env.DB }, "GET", "/api/rooms/ABCDEFGH")).status, 500);
}
{
  // The join page: opens the app, shows the code, runs no scripts.
  const env = environment();
  const page = await call(env, "GET", "/join/k7qp-m3xd");
  assert.equal(page.status, 200);
  const html = await page.text();
  assert.ok(html.includes("rrbtd6://join/K7QPM3XD") && html.includes("K7QP-M3XD"));
  assert.ok(!/<script/i.test(html));
  assert.match(page.headers.get("content-security-policy"), /default-src 'none'/);
  assert.equal(page.headers.get("x-frame-options"), "DENY");
  const bad = await call(env, "GET", "/join/%22%3E%3Cscript%3E");
  assert.equal(bad.status, 404);
  assert.ok(!(await bad.text()).includes("<script"));
  assert.equal((await call(env, "GET", "/nothing")).status, 404);
}
console.log("room code worker: all checks passed");
