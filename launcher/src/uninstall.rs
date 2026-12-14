//! Windows: RustTD6 in Settings > Apps / Control Panel > Programs (a per-user entry under
//! HKCU\...\Uninstall, so no administrator is needed), and `--uninstall`, which removes the
//! install folder, the shortcuts the launcher made, the rrbtd6:// link and the entry itself.
//!
//! An exe can't delete the folder it runs from, so the uninstaller copies itself to %TEMP% and
//! that copy (`--uninstall-finish`) waits for it to end, deletes the folder and then itself.
//! macOS / Linux: nothing to register, and `--uninstall` does nothing.
#![cfg_attr(not(windows), allow(dead_code))]
use std::path::{Path, PathBuf};

/// What this run was started to do.
#[derive(Debug, PartialEq)]
pub enum Mode {
    /// Install, update and play (the usual).
    Play,
    /// Register the Apps entry (with its size) and end: for scripts and tests.
    Register,
    /// Remove RustTD6 (asking first unless quiet).
    Uninstall { quiet: bool },
    /// The %TEMP% copy: wait for `wait` to end, then delete `dir`.
    Finish { dir: PathBuf, wait: u32, quiet: bool, backup: Option<PathBuf> },
}

pub fn mode(args: &[String]) -> Mode {
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let quiet = has("--quiet") || has("/S") || has("/quiet");
    if let Some(dir) = after("--uninstall-finish") {
        return Mode::Finish {
            dir: PathBuf::from(dir),
            wait: after("--wait").and_then(|p| p.parse().ok()).unwrap_or(0),
            quiet,
            backup: after("--backup").map(PathBuf::from),
        };
    }
    if has("--uninstall") || has("/uninstall") {
        return Mode::Uninstall { quiet };
    }
    if has("--register") {
        return Mode::Register;
    }
    Mode::Play
}

/// The entry's key name under ...\Uninstall (RRBTD6_UNINSTALL_KEY instead, for tests, so they
/// never touch a real install's entry).
fn key_name() -> String {
    std::env::var("RRBTD6_UNINSTALL_KEY").ok().filter(|k| !k.is_empty() && !k.contains('\\')).unwrap_or_else(|| "RustTD6".into())
}

fn key_path() -> String {
    format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{}", key_name())
}

#[derive(Debug, PartialEq)]
pub enum Value {
    Text(String),
    Number(u32),
}

/// The entry's values (EstimatedSize is written separately, when measured).
pub fn entry_values(launcher: &Path, dir: &Path, version: &str) -> Vec<(&'static str, Value)> {
    let exe = launcher.display().to_string();
    vec![
        ("DisplayName", Value::Text("RustTD6".into())),
        ("DisplayVersion", Value::Text(version.into())),
        ("Publisher", Value::Text("RustTD6 (fan project)".into())),
        ("InstallLocation", Value::Text(dir.display().to_string())),
        ("DisplayIcon", Value::Text(exe.clone())),
        ("UninstallString", Value::Text(format!("\"{exe}\" --uninstall"))),
        ("QuietUninstallString", Value::Text(format!("\"{exe}\" --uninstall --quiet"))),
        ("NoModify", Value::Number(1)),
        ("NoRepair", Value::Number(1)),
    ]
}

/// The installed RustTD6 version: version.json's, or the one this launcher was built with.
pub fn version(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("version.json")).ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v["version"].as_str().map(str::to_owned))
        .unwrap_or_else(|| include_str!("../../VERSION").trim().to_owned())
}

/// A source checkout or build folder (never registered or deleted): it or one of the two
/// folders above it (target/release) has .git or Cargo.toml.
pub fn is_dev_folder(dir: &Path) -> bool {
    dir.ancestors().take(3).any(|a| a.join(".git").exists() || a.join("Cargo.toml").is_file())
}

