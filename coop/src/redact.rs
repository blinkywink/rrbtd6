//! Log redaction: one helper for every log and crash report RustTD6 writes (setup.log, the crash
//! log, mod logs, co-op lines). A log can end up in a GitHub issue or a Discord message, so it must
//! never hold the player's name or home folder, an IP address, a room code or invite, a Steam or
//! NK id, or a token. Only this file decides what counts; callers pass every line through
//! [`redact`] before it is written or shown in a report.
//!
//! Plain std only, so the launcher (which doesn't link the co-op crate) includes this same file
//! with `#[path]`.
//!
//! What it replaces:
//! - the home folder (HOME / USERPROFILE) with `~`, and any other `/Users/<name>`, `/home/<name>`,
//!   `C:\Users\<name>` folder's name with `<user>`;
//! - the account name (USER / USERNAME) where it stands as a whole word, with `<user>`;
//! - IPv4 and IPv6 addresses with `<ip>` (a port after them stays);
//! - room codes (`ABCD-EFGH`, `/join?ABCDEFGH`, `rrbtd6://join/...`) with `<room code>`;
//! - Steam ids (17 digits, 7656119...) with `<steam id>`;
//! - the value after a secret-looking key (`token=`, `"secret": "..."`, `Bearer ...`, `invite: `,
//!   `nk_id=`, ...) with `<redacted>`;
//! - long mixed letter-and-digit words (40+ characters: invite tickets, keys) with `<token>`.
//!   Pure hex (file hashes, commit ids) stays, as it identifies data, not people.

/// What to look for beyond the fixed patterns: the home folders and account names of this run.
#[derive(Clone, Debug, Default)]
pub struct Context {
    pub homes: Vec<String>,
    pub users: Vec<String>,
}

impl Context {
    /// This process's home folder and account name, from the environment.
    pub fn from_env() -> Context {
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        let mut homes: Vec<String> = ["HOME", "USERPROFILE"].iter().filter_map(|k| var(k)).collect();
        // Longest first, so `/home/a/b` wins over `/home/a`; no bare root.
        homes.retain(|h| h.trim_end_matches(['/', '\\']).len() > 3);
        homes.sort_by_key(|h| std::cmp::Reverse(h.len()));
        homes.dedup();
        let mut users: Vec<String> = ["USER", "USERNAME", "LOGNAME"].iter().filter_map(|k| var(k)).collect();
        users.retain(|u| u.chars().count() >= 3);
        users.dedup();
        Context { homes, users }
    }
}

/// `text` with everything personal replaced, using this process's home folder and account name.
pub fn redact(text: &str) -> String {
    static CONTEXT: std::sync::OnceLock<Context> = std::sync::OnceLock::new();
    redact_with(text, CONTEXT.get_or_init(Context::from_env))
}

/// [`redact`] with an explicit context (tests, or a report written for another machine).
pub fn redact_with(text: &str, cx: &Context) -> String {
    let mut out = text.to_owned();
    for home in &cx.homes {
        for form in [home.clone(), home.replace('\\', "/"), home.replace('/', "\\")] {
            out = replace_ci(&out, form.trim_end_matches(['/', '\\']), "~");
        }
    }
    out = profile_folders(&out);
    out = join_links(&out);
    out = secret_values(&out);
    out = words(&out, cx);
    out
}

