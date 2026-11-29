// RustTD6 room codes and join links (rusttd6.com): a Cloudflare Worker with a D1 database.
//
//   POST   /api/rooms         {"invite": "RR1-..."} -> {"code", "secret", "expires"}   (host)
//   GET    /api/rooms/<code>  -> {"invite"}                                            (joiner)
//   DELETE /api/rooms/<code>  Authorization: Bearer <secret>                          (host)
//   GET    /join/<code>       a page that opens the game into the room (rrbtd6://join/<code>)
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
  const join = path.match(/^\/join\/([^/]{1,32})\/?$/);
  if (join && (request.method === "GET" || request.method === "HEAD")) return joinPage(normalize(join[1]));
  if (path === "/" && (request.method === "GET" || request.method === "HEAD")) return page("RustTD6", "<h1>RustTD6</h1><p>Got a room link from a friend? Open it and RustTD6 joins the room.</p>");
  return page("Not found", "<h1>Not found</h1>", 404);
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

function joinPage(code) {
  if (!code) return page("Not a room link", "<h1>Not a room link</h1><p>This link isn't a RustTD6 room. Ask your friend to send it again.</p>", 404);
  const shown = `${code.slice(0, 4)}-${code.slice(4)}`;
  const app = `rrbtd6://join/${code}`;
  // The code is only letters and digits from ALPHABET: nothing in it needs escaping.
  return page(`Join ${shown}`, `
<h1>Join a RustTD6 room</h1>
<p class="code">${shown}</p>
<p><a class="button" href="${app}">Open RustTD6</a></p>
<p>If RustTD6 doesn't open, start it and go to <b>Co-op</b> &rarr; <b>Join Match</b>, then enter the code above.</p>
<p class="small">The code works while the host's room is waiting for players, for up to 6 hours.</p>`, 200, app);
}

function page(title, body, status = 200, open = null) {
  // Opening the app: a refresh to its link (the browser asks first). No scripts on this site.
  const refresh = open ? `<meta http-equiv="refresh" content="0;url=${open}">` : "";
  const html = `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">${refresh}<title>${title}</title>
<style>body{font:16px/1.5 system-ui,sans-serif;max-width:32rem;margin:3rem auto;padding:0 1rem;color:#1c2a39;background:#f4f8fc}
h1{font-size:1.5rem}.code{font:700 2.25rem ui-monospace,monospace;letter-spacing:.1em}.small{color:#5a6b7c;font-size:.875rem}
.button{display:inline-block;padding:.75rem 1.5rem;background:#2f7de1;color:#fff;border-radius:.5rem;text-decoration:none;font-weight:600}
@media (prefers-color-scheme:dark){body{background:#101820;color:#e6eef6}.small{color:#9fb0c0}}</style></head><body>${body}</body></html>`;
  return new Response(html, { status, headers: headers("text/html; charset=utf-8") });
}

function json(value, status = 200) {
  return new Response(JSON.stringify(value), { status, headers: headers("application/json") });
}

function headers(type) {
  return {
    "Content-Type": type,
    "Cache-Control": "no-store",
    "Content-Security-Policy": "default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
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