/// Why `dir` must not be deleted as a RustTD6 install (None: it's one).
pub fn removal_problem(dir: &Path) -> Option<String> {
    if !dir.is_absolute() || dir.components().count() < 3 {
        return Some(format!("{} is too close to the top of the drive.", dir.display()));
    }
    if !dir.join(crate::LAUNCHER).is_file() {
        return Some(format!("{} has no {}.", dir.display(), crate::LAUNCHER));
    }
    if !["rrbtd6.json", "version.json", crate::GAME].iter().any(|f| dir.join(f).exists()) {
        return Some(format!("{} doesn't look like a RustTD6 install.", dir.display()));
    }
    if is_dev_folder(dir) {
        return Some(format!("{} is a source or build folder.", dir.display()));
    }
    let home = |v: &str| std::env::var_os(v).map(PathBuf::from);
    let personal = ["USERPROFILE", "LOCALAPPDATA", "APPDATA", "HOME", "TEMP", "TMP"].iter().filter_map(|v| home(v))
        .flat_map(|h| [h.join("Documents"), h.join("Desktop"), h.join("Downloads"), h])
        .collect::<Vec<_>>();
    if personal.iter().any(|p| same(p, dir)) {
        return Some(format!("{} is a personal folder.", dir.display()));
    }
    None
}

fn same(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| p.display().to_string().trim_end_matches(['\\', '/']).to_ascii_lowercase();
    n(a) == n(b)
}

/// PowerShell that ends every process run from `dir` (the game, a launcher, setup's Python) other
/// than `me`, and deletes the RustTD6 shortcuts on the desktop and in the Start menu that start
/// `launcher` (shortcuts the player made to something else are left alone).
pub fn cleanup_script(dir: &Path, launcher: &Path, me: u32) -> String {
    let q = |s: String| s.replace('\'', "''");
    let prefix = q(format!("{}\\", dir.display().to_string().trim_end_matches('\\')));
    let target = q(launcher.display().to_string());
    format!(
        "Get-Process | Where-Object {{ $_.Id -ne {me} -and $_.Path -and $_.Path.StartsWith('{prefix}', [StringComparison]::OrdinalIgnoreCase) }} | Stop-Process -Force -ErrorAction SilentlyContinue;\
         $w=New-Object -ComObject WScript.Shell;\
         foreach($f in 'Desktop','Programs'){{$d=[Environment]::GetFolderPath($f);if($d){{$p=Join-Path $d 'RustTD6.lnk';if(Test-Path -LiteralPath $p){{if($w.CreateShortcut($p).TargetPath -eq '{target}'){{Remove-Item -LiteralPath $p -Force}}}}}}}}"
    )
}

/// The files a profile backup holds (the game's Profile > Backup set) and the player's folders.
const PROFILE_FILES: [&str; 3] = ["local-profile.json", "tower-xp.json", "settings.json"];
const PLAYER_FOLDERS: [&str; 2] = ["mods", "Custom Music"];

/// Documents\RustTD6 Backups, where the game's Profile > Restore looks (RRBTD6_BACKUP_DIR instead).
fn backup_root() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("RRBTD6_BACKUP_DIR") {
        return Some(PathBuf::from(dir));
    }
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
    Some(PathBuf::from(home).join("Documents").join("RustTD6 Backups"))
}