/// Case-insensitive (ASCII) replacement; Windows paths come in any case.
fn replace_ci(text: &str, needle: &str, with: &str) -> String {
    if needle.is_empty() {
        return text.to_owned();
    }
    let lower = text.to_ascii_lowercase();
    let n = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(i) = lower[at..].find(&n) {
        let start = at + i;
        let end = start + n.len();
        // Only a whole folder: `/home/al` must not eat into `/home/alice`.
        let next = text[end..].chars().next();
        if next.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '.') {
            out.push_str(&text[at..end]);
        } else {
            out.push_str(&text[at..start]);
            out.push_str(with);
        }
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

/// The name after `Users\` / `/Users/` / `/home/` (any case), whatever machine wrote the path.
fn profile_folders(text: &str) -> String {
    const SHARED: [&str; 5] = ["public", "shared", "default", "all users", "<user>"];
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    let mut i = 0;
    while i < text.len() {
        let rest = &lower[i..];
        let prefix = ["users/", "users\\", "home/"].into_iter().find(|p| rest.starts_with(p));
        let after_separator = i > 0 && matches!(text.as_bytes()[i - 1], b'/' | b'\\');
        if let (Some(p), true) = (prefix, after_separator) {
            let start = i + p.len();
            // Windows names may hold spaces (`C:\\Users\\Bob Smith`); a `/` path ends at one.
            let windows = p.ends_with('\\');
            let end = text[start..]
                .find(|c: char| matches!(c, '/' | '\\' | '"' | '\'' | '\n' | '\r' | ')' | ']' | ',' | ';') || (c == ' ' && !windows))
                .map_or(text.len(), |e| start + e);
            let name = &text[start..end];
            if !name.is_empty() && !SHARED.contains(&name.to_ascii_lowercase().as_str()) {
                out.push_str(&text[at..start]);
                out.push_str("<user>");
                at = end;
                i = end;
                continue;
            }
        }
        i += text[i..].chars().next().map_or(1, char::len_utf8);
    }
    out.push_str(&text[at..]);
    out
}

/// The code after a join link (`rusttd6.com/join?CODE`, `/join/CODE`, `rrbtd6://join/CODE`).
fn join_links(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    let mut from = 0;
    while let Some(k) = lower[from..].find("join") {
        let i = from + k;
        let after = i + 4;
        from = after;
        let joined_by_separator = i > 0 && matches!(text.as_bytes()[i - 1], b'/');
        if !joined_by_separator || !matches!(text.as_bytes().get(after), Some(b'?' | b'/')) {
            continue;
        }
        let start = after + 1;
        let end = text[start..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).map_or(text.len(), |e| start + e);
        if end > start {
            out.push_str(&text[at..start]);
            out.push_str("<room code>");
            at = end;
            from = end;
        }
    }
    out.push_str(&text[at..]);
    out
}

/// Keys whose value is a secret or an id, in `key=value`, `key: value`, `"key": "value"` form.
const SECRET_KEYS: &[&str] = &[
    "token", "access_token", "refresh_token", "secret", "password", "passwd", "auth", "authorization",
    "bearer", "session", "sessionid", "session_id", "ticket", "invite", "apikey", "api_key", "steamid",
    "steam_id", "nkid", "nk_id", "userid", "user_id", "room_code", "roomcode",
];

fn secret_values(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    let mut i = 0;
    while i < text.len() {
        let word_start = i == 0 || !is_word(bytes[i - 1]);
        let key = word_start.then(|| SECRET_KEYS.iter().filter(|k| lower[i..].starts_with(**k)).max_by_key(|k| k.len())).flatten();
        if let Some(key) = key {
            let mut j = i + key.len();
            if j < bytes.len() && is_word(bytes[j]) {
                i += 1;
                continue;
            }
            // `"token"`: the key's own closing quote.
            if j < bytes.len() && bytes[j] == b'"' {
                j += 1;
            }
            let sep_start = j;
            while j < bytes.len() && matches!(bytes[j], b' ' | b'\t') {
                j += 1;
            }
            let has_sep = j < bytes.len() && matches!(bytes[j], b'=' | b':');
            if has_sep {
                j += 1;
                while j < bytes.len() && matches!(bytes[j], b' ' | b'\t') {
                    j += 1;
                }
            } else if !(*key == "bearer" && j > sep_start) {
                i += 1;
                continue;
            }
            let quoted = j < bytes.len() && matches!(bytes[j], b'"' | b'\'');
            if quoted {
                j += 1;
            }
            let value_start = j;
            while j < bytes.len() && !matches!(bytes[j], b'"' | b'\'' | b'&' | b',' | b';' | b'}' | b']' | b'\n' | b'\r') && (quoted || !matches!(bytes[j], b' ' | b'\t')) {
                j += 1;
            }
            // `Authorization: Bearer abc`: the value after the scheme.
            if *key != "bearer" && lower[value_start..].starts_with("bearer ") {
                let scheme_end = value_start + 7;
                out.push_str(&text[at..scheme_end]);
                let mut k = scheme_end;
                while k < bytes.len() && !matches!(bytes[k], b' ' | b'"' | b'\'' | b',' | b'\n' | b'\r') {
                    k += 1;
                }
                out.push_str("<redacted>");
                at = k;
                i = k;
                continue;
            }
            if j > value_start {
                out.push_str(&text[at..value_start]);
                out.push_str("<redacted>");
                at = j;
                i = j;
                continue;
            }
        }
        i += text[i..].chars().next().map_or(1, char::len_utf8);
    }
    out.push_str(&text[at..]);
    out
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Room code characters (coop::codes: no 0/O, 1/I lookalikes).
fn code_char(c: char) -> bool {
    matches!(c, '2'..='9' | 'A'..='H' | 'J'..='N' | 'P'..='Z')
}

/// Word-level patterns: IP addresses, room codes, Steam ids, long tokens, account names.
fn words(text: &str, cx: &Context) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    let mut copied = 0;
    while i < chars.len() {
        let (start, c) = chars[i];
        let prev = if i == 0 { None } else { Some(chars[i - 1].1) };
        // (Right after a `<user>` label is no boundary either, so a second pass changes nothing.)
        let boundary = prev.is_none_or(|p| !(p.is_alphanumeric() || p == '_' || p == '>'));
        if !boundary || !(c.is_ascii_alphanumeric() || c == ':' || c == '[') {
            i += 1;
            continue;
        }
        if let Some((len, label)) = classify(&text[start..], cx) {
            let end = start + len;
            out.push_str(&text[copied..start]);
            out.push_str(label);
            copied = end;
            while i < chars.len() && chars[i].0 < end {
                i += 1;
            }
            continue;
        }
        // Not a match: move past this word, and past a dotted number it starts (a version like
        // 1.2.3.4.5 holds no address further in).
        i += 1;
        while i < chars.len() && (chars[i].1.is_alphanumeric() || chars[i].1 == '_' || (chars[i].1 == '.' && chars.get(i + 1).is_some_and(|n| n.1.is_alphanumeric()))) {
            i += 1;
        }
    }
    out.push_str(&text[copied..]);
    out
}

/// What the text starting at a word boundary begins with, and how many bytes of it to replace.
fn classify(run: &str, cx: &Context) -> Option<(usize, &'static str)> {
    if let Some(len) = ipv4(run) {
        return Some((len, "<ip>"));
    }
    if let Some(len) = ipv6(run) {
        return Some((len, "<ip>"));
    }
    // The leading word (letters/digits) of the run.
    let word_len = run.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(run.len());
    let word = &run[..word_len];
    // ABCD-EFGH, as rooms show their codes.
    if run.is_char_boundary(9) && word_len == 4 && run.as_bytes()[4] == b'-' {
        let code = &run[..9];
        let tail_ok = run[9..].chars().next().is_none_or(|c| !c.is_ascii_alphanumeric());
        if tail_ok && code.chars().enumerate().all(|(k, c)| k == 4 || code_char(c)) && code.chars().any(|c| c.is_ascii_digit()) {
            return Some((9, "<room code>"));
        }
    }
    if word_len == 17 && word.starts_with("7656119") && word.bytes().all(|b| b.is_ascii_digit()) {
        return Some((17, "<steam id>"));
    }
    if word_len >= 40 && word.bytes().any(|b| b.is_ascii_digit()) && word.bytes().any(|b| b.is_ascii_alphabetic()) && !word.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some((word_len, "<token>"));
    }
    if !word.is_empty() && cx.users.iter().any(|u| u.eq_ignore_ascii_case(word)) {
        return Some((word_len, "<user>"));
    }
    None
}

