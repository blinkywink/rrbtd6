# BTD6 community mods (Content Browser) in RustTD6

Goal: let players see the mods other BTD6 players published through 58.0's Content Browser
(Mods tab) and add them to RustTD6 through the existing importer (OFFICIAL_MODS.md,
tools/assets/official_mods.py). Read-only: no uploads, likes, reports or account changes.

This file records how BTD6 58.0 does it (from GameAssembly.dll / global-metadata.dat of the Steam
58.0 build, Ghidra decompiles under research/dumps/decomp, string literals resolved with
tools/il2cpp/literal.py) and four read-only requests made on 2026-12-01 to check the formats.

## Short answer

| | How BTD6 does it | Needs an NK account / signing? |
|---|---|---|
| **Download one mod** (by id / share code) | `GET https://static-api.nkstatic.com/appdocs/11/es/mods/<id>` (public CDN) | **No.** Plain GET, no headers, no session |
| **List / search / sort mods** | `POST https://api.ninjakiwi.com/utility/es/search/full` (LiNK API, Elasticsearch query, index `mods`) | **Yes, in practice.** Every LiNK request is signed with BTD6's per-SKU secret and the current session |
| Public listing without signing | NK Open Data has `GET https://data.ninjakiwi.com/btd6/maps/filter/newest` for maps | No `mods` feed exists (`/btd6/mods/filter/newest` returns 404) |

So: downloading a community mod whose code you know is anonymous and easy; *browsing* the list is
only possible by acting as the BTD6 client on NK's account API. Recommendation at the end.

## Downloading a mod (anonymous, verified)

`PlayerContentManager.DownloadContentData` (`<DownloadContentData>d__63.MoveNext`):