/// Copies the profile, settings, mods and Custom Music out of `dir` into a new dated folder in
/// `into`. None when there's nothing of the player's to keep.
pub fn backup(dir: &Path, into: &Path) -> std::io::Result<Option<PathBuf>> {
    let data = dir.join("local_extracted");
    let files: Vec<&str> = PROFILE_FILES.iter().copied().filter(|f| data.join(f).is_file()).collect();
    let folders: Vec<&str> = PLAYER_FOLDERS.iter().copied()
        .filter(|f| std::fs::read_dir(dir.join(f)).is_ok_and(|mut d| d.next().is_some())).collect();
    if files.is_empty() && folders.is_empty() {
        return Ok(None);
    }
    let base = format!("{} (uninstall)", stamp());
    let mut out = into.join(&base);
    let mut n = 2;
    while out.exists() {
        out = into.join(format!("{base} ({n})"));
        n += 1;
    }
    std::fs::create_dir_all(&out)?;
    for f in files {
        std::fs::copy(data.join(f), out.join(f))?;
    }
    for f in folders {
        copy_tree(&dir.join(f), &out.join(f))?;
    }
    Ok(Some(out))
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_tree(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

/// The local date and time as a folder name that sorts by time ("2026-12-01 18.04.09"), as the
/// game names its backups.
fn stamp() -> String {
    #[cfg(windows)]
    {
        let mut t = [0u16; 8];
        unsafe { win::GetLocalTime(t.as_mut_ptr()) };
        format!("{:04}-{:02}-{:02} {:02}.{:02}.{:02}", t[0], t[1], t[3], t[4], t[5], t[6])
    }
    #[cfg(not(windows))]
    {
        let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        format!("{s}")
    }
}

/// Unique bytes on disk in `dir` and below, in KB (EstimatedSize's unit).
/// Hard-linked duplicates (`dedupe`) share storage and are counted once.
pub fn size_kb(dir: &Path) -> u32 {
    let mut seen = std::collections::HashSet::<(u64, u64)>::new();
    fn file_id(path: &Path) -> Option<(u64, u64, u64)> {
        #[cfg(windows)]
        {
            win::file_id_and_size(path)
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let m = std::fs::metadata(path).ok()?;
            Some((m.dev(), m.ino(), m.len()))
        }
        #[cfg(not(any(windows, unix)))]
        {
            let _ = path;
            None
        }
    }
    fn walk(dir: &Path, seen: &mut std::collections::HashSet<(u64, u64)>) -> u64 {
        let mut total = 0u64;
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() {
                total += walk(&e.path(), seen);
            } else if t.is_file() {
                let p = e.path();
                if let Some((dev, ino, len)) = file_id(&p) {
                    if seen.insert((dev, ino)) {
                        total += len;
                    }
                } else {
                    total += e.metadata().map_or(0, |m| m.len());
                }
            }
        }
        total
    }
    (walk(dir, &mut seen) / 1024).min(u32::MAX as u64) as u32
}

#[cfg(windows)]
mod win {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        pub fn RegCreateKeyExW(key: isize, sub: *const u16, reserved: u32, class: *const u16, options: u32, access: u32, security: *const std::ffi::c_void, out: *mut isize, disposition: *mut u32) -> i32;
        pub fn RegSetValueExW(key: isize, name: *const u16, reserved: u32, ty: u32, data: *const u8, len: u32) -> i32;
        pub fn RegCloseKey(key: isize) -> i32;
        pub fn RegDeleteTreeW(key: isize, sub: *const u16) -> i32;
        pub fn RegGetValueW(hkey: isize, sub: *const u16, value: *const u16, flags: u32, ty: *mut u32, data: *mut u8, len: *mut u32) -> i32;
    }
    #[repr(C)]
    struct ByHandleFileInfo {
        attrs: u32,
        creation: [u32; 2],
        access: [u32; 2],
        write: [u32; 2],
        vol_serial: u32,
        size_hi: u32,
        size_lo: u32,
        links: u32,
        idx_hi: u32,
        idx_lo: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn GetLocalTime(t: *mut u16);
        pub fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        pub fn WaitForSingleObject(handle: isize, ms: u32) -> u32;
        pub fn CloseHandle(handle: isize) -> i32;
        fn CreateFileW(name: *const u16, access: u32, share: u32, sec: *const std::ffi::c_void, disp: u32, flags: u32, tmpl: isize) -> isize;
        fn GetFileInformationByHandle(file: isize, info: *mut ByHandleFileInfo) -> i32;
    }
    pub fn file_id_and_size(path: &std::path::Path) -> Option<(u64, u64, u64)> {
        let w = wide(&path.as_os_str().to_string_lossy());
        // 0 access = query metadata only (share R|W|D = 7, OPEN_EXISTING = 3).
        let h = unsafe { CreateFileW(w.as_ptr(), 0, 7, std::ptr::null(), 3, 0, 0) };
        if h == -1 || h == 0 {
            return None;
        }
        let mut info = unsafe { std::mem::zeroed::<ByHandleFileInfo>() };
        let ok = unsafe { GetFileInformationByHandle(h, &mut info) } != 0;
        unsafe { CloseHandle(h) };
        ok.then_some((
            info.vol_serial as u64,
            ((info.idx_hi as u64) << 32) | (info.idx_lo as u64),
            ((info.size_hi as u64) << 32) | (info.size_lo as u64),
        ))
    }
    pub const HKCU: isize = 0x8000_0001u32 as i32 as isize;

    pub fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// Writes values into HKCU\`key` (made if missing). False if any failed.
    pub fn set(key: &str, values: &[(&str, super::Value)]) -> bool {
        let mut handle = 0isize;
        // KEY_WRITE
        if unsafe { RegCreateKeyExW(HKCU, wide(key).as_ptr(), 0, std::ptr::null(), 0, 0x20006, std::ptr::null(), &mut handle, std::ptr::null_mut()) } != 0 {
            return false;
        }
        let mut ok = true;
        for (name, value) in values {
            let name = wide(name);
            let r = match value {
                super::Value::Text(t) => {
                    let data = wide(t);
                    unsafe { RegSetValueExW(handle, name.as_ptr(), 0, 1, data.as_ptr() as *const u8, (data.len() * 2) as u32) }
                }
                super::Value::Number(n) => unsafe { RegSetValueExW(handle, name.as_ptr(), 0, 4, n as *const u32 as *const u8, 4) },
            };
            ok &= r == 0;
        }
        unsafe { RegCloseKey(handle) };
        ok
    }

    pub fn text(key: &str, value: &str) -> Option<String> {
        let (k, v) = (wide(key), wide(value));
        let mut len = 0u32;
        unsafe {
            // RRF_RT_REG_SZ
            if RegGetValueW(HKCU, k.as_ptr(), v.as_ptr(), 0x2, std::ptr::null_mut(), std::ptr::null_mut(), &mut len) != 0 || len == 0 {
                return None;
            }
            let mut buf = vec![0u16; len as usize / 2 + 1];
            if RegGetValueW(HKCU, k.as_ptr(), v.as_ptr(), 0x2, std::ptr::null_mut(), buf.as_mut_ptr() as *mut u8, &mut len) != 0 {
                return None;
            }
            let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            Some(String::from_utf16_lossy(&buf[..n]))
        }
    }

    pub fn number(key: &str, value: &str) -> Option<u32> {
        let (k, v) = (wide(key), wide(value));
        let (mut data, mut len) = (0u32, 4u32);
        // RRF_RT_REG_DWORD
        (unsafe { RegGetValueW(HKCU, k.as_ptr(), v.as_ptr(), 0x10, std::ptr::null_mut(), &mut data as *mut u32 as *mut u8, &mut len) } == 0).then_some(data)
    }

    pub fn delete(key: &str) {
        unsafe { RegDeleteTreeW(HKCU, wide(key).as_ptr()) };
    }

    /// Waits up to `ms` for process `pid` to end.
    pub fn wait_for(pid: u32, ms: u32) {
        // SYNCHRONIZE
        let h = unsafe { OpenProcess(0x0010_0000, 0, pid) };
        if h != 0 {
            unsafe {
                WaitForSingleObject(h, ms);
                CloseHandle(h);
            }
        }
    }
}

