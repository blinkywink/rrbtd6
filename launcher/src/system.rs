//! Windows facts the launcher needs on any PC: where BTD6 is (Steam on any drive, Epic), the
//! system proxy, free disk space, file hashes and plain dialogs. No extra crates: the Win32 calls
//! are declared here.
use std::path::{Path, PathBuf};

#[cfg(windows)]
mod ffi {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        pub fn RegGetValueW(hkey: isize, sub: *const u16, value: *const u16, flags: u32, ty: *mut u32, data: *mut u8, len: *mut u32) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn GetDiskFreeSpaceExW(dir: *const u16, avail: *mut u64, total: *mut u64, free: *mut u64) -> i32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn MessageBoxW(window: *mut std::ffi::c_void, text: *const u16, title: *const u16, flags: u32) -> i32;
    }
    #[link(name = "bcrypt")]
    unsafe extern "system" {
        pub fn BCryptOpenAlgorithmProvider(alg: *mut *mut std::ffi::c_void, id: *const u16, imp: *const u16, flags: u32) -> i32;
        pub fn BCryptHash(alg: *mut std::ffi::c_void, secret: *const u8, secret_len: u32, input: *const u8, input_len: u32, out: *mut u8, out_len: u32) -> i32;
        pub fn BCryptCloseAlgorithmProvider(alg: *mut std::ffi::c_void, flags: u32) -> i32;
    }
    pub const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
    pub const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

#[cfg(windows)]
fn wide_path(p: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    p.as_os_str().encode_wide().chain(Some(0)).collect()
}

/// A REG_SZ value (None: missing).
#[cfg(windows)]
fn reg_string(machine: bool, key: &str, value: &str) -> Option<String> {
    let root = if machine { ffi::HKEY_LOCAL_MACHINE } else { ffi::HKEY_CURRENT_USER };
    let (k, v) = (wide(key), wide(value));
    let mut len = 0u32;
    // RRF_RT_REG_SZ
    unsafe {
        if ffi::RegGetValueW(root, k.as_ptr(), v.as_ptr(), 0x2, std::ptr::null_mut(), std::ptr::null_mut(), &mut len) != 0 || len == 0 {
            return None;
        }
        let mut buf = vec![0u16; len as usize / 2 + 1];
        if ffi::RegGetValueW(root, k.as_ptr(), v.as_ptr(), 0x2, std::ptr::null_mut(), buf.as_mut_ptr() as *mut u8, &mut len) != 0 {
            return None;
        }
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..n]))
    }
}

/// A REG_DWORD value.
#[cfg(windows)]
fn reg_dword(key: &str, value: &str) -> Option<u32> {
    let (k, v) = (wide(key), wide(value));
    let mut data = 0u32;
    let mut len = 4u32;
    // RRF_RT_REG_DWORD
    let ok = unsafe { ffi::RegGetValueW(ffi::HKEY_CURRENT_USER, k.as_ptr(), v.as_ptr(), 0x10, std::ptr::null_mut(), &mut data as *mut u32 as *mut u8, &mut len) } == 0;
    ok.then_some(data)
}

fn is_btd6(p: &Path) -> bool {
    p.join("GameAssembly.dll").is_file()
}

/// The BTD6 folder a player meant when they picked `p` in "Find BTD6 myself": that folder, or one a
/// step off that people pick by mistake: the folder above (they opened `BloonsTD6_Data`), a
/// `BloonsTD6` inside it (they stopped at `steamapps/common`), or BTD6 in the Steam library they
/// picked (the library itself, or its `steamapps`), including the Mac's `download_depot` folder.
pub fn btd6_near(p: &Path) -> Option<PathBuf> {
    let depot = format!("app_{BTD6_APP}/depot_{BTD6_WINDOWS_DEPOT}");
    let mut candidates = vec![p.to_path_buf()];
    candidates.extend(p.parent().map(Path::to_path_buf));
    for under in ["BloonsTD6", "common/BloonsTD6", "steamapps/common/BloonsTD6"] {
        candidates.push(p.join(under));
    }
    for under in [format!("content/{depot}"), format!("steamapps/content/{depot}"), depot.clone()] {
        candidates.push(p.join(under));
    }
    candidates.into_iter().find(|c| is_btd6(c))
}