1. `SocialBoundaryUtils.TryPassSocialBoundary(8, ...)` (the game's age / social gate, client side).
2. URL: `string.Format("/appdocs/{0}/es/{1}/{2}", appID, ContentType.GetEsIndex(), contentId)`
   resolved against `EnvironmentExtensions.GetUriForCdn(environment, path)`. Production CDN host
   (the `UrlsDefinitionAttribute` blob in global-metadata.dat): `static-api.nkstatic.com`; BTD6's
   appID is 11 (also what tools/assets/fetch_live_events.py uses).
3. `HttpRequestFactory.Get(url)`: a plain GET with no auth envelope.
4. `PlayerContentManager.DecompressAndDeserialise`: Base64 (`FromBase64Transform`) -> zlib
   (`ZlibStream`, DotNetZip) -> JSON (Newtonsoft). For mods the model is `ModContentModel`
   (one member, `modPackage`: the same `ModPackageModel` the importer already reads); then
   `PackageCapabilities.ReadsAll` and the package is saved to `ModDataStorage`
   (`Mods/ContentData/<id>`, which official_mods.py already scans).

`ContentTypeExtensions.GetEsIndex`: 0 `challenges`, 1 `odysseys`, 2 `maps`, 3 `mods`.

Checked with one map (no public mod id was at hand; maps take the identical code path):
`GET https://static-api.nkstatic.com/appdocs/11/es/maps/ZFVDWEO` (id from the Open Data newest
list) -> 200, `text/plain`, 3,080 bytes, `Server: BunnyCDN`, `Cache-Control: public, max-age=1200`,
weak ETag; body `eJzt...` = base64 of a zlib stream (`78 9c`) of
`{"customMapModel":{...},"name":...,"mode":...,"difficulty":...}`. A mod is expected to decode to
`{"modPackage":{"manifest":...,"patches":[...],"modifiers":[...]}}`.

**Share code = content id (settled from the 58.0 decompiles, 2026-12-02).** What the player types
into the Content Browser's search box goes `ContentBrowser.RunSearch` (`<RunSearch>d__165`):
`BrowserBase.TryReadShareLink(text)` first: for each `ContentType` (Challenge, Odyssey, Map, Mod,
Game: `NinjaKiwi.GUTS.Models.ContentBrowser.ContentType`) `ShareLinkAt` builds the prefix
`string.Format("{0}/{1}/", "https://join.btd6.com", type)`, finds its last ordinal
(case-sensitive) occurrence, takes the 7 characters after it and keeps them if
`ContentBrowserLoader.IsValidContentId` passes; the rightmost match wins and opens that type's tab.
Otherwise the text itself is used after `String.Trim()`. `IsValidContentId`: length exactly 7 and
the static `Regex("^[a-zA-Z]+$")` (ContentBrowserLoader .cctor). That string then goes unchanged
(no ToUpper anywhere on the way: `TabOfCodeAsync`, `ShowCode`, `GetContentWithId`,
`DownloadContentData`) into the CDN path. So the in-game code *is* the content id: 7 ASCII
letters, case as typed (BTD6 shows codes in capitals). No conversion is needed.

Not verified (no public mod id was at hand): what the CDN returns for a deleted / superseded mod
(likely 404 or the old blob; `PlayerContentInfo.isDeleted` / `isSuperseded` live in the search
index, not the blob). The client treats 404 / 410 as "no such mod".

The importer reads plain or DGDATA JSON, not base64+zlib, so the download step must decode to JSON
before writing the file (or the importer learns a third envelope).

## Listing, searching and sorting (LiNK API, signed)

Call chain: `ContentBrowserLoader.RunContentSearch` -> `ContentBrowserQueries.Search`
(`<Search>d__38`) -> `PlayerContentManager.GetPlayerContentSearchResult` (`d__79`) ->
`NinjaKiwi.LiNK.Api.utils_ESFullSearch.Call(index, query, options, limit, offset, ...)` ->
`EndpointBase.SendAndReceive` -> `EndpointBase.Send` -> `Authority.Authorise` ->
`HttpRequestFactory` POST.

- **Endpoint:** `https://api.ninjakiwi.com/utility/es/search/full` (path literal; host from the
  production `UrlsDefinition`: api `api.ninjakiwi.com`, cdn `static-api.nkstatic.com`, priority cdn
  `fast-static-api.nkstatic.com/storage/static`, webview `webview.ninjakiwi.com`; staging hosts
  also ship). `/utility/es/search` (Utils_ESSearch, body plus an `options` object) is the smaller
  sibling; the browser uses `/full`.
- **Query** (NinjaKiwi.GUTS.Utils.ElasticSearch): a raw Elasticsearch bool query built client side.
  `ElasticQuery { boolQuery: QueryObjects { must, must_not, filter, should, minimum_should_match } }`
  with `term`, `match`, `exists` and Painless `script` clauses (`PainlessScript { lang, source,
  parameters }`), `ElasticQueryOptions { sort, search_type }` (SortType asc/desc; SearchType
  query_then_fetch / dfs_query_then_fetch). Mod-specific parts (`ContentBrowserQueries`):
  `ApplyMods` adds `exists: mods` (or filters it out); `ApplySearchFilters` adds `owner`, `modType`
  (WriteModType: gameplay vs cosmetic) and `customMaps` terms; `ApplyCurationFilters` adds
  Painless scripts over `availabilityScore`, `validationCount`, `rejectionCount`
  (e.g. `doc['availabilityScore'].value >= {n}`); `GetPlayerContentSearchResult` adds
  `isDeleted: false`; featured uses sort `createdAt` + a `featured` id list; time spans
  (`AdvSearchTimeSpan` last24Hours / lastWeek / lastMonth / allTime) and version filters come from
  `ContentBrowserQuery.GetTimeFilter / GetVersionFilter`; "trending" is
  `ContentBrowserTrendingQuery` (day weights).
- **Paging:** `limit` + `offset` arguments; the page size and the minimum spacing between searches
  and page loads are server settings (`ContentBrowserSettings`: `minSearchInterval`,
  `minPageLoadInterval`, `maxListSize`, `maxCacheMb`, `maxCacheCount`, `featuredQueryCacheTime`,
  `requireAcctToLike`), delivered with the live game settings.
- **Response:** total + a list of `ESDocument { ID, CreatedAt, Document }`; the game maps it to
  `PlayerContentSearchResult { totalItems, playerContentInfos }`. Each `PlayerContentInfo` has
  `id, owner (nkapiID), contentName, createdAt, gameVersion, gameVersionNumber, stats { plays,
  playsUnique, wins, losses, upvotes, restarts, ... }, isDeleted, contentType, availabilityScore,
  curations, validationCount, rejectionCount, groupId, isSuperseded, isPending, versionIndex,
  sourceId, canCopy, isOpenUse, versionCreatedAt, mods, customMaps, modType, ...`. The mod's icon
  is not in the listing; it is `manifest.icon` inside the package (so a card's icon needs the CDN
  blob). The author's display name is resolved separately (`PlayerContentManager.GetAuthorName`).
- **Envelope / auth** (`EndpointBase.Send`, `Authority.Authorise`, `Transfer.Auth`): the JSON body
  is wrapped with `auth { session, appID, skuID, deviceID }`, a nonce (`Generate64BitNonce`, 19
  digits) and `sig = MD5(sessionString + skuSignature + data + nonce)` (hex). `skuSignature` is a
  per-SKU secret the BTD6 client carries (`ApiParameters { appID, skuID, skuSignature }`).
- **Session:** `utils_ESSearch` / `utils_ESFullSearch` sit on `NinjaKiwi.LiNK.Api` (built with the
  same parameters object as the login / create-account endpoints), not on `LiNKAccount` (where
  `storage_Load`, `user_Current`, `utils_ESCreate/Update` live). So the client does not insist on a
  logged-in session for search, but `Authorise` always reads a string from the current `Session`
  object, and every BTD6 install has at least an anonymous LiNK account (`/user/create/anonymous`).
  Whether the server accepts a search with no session id was not tested (it would need the signing
  secret; see below).

Other ContentBrowser endpoints (`/contentBrowser/getInfo`, `/curation/*`, `/accolades/*`,
`/report`) are account actions and out of scope.

## What is possible without an account

- **Add by code:** yes. A player who has a mod's code (shared on Discord / Reddit / in game) can
  paste it and RustTD6 fetches the package from the public CDN. No NK account, no session, no
  secret, one cacheable GET.
- **Browse / search / sort:** not without signing requests as the BTD6 client. NK Open Data
  (`data.ninjakiwi.com/btd6/...`, NK's official public read-only API) lists maps and challenges
  but has no mods feed in 58.0 (404). Its root page is behind a Cloudflare challenge; the JSON
  routes are not.

## Proposed design for RustTD6

**Phase 1 (do now, anonymous):** a "Community" tab next to "Online" in the Mods screen
(renderer/src/mod_browser.rs; the Online tab is the rusttd6-mods catalogue in mod_catalog.rs).

- A code field + "Add". On Add: validate the code (A-Z / 0-9, short; never put anything else in
  the URL), `GET https://static-api.nkstatic.com/appdocs/11/es/mods/<CODE>` on a background thread
  (one request, 20 s timeout, no retry loop, 4 MB cap like fetch_live_events.py), decode
  base64 -> zlib -> JSON, require a `modPackage` with a `manifest`, and write it as plain JSON to
  RustTD6's own folder (e.g. `<RustTD6 data>/community_mods/<CODE>.json`, not BTD6's
  `Mods/ContentData`, so BTD6's own files are never touched). Add that folder to
  `official_mods.py`'s sources (or pass it in) so the normal import turns it into
  `mods/btd6-<id>/mod.json` with the same exactness rules and error reporting.
- Card: name / description / version / `gameVersion` from the manifest, the icon rendered from
  `manifest.icon` (ModIconModel; the Icon Studio format, already parsed for local mods if the
  importer handles icons, else a placeholder), "Imported from code XXXX", Update (re-fetch with
  If-None-Match on the stored ETag) and Remove.
- Caching: keep the raw blob + ETag + fetch time; never fetch the same code more than once per
  20 min (the CDN's own max-age=1200); a re-import works fully offline from the cache.
- Offline: the tab shows the cached mods and their import state; Add shows "Needs an internet
  connection" without retrying. Nothing online runs at startup; only the Add / Update click sends a
  request.
- Politeness: one request at a time, a minimum gap of a few seconds between user-triggered fetches,
  a fixed generic User-Agent, no parallel downloads (see memory note: NK rate-limits by IP and a
  ~6-request burst once got the home IP blocked; this is the CDN, not the account API, but the same
  rule applies).

**Phase 1 as built (2026-12-02):** `renderer/src/community_mods.rs` + the Community tab in
`renderer/src/mod_browser.rs`.

- The tab (fifth list tab, BTD6's EnterCodeIcon) shows a code field (typing, Ctrl+V, Enter) and
  Add over the downloaded mods; the details pane shows the manifest's name, code, version, game
  version and description, the import state ("Imported as the mod btd6-<id>", the importer's
  reasons when it can't, "Importing...", or "needs 58.0 game data") and Remove. With nothing
  added it explains the feature. Hidden while viewing a co-op room's mods, like Online.
- `parse_code` reads text exactly as RunSearch does (above): a join.btd6.com/Mod link or a
  trimmed 7-letter code; links of other types say "that's a map / challenge ...". Nothing but a
  valid id is ever put in the URL.
- `Worker::add` (one job at a time; a new request at most every 5 s) -> `add_with`: a code
  fetched in the last 20 minutes (found or 404) answers from the cache with no request; else one
  `rrbtd6_coop::codes::https_fetch` GET (20 s timeout, 4 MB cap, no redirects, User-Agent
  "RustTD6", `If-None-Match` with the stored ETag when a copy exists). 200: Base64 -> zlib ->
  JSON (16 MB cap), must be `{"modPackage": {"manifest": ...}}`, written pretty-printed to
  `<install>/mods_btd6_community/<code>.json` (tmp + rename); 304: copy kept; 404/410: "No BTD6 mod
  has the code X ..." (a copy downloaded before stays); 429 / other / network error: a clear
  message, nothing changed, not cached. The ETag and check time live in `.state/<code>.json` (a
  subfolder, which the importer doesn't read).
- After a download the normal import runs (`official_mods::refresh_in_background`, queued if one
  is running): `official_mods.py import` reads `mods_btd6_community` beside BTD6's own folders
  (`community_sources`), so the mod becomes `mods/btd6-<id>` or a greyed entry with its reasons;
  the Mods page rescans when the import finishes.
- Remove deletes the download, its `.state` record, the `mods/` folder whose
  `.btd6_official.json` names that file, its lines in the import report, and takes the mod out of
  the enabled list.
- Not done: the maker's name (needs the account service). The Icon Studio icon is drawn (see
  "Previews and icons" below). Adding the same code again after 20 minutes is the "Update" (a
  conditional GET).
- Live check: see "Requests made" below.

**Phase 2 (browsing list), only with a public route:** a list with name, author, icon,
upvotes / plays and sort (newest / trending / most liked) needs the ES search. Options:

1. Wait for / ask NK for a mods feed on Open Data (it has the map equivalent). If it appears, the
   tab lists `data.ninjakiwi.com/btd6/mods/filter/<newest|trending|mostLiked>` pages (25 per page,
   `next` / `prev` links), cached for minutes, then Add downloads from the CDN as above.
2. (Chosen by the user, 2026-12-02, on their own account and at their own risk.) A maintainer-run
   indexer signed in with the user's own BTD6 linking code, publishing only public listing fields
   to the catalogue repo; players never sign in. See "Indexer" below.

## Indexer (tools/assets/index_community_mods.py, maintainer-run)

Run by hand in an interactive terminal (`python -I tools/assets/index_community_mods.py`); nothing
in the game client calls it. Offline tests: `python -I tools/assets/test_index_community_mods.py`.

- **Client parameters**, per build, in memory only: `PlayerService.GetDefaultApi` (located through
  the metadata) builds LiNK's `Api` with appID 11 (`mov r8d,0Bh`) and, as its 5th argument
  (`mov [rsp+20h],rcx`), a 16-character string literal loaded from a metadata-usage slot: that is
  the signing parameter. `--check-install` finds it without sending anything. SKU: 58.0's
  `PlayerService.get_SKU_ID`, Windows desktop: Steam 35 (0x23), Epic 1136 (0x470).
- **Sign-in** (as the removed link_account.py did, commit 1807fa00): the typed linking code
  (hyphen removed, LinkCodeSignInPanel.GetAuthToken) in one `POST /user/login/token`, data
  `{"token","sessionTicket":null}`, `auth.session` null; the answer's `data` must pass
  HMAC-SHA1 with the parameter. The session is saved DPAPI-encrypted under
  `%LOCALAPPDATA%/rrbtd6/native-account/session-community.dpapi` (Linux / macOS: owner-only
  `~/.config/rusttd6-indexer/session-community.json`, folder 0700); `--sign-out` deletes it; an
  expired one prompts again; `--sign-in` only signs in. The code, session and parameter are never
  printed, logged or stored elsewhere.
- **Session lifetime / renewal**: a linking-code session's `expires` is sign-in + 365 days
  (8760 h, seen 2026-12-02). 58.0 never renews it: `Api.LoadSessionFromModel` builds a plain
  `Session` (StandardSession), whose `Renew` @0x1833ea770 returns a completed task; only
  `SecureSession.Renew` @0x1833ea570 (<Renew>d__4 @0x1833f1020) re-logs in, with
  `User_LoginSession` (`POST /user/login/session`, the session's encrypted id plus a fresh ticket
  from the platform provider it was built with), and only `Api.ConvertToSecureSession`
  (PlayStation storage) makes one. `User_RefreshSession.Call` throws NotImplementedException. On
  Steam the game signs in again with a Steam ticket, which a headless host can't make. So the
  indexer doesn't renew: `--session-status` (no network) exits 0 ok, 2 under 30 days left, 3 none /
  expired, and the host job turns 2 / 3 into a notice (below).
- **Search**: `Utils_ESFullSearch.Call`'s data model `{index, query, options, limit, offset, hint}`
  (anonymous type 171 in NinjaKiwi.LiNK), index `mods`, signed with the session
  (`MD5(session + parameter + data + nonce)`). Query: `ElasticQuery.boolQuery` serialises as
  `bool` (its JsonProperty, read from the metadata's attribute data; `PainlessScript.parameters`
  is `params`, `PlayerContentInfo.contentName` is `challengeName`), with
  GetPlayerContentSearchResult's `isDeleted: false` term and, with `--min-availability N`, the
  curation floor in the game's own Painless form `doc['availabilityScore'].value >= N`.
  Options: `ElasticQueryOptions.sort` by `stats.upvotes`, then `stats.plays`, then `createdAt`,
  each descending (popular first), `_id` as a tie-break.
- **Pace and stops**: one request at a time, at least 5 s apart (default 8 s; the server's
  `minSearchInterval` / `minPageLoadInterval` come with the live settings, which the tool doesn't
  fetch; raise `--gap` if they are larger), 25 per page, at most 2,000 hits per run (`--cap`).
  HTTP 429, any other HTTP error, an error envelope, an unsigned / unverifiable answer or a format
  change stops the run at once; there are no retries. Progress is kept after every page.
- **Resume and refresh**: `research/dumps/community/state.json` (git-ignored) keeps, per sort, the
  offset reached and whether it ended; the next run continues there, a finished sort starts over
  (refreshing plays / upvotes of known mods). It also keeps the search's `totalItems`, shown as
  "indexed N of TOTAL" in the tool, in community.json and in the tab's header.
- **Listing fields** (`--show-fields`: one search, prints only the answer's key names, nested,
  no values; ran once 2026-12-02): the answer is `{found, next, results, total}`; an item has
  `availabilityScore, challengeName, createdAt, curations[], gameVersion, gameVersionNumber, groupId,
  id, isArcadePlayer, isDeleted, isNetflixPlayer, isOpenUse, isPending, isSwitchPlayer, isUnlosable,
  isUnwinable, latestVersionBeaten, map, modType, odysseyDifficulty, owner, pageFile, properties{...},
  rawAccolades{Awesomer_qt, Awesomer_ts, Fun_qt, Fun_ts}, rejectionCount, stats{firstWin, latestWin,
  losses, lossesUnique, plays, playsUnique, restarts, upvotes, wins, winsUnique}, topContributors{top1,
  top2}, validationCount, versionCreatedAt, versionIndex`. No description, tags or icon: those are
  in the package.
- **Kept**: code, name, created, updated (`versionCreatedAt`), version_index, gameVersion,
  modType, open_use, and the counts plays, players (playsUnique), upvotes, wins, winners, losses,
  losers, restarts, awesome / fun (accolade quantities); an author display name
  only if the listing document carries one (PlayerContentInfo has only `owner`, an account id,
  which is never read; the game resolves names with a separate account lookup the tool doesn't
  make). Deleted, superseded and pending versions are dropped.
- **Publish**: `--publish <dir>` writes `community.json` (no network; header, then one mod per
  line, most upvoted first, so it is deterministic). The indexer host force-pushes it as a single
  orphan commit to the catalogue's `community` branch (see "Indexer host"); main keeps the README
  and index.json. The client fetches it once when the Community tab opens
  (community_mods::LISTING_URL, falling back to main's copy) and lists it (sorts: Most upvoted
  (default), Most played, Newest, Recently updated; the toolbar search; 50 rows per Show More); Add
  downloads through the CDN path above. community.json carries listing fields only.
- **`--details`** (optional maintainer tool, never published): fetches listed mods' packages from
  the CDN into `research/dumps/community/packages` (one request >= 1.5 s apart, most upvoted first,
  ETag, resumable, 429 / errors stop) to check package formats offline.
- **Not verified** (no live request was made while building it): the exact JSON shape of the
  search answer (`PagedCollection<ESDocument>`: `totalItems`, `itemList`; the item's document key
  is read tolerantly), whether `SortBy` writes `{field: {"order": "desc"}}` or `{field: "desc"}`,
  the trending sort (`ContentBrowserTrendingQuery` needs the server's day weights, so it isn't
  used), and the game's exact curation / version filters per tab (TabSettings from live settings).
  The first run tells: a rejected query stops after one request.

## Indexer host (tools/indexer/, README there)

A lingering systemd user timer on an always-on Linux box (the user's mini PC) runs
`tools/indexer/run.sh` at 03:00 and 15:00 UTC plus up to 2 h random delay (Persistent): flock
(never two runs), `--check-install`, `--session-status` (no usable session: the NK listing pass is
skipped), the per-sort list pass (5,000 per sort, 100 per search, 8 s apart; mods, then challenges: see "Challenges, per-sort lists and chunked files"), `--details`
only if `DETAILS=1` in its config.env, `--publish`, and, only when the mods or the status changed (run
timestamps ignored), one orphan commit of `community.json`, the chunk files and `status.json` force-pushed to
`community` with a write deploy key for that repo only, as blinkywink. History never grows there.

- Listing URL: `https://raw.githubusercontent.com/blinkywink/rusttd6-mods/community/community.json`
  (clients fall back to main/community.json). Size, listing fields only: about 230 B per mod,
  ~0.85 MB for all ~3,600 mods (measured 2026-12-02; had package details / icons been merged in,
  ~1,100 B per such mod, ~4.0 MB, at the client's 4 MiB MAX_LISTING).
- Notices: `NOTICE.txt` on the host, the run log, and `status.json` on the branch
  (`needs_linking_code`, `notices`; no account data). The deploy key can't open GitHub issues, so
  `status.json` is the public flag.
- Game files: the user's own `GameAssembly.dll` and `global-metadata.dat` in the host's private
  `~/rusttd6-indexer/game` (0600), copied by `tools/indexer/deploy.sh <host> --game-only` when
  their SHA-256 changed (after a BTD6 update). Never in a repository.
- Sign-in, first time and yearly: `ssh -t <user>@<host> ~/rusttd6-indexer/sign-in.sh`.

## Challenges, per-sort lists and chunked files (indexer, 2026-12-08)

Owner rules: store as little as possible (the client reads the rest live from NK by code), and the
client never downloads a whole index: it loads chunks as the player pages through the browser.

- **Two indexes** in the same run: `mods` (state `data/state.json`) and `challenges` (`--index
  challenges`, `data/challenges_state.json`); same pacing (one search >= PAGE_GAP, 8 s on the host,
  100 results per search, never bursts). Challenges: listing only, no daily challenges / odysseys; a
  challenge's rules come live from `https://data.ninjakiwi.com/btd6/challenges/challenge/<id>`.
  Challenge hit keys (probe): challengeName, contentType, createdAt (epoch ms), gameVersion(Number), id,
  isDeleted, isUnlosable, isUnwinable, latestVersionBeaten, map, owner, pageFile,
  properties{endRound, isExtreme, startRound}, rawAccolades, stats{...}, availabilityScore, curations.
- **Maps** (`--index maps`, ES index 2, 2026-12-09): the same per-sort lists and chunks for community
  custom maps, minimal record `id, name, created, plays, upvotes` (`map_record`); the map itself comes
  from the public CDN by code (renderer/src/custom_maps.rs). The name key of a map hit isn't probed
  yet: run `--index maps --show-fields` once (signed in) and fix `map_record` if none of mapName /
  contentName / name / challengeName is it (until then a nameless hit lists as `Map <code>`). The
  host's run.sh runs it after the challenges pass (`data/maps_state.json`, published as `maps/`).
- **Per-sort lists, rebuilt every run:** for each of Most upvoted (`stats.upvotes`), Most played
  (`stats.plays`) and Newest (`createdAt`) the first `SORT_LIMIT` = 5,000 results in order (plain offset
  paging stays under the 10,000 cap, so no date windows). A sort that stops early (error) resumes from its
  partial list next run (`state['building']`). Records in no list are dropped, so each index holds at
  most 3 x 5,000 entries (<= 15,000). Not offered: Trending (`ContentBrowserTrendingQuery` needs the
  server's day weights) and Oldest (the game's browser has none).
- **Minimal record** (`listing_items`): `id, name, map (challenges), created, plays, upvotes`. The owner
  is never read.
- **Chunks on the `community` branch:** `<index>/<sort>/<n>.json` = `{"index","sort","n","items":[...]}`,
  96 entries per chunk (12 pages of the browser's 8 cards) with the records inline, and
  `<index>/meta.json` (`sorts: {sort: {count, chunks}}`, `chunk_size`, `total`, `updated`). Written only
  when their content changed; deterministic. `community.json` (all kept mods, full listing fields, most
  upvoted first) is still published unchanged in format for the current game.
- The branch is pushed only when something other than the run timestamps ("updated") changed.

## Game side: chunked lists and the Challenges tab (renderer/src/community_index.rs, 2026-12-08)

- `community_index::Loader` (one per index) asks for `<index>/meta.json`, then only the chunk the
  page shown needs (`Pager::next_chunk(sort, rows wanted)`): the Content Browser wants the page
  shown plus one page ahead, the list view its rows plus one Show More. One request at a time,
  >= 0.4 s apart (GitHub raw, not NK). A failed chunk isn't asked again until Refresh / reopening
  the tab; Refresh forgets everything (the indexer rewrites the lists each run). Chunks are
  checked (`parse_chunk`: right index / sort / n, ids by the indexer's regexes, plain names,
  <= chunk_size), meta too (`parse_meta`).
- Mods: `community_mods::listing_from` turns what is loaded of the sort into the old `Listing`
  (`listed` = the sort's full count for paging; other sorts' rows in `known` for lookups by code).
  The sorts are the indexer's three (Most upvoted, Most played, Newest; "Recently updated" is gone:
  the chunks have no update date, author, type or counts beyond plays / upvotes). Search filters
  the rows loaded; a 7-letter code still adds any mod. The client no longer reads community.json
  (RRBTD6_COMMUNITY_LISTING autotests still can).
- Challenges: the Content Browser's Challenges filter tab (needs setup's
  `ContentBrowserChallengePanel.json`, extract_all menu_additions 11). Cards: map art from
  ui/mapset.json's sprite, name, code (as the maker line), upvotes, Play. Opening a card fetches
  `data.ninjakiwi.com/btd6/challenges/challenge/<code>` (`ChallengeFetch`: one at a time, >= 5 s
  apart, a newer click replaces a waiting one; `fetch_challenge_with`: kept in
  `<install>/community_challenges/<code>.json`, reused for 20 min and offline) and shows the game's
  ChallengeRulesScreen (`event_details::Detail::fill`, the boss rules page's filler) with Play.
  Open Data body keys used: map, mode, difficulty, startingCash, lives, maxLives, startRound,
  endRound, maxTowers, maxParagons, abilityCooldownReductionMultiplier, removeableCostMultiplier,
  leastCashUsed, leastTiersUsed, disableMK / Selling / Powers, noContinues, roundSets,
  _bloonModifiers {speed, moabSpeed, regrowRate, healthMultipliers {bloons, moabs}, allCamo,
  allRegen}, _towers [{tower, max, pathNNumBlockedTiers, isHero}] (ChosenPrimaryHero = the hero
  picked). Not used: _powers (counts), disableInstas, disableDoubleCash, seed.
- Play: `community_index::plan` -> map key, game.json mode (only the difficulty's own modes:
  game.json has no "Medium Deflation"; such mixes are refused, not approximated) and an
  `rrbtd6_coop::Challenge` (the Challenge Editor's fields: game/challenge.rs applies it as for a
  co-op Custom match); frontend `FrontAction::PlayChallenge` -> main.rs `solo_challenge` (mode and
  rules for that game only; no map medal or Monkey Money).
- Seen 2026-12-08: the published `mods/plays/0.json` starts with 0-play mods in id order (mods'
  `stats.plays` may simply all be 0 so far; challenges/plays is sorted). Worth a look on the
  indexer side if mods do have plays.

## Previews and icons in the Community tab (renderer/src/community_mods.rs, mod_icon.rs)

- Like BTD6's browser, a row's description, version, what it changes and its icon come from the
  mod's package, fetched from the CDN as rows come into view: `Previews::schedule` gets the rows
  laid out inside the list's mask (checked 4 times a second) plus 4 rows ahead and the picked mod;
  at most 2 requests in flight; never the same code within 20 minutes (the CDN's max-age); older
  copies revalidated with their ETag; 404 shows "no longer has this mod"; a 429 pauses previews for
  5 minutes. Kept per code in `mods_btd6_community/.preview/<code>.json` (only the preview).
- What it changes (`preview_of`): distinct entities per kind from the patches (a root id, else the
  target's selector) and modifier rules (target entityType, default Tower), plus operation / rule
  counts: "Changes 16 towers, 21 bloons and 1 round set (189 edits, 44 rules).".
- Icons: `mod_icon.rs` ports `ModIconRenderer.Build` (module notes: area 679 x 394,
  ModIconPresets backgrounds / patterns, PlaceElement transforms, BoxOf sizing, StickerArt bake:
  fade, HSV tint, outline, shadow; TMP SDF text with the dumped look materials and IconTextCurve).
  Package JSON names: `bg, bgShade, bgPattern, bgArt, layers[{kind, x, y, scale, rot, flipX, flipY,
  hidden, sz, opacity, outline, shadow, sprite, tint, color, text, font, ...}]`. Sprite references
  (`Atlas[Name]` or a GUID via catalog_sprites.json) resolve to the player's exported PNGs; icons
  are composed on a background thread into `mods_btd6_community/.icons/<hash>.png` and registered
  as sprites; nothing of the game's art is published. Downloaded mods use the same composer.

## Risks

- **Account / signing:** browsing needs signed LiNK calls (MD5 over session + SKU secret + body +
  nonce). Only the maintainer-run indexer signs, with the user's own session; the client never
  does. The SKU secret is deliberately not written down here or anywhere in the repository.
- **NK terms:** automated or third-party access to NK services is NK's call. The CDN blob is what
  the game itself downloads anonymously and Open Data is NK's published API, but neither is a
  promise for third-party clients; keep the feature opt-in and easy to switch off, and stop if NK
  objects. RustTD6 must not redistribute downloaded mods (they stay on the player's machine).
- **Rate limits:** NK blocks by IP (2026-10-26 incident). Client limits above; the server-side
  `minSearchInterval` / `minPageLoadInterval` values were not read (they come with live settings).
- **Format drift:** the content blob is base64+zlib JSON today; a later BTD6 update can change the
  envelope, the index name or the path. Fail with a clear message; never guess.
- **Exactness:** a community mod may use operations the importer refuses (OFFICIAL_MODS.md, open
  items); the card shows the import errors like a local mod's.
- **Content:** community mods are user content; NK's curation (availabilityScore / reports) is
  applied server side to listings, not to direct code downloads. Show the author-given name and
  description as plain text only.

## Requests made for this note (2026-12-01, one at a time)

1. `GET data.ninjakiwi.com/btd6/mods/filter/newest` -> 404 (`Cannot GET`).
2. `GET data.ninjakiwi.com/` -> 403 Cloudflare challenge page (not pursued).
3. `GET data.ninjakiwi.com/btd6/maps/filter/newest` -> 200, `{error, success, body[25], model,
   next, prev}`, rows `{name, createdAt, id, creator, metadata}`.
4. `GET static-api.nkstatic.com/appdocs/11/es/maps/ZFVDWEO` -> 200, base64 zlib JSON (above).

No login, no LiNK API call, no account or session data read.

## Challenge card fields (2026-12-09)

A Challenges card shows what the game's ContentBrowserChallengePanel shows: name, map art, creator name,
avatar and banner, upvotes and the win rate (wins / plays), from `card_info.rs`, not from the minimal index.
For the cards on screen only: the challenge answer (`challenges/challenge/<code>`, kept in
`community_challenges/`), the creator (`btd6/users/<id>`: display name and picture addresses, kept in
`community_challenges/users/`) and the two pictures (`images/`), one request at a time, a second apart (the shown cards' challenge answers first, then creators, then pictures), none while the opened challenge's own request runs, no retry after a failure until the next run.
Until answered the card has no name, no pictures and no win rate. The tick (own completion), Modded and
Featured marks, likes toggle state and favourite heart need the player's NK account or server data and stay
hidden. Ninja Kiwi has no public mods endpoint (data.ninjakiwi.com/btd6/mods is a 404), so Mods cards keep
the listing's fields. The opened challenge's rules line adds "By <creator>", plays and win rate.