/// Days since 1970, for when the size was last measured.
#[cfg(windows)]
fn today() -> u32 {
    (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) / 86_400) as u32
}

/// Writes only the metadata fields (name, version, folder, uninstall command) without sizing.
#[cfg(windows)]
pub fn register_entry(dir: &Path) -> bool {
    if crate::unattended() || is_dev_folder(dir) {
        return false;
    }
    let ok = win::set(&key_path(), &entry_values(&dir.join(crate::LAUNCHER), dir, &version(dir)));
    if !ok {
        crate::log("Couldn't add RustTD6 to Windows' installed apps.");
    }
    ok
}
#[cfg(not(windows))]
pub fn register_entry(_dir: &Path) -> bool {
    false
}

/// Adds or refreshes the Apps entry for the install in `dir` (its location follows the folder the
/// launcher runs from). The size is measured on another thread when it's a week old, `force_size`
/// is set (right after an install/update), or the folder changed; join the handle before ending.
#[cfg(windows)]
pub fn register(dir: &Path, force_size: bool) -> Option<std::thread::JoinHandle<()>> {
    if !register_entry(dir) {
        return None;
    }
    let key = key_path();
    let moved = win::text(&key, "InstallLocation").is_none_or(|old| !same(Path::new(&old), dir));
    let fresh = win::number(&key, "RustTD6SizeDay").is_some_and(|d| today().saturating_sub(d) < 7);
    if !force_size && fresh && !moved {
        return None;
    }
    let dir = dir.to_path_buf();
    Some(std::thread::spawn(move || {
        let kb = size_kb(&dir);
        win::set(&key, &[("EstimatedSize", Value::Number(kb)), ("RustTD6SizeDay", Value::Number(today()))]);
    }))
}
#[cfg(not(windows))]
pub fn register(_dir: &Path, _force_size: bool) -> Option<std::thread::JoinHandle<()>> {
    None
}