/// Four dotted octets 0-255, not part of a longer dotted number (a version like 1.2.3.4.5).
fn ipv4(run: &str) -> Option<usize> {
    let mut len = 0;
    let mut parts = 0;
    let bytes = run.as_bytes();
    while parts < 4 {
        let start = len;
        while len < bytes.len() && bytes[len].is_ascii_digit() && len - start < 3 {
            len += 1;
        }
        if len == start || run[start..len].parse::<u16>().ok()? > 255 {
            return None;
        }
        parts += 1;
        if parts < 4 {
            if bytes.get(len) != Some(&b'.') {
                return None;
            }
            len += 1;
        }
    }
    match bytes.get(len) {
        Some(b) if b.is_ascii_digit() || b.is_ascii_alphabetic() => None,
        Some(b'.') if bytes.get(len + 1).is_some_and(u8::is_ascii_digit) => None,
        _ => Some(len),
    }
}

/// An IPv6 address: hex groups and colons, with `::` or at least 4 colons, and a digit somewhere
/// (so `std::fs` paths and `12:34:56` times are left alone). A `[addr]` bracket is kept.
fn ipv6(run: &str) -> Option<usize> {
    let start = usize::from(run.starts_with('['));
    let body: &str = &run[start..];
    let len = body.find(|c: char| !(c.is_ascii_hexdigit() || c == ':' || c == '.')).unwrap_or(body.len());
    let mut addr = &body[..len];
    // A trailing `:port` after a bracketed address belongs to the port, not the address.
    if start == 1 && !body[len..].starts_with(']') {
        return None;
    }
    addr = addr.trim_end_matches('.');
    let colons = addr.matches(':').count();
    let next = body[addr.len()..].chars().next();
    if next.is_some_and(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let ok = (addr.contains("::") || colons >= 4)
        && (2..=8).contains(&colons)
        && addr.bytes().any(|b| b.is_ascii_digit())
        && !addr.contains(":::")
        && addr.split(':').all(|g| g.len() <= 4 || (g.contains('.') && ipv4(g).is_some()));
    // Times (`12:34:56:78`) have no hex letters and no `::`: four colons of plain digits stay.
    let plain_digits = !addr.contains("::") && addr.bytes().all(|b| b.is_ascii_digit() || b == b':');
    (ok && !plain_digits).then_some(start + addr.len() + start)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cx() -> Context {
        Context { homes: vec!["/home/evan".into(), "C:\\Users\\Admin".into()], users: vec!["evan".into(), "Admin".into()] }
    }
    fn r(text: &str) -> String {
        redact_with(text, &cx())
    }

    #[test]
    fn home_folders_become_tilde_in_any_slash_and_case() {
        assert_eq!(r("data folder: /home/evan/rrbtd6/local_extracted"), "data folder: ~/rrbtd6/local_extracted");
        assert_eq!(r(r"opened C:\Users\Admin\Desktop\rrbtd6\setup.log"), r"opened ~\Desktop\rrbtd6\setup.log");
        assert_eq!(r(r"opened c:\users\admin\Desktop"), r"opened ~\Desktop");
        assert_eq!(r("C:/Users/Admin/AppData/Local"), "~/AppData/Local");
        // A longer folder name isn't the home folder.
        assert_eq!(r("/home/evanston/x"), "/home/<user>/x");
    }

    #[test]
    fn other_profile_folders_lose_their_name() {
        assert_eq!(r("/Users/alice/Library/Logs/x.log"), "/Users/<user>/Library/Logs/x.log");
        assert_eq!(r(r"D:\Users\Bob Smith\game"), r"D:\Users\<user>\game");
        assert_eq!(r("/Users/alice and more"), "/Users/<user> and more");
        assert_eq!(r("/home/runner/work/rrbtd6"), "/home/<user>/work/rrbtd6");
        assert_eq!(r(r"C:\Users\Public\Documents"), r"C:\Users\Public\Documents");
        // Not a profile folder: no separator before it.
        assert_eq!(r("home/readme"), "home/readme");
    }

    #[test]
    fn account_names_as_whole_words() {
        assert_eq!(r("signed in as evan on this PC"), "signed in as <user> on this PC");
        assert_eq!(r("Admin rights needed"), "<user> rights needed");
        assert_eq!(r("EVAN's run"), "<user>'s run");
        // Inside another word they stay.
        assert_eq!(r("evangelion administrator"), "evangelion administrator");
    }

    #[test]
    fn ip_addresses_keep_their_port() {
        assert_eq!(r("connected to 192.168.1.20:4433"), "connected to <ip>:4433");
        assert_eq!(r("peer [2001:db8::1]:4433 up"), "peer <ip>:4433 up");
        assert_eq!(r("relay:192.168.0.1"), "relay:<ip>");
        assert_eq!(r("relay fe80::1c2b:3aff:fe4d:5e6f%en0"), "relay <ip>%en0");
        assert_eq!(r("loopback ::1"), "loopback <ip>");
        assert_eq!(r("10.0.0.1."), "<ip>.");
    }

    #[test]
    fn versions_times_and_rust_paths_are_not_ips() {
        for keep in [
            "RustTD6 0.873 on BTD6 58.2.12441",
            "version 1.2.3.4.5",
            "at 12:34:56",
            "std::fs::read failed",
            "core::panicking::panic_fmt",
            "u8::MAX",
            "300.1.1.1 is no address",
        ] {
            assert_eq!(r(keep), keep);
        }
    }

    #[test]
    fn room_codes_and_join_links() {
        assert_eq!(r("room ABCD-2345 opened"), "room <room code> opened");
        assert_eq!(r("joining https://rusttd6.com/join?ABCD2345"), "joining https://rusttd6.com/join?<room code>");
        assert_eq!(r("rrbtd6://join/abcd-2345 opened"), "rrbtd6://join/<room code> opened");
        assert_eq!(r("room_code=ABCD2345"), "room_code=<redacted>");
        assert_eq!(r("/join/ alone"), "/join/ alone");
        // A plain word with a dash and no digit isn't a code.
        assert_eq!(r("WAVE-NEXT"), "WAVE-NEXT");
    }

    #[test]
    fn steam_ids_and_tokens() {
        assert_eq!(r("steam user 76561198012345678 online"), "steam user <steam id> online");
        assert_eq!(r("token=abc123SECRET&x=1"), "token=<redacted>&x=1");
        assert_eq!(r(r#"{"nk_id":"5f2a9c","name":"x"}"#), r#"{"nk_id":"<redacted>","name":"x"}"#);
        assert_eq!(r("Authorization: Bearer eyJhbGciOi.payload.sig"), "Authorization: Bearer <redacted>");
        assert_eq!(r("invite: endpointabc"), "invite: <redacted>");
        assert_eq!(r("SESSION = xyz"), "SESSION = <redacted>");
        // A key as part of a word, or with no value, stays.
        assert_eq!(r("tokens left: 3"), "tokens left: 3");
        assert_eq!(r("session ended"), "session ended");
    }

    #[test]
    fn long_mixed_words_are_tokens_but_hashes_stay() {
        let ticket = "endpointabcdefghijklmnopqrstuvwxyz234567abcdefghijk";
        assert_eq!(r(&format!("ticket {ticket}")), "ticket <token>");
        let hash = "e2ad6b1ca65ff49191aaf69b357644d7ad70cbd0";
        assert_eq!(r(&format!("commit {hash}")), format!("commit {hash}"));
        assert_eq!(r("the_example_mods_are_far_under_the_load_caps"), "the_example_mods_are_far_under_the_load_caps");
    }

    #[test]
    fn unicode_and_empty_input_never_panic() {
        assert_eq!(r(""), "");
        assert_eq!(r("/home/évan/ñ 192.168.0.1"), "/home/<user>/ñ <ip>");
        assert_eq!(r("C:\\Users\\Админ\\игра"), "C:\\Users\\<user>\\игра");
        for text in ["[", ":", "::", "[::", "token=", "bearer", "1.2.3.", "ABCD-", "\u{0}\u{ffff}"] {
            let _ = r(text);
        }
    }

    #[test]
    fn random_text_never_panics_and_redacting_twice_changes_nothing() {
        // A fixed xorshift, so a failure repeats: pieces of every pattern glued at random.
        const PIECES: [&str; 24] = [
            "/home/", "C:\\Users\\", "evan", "Admin", "192.168.", "1.", "255", "::", ":", "fe80", "[", "]",
            "ABCD-", "2345", "/join?", "token", "=", "\"", " ", "7656119801234567", "8", "é", "Bearer ", "\n",
        ];
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
        for _ in 0..4000 {
            let mut text = String::new();
            for _ in 0..(x % 12) {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                text.push_str(PIECES[(x % PIECES.len() as u64) as usize]);
            }
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let once = r(&text);
            assert_eq!(r(&once), once, "from {text:?}");
        }
    }

    #[test]
    fn from_env_skips_short_and_root_values() {
        let cx = Context::from_env();
        assert!(cx.homes.iter().all(|h| h.trim_end_matches(['/', '\\']).len() > 3));
        assert!(cx.users.iter().all(|u| u.chars().count() >= 3));
    }
}
