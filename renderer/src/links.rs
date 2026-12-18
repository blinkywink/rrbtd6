//! Room links: rusttd6.com/join?<code> opens rrbtd6://join/<code>, which opens the game straight
//! into that co-op room. On Windows the link type is registered for this player (HKCU, no admin)
//! when the game starts. A link opened while the game is running goes to that game instead of
//! starting a second copy: over a local socket that only the running game listens on, using a key
//! it writes to the data folder.
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

const INSTANCE: &str = "instance.json";
const PREFIX: &str = "rrbtd6://join/";

/// A link's room code (an invite, or a short code), if `text` is a room link.
pub fn join_code(text: &str) -> Option<String> {
    let code = text.strip_prefix(PREFIX)?.trim_end_matches('/');
    (!code.is_empty() && code.len() <= 160 && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')).then(|| code.to_owned())
}

/// The room link this run was started with.
pub fn from_args() -> Option<String> {
    std::env::args().skip(1).find(|a| join_code(a).is_some())
}

/// Hands `link` to the game already running, if there is one (then this copy can stop).
pub fn forward(root: &Path, link: &str) -> bool {
    let Some((port, key)) = std::fs::read(root.join(INSTANCE)).ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| Some((u16::try_from(v["port"].as_u64()?).ok()?, v["key"].as_str()?.to_owned())))
    else { return false };
    let Ok(mut stream) = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_millis(500)) else { return false };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    if stream.write_all(format!("{key}\n{link}\n").as_bytes()).is_err() || stream.shutdown(std::net::Shutdown::Write).is_err() { return false; }
    let mut answer = [0u8; 2];
    stream.read_exact(&mut answer).is_ok() && &answer == b"ok"
}

/// Listens for room links opened while this game runs.
pub fn listen(root: &Path) -> Option<Receiver<String>> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).ok()?;
    let port = listener.local_addr().ok()?.port();
    let key = random_key();
    crate::save_file::write(&root.join(INSTANCE), serde_json::json!({ "port": port, "key": key }).to_string().as_bytes()).ok()?;
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new().name("room-links".into()).spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            // Two lines (the key, the link), then the sender stops writing.
            let mut buf = Vec::new();
            if (&mut stream).take(512).read_to_end(&mut buf).is_err() { continue; }
            let text = String::from_utf8_lossy(&buf).into_owned();
            let mut lines = text.lines();
            if lines.next() == Some(key.as_str()) {
                if let Some(link) = lines.next().filter(|l| join_code(l).is_some()) {
                    let _ = stream.write_all(b"ok");
                    if tx.send(link.to_owned()).is_err() { return; }
                }
            }
        }
    }).ok()?;
    Some(rx)
}

/// 128 random bits (std's hasher keys come from the system's randomness).
fn random_key() -> String {
    use std::hash::{BuildHasher, Hasher};
    (0..2).map(|i| {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(i);
        format!("{:016x}", h.finish())
    }).collect()
}

/// Windows: rrbtd6:// links open this game (for this player only), once per game location.
#[cfg(windows)]
pub fn register(root: &Path) {
    use std::os::windows::process::CommandExt;
    let Ok(exe) = std::env::current_exe() else { return };
    let command = format!("\"{}\" \"%1\"", exe.display());
    let marker = root.join("link-registered.txt");
    if std::fs::read_to_string(&marker).ok().as_deref() == Some(command.as_str()) { return; }
    std::thread::spawn(move || {
        const NO_WINDOW: u32 = 0x0800_0000;
        let key = r"HKCU\Software\Classes\rrbtd6";
        let reg = |args: &[&str]| std::process::Command::new("reg").args(args).creation_flags(NO_WINDOW)
            .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
            .status().is_ok_and(|s| s.success());
        let open = format!(r"{key}\shell\open\command");
        if reg(&["add", key, "/ve", "/d", "URL:RustTD6 room link", "/f"]) && reg(&["add", key, "/v", "URL Protocol", "/d", "", "/f"])
            && reg(&["add", &open, "/ve", "/d", &command, "/f"]) {
            let _ = std::fs::write(marker, command);
        }
    });
}
#[cfg(not(windows))]
pub fn register(_root: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_room_links_are_taken() {
        assert_eq!(join_code("rrbtd6://join/K7QPM3XD").as_deref(), Some("K7QPM3XD"));
        assert_eq!(join_code("rrbtd6://join/RR1-ab12-cd34/").as_deref(), Some("RR1-ab12-cd34"));
        for bad in ["rrbtd6://join/", "rrbtd6://other/K7QP", "https://rusttd6.com/join/K7QP", "rrbtd6://join/a b", "rrbtd6://join/x\"&calc"] {
            assert_eq!(join_code(bad), None, "{bad}");
        }
    }
    #[test]
    fn a_link_opened_while_the_game_runs_reaches_it() {
        let root = std::env::temp_dir().join(format!("rrbtd6-links-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        assert!(!forward(&root, "rrbtd6://join/K7QPM3XD"), "no game running yet");
        let inbox = listen(&root).unwrap();
        assert!(forward(&root, "rrbtd6://join/K7QPM3XD"));
        assert_eq!(inbox.recv_timeout(Duration::from_secs(2)).unwrap(), "rrbtd6://join/K7QPM3XD");
        // The wrong key gets nothing in.
        let text = std::fs::read_to_string(root.join(INSTANCE)).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        std::fs::write(root.join(INSTANCE), serde_json::json!({"port": v["port"], "key": "0".repeat(32)}).to_string()).unwrap();
        assert!(!forward(&root, "rrbtd6://join/K7QPM3XD"));
        assert!(inbox.recv_timeout(Duration::from_millis(300)).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