/// The rrbtd6:// link the game registers, when it opens a game in `dir`.
#[cfg(windows)]
fn remove_link(dir: &Path) {
    let command = r"Software\Classes\rrbtd6\shell\open\command";
    let ours = win::text(command, "").is_some_and(|c| {
        let exe = c.trim_start_matches('"').split('"').next().unwrap_or("").to_owned();
        Path::new(&exe).parent().is_some_and(|p| same(p, dir))
    });
    if ours {
        win::delete(r"Software\Classes\rrbtd6");
    }
}

/// `--uninstall`: asks (unless quiet), backs up what the player chose to keep, closes RustTD6,
/// removes the shortcuts and hands the folder to a copy in %TEMP% to delete. Returns the exit code.
#[cfg(windows)]
pub fn uninstall(here: &Path, quiet: bool) -> i32 {
    // Run from somewhere else (a download): the registered install.
    let dir = if removal_problem(here).is_none() { here.to_path_buf() } else {
        match win::text(&key_path(), "InstallLocation").map(PathBuf::from) {
            Some(d) if removal_problem(&d).is_none() => d,
            other => {
                // The entry points at a folder that's gone: just drop the entry.
                if other.as_ref().is_some_and(|d| !d.exists()) {
                    win::delete(&key_path());
                }
                if !quiet {
                    let why = removal_problem(here).unwrap_or_default();
                    crate::ui::ask("RustTD6 isn't installed here", &format!("There's no RustTD6 install to remove. {why}"), &["OK"]);
                    crate::ui::close();
                }
                return 1;
            }
        }
    };
    let mut keep = true;
    if !quiet {
        let body = format!("Remove RustTD6 and its downloaded data? Your BTD6 install and saves are not touched.\n\n\
            Everything in {} is deleted, including your RustTD6 local profile, settings, mods and Custom Music.", dir.display());
        let (choice, ticked) = crate::ui::ask_checks("Uninstall RustTD6", &body,
            &[("Keep a backup of my profile, settings, mods and music in Documents\\RustTD6 Backups", true)], &["Uninstall", "Cancel"]);
        if choice != 0 {
            crate::ui::close();
            return 0;
        }
        keep = ticked.first().copied().unwrap_or(true);
    }
    let mut saved = None;
    if keep {
        match backup_root().ok_or_else(|| "no Documents folder".to_string()).and_then(|r| backup(&dir, &r).map_err(|e| e.to_string())) {
            Ok(at) => saved = at,
            Err(e) => {
                let go_on = !quiet && crate::ui::ask("Couldn't back up your profile",
                    &format!("RustTD6 couldn't copy your profile, settings and mods to Documents\\RustTD6 Backups ({e}).\n\nUninstall anyway, without a backup?"),
                    &["Uninstall anyway", "Cancel"]) == 0;
                if !go_on {
                    crate::ui::close();
                    return 1;
                }
            }
        }
    }
    if crate::ui::is_open() {
        crate::ui::stage("Removing RustTD6");
    }
    let mut ps = std::process::Command::new("powershell.exe");
    ps.args(["-NoProfile", "-NonInteractive", "-Command", &cleanup_script(&dir, &dir.join(crate::LAUNCHER), std::process::id())]);
    crate::hide_console(&mut ps);
    let _ = ps.status();
    remove_link(&dir);
    // The folder can't go while this exe runs from it: a copy in %TEMP% finishes the job.
    let temp = std::env::temp_dir();
    let copy = temp.join(format!("rusttd6-uninstall-{}.exe", std::process::id()));
    let started = std::env::current_exe().and_then(|me| std::fs::copy(me, &copy)).and_then(|_| {
        let mut finish = std::process::Command::new(&copy);
        finish.arg("--uninstall-finish").arg(&dir).arg("--wait").arg(std::process::id().to_string()).current_dir(&temp);
        if quiet {
            finish.arg("--quiet");
        }
        if let Some(at) = &saved {
            finish.arg("--backup").arg(at);
        }
        finish.spawn()
    });
    crate::ui::close();
    match started {
        Ok(_) => 0,
        Err(e) => {
            if !quiet {
                crate::system::ask("RustTD6", &format!("RustTD6 couldn't finish uninstalling ({e}). Delete {} yourself.", dir.display()), false);
            }
            1
        }
    }
}
#[cfg(not(windows))]
pub fn uninstall(_here: &Path, _quiet: bool) -> i32 {
    println!("Nothing to uninstall here: on this system, delete the RustTD6 folder to remove it.");
    0
}

