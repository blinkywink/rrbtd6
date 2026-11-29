// RustTD6 room codes: a Cloudflare Worker with a D1 database (the join links are the website's
// /join page, which only opens the game).
//
//   POST   /api/rooms         {"invite": "RR1-..."} -> {"code", "secret", "expires"}   (host)
//   GET    /api/rooms/<code>  -> {"invite"}                                            (joiner)
//   DELETE /api/rooms/<code>  Authorization: Bearer <secret>                          (host)
//
// The invite is what admits a player to a room; a code only stands in for it while the room waits
// for players. Codes are 8 characters from a 32-letter alphabet (40 bits), expire after 6 hours,
// and are deleted by the host when the match starts or the room closes. Lookups and listings are
// rate limited per address, so guessing codes gets nowhere. Only the secret's hash is stored.
// No cookies, no logs of invites, no cross-site access (no CORS headers).

const ALPHABET = "23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
const CODE_LEN = 8;
const TTL_SECONDS = 6 * 60 * 60;
const INVITE = /^RR1-[0-9a-f]{64}-[0-9a-f]{32}$/;
const CODE = /^[23456789ABCDEFGHJKLMNPQRSTUVWXYZ]{8}$/;
const MAX_BODY = 1024;

export default {
  async fetch(request, env) {
    try {
      return await route(request, env);
    } catch {
      return json({ error: "server" }, 500);
    }
  },
  // Hourly: expired codes go (lookups ignore them anyway).
  async scheduled(_event, env) {
    await env.DB.prepare("DELETE FROM rooms WHERE expires < ?").bind(now()).run();
  },
};

async function route(request, env) {
  const path = new URL(request.url).pathname;
  if (path === "/api/rooms") {
    return request.method === "POST" ? create(request, env) : json({ error: "method" }, 405);
  }
  const api = path.match(/^\/api\/rooms\/([^/]{1,32})$/);
  if (api) {
    const code = normalize(api[1]);
    if (request.method === "GET") return lookup(request, env, code);
    if (request.method === "DELETE") return remove(request, env, code);
    return json({ error: "method" }, 405);
  }
  return json({ error: "not found" }, 404);
}

/// A code as typed or linked (case and dashes don't matter), or null.
function normalize(text) {
  let code;
  try {
    code = decodeURIComponent(text).replace(/[-\s]/g, "").toUpperCase();
  } catch {
    return null;
  }
  return CODE.test(code) ? code : null;
}

async function allowed(limiter, request) {
  // Fails closed: without its rate limit binding the service refuses.
  if (!limiter) throw new Error("rate limit binding missing");
  const key = request.headers.get("CF-Connecting-IP") || "local";
  const { success } = await limiter.limit({ key });
  return success;
}

async function create(request, env) {
  if (!(await allowed(env.CREATES, request))) return json({ error: "slow down" }, 429);
  const length = Number(request.headers.get("content-length") || "0");
  if (length > MAX_BODY) return json({ error: "too large" }, 413);
  const text = await request.text();
  if (text.length > MAX_BODY) return json({ error: "too large" }, 413);
  let invite;
  try {
    invite = JSON.parse(text).invite;
  } catch {
    return json({ error: "bad request" }, 400);
  }
  if (typeof invite !== "string" || !INVITE.test(invite)) return json({ error: "bad invite" }, 400);
  const secret = hex(crypto.getRandomValues(new Uint8Array(32)));
  const hash = await sha256(secret);
  const expires = now() + TTL_SECONDS;
  // Old codes out of the way now and then (the hourly job does the rest).
  if (Math.random() < 0.05) await env.DB.prepare("DELETE FROM rooms WHERE expires < ?").bind(now()).run();
  for (let attempt = 0; attempt < 5; attempt++) {
    const code = newCode();
    const result = await env.DB.prepare("INSERT OR IGNORE INTO rooms (code, invite, secret_hash, expires) VALUES (?, ?, ?, ?)")
      .bind(code, invite, hash, expires).run();
    if (result.meta.changes === 1) return json({ code, secret, expires }, 201);
  }
  return json({ error: "busy" }, 503);
}

async function lookup(request, env, code) {
  if (!(await allowed(env.LOOKUPS, request))) return json({ error: "slow down" }, 429);
  if (!code) return json({ error: "not found" }, 404);
  const row = await env.DB.prepare("SELECT invite FROM rooms WHERE code = ? AND expires > ?").bind(code, now()).first();
  return row ? json({ invite: row.invite }) : json({ error: "not found" }, 404);
}

async function remove(request, env, code) {
  if (!(await allowed(env.LOOKUPS, request))) return json({ error: "slow down" }, 429);
  const auth = request.headers.get("Authorization") || "";
  const secret = auth.startsWith("Bearer ") ? auth.slice(7) : "";
  // The same answer whether or not the code and secret match: nothing to learn from it.
  if (code && /^[0-9a-f]{64}$/.test(secret)) {
    await env.DB.prepare("DELETE FROM rooms WHERE code = ? AND secret_hash = ?").bind(code, await sha256(secret)).run();
  }
  return new Response(null, { status: 204, headers: headers("text/plain") });
}

function json(value, status = 200) {
  return new Response(JSON.stringify(value), { status, headers: headers("application/json") });
}

function headers(type) {
  return {
    "Content-Type": type,
    "Cache-Control": "no-store",
    "Content-Security-Policy": "default-src 'none'; frame-ancestors 'none'",
    "X-Content-Type-Options": "nosniff",
    "Referrer-Policy": "no-referrer",
    "X-Frame-Options": "DENY",
  };
}

function newCode() {
  // 256 is a multiple of 32: every letter is equally likely.
  return Array.from(crypto.getRandomValues(new Uint8Array(CODE_LEN)), (b) => ALPHABET[b % 32]).join("");
}

function hex(bytes) {
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

async function sha256(text) {
  return hex(new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text))));
}

function now() {
  return Math.floor(Date.now() / 1000);
}