/// Steam library folders (`steamapps/libraryfolders.vdf`'s "path" entries), the Steam folder first.
/// Steam before 2021 wrote each library as a numbered entry instead (`"1" "D:\\SteamLibrary"`);
/// a file Steam hasn't rewritten since still reads.
fn steam_libraries(steam: &Path) -> Vec<PathBuf> {
    let mut out = vec![steam.to_path_buf()];
    if let Ok(bytes) = std::fs::read(steam.join("steamapps").join("libraryfolders.vdf")) {
        let text = String::from_utf8_lossy(&bytes);
        for line in text.lines() {
            let parts: Vec<&str> = line.split('"').collect();
            // \t"path"\t\t"D:\\SteamLibrary"   (or, older, \t"1"\t\t"D:\\SteamLibrary")
            // (Numbered entries also list apps and their sizes in today's file: only a folder counts.)
            let numbered = !parts.get(1).is_none_or(|k| k.is_empty()) && parts[1].bytes().all(|b| b.is_ascii_digit())
                && parts.get(3).is_some_and(|v| looks_absolute(v));
            if parts.len() >= 4 && (parts[1].eq_ignore_ascii_case("path") || numbered) && !parts[3].is_empty() {
                let p = PathBuf::from(parts[3].replace("\\\\", "\\"));
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
    }
    out
}

/// A folder path from any system: `/x`, `\\server\x` or `D:\x`.
fn looks_absolute(path: &str) -> bool {
    let b = path.as_bytes();
    path.starts_with('/') || path.starts_with('\\') || (b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':')
}

/// Epic install locations (its launcher's `.item` manifests) named Bloons TD 6.
#[cfg_attr(not(windows), allow(dead_code))]
fn epic_installs() -> Vec<PathBuf> {
    let dir = std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:/ProgramData"));
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir.join("Epic").join("EpicGamesLauncher").join("Data").join("Manifests")) else { return out };
    for e in entries.flatten() {
        if e.path().extension().is_some_and(|x| x == "item")
            && let Ok(v) = std::fs::read_to_string(e.path()).map(|s| serde_json::from_str::<serde_json::Value>(&s).unwrap_or_default())
        {
            let name = v["DisplayName"].as_str().unwrap_or("");
            if name.to_ascii_lowercase().contains("bloons td 6")
                && let Some(at) = v["InstallLocation"].as_str()
            {
                out.push(PathBuf::from(at));
            }
        }
    }
    out
}

/// The BTD6 install: Steam (any library on any drive), Epic, then the default folders.
pub fn find_btd6() -> Option<PathBuf> {
    // Debug builds only: see the "not found" screen on a PC that has BTD6.
    #[cfg(debug_assertions)]
    if std::env::var_os("RRBTD6_PRETEND_NO_BTD6").is_some() {
        return None;
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    #[cfg(windows)]
    {
        let steam = reg_string(false, "Software\\Valve\\Steam", "SteamPath")
            .or_else(|| reg_string(true, "SOFTWARE\\WOW6432Node\\Valve\\Steam", "InstallPath"))
            .or_else(|| reg_string(true, "SOFTWARE\\Valve\\Steam", "InstallPath"));
        if let Some(steam) = steam {
            for lib in steam_libraries(Path::new(&steam)) {
                candidates.push(lib.join("steamapps").join("common").join("BloonsTD6"));
            }
        }
    }
    #[cfg(windows)]
    {
        candidates.extend(epic_installs());
        candidates.push(PathBuf::from("C:/Program Files (x86)/Steam/steamapps/common/BloonsTD6"));
        candidates.push(PathBuf::from("C:/Program Files/Epic Games/BloonsTD6"));
    }
    #[cfg(not(windows))]
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        candidates.extend(unix_candidates(&home));
    }
    candidates.into_iter().find(|p| is_btd6(p))
}

/// BTD6's Steam app and its Windows depot (the files RustTD6 reads, on every system).
pub const BTD6_APP: u32 = 960090;
pub const BTD6_WINDOWS_DEPOT: u32 = 960091;

/// Where Linux and macOS Steam keep the Windows files: Linux installs BTD6 through Proton into
/// steamapps/common like Windows does; on a Mac, `download_depot 960090 960091` in Steam's console
/// saves them under steamapps/content (by default the one inside Steam.AppBundle, beside the Steam
/// program). Steam itself may be the regular, Flatpak or Snap one.
#[cfg_attr(windows, allow(dead_code))]
fn unix_candidates(home: &Path) -> Vec<PathBuf> {
    let roots = [
        ".steam/steam", ".steam/root", ".local/share/Steam",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam", ".var/app/com.valvesoftware.Steam/data/Steam",
        "snap/steam/common/.local/share/Steam", "Library/Application Support/Steam",
        // macOS: the Steam console's download_depot saves beside the Steam program itself.
        "Library/Application Support/Steam/Steam.AppBundle/Steam/Contents/MacOS",
    ];
    let mut out = Vec::new();
    for root in roots.iter().map(|r| home.join(r)).filter(|r| r.join("steamapps").is_dir()) {
        for lib in steam_libraries(&root) {
            for p in [lib.join("steamapps/common/BloonsTD6"),
                      lib.join(format!("steamapps/content/app_{BTD6_APP}/depot_{BTD6_WINDOWS_DEPOT}"))] {
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
    }
    out
}

/// The proxy to reach GitHub / python.org through: HTTPS_PROXY / ALL_PROXY, else the Windows
/// system proxy (Internet Settings, "Use a proxy server").
pub fn proxy() -> Option<String> {
    for name in ["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"] {
        if let Some(v) = std::env::var(name).ok().filter(|v| !v.trim().is_empty()) {
            return Some(v);
        }
    }
    #[cfg(windows)]
    {
        const KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings";
        if reg_dword(KEY, "ProxyEnable") == Some(1) {
            let server = reg_string(false, KEY, "ProxyServer")?;
            // "host:port", or "http=host:port;https=host:port;...".
            let pick = if server.contains('=') {
                let entries: Vec<(&str, &str)> = server.split(';').filter_map(|e| e.split_once('=')).collect();
                entries.iter().find(|e| e.0.eq_ignore_ascii_case("https")).or_else(|| entries.iter().find(|e| e.0.eq_ignore_ascii_case("http"))).map(|e| e.1.to_string())?
            } else {
                server
            };
            let pick = pick.trim().to_string();
            if !pick.is_empty() {
                return Some(if pick.contains("://") { pick } else { format!("http://{pick}") });
            }
        }
    }
    None
}

/// Bytes free to this user on the drive holding `dir` (None: it can't say).
pub fn free_bytes(dir: &Path) -> Option<u64> {
    #[cfg(windows)]
    {
        let mut avail = 0u64;
        let ok = unsafe { ffi::GetDiskFreeSpaceExW(wide_path(dir).as_ptr(), &mut avail, std::ptr::null_mut(), std::ptr::null_mut()) } != 0;
        ok.then_some(avail)
    }
    // macOS and Linux: `df -Pk` (POSIX output, 1024-byte blocks), which every system has.
    #[cfg(not(windows))]
    {
        let out = std::process::Command::new("df").arg("-Pk").arg("--").arg(dir).env("LC_ALL", "C")
            .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?;
        if !out.status.success() {
            return None;
        }
        df_available_bytes(&String::from_utf8_lossy(&out.stdout))
    }
}

/// The "Available" column of `df -Pk`'s last line, in bytes. The columns are found from the
/// "Capacity" one (`42%`), because a file system or mount name can hold spaces
/// (`map auto_home`, `/Volumes/My Disk`), which shifts a plain column count.
#[cfg_attr(windows, allow(dead_code))]
fn df_available_bytes(output: &str) -> Option<u64> {
    let line = output.lines().rev().find(|l| !l.trim().is_empty())?;
    let fields: Vec<&str> = line.split_whitespace().collect();
    let number = |i: usize| fields[i].parse::<u64>().ok();
    (3..fields.len()).find_map(|i| {
        let percent = fields[i].strip_suffix('%')?;
        if percent.is_empty() || !percent.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        number(i - 3)?;
        number(i - 2)?;
        number(i - 1)?.checked_mul(1024)
    })
}

/// SHA-256 of `bytes`, lowercase hex (Windows' own BCrypt).
pub fn sha256_hex(bytes: &[u8]) -> Option<String> {
    #[cfg(windows)]
    unsafe {
        let mut alg = std::ptr::null_mut();
        if ffi::BCryptOpenAlgorithmProvider(&mut alg, wide("SHA256").as_ptr(), std::ptr::null(), 0) != 0 {
            return None;
        }
        let mut out = [0u8; 32];
        let mut done = true;
        // BCryptHash takes a u32 length: hash in one call when it fits (every release file does).
        if bytes.len() > u32::MAX as usize || ffi::BCryptHash(alg, std::ptr::null(), 0, bytes.as_ptr(), bytes.len() as u32, out.as_mut_ptr(), 32) != 0 {
            done = false;
        }
        ffi::BCryptCloseAlgorithmProvider(alg, 0);
        done.then(|| out.iter().map(|b| format!("{b:02x}")).collect())
    }
    #[cfg(not(windows))]
    {
        use sha2::Digest;
        Some(sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect())
    }
}

/// Windows' folder picker (None: cancelled).
pub fn pick_folder(title: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    unsafe {
        #[repr(C)]
        struct BrowseInfo { owner: isize, root: isize, display: *mut u16, title: *const u16, flags: u32, callback: isize, param: isize, image: i32 }
        #[link(name = "shell32")]
        unsafe extern "system" {
            fn SHBrowseForFolderW(info: *const BrowseInfo) -> isize;
            fn SHGetPathFromIDListW(list: isize, path: *mut u16) -> i32;
        }
        #[link(name = "ole32")]
        unsafe extern "system" {
            fn CoInitializeEx(reserved: isize, flags: u32) -> i32;
            fn CoTaskMemFree(p: isize);
        }
        CoInitializeEx(0, 0x2); // apartment-threaded, as the dialog needs
        let mut display = [0u16; 260];
        let t = wide(title);
        // BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE | BIF_NONEWFOLDERBUTTON
        let info = BrowseInfo { owner: 0, root: 0, display: display.as_mut_ptr(), title: t.as_ptr(), flags: 0x1 | 0x40 | 0x200, callback: 0, param: 0, image: 0 };
        let list = SHBrowseForFolderW(&info);
        if list == 0 {
            return None;
        }
        let mut path = [0u16; 1024];
        let ok = SHGetPathFromIDListW(list, path.as_mut_ptr()) != 0;
        CoTaskMemFree(list);
        let n = path.iter().position(|&c| c == 0).unwrap_or(0);
        (ok && n > 0).then(|| PathBuf::from(String::from_utf16_lossy(&path[..n])))
    }
    // macOS: its own folder chooser; Linux: zenity or kdialog when installed.
    #[cfg(not(windows))]
    {
        let run = |cmd: &mut std::process::Command| cmd.output().ok().filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|p| !p.is_empty()).map(PathBuf::from);
        if cfg!(target_os = "macos") {
            let script = format!("POSIX path of (choose folder with prompt \"{}\")", title.replace('"', "'"));
            return run(std::process::Command::new("osascript").args(["-e", &script]));
        }
        run(std::process::Command::new("zenity").args(["--file-selection", "--directory", "--title", title]))
            .or_else(|| run(std::process::Command::new("kdialog").args(["--getexistingdirectory", ".", "--title", title])))
    }
}

/// Puts `text` on the clipboard (macOS: pbcopy). False when it couldn't.
pub fn copy_text(text: &str) -> bool {
    use std::io::Write;
    let Ok(mut child) = std::process::Command::new("pbcopy").stdin(std::process::Stdio::piped()).spawn() else { return false };
    let wrote = child.stdin.take().is_some_and(|mut pipe| pipe.write_all(text.as_bytes()).is_ok());
    child.wait().is_ok_and(|status| status.success()) && wrote
}

/// A message box with Yes / No / Cancel (6 / 7 / 2), or OK.
pub fn ask(title: &str, text: &str, yes_no_cancel: bool) -> i32 {
    #[cfg(windows)]
    {
        // MB_YESNOCANCEL | MB_ICONQUESTION, or MB_OK | MB_ICONWARNING; MB_SETFOREGROUND
        let flags = if yes_no_cancel { 0x3 | 0x20 } else { 0x30 } | 0x10000;
        unsafe { ffi::MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide(title).as_ptr(), flags) }
    }
    // No message box here: nobody can answer, so the safe choice, Cancel. ("No" was picked before,
    // which in setup's error screen meant "Try again", forever, with nobody there to stop it.)
    #[cfg(not(windows))]
    {
        println!("{title}: {text}");
        if yes_no_cancel { 2 } else { 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(windows))]
    #[test]
    fn a_question_nobody_can_answer_is_cancelled() {
        assert_eq!(ask("RustTD6", "Install here?", true), 2);
        assert_eq!(ask("RustTD6", "Done.", false), 1);
    }

    #[test]
    fn a_folder_picked_one_step_off_still_finds_btd6() {
        let root = std::env::temp_dir().join(format!("rrbtd6-near-{}", std::process::id()));
        let game = root.join("Library/steamapps/common/BloonsTD6");
        std::fs::create_dir_all(game.join("BloonsTD6_Data")).unwrap();
        std::fs::write(game.join("GameAssembly.dll"), b"").unwrap();
        for picked in [game.clone(), game.join("BloonsTD6_Data"), root.join("Library/steamapps/common"),
                       root.join("Library/steamapps"), root.join("Library")] {
            assert_eq!(btd6_near(&picked), Some(game.clone()), "picked {}", picked.display());
        }
        // Two steps off, or an unrelated folder: not guessed.
        assert_eq!(btd6_near(&root), None);
        assert_eq!(btd6_near(&root.join("nowhere")), None);
        // A Mac's download_depot folder, picked at Steam's steamapps or content folder.
        let mac = root.join("Steam/steamapps/content").join(format!("app_{BTD6_APP}/depot_{BTD6_WINDOWS_DEPOT}"));
        std::fs::create_dir_all(&mac).unwrap();
        std::fs::write(mac.join("GameAssembly.dll"), b"").unwrap();
        assert_eq!(btd6_near(&root.join("Steam/steamapps")), Some(mac.clone()));
        assert_eq!(btd6_near(&root.join("Steam/steamapps/content")), Some(mac.clone()));
        assert_eq!(btd6_near(&root.join("Steam")), Some(mac));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn steam_library_paths_parse_with_escaped_backslashes() {
        let dir = std::env::temp_dir().join(format!("rrbtd6-vdf-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("steamapps")).unwrap();
        std::fs::write(
            dir.join("steamapps").join("libraryfolders.vdf"),
            "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t\t\"apps\"\n\t\t{\n\t\t\t\"960090\"\t\t\"40000000000\"\n\t\t}\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"E:\\\\Games\\\\Steam\"\n\t}\n}\n",
        )
        .unwrap();
        let libs = steam_libraries(&dir);
        assert_eq!(libs[1], PathBuf::from("D:\\SteamLibrary"));
        assert_eq!(libs[2], PathBuf::from("E:\\Games\\Steam"));
        assert_eq!(libs.len(), 3, "an app's size is not a library: {libs:?}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn steam_library_files_from_older_steam_and_odd_paths_still_read() {
        let dir = std::env::temp_dir().join(format!("rrbtd6-vdf-old-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("steamapps")).unwrap();
        // Before 2021: numbered entries, beside numbers that aren't libraries. Windows line ends.
        std::fs::write(
            dir.join("steamapps").join("libraryfolders.vdf"),
            "\"LibraryFolders\"\r\n{\r\n\t\"TimeNextStatsReport\"\t\t\"1700000000\"\r\n\t\"ContentStatsID\"\t\t\"-123\"\r\n\t\"1\"\t\t\"D:\\\\Steam Library\"\r\n\t\"2\"\t\t\"/home/jos\u{e9}/Jeux \u{65e5}\u{672c}\"\r\n\t\"3\"\t\t\"\"\r\n}\r\n",
        )
        .unwrap();
        let libs = steam_libraries(&dir);
        assert_eq!(libs[1..], [PathBuf::from("D:\\Steam Library"), PathBuf::from("/home/jos\u{e9}/Jeux \u{65e5}\u{672c}")]);
        // A file that isn't UTF-8 (written by another tool) gives what it can, not nothing.
        std::fs::write(dir.join("steamapps").join("libraryfolders.vdf"), b"\t\"path\"\t\t\"/mnt/\xff games\"\n\t\"path\"\t\t\"/mnt/ok\"\n").unwrap();
        let libs = steam_libraries(&dir);
        assert!(libs.contains(&PathBuf::from("/mnt/ok")), "{libs:?}");
        // No file, or a library on a drive that isn't plugged in: just the Steam folder, no error.
        std::fs::remove_file(dir.join("steamapps").join("libraryfolders.vdf")).unwrap();
        assert_eq!(steam_libraries(&dir), vec![dir.clone()]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unix_steam_folders_include_flatpak_libraries_and_the_mac_depot() {
        let home = std::env::temp_dir().join(format!("rrbtd6-home-{}", std::process::id()));
        let flatpak = home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam");
        std::fs::create_dir_all(flatpak.join("steamapps")).unwrap();
        std::fs::write(flatpak.join("steamapps/libraryfolders.vdf"), "\"libraryfolders\"\n{\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"/mnt/games/Steam\"\n\t}\n}\n").unwrap();
        let mac = home.join("Library/Application Support/Steam");
        std::fs::create_dir_all(mac.join("steamapps")).unwrap();
        let found = unix_candidates(&home);
        assert!(found.contains(&flatpak.join("steamapps/common/BloonsTD6")));
        assert!(found.contains(&PathBuf::from("/mnt/games/Steam").join("steamapps/common/BloonsTD6")));
        assert!(found.contains(&mac.join("steamapps/content/app_960090/depot_960091")));
        // The Steam console's own download folder, which only exists once a depot was downloaded.
        let console = mac.join("Steam.AppBundle/Steam/Contents/MacOS");
        std::fs::create_dir_all(console.join("steamapps/content")).unwrap();
        assert!(unix_candidates(&home).contains(&console.join("steamapps/content/app_960090/depot_960091")));
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn df_output_gives_the_available_column_in_bytes() {
        let linux = "Filesystem     1024-blocks      Used Available Capacity Mounted on\n/dev/nvme0n1p2   488245288 301234568 162137652      66% /\n";
        assert_eq!(df_available_bytes(linux), Some(162137652 * 1024));
        // macOS: a file system and a mount point with spaces in their names.
        let mac = "Filesystem   1024-blocks      Used Available Capacity  Mounted on\nmap auto_home           0         0         0     100%  /System/Volumes/Data/home\n";
        assert_eq!(df_available_bytes(mac), Some(0));
        let volume = "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/disk4s1 1000 400 600 40% /Volumes/My 100% Disk\n";
        assert_eq!(df_available_bytes(volume), Some(600 * 1024));
        // Nothing usable: the header alone, an error text, a dash where a number belongs.
        assert_eq!(df_available_bytes("Filesystem 1024-blocks Used Available Capacity Mounted on\n"), None);
        assert_eq!(df_available_bytes("df: /nowhere: No such file or directory\n"), None);
        assert_eq!(df_available_bytes("none - - - 5% /proc\n"), None);
        assert_eq!(df_available_bytes(""), None);
    }

    #[cfg(not(windows))]
    #[test]
    fn free_space_is_read_for_a_folder_with_spaces_and_non_ascii_letters() {
        let dir = std::env::temp_dir().join(format!("rrbtd6 fr\u{e9}\u{e9} sp\u{e5}ce {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let free = free_bytes(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(free.is_some(), "df gave no free space for {}", dir.display());
    }

    #[test]
    fn sha256_matches_a_known_digest() {
        assert_eq!(sha256_hex(b"abc").unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