/// The %TEMP% copy: once the uninstaller has ended, deletes the install folder and the entry, says
/// so, and deletes itself.
#[cfg(windows)]
pub fn finish(dir: &Path, wait: u32, quiet: bool, backup: Option<&Path>) -> i32 {
    if wait != 0 {
        win::wait_for(wait, 30_000);
    }
    let problem = removal_problem(dir);
    let mut left = problem.is_some();
    if problem.is_none() {
        // Just-closed processes can hold files for a moment; read-only files need their flag off.
        for attempt in 0..10 {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(500));
                clear_read_only(dir);
            }
            if std::fs::remove_dir_all(dir).is_ok() || !dir.exists() {
                break;
            }
        }
        left = dir.exists();
    }
    // The entry goes either way: what's left isn't a working install.
    if win::text(&key_path(), "InstallLocation").is_none_or(|d| same(Path::new(&d), dir)) {
        win::delete(&key_path());
    }
    if !quiet {
        let mut text = if left {
            format!("RustTD6 was removed, but some files couldn't be deleted. You can delete {} yourself.", dir.display())
        } else {
            "RustTD6 was removed.".to_string()
        };
        if let Some(at) = backup {
            text += &format!("\n\nYour profile, settings and mods were backed up to {}. Profile > Restore brings the profile back if you install RustTD6 again.", at.display());
        }
        crate::ui::ask("RustTD6 uninstalled", &text, &["OK"]);
        crate::ui::close();
    }
    // This copy, once it has ended.
    if let Ok(me) = std::env::current_exe() {
        use std::os::windows::process::CommandExt;
        let mut del = std::process::Command::new("cmd.exe");
        del.raw_arg(format!("/d /c ping -n 3 127.0.0.1 >nul & del /f /q \"{}\"", me.display())).current_dir(std::env::temp_dir());
        crate::hide_console(&mut del);
        let _ = del.spawn();
    }
    i32::from(left)
}
#[cfg(not(windows))]
pub fn finish(_dir: &Path, _wait: u32, _quiet: bool, _backup: Option<&Path>) -> i32 {
    0
}

