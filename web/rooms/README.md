# rusttd6.com: room codes and join links

A Cloudflare Worker (`src/worker.js`) with a D1 database. It does two things:

- **Short room codes.** A host's game lists its room's invite here and gets an 8-character code,
  shown in the lobby as `K7QP-M3XD`. Friends type the code, and their game looks up the invite.
- **Join links.** `https://rusttd6.com/join/K7QPM3XD` shows a page that opens RustTD6
  (`rrbtd6://join/K7QPM3XD`) straight into the room. The lobby's Copy Link button copies this link.

Without the Worker, games still work: rooms show the long invite instead, and pasting it still works.

## Security

- **The invite stays the real key to a room.** A code only stands in for it while the room is
  waiting for players.
- **Codes don't last.**
  - The host's game deletes its code when the match starts or the room closes.
  - Any code is gone after 6 hours.
- **Guessing doesn't work.**
  - Codes are 8 characters from 32 letters (40 bits).
  - Each address gets 20 lookups and 10 new rooms a minute.
  - Without its rate limit settings the Worker refuses everything rather than run unlimited.
- **Deleting needs the host's secret.**
  - The host gets a random secret with its code; the database keeps only its hash.
  - A wrong secret gets the same answer as a right one.
- **Only the game can use the API.**
  - No cookies, no CORS headers (other websites can't use the API), and no logging of invites.
- **The join page runs no scripts.**
  - Strict Content-Security-Policy, and it can't be framed.
  - The code is checked against the 32 letters before it's put in the page.

## What you do on Cloudflare (one time)

You need the `rusttd6.com` domain in your Cloudflare account, and Node.js on your computer. For a
different domain, change `rusttd6.com` in `wrangler.toml` and `SITE` in `coop/src/codes.rs`.

1. **Add the domain to Cloudflare.**
   - Dashboard → **Add a domain** → `rusttd6.com` → Free plan.
   - At your registrar, set the domain's nameservers to the two that Cloudflare shows.
   - Skip this step if you bought the domain through Cloudflare.
   - Wait until the domain shows **Active**.
2. **Log in from a terminal** in this folder (`web/rooms`). A browser opens; allow it.
   ```
   npx wrangler login
   ```
3. **Create the database.**
   ```
   npx wrangler d1 create rusttd6-rooms
   ```
   It prints a `database_id`. Paste it into `wrangler.toml` in place of
   `PASTE_THE_DATABASE_ID_HERE`.
4. **Create the table.**
   ```
   npx wrangler d1 execute rusttd6-rooms --remote --file schema.sql
   ```
5. **Deploy.**
   ```
   npx wrangler deploy
   ```
   This also sets up `rusttd6.com` to point at the Worker, and the hourly cleanup.
6. **Check it.** Each of these should show a page or a 404 reply, not an error:
   - Open `https://rusttd6.com/join/ABCD2345`: a "Join a RustTD6 room" page.
   - Open `https://rusttd6.com/api/rooms/ABCD2345`: `{"error":"not found"}`.

To update the Worker later, run `npx wrangler deploy` again.

## Testing locally (nothing to install besides Node 22.5+)

```
node web/rooms/test/test_worker.mjs          # the Worker's rules
node web/rooms/test/dev_server.mjs 8788      # a local stand-in for Cloudflare
```

With the stand-in running, a full relay match joined by code:

```
RRBTD6_ROOM_SERVICE=http://127.0.0.1:8788 python tools/tests/test_coop_transport.py target/game/coop-probe.exe --match --codes --players=3
```