#[cfg(windows)]
fn clear_read_only(dir: &Path) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            clear_read_only(&p);
        } else if let Ok(m) = e.metadata() {
            let mut perm = m.permissions();
            if perm.readonly() {
                #[allow(clippy::permissions_set_readonly_false)]
                perm.set_readonly(false);
                let _ = std::fs::set_permissions(&p, perm);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(a: &[&str]) -> Vec<String> {
        std::iter::once("rrbtd6-launcher.exe").chain(a.iter().copied()).map(String::from).collect()
    }
    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rrbtd6-uninstall-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn arguments_pick_the_mode() {
        assert_eq!(mode(&args(&[])), Mode::Play);
        assert_eq!(mode(&args(&["--offline"])), Mode::Play);
        assert_eq!(mode(&args(&["rrbtd6://join/ABC"])), Mode::Play);
        assert_eq!(mode(&args(&["--register"])), Mode::Register);
        assert_eq!(mode(&args(&["--uninstall"])), Mode::Uninstall { quiet: false });
        assert_eq!(mode(&args(&["--uninstall", "--quiet"])), Mode::Uninstall { quiet: true });
        assert_eq!(mode(&args(&["--uninstall-finish", r"C:\Games\RustTD6", "--wait", "1234", "--quiet", "--backup", r"D:\b"])),
            Mode::Finish { dir: r"C:\Games\RustTD6".into(), wait: 1234, quiet: true, backup: Some(r"D:\b".into()) });
        assert_eq!(mode(&args(&["--uninstall-finish", r"C:\x y\RustTD6"])), Mode::Finish { dir: r"C:\x y\RustTD6".into(), wait: 0, quiet: false, backup: None });
    }

    // Windows paths and registry values: only meaningful (and only `\`-joined) on Windows.
    #[cfg(windows)]
    #[test]
    fn entry_values_point_at_the_launcher() {
        let dir = Path::new(r"C:\Users\P\AppData\Local\RustTD6");
        let values = entry_values(&dir.join("rrbtd6-launcher.exe"), dir, "0.827");
        let get = |n: &str| values.iter().find(|v| v.0 == n).map(|v| &v.1);
        assert_eq!(get("DisplayName"), Some(&Value::Text("RustTD6".into())));
        assert_eq!(get("DisplayVersion"), Some(&Value::Text("0.827".into())));
        assert_eq!(get("InstallLocation"), Some(&Value::Text(dir.display().to_string())));
        assert_eq!(get("UninstallString"), Some(&Value::Text(r#""C:\Users\P\AppData\Local\RustTD6\rrbtd6-launcher.exe" --uninstall"#.into())));
        assert_eq!(get("QuietUninstallString"), Some(&Value::Text(r#""C:\Users\P\AppData\Local\RustTD6\rrbtd6-launcher.exe" --uninstall --quiet"#.into())));
        assert_eq!(get("NoModify"), Some(&Value::Number(1)));
        assert_eq!(get("NoRepair"), Some(&Value::Number(1)));
        assert!(get("Publisher").is_some() && get("DisplayIcon").is_some());
    }

    #[test]
    fn version_comes_from_version_json_or_the_build() {
        let d = temp("version");
        assert_eq!(version(&d), include_str!("../../VERSION").trim());
        std::fs::write(d.join("version.json"), r#"{"build":5,"version":"0.900"}"#).unwrap();
        assert_eq!(version(&d), "0.900");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn only_real_installs_are_removed() {
        let d = temp("guard").join("RustTD6");
        std::fs::create_dir_all(&d).unwrap();
        assert!(removal_problem(&d).is_some(), "empty folder");
        std::fs::write(d.join(crate::LAUNCHER), b"x").unwrap();
        assert!(removal_problem(&d).is_some(), "launcher alone");
        std::fs::write(d.join("rrbtd6.json"), b"{}").unwrap();
        assert_eq!(removal_problem(&d), None);
        std::fs::write(d.join("Cargo.toml"), b"").unwrap();
        assert!(removal_problem(&d).is_some(), "a build folder");
        std::fs::remove_file(d.join("Cargo.toml")).unwrap();
        assert!(removal_problem(Path::new("RustTD6")).is_some(), "relative");
        // This test's own checkout and its build folder.
        assert!(is_dev_folder(Path::new(env!("CARGO_MANIFEST_DIR"))));
        assert!(is_dev_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/release")));
        std::fs::remove_dir_all(d.parent().unwrap()).unwrap();
    }

    #[test]
    fn backup_keeps_profile_settings_mods_and_music() {
        let d = temp("backup");
        let (install, into) = (d.join("RustTD6"), d.join("Backups"));
        std::fs::create_dir_all(install.join("local_extracted/game")).unwrap();
        std::fs::write(install.join("local_extracted/game/game.json"), b"{}").unwrap();
        assert_eq!(backup(&install, &into).unwrap(), None, "nothing of the player's");
        std::fs::write(install.join("local_extracted/local-profile.json"), br#"{"name":"P"}"#).unwrap();
        std::fs::write(install.join("local_extracted/settings.json"), b"{}").unwrap();
        std::fs::create_dir_all(install.join("mods/some-mod")).unwrap();
        std::fs::write(install.join("mods/some-mod/mod.json"), b"{}").unwrap();
        std::fs::create_dir_all(install.join("Custom Music")).unwrap();
        std::fs::write(install.join("Custom Music/song.ogg"), b"ogg").unwrap();
        let at = backup(&install, &into).unwrap().unwrap();
        assert!(at.file_name().unwrap().to_string_lossy().ends_with("(uninstall)"));
        for f in ["local-profile.json", "settings.json", "mods/some-mod/mod.json", "Custom Music/song.ogg"] {
            assert!(at.join(f).is_file(), "{f}");
        }
        assert!(!at.join("game").exists() && !at.join("tower-xp.json").exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn cleanup_only_touches_this_folder_and_its_shortcuts() {
        let s = cleanup_script(Path::new(r"C:\Bob's Games\RustTD6\"), Path::new(r"C:\Bob's Games\RustTD6\rrbtd6-launcher.exe"), 42);
        assert!(s.contains(r"StartsWith('C:\Bob''s Games\RustTD6\'"));
        assert!(s.contains("$_.Id -ne 42"));
        assert!(s.contains(r"-eq 'C:\Bob''s Games\RustTD6\rrbtd6-launcher.exe'"));
        assert!(s.contains("'Desktop','Programs'") && s.contains("'RustTD6.lnk'"));
    }

    #[test]
    fn size_counts_every_file() {
        let d = temp("size");
        std::fs::create_dir_all(d.join("a/b")).unwrap();
        std::fs::write(d.join("a/b/x"), vec![0u8; 3000]).unwrap();
        std::fs::write(d.join("y"), vec![0u8; 2000]).unwrap();
        // A hardlink shares storage with `a/b/x`, so it must not double the count.
        let _ = std::fs::hard_link(d.join("a/b/x"), d.join("a/b/x_link"));
        assert_eq!(size_kb(&d), 4);
        std::fs::remove_dir_all(d).unwrap();
    }
}
