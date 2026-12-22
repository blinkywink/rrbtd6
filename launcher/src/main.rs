//! rrbtd6 launcher: installs RustTD6, keeps it up to date and starts the game. It's also the
//! setup program: run it from anywhere and it installs itself, finds BTD6 and extracts the data.
//!
//! Layout of the install folder (the launcher's own folder):
//!   rrbtd6-launcher.exe   this program
//!   rrbtd6.json           {"game": "<BTD6 folder>"} (found automatically, or picked by the player)
//!   version.json          the installed release ({"build": N, ...})
//!   rrbtd6.exe            the game, from the latest GitHub release
//!   tools/                the extraction scripts, from the same release
//!   python/               a private Python with tools/requirements.txt
//!   local_extracted/      game data extracted from your own BTD6 install (never redistributed)
//!   setup.log             what the last setup or update did, for troubleshooting
//!
//! Only GitHub and python.org / PyPI are contacted, never Ninja Kiwi.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod transaction;
// The same log redaction the game uses (no co-op crate here, so the file itself).
#[path = "../../coop/src/redact.rs"]
mod redact;
mod compatibility;
mod crash_notice;
mod crash_report;
mod system;
mod ui;
mod uninstall;
#[cfg(target_os = "macos")]
mod macos_link;

use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const REPO: &str = "blinkywink/rrbtd6";
const PYTHON_VERSION: &str = "3.13.1";
const APP_VERSION: &str = include_str!("../../VERSION");
const USER_AGENT: &str = "rrbtd6-launcher";
const DISCORD: &str = "https://discord.gg/GBah4crmpC";

/// This system's file names: the game and the launcher in the install folder, and their names
/// among a release's files (version.json lists each file's SHA-256 under that name).
#[cfg(windows)]
pub const GAME: &str = "rrbtd6.exe";
#[cfg(not(windows))]
pub const GAME: &str = "rrbtd6";
#[cfg(windows)]
pub const LAUNCHER: &str = "rrbtd6-launcher.exe";
#[cfg(not(windows))]
pub const LAUNCHER: &str = "rrbtd6-launcher";
#[cfg(windows)]
const ASSETS: (&str, &str) = ("rrbtd6.exe", "rrbtd6-launcher.exe");
#[cfg(target_os = "macos")]
const ASSETS: (&str, &str) = ("rrbtd6-macos", "rrbtd6-launcher-macos");
#[cfg(all(unix, not(target_os = "macos")))]
const ASSETS: (&str, &str) = ("rrbtd6-linux", "rrbtd6-launcher-linux");

enum Update{Installed,Current,KeepInstalled}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

static LOG: OnceLock<Mutex<Option<fs::File>>> = OnceLock::new();
static CHILDREN: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// A line for setup.log (and the console, when started from one), without the player's name,
/// home folder, addresses or tokens (redact.rs): setup.log is what people attach to bug reports.
pub fn log(text: &str) {
    let text = redact::redact(text);
    println!("{text}");
    if let Some(lock) = LOG.get()
        && let Some(file) = lock.lock().unwrap().as_mut()
    {
        let _ = writeln!(file, "{text}");
    }
}

macro_rules! say { ($($t:tt)*) => { log(&format!($($t)*)) } }

fn open_log(dir: &Path) {
    let path = dir.join("setup.log");
    // Keep the log small: start over when it passes 4 MB.
    let big = fs::metadata(&path).map(|m| m.len() > 4 << 20).unwrap_or(false);
    let file = if big { fs::File::create(&path) } else { fs::OpenOptions::new().create(true).append(true).open(&path) };
    let _ = LOG.set(Mutex::new(file.ok()));
    let version = env!("CARGO_PKG_VERSION");
    say!("\n==== RustTD6 launcher {version} ({}) ====", std::env::args().skip(1).collect::<Vec<_>>().join(" "));
}

/// Ends every process the launcher started (and their children): setup was stopped.
pub fn stop_children() {
    for pid in CHILDREN.lock().unwrap().drain(..) {
        #[cfg(windows)]
        {
            let mut kill = Command::new("taskkill");
            kill.args(["/T", "/F", "/PID", &pid.to_string()]).stdout(Stdio::null()).stderr(Stdio::null());
            hide_console(&mut kill);
            let _ = kill.status();
        }
        #[cfg(not(windows))]
        {
            // Spawned children lead their own process group (check), so -pid kills the whole tree.
            let pgid = format!("-{pid}");
            let p = pid.to_string();
            let _ = Command::new("pkill").args(["-KILL", "-P", &p]).stdout(Stdio::null()).stderr(Stdio::null()).status();
            let _ = Command::new("kill").args(["-TERM", &pgid]).stdout(Stdio::null()).stderr(Stdio::null()).status();
            let _ = Command::new("kill").args(["-KILL", &pgid]).stdout(Stdio::null()).stderr(Stdio::null()).status();
            let _ = Command::new("kill").args(["-KILL", &p]).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
    }
}

fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path).map(|m| m.permissions().mode() & 0o111 != 0).unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

/// Marks a downloaded/copied binary executable on Unix and clears macOS quarantine.
fn make_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o755));
    }
    #[cfg(target_os = "macos")]
    let _ = Command::new("xattr").args(["-d", "com.apple.quarantine"]).arg(path).output();
    #[cfg(not(unix))]
    let _ = path;
}

/// Console programs started by the launcher (Python, pip, taskkill) get no window of their own.
fn hide_console(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// Started from a terminal: print there too (the launcher is a window program).
fn attach_console() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" { fn AttachConsole(pid: u32) -> i32; }
        unsafe { AttachConsole(u32::MAX) };
    }
}

/// The room link this run was opened with (rrbtd6://join/...): an argument, or on macOS the
/// browser's Apple Event.
static LINK: OnceLock<Option<String>> = OnceLock::new();

fn main() {
    // `--version`: prints the release and exits before any window or install step (the AppImage's
    // smoke test in tools/package_appimage.sh).
    if std::env::args().nth(1).as_deref() == Some("--version") {
        attach_console();
        println!("RustTD6 launcher {}", APP_VERSION.trim());
        return;
    }
    // A panic leaves logs/crash-<seconds>.txt (crash_report.rs), offered on the next start.
    crash_report::install_hook();
    #[cfg(target_os = "macos")]
    let _ = LINK.set(
        if std::env::current_exe().ok().as_deref().and_then(app_bundle_root).is_some()
            && !std::env::args().any(|a| a == "--here")
        {
            macos_link::launch_link(Duration::from_secs(2))
        } else {
            None
        },
    );
    // macOS / Linux: windows belong to the main thread, so the work runs on another one.
    #[cfg(not(windows))]
    {
        std::thread::spawn(|| {
            // (A panic here must end the launcher: the main thread would otherwise wait for this
            // work forever, with or without its window. The report is already written by then.)
            if std::panic::catch_unwind(app).is_err() {
                std::process::exit(101);
            }
            ui::finish();
        });
        ui::run_main_thread();
    }
    #[cfg(windows)]
    app();
}

fn app() {
    attach_console();
    // RRBTD6_LAUNCHER_FORCE_PANIC=<folder>: a crash on purpose, with <folder> as the install folder
    // (setup.log and logs/ go there), for the crash report test (tests/launcher_crash.rs).
    if let Some(folder) = std::env::var_os("RRBTD6_LAUNCHER_FORCE_PANIC").filter(|f| !f.is_empty()) {
        let folder = PathBuf::from(folder);
        open_log(&folder);
        crash_report::set_install(&folder);
        panic!("RRBTD6_LAUNCHER_FORCE_PANIC: a crash on purpose, to check the crash report");
    }
    let dir = match std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        Some(d) => d,
        None => { system::ask("RustTD6", "RustTD6 couldn't tell which folder it's in. Download it again and run it from your Downloads folder.", false); return }
    };
    // Windows' installed apps list: --uninstall (and the copy that finishes it), --register.
    let args: Vec<String> = std::env::args().collect();
    match uninstall::mode(&args) {
        uninstall::Mode::Play => {}
        uninstall::Mode::Uninstall { quiet } => std::process::exit(uninstall::uninstall(&dir, quiet)),
        uninstall::Mode::Finish { dir, wait, quiet, backup } => std::process::exit(uninstall::finish(&dir, wait, quiet, backup.as_deref())),
        uninstall::Mode::Register => {
            if let Some(sizing) = uninstall::register(&dir, true) {
                let _ = sizing.join();
            }
            return;
        }
    }
    // Run from a download: install into the recommended folder and continue from there.
    let dir = match standalone_install(&dir) {
        Ok(Install::HandedOver) => return,
        Ok(Install::Here) => dir,
        Ok(Install::CarryOnIn(folder)) => folder,
        Err(e) => {
            system::ask("RustTD6", &format!("RustTD6 couldn't install itself.\n\n{e}\n\nTry running it again. If it keeps happening, ask for help on Discord: {DISCORD}"), false);
            std::process::exit(1);
        }
    };
    open_log(&dir);
    crash_report::set_install(&dir);
    // Listed in Windows' installed apps first; size is measured after setup/updates finish so
    // transient staging folders aren't counted.
    let _ = uninstall::register_entry(&dir);
    let mut attempt = 0u32;
    loop {
        let outcome = run(&dir);
        stop_children();
        let error = match outcome {
            Ok(updated) => {
                ui::close();
                if let Some(sizing) = uninstall::register(&dir, updated) {
                    let _ = sizing.join();
                }
                return;
            }
            Err(e) => e,
        };
        say!("Setup stopped: {error}");
        // Started again while another launcher is working in this folder (a second click on the
        // shortcut): that one carries on, so this one just ends.
        if error.to_string().contains("Another launcher is installing") {
            ui::close();
            return;
        }
        // --unattended (tests, scripts): no window, no retries, just the exit code.
        if unattended() {
            eprintln!("
rrbtd6 launcher failed: {error}");
            std::process::exit(1);
        }
        let problem = Problem::of(&error.to_string());
        attempt += 1;
        // Fix it ourselves first: once as it was, then after a repair (fresh tools and Python
        // packages). Setup keeps finished stages, so a retry carries on where it stopped.
        if problem.retry && attempt <= 2 {
            if attempt == 2 {
                repair(&dir);
            }
            if ui::is_open() {
                ui::stage("Something went wrong, trying again");
            }
            std::thread::sleep(Duration::from_secs(3));
            continue;
        }
        let mut buttons = vec!["Try again"];
        if problem.pick_folder {
            buttons.insert(0, "Find BTD6 myself");
            // A Mac: the Steam command, copied, and the console to paste it into.
            #[cfg(target_os = "macos")]
            { buttons.insert(0, "Open Steam console"); buttons.insert(0, "Copy command"); }
        }
        // What the last press did (the command was copied, or couldn't be), shown under the steps.
        let mut note = "";
        buttons.extend(["Open setup log", "Close"]);
        loop {
            // The error itself only when it says more than the heading.
            let detail = error.to_string();
            let body = if detail.to_ascii_lowercase().starts_with(&problem.heading.to_ascii_lowercase()) {
                problem.body.to_string()
            } else {
                format!("{}\n\nWhat went wrong: {}", problem.body, short(&detail))
            };
            let body = if note.is_empty() { body } else { format!("{body}\n\n{note}") };
            let choice = buttons[ui::ask(problem.heading, &body, &buttons)];
            match choice {
                "Find BTD6 myself" => match system::pick_folder("Choose your Bloons TD 6 folder (the one with BloonsTD6.exe)")
                    .map(|p| system::btd6_near(&p).ok_or(p)) {
                    Some(Ok(p)) => {
                        let _ = fs::write(dir.join("rrbtd6.json"), serde_json::json!({"game": p}).to_string());
                        break;
                    }
                    Some(Err(_)) => { ui::ask("That isn't the BTD6 folder", "Choose the folder that has BloonsTD6.exe and GameAssembly.dll in it. In Steam: right-click Bloons TD 6 > Manage > Browse local files.", &["OK"]); }
                    None => {}
                },
                // Both copy the command, so opening the console is enough to be ready to paste.
                "Copy command" | "Open Steam console" => {
                    let copied = system::copy_text(&depot_command());
                    if choice == "Open Steam console" {
                        let _ = Command::new("open").arg("steam://open/console").spawn();
                    }
                    note = match (copied, choice) {
                        (true, "Copy command") => "Copied. Paste it into the Steam console and press Enter.",
                        (true, _) => "The command is copied. Paste it into the Steam console (Command+V) and press Enter.",
                        _ => "Couldn't copy the command, so type it into the Steam console.",
                    };
                }
                "Open setup log" => {
                    let opener = if cfg!(windows) { "notepad.exe" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
                    let _ = Command::new(opener).arg(dir.join("setup.log")).spawn();
                }
                "Try again" => break,
                _ => { ui::close(); std::process::exit(1); }
            }
        }
        attempt = 0;
        ui::stage("Trying again");
    }
}

/// The Steam console command that downloads BTD6's Windows files (a Mac).
fn depot_command() -> String {
    format!("download_depot {} {}", system::BTD6_APP, system::BTD6_WINDOWS_DEPOT)
}

pub fn unattended() -> bool {
    std::env::args().any(|a| a == "--unattended")
}

fn short(e: &str) -> String {
    let e = e.trim();
    if e.chars().count() > 300 { format!("{}...", e.chars().take(300).collect::<String>()) } else { e.to_string() }
}

/// What to tell the player about an error, and whether to retry it automatically.
struct Problem { heading: &'static str, body: &'static str, retry: bool, pick_folder: bool }

impl Problem {
    fn of(error: &str) -> Problem {
        let e = error.to_ascii_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| e.contains(w));
        // A Mac runs RustTD6 from BTD6's Windows files, which Steam downloads on request.
        #[cfg(target_os = "macos")]
        if has(&["couldn't find bloons td 6"]) {
            return Problem { heading: "Get BTD6's Windows files", retry: false, pick_folder: true,
                body: "RustTD6 reads the game's art and sounds from the Windows version of BTD6, which Steam can download on a Mac too (about 3 GB; RustTD6 deletes it again when it's done).

1. Press Open Steam console (Steam must be running). It copies the command below for you.
2. Paste it there (Command+V) and press Enter:  download_depot 960090 960091
3. Wait until Steam says the depot download is complete, then press Try again. RustTD6 finds the download by itself." };
        }
        // Linux has no BTD6 of its own: Steam installs the Windows version through Proton.
        #[cfg(target_os = "linux")]
        if has(&["couldn't find bloons td 6"]) {
            return Problem { heading: "Couldn't find Bloons TD 6", retry: false, pick_folder: true,
                body: "RustTD6 reads the game's art and sounds from your own copy of BTD6, the Windows version that Steam installs through Proton. Install Bloons TD 6 in Steam and press Try again, or show RustTD6 where it is (in Steam: right-click Bloons TD 6 > Manage > Browse local files). If Steam won't install it, right-click it > Properties > Compatibility and turn on a Steam Play compatibility tool." };
        }
        if has(&["couldn't find bloons td 6"]) {
            return Problem { heading: "Couldn't find Bloons TD 6", retry: false, pick_folder: true,
                body: "RustTD6 needs BTD6 installed on this PC (Steam or Epic), because it reads the game's art and sounds from your own copy. Install BTD6 and press Try again, or show RustTD6 where it is." };
        }
        if has(&["btd6 is out of date"]) {
            return Problem { heading: "Update Bloons TD 6 first", retry: false, pick_folder: false,
                body: "Your BTD6 is older than the version RustTD6 is built for, so your copy lacks art RustTD6 uses. Update BTD6, then press Try again. Steam: restart Steam, or right-click Bloons TD 6 > Properties > Updates. Epic: open the Epic Games Launcher; it updates BTD6 from your Library." };
        }
        // The launcher's own check, or the disk filling up mid-download or mid-extraction (Rust's
        // and Python's wording; the OS error numbers because Windows words its message in the
        // system language).
        let disk_full_code = if cfg!(windows) { "os error 112" } else { "os error 28" };
        if has(&["not enough free disk space", "no space left on device", "not enough space on the disk", "errno 28", "winerror 112", "disk quota exceeded", disk_full_code]) {
            return Problem { heading: "Not enough disk space", retry: false, pick_folder: false,
                body: "Setup needs about 15 GB free the first time (the game data is about 7 GB). Free up some space, then press Try again." };
        }
        // A drive that refuses every write (a read-only mount, a disk image, a write-protected USB stick).
        // The plain "permission denied" of one locked file is the access case further down.
        let read_only_code = if cfg!(windows) { "(os error 19)" } else { "(os error 30)" };
        if has(&["read-only file system", "write-protected", "write protected", read_only_code]) {
            return Problem { heading: "RustTD6's folder can't be written to", retry: false, pick_folder: false,
                body: "RustTD6's folder is on a drive that can't be changed (a read-only or write-protected drive, or a mounted disk image). Move RustTD6 to a folder on your main drive, such as your home folder, and start it from there." };
        }
        if has(&["memoryerror", "out of memory", "0xc0000017", "unable to allocate", "not enough memory"]) {
            return Problem { heading: "Your PC ran out of memory", retry: false, pick_folder: false,
                body: "Setup uses a lot of memory. Close other programs (browsers and games especially), then press Try again. It carries on from where it stopped." };
        }
        if has(&["stuck"]) {
            return Problem { heading: "Setup got stuck", retry: true, pick_folder: false,
                body: "Setup stopped making progress, so RustTD6 stopped it. Press Try again, or close RustTD6 and open it again: it carries on from where it stopped." };
        }
        if has(&["btd6's files are incomplete"]) {
            return Problem { heading: "BTD6 isn't fully downloaded", retry: true, pick_folder: false,
                body: "Some of BTD6's own files are missing, which usually means Steam or Epic is still downloading or updating it. Let it finish, then press Try again. If it keeps happening, have Steam check the game: right-click Bloons TD 6 > Properties > Installed Files > Verify integrity of game files." };
        }
        if has(&["setup understands", "only v39", "newer unity", "type table"]) {
            return Problem { heading: "This BTD6 version isn't supported yet", retry: false, pick_folder: false,
                body: "BTD6 has updated in a way RustTD6's setup doesn't understand yet. RustTD6 updates itself when support is added, so try again in a day or two." };
        }
        // A file that downloaded but failed its check twice (see fetch_checked).
        if has(&["damaged while downloading"]) {
            return Problem { heading: "A download arrived damaged", retry: true, pick_folder: false,
                body: "A file RustTD6 downloaded arrived damaged, twice. That usually means an unstable connection, or a network or antivirus web filter that changes downloads. Press Try again, or try another network." };
        }
        // "status code 5..": any server error (GitHub's own outages: 500, 504 as much as 502, 503).
        // A garbled answer ("decoding chunks", "bad status") is the network's doing too.
        if has(&["dns", "connect", "timed out", "timeout", "network", "resolve", "github", "403", "429", "502", "503", "certificate", "tls", "response body closed",
            "status code 5", "decoding chunks", "bad status"]) {
            return Problem { heading: "Couldn't download RustTD6", retry: true, pick_folder: false,
                body: "RustTD6 couldn't reach GitHub, where it downloads from. Check your internet connection, then press Try again. School and work networks sometimes block GitHub." };
        }
        if has(&["os error 5", "access is denied", "permission", "os error 32", "being used by another process", "os error 225", "virus"]) {
            if cfg!(windows) {
                return Problem { heading: "Windows blocked a file", retry: true, pick_folder: false,
                    body: "Windows or an antivirus program stopped RustTD6 from using one of its files. Press Try again. If it keeps happening, allow RustTD6's folder in your antivirus." };
            }
            return Problem { heading: "Couldn't access a file", retry: true, pick_folder: false,
                body: "RustTD6 wasn't allowed to run or change one of its files. Press Try again, or check Open setup log to see which file failed." };
        }
        if has(&["another launcher is installing"]) {
            return Problem { heading: "RustTD6 is already setting up", retry: false, pick_folder: false,
                body: "Another RustTD6 window is already setting up. Let that one finish, or close it and press Try again." };
        }
        Problem { heading: "Setup couldn't finish", retry: true, pick_folder: false,
            body: "Something went wrong while setting up RustTD6. Press Try again: it carries on from where it stopped. If it keeps happening, ask for help on Discord (discord.gg/GBah4crmpC) and attach setup.log." }
    }
}

#[cfg(test)]
mod game_files_tests {
    use super::*;

    #[test]
    fn an_incomplete_btd6_folder_is_named_as_that_and_can_be_retried() {
        // The line tools/extract_all.py game_problem() prints (tools/tests/test_setup_game_check.py).
        let p = Problem::of("BTD6's files are incomplete in /games/BTD6 (missing: BloonsTD6_Data/StreamingAssets/aa/catalog.bin). Let Steam or Epic finish downloading BTD6, or have it verify the game's files, then try again.");
        assert_eq!(p.heading, "BTD6 isn't fully downloaded");
        assert!(p.retry && !p.pick_folder);
        assert_eq!(Problem::of("Not a BTD6 install: /games/BTD6").heading, "Setup couldn't finish");
    }

    #[test]
    fn btd6_not_found_says_how_to_get_it_on_this_system() {
        let p = Problem::of("Couldn't find Bloons TD 6");
        assert!(!p.retry && p.pick_folder, "the player picks the folder or installs BTD6 first");
        if cfg!(target_os = "macos") {
            assert!(p.body.contains("download_depot 960090 960091"), "{}", p.body);
        } else if cfg!(target_os = "linux") {
            assert!(p.body.contains("Proton") && !p.body.contains("Epic"), "{}", p.body);
        } else {
            assert!(p.body.contains("Steam or Epic"), "{}", p.body);
        }
    }
}

/// Before the second automatic retry: get fresh tools and Python packages next time. The
/// extracted data and finished stages are kept.
fn repair(dir: &Path) {
    say!("Repairing: fresh tools and Python packages on the next try.");
    let _ = fs::remove_file(dir.join("python/requirements.installed"));
    if dir.join(GAME).is_file() {
        // An unreadable version.json makes the update step download the release again.
        let _ = fs::remove_file(dir.join("version.json"));
    }
}

fn resolve_btd6(dir: &Path) -> Result<PathBuf> {
    let config: serde_json::Value = fs::read_to_string(dir.join("rrbtd6.json")).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    if let Some(g) = config["game"].as_str().map(PathBuf::from).filter(|g| g.join("GameAssembly.dll").exists()) {
        return Ok(g);
    }
    // Moved or never set: Steam (any library on any drive), Epic, the default folders.
    let found = system::find_btd6().ok_or("Couldn't find Bloons TD 6")?;
    let mut config = if config.is_object() { config } else { serde_json::json!({}) };
    config["game"] = serde_json::Value::String(found.to_string_lossy().into_owned());
    let _ = fs::write(dir.join("rrbtd6.json"), serde_json::to_string(&config)?);
    say!("Found BTD6 at {}", found.display());
    Ok(found)
}

fn shaders_need_rebuild(dir: &Path) -> bool {
    let shaders = dir.join("local_extracted/shaders");
    if !shaders.is_dir() || !dir.join("tools/assets/rebuild_shader_glsl.py").is_file() {
        return false;
    }
    let sample = shaders.join("Shader_Graphs_WaterPanning.json");
    let check = |p: &Path| {
        fs::read_to_string(p).ok().is_some_and(|t| {
            t.contains("movc4(")
                || (t.contains("vec4 bmask(") && !t.contains("uvec4 bmask("))
                || t.contains("\\n    vec4 r0 = vec4(0.0);")
                || t.contains("\n    vec4 r0 = vec4(0.0);")
        })
    };
    if sample.is_file() {
        return check(&sample);
    }
    fs::read_dir(shaders).into_iter().flatten().flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .take(4)
        .any(|p| check(&p))
}

fn ensure_current_shaders(dir: &Path) {
    if !shaders_need_rebuild(dir) {
        return;
    }
    let bundled = python_bin(&dir.join("python"));
    let py = if bundled.is_file() {
        bundled
    } else if cfg!(windows) {
        PathBuf::from("python")
    } else {
        PathBuf::from("python3")
    };
    let mut cmd = Command::new(py);
    cmd.args(["-X", "utf8", "-I"])
        .arg(dir.join("tools/assets/rebuild_shader_glsl.py"))
        .arg(dir.join("local_extracted"))
        .current_dir(dir)
        .stdin(Stdio::null());
    hide_console(&mut cmd);
    match cmd.output() {
        Ok(out) if out.status.success() => say!("Rebuilt shaders cleanly."),
        Ok(out) => say!("Shader rebuild skipped ({}): {}", out.status, String::from_utf8_lossy(&out.stderr).trim()),
        Err(e) => say!("Shader rebuild skipped ({e})."),
    }
}

fn run(dir: &Path) -> Result<bool> {
    let _install_lock = transaction::lock(dir)?;
    transaction::recover(dir)?;
    let skip_update = std::env::args().any(|a| a == "--offline");
    let refresh_assets=std::env::args().any(|a|a=="--refresh-assets");
    let first_run = !setup_complete(dir);
    let mut installed_or_updated = first_run;
    if first_run {
        ui::open();
        ui::stage("Looking for Bloons TD 6");
        let _ = resolve_btd6(dir)?;
    }

    if !skip_update {
        match update(dir,refresh_assets) {
            Ok(Update::Installed) => {
                say!("Updated to the latest build.");
                installed_or_updated = true;
                let _ = uninstall::register_entry(dir);
            }
            Ok(Update::Current) => say!("Up to date."),
            Ok(Update::KeepInstalled) => say!("Starting the installed version."),
            // Offline or GitHub unreachable: keep playing the installed build if there is one.
            Err(e) if dir.join(GAME).exists() && !transaction::pending(dir) && !first_run => say!("Update check skipped: {e}"),
            Err(e) => return Err(e),
        }
    }
    // A working install is playable offline and while a new asset revision is deferred.
    if !setup_complete(dir) {
        ui::open();
        let game = resolve_btd6(dir)?;
        let python = ensure_python(dir)?;
        extract(dir, &python, &game, compatibility::SUPPORTED_BTD6.trim())?;
        drop_depot_download(&game);
    } else {
        ensure_current_shaders(dir);
    }

    // The first setup ends on a "ready" screen: where to put shortcuts, then Play.
    let fresh: serde_json::Value = fs::read_to_string(dir.join("rrbtd6.json")).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    if first_run && ui::is_open() && !fresh["shortcuts_asked"].as_bool().unwrap_or(false) {
        let launcher = dir.join(LAUNCHER);
        // A Mac starts it from Applications/RustTD6.app, so there's nothing to choose there.
        let (choice, ticked) = if cfg!(target_os = "macos") {
            (ui::ask("RustTD6 is ready", "Setup is done. Open RustTD6 from your Applications folder any time; it keeps itself up to date.", &["Play RustTD6", "Close"]), vec![false, false])
        } else {
            ui::ask_checks("RustTD6 is ready",
                &format!("Setup is done. Choose where you'd like a shortcut to start it from next time. You can also start it from {}.", launcher.display()),
                &[("Desktop shortcut", true), (if cfg!(windows) { "Start menu" } else { "App menu" }, true)],
                &["Play RustTD6", "Close"])
        };
        shortcuts(&launcher, dir, ticked[0], ticked[1]);
        let mut config = if fresh.is_object() { fresh } else { serde_json::json!({}) };
        config["shortcuts_asked"] = serde_json::Value::Bool(true);
        let _ = fs::write(dir.join("rrbtd6.json"), serde_json::to_string(&config)?);
        if choice != 0 {
            return Ok(installed_or_updated);
        }
    }
    // A crash in an earlier run: said once, with the report's folder and a GitHub link.
    crash_notice::offer(dir);
    say!("Starting rrbtd6...");
    if ui::is_open() {
        ui::stage("Starting RustTD6");
    }
    // A room link the game was opened with (rrbtd6://join/...) goes on to it.
    let room = |a: &String| a.starts_with("rrbtd6://join/") && a.len() <= 200
        && a["rrbtd6://join/".len()..].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'/');
    let link = std::env::args().skip(1).find(room).or_else(|| LINK.get().cloned().flatten().filter(room));
    #[cfg(target_os = "macos")]
    {
        sync_macos_app_bundles(dir, false);
        let me = std::env::current_exe().ok();
        if let Some(bundled) = macos_game_binary(me.as_deref()) {
            let mut cmd = Command::new(&bundled);
            cmd.arg("--from-launcher").args(link.iter()).current_dir(dir).stdin(Stdio::null());
            game_output(&mut cmd, dir);
            use std::os::unix::process::CommandExt;
            let err = cmd.exec();
            say!("Couldn't start bundled {} ({err}); trying installed copy.", bundled.display());
        }
    }
    let mut game_process=Command::new(dir.join(GAME));
    game_process.arg("--from-launcher").args(link).current_dir(dir).stdin(Stdio::null());
    game_output(&mut game_process, dir);
    game_process.spawn().map_err(|e| format!("Couldn't start {GAME} ({e})"))?;
    Ok(installed_or_updated)
}

/// The game's output goes to logs/game.log, and the game writes its crash reports beside it
/// (crash_notice.rs); without a log folder, nowhere.
fn game_output(cmd: &mut Command, dir: &Path) {
    let log = crash_notice::game_log(dir);
    let out = log.as_ref().and_then(|f| f.try_clone().ok());
    cmd.stdout(out.map_or_else(Stdio::null, Stdio::from)).stderr(log.map_or_else(Stdio::null, Stdio::from))
        .env("RRBTD6_LOG_DIR", crash_notice::dir(dir));
}

/// Whether extraction finished: assets_version.json is the last thing it writes. game.json alone
/// isn't enough, because it's written partway through, so a setup that stopped later would look
/// complete and start a game with missing data.
fn setup_complete(dir: &Path) -> bool {
    dir.join("local_extracted/game/game.json").is_file() && dir.join("local_extracted/assets_version.json").is_file()
}

/// BTD6's Windows files downloaded with Steam's download_depot (a Mac) are only needed while setup
/// reads them: delete them afterwards (about 3 GB). Steam's own installs are never touched.
fn drop_depot_download(game: &Path) {
    let depot = format!("steamapps/content/app_{}/depot_{}", system::BTD6_APP, system::BTD6_WINDOWS_DEPOT);
    if game.to_string_lossy().replace('\\', "/").ends_with(&depot) && game.join("GameAssembly.dll").is_file() {
        match fs::remove_dir_all(game) {
            Ok(()) => say!("Removed the downloaded Windows files ({}); setup has what it needs.", game.display()),
            Err(e) => say!("Couldn't remove {} ({e}); you can delete it yourself.", game.display()),
        }
    }
}

/// The folder RustTD6 installs into: per-user, always writable, not synced.
fn recommended_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        return std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("RustTD6"));
    }
    let home = PathBuf::from(std::env::var_os("HOME")?);
    Some(if cfg!(target_os = "macos") { home.join("Library/Application Support/RustTD6") } else {
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share")).join("RustTD6")
    })
}

/// Why a folder path of `length` characters is too long for RustTD6 (None: it isn't). Only Windows
/// has the 260-character limit; macOS and Linux allow paths far longer than the game data needs.
fn path_length_problem(length: usize, windows: bool) -> Option<String> {
    // Windows limits paths to 260 characters and the game data goes about 160 deep.
    (windows && length > 95).then(|| format!("The folder path is {length} characters long; Windows limits file paths to 260 and the game data goes about 160 deep."))
}

/// The closing line of the "can't install there" question: the example folder fits the system.
fn folder_tip(windows: bool) -> &'static str {
    if windows { "Choose another folder? A short path like C:\\Games works well." } else { "Choose another folder? One in your home folder works well." }
}

/// Why RustTD6 can't go in `folder` (None: it can).
fn folder_problem(folder: &Path) -> Option<String> {
    if let Some(problem) = path_length_problem(folder.display().to_string().chars().count(), cfg!(windows)) {
        return Some(problem);
    }
    if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramFiles(x86)", "SystemRoot"] {
            if let Some(root) = std::env::var_os(var)
                && folder.starts_with(PathBuf::from(root))
            {
                return Some("Windows only lets administrators change files there, so RustTD6 couldn't save its data.".into());
            }
        }
    }
    if let Err(e) = fs::create_dir_all(folder).and_then(|_| fs::write(folder.join(".write-test"), b"ok")).and_then(|_| fs::remove_file(folder.join(".write-test"))) {
        return Some(format!("RustTD6 can't write to that folder: {}.", write_problem(&e, folder)));
    }
    None
}

/// Why a folder can't be written, in words a player can act on.
fn write_problem(e: &std::io::Error, folder: &Path) -> String {
    use std::io::ErrorKind::*;
    match e.kind() {
        PermissionDenied => "you don't have permission to change files there".into(),
        ReadOnlyFilesystem => "that drive is read-only".into(),
        StorageFull => "that drive is full".into(),
        // A file (not a folder) somewhere along the path.
        NotADirectory | AlreadyExists => match folder.ancestors().find(|a| a.is_file()) {
            Some(file) => format!("{} is a file, not a folder", file.display()),
            None => "a file is in the way".into(),
        },
        _ => e.to_string(),
    }
}

#[cfg(test)]
mod folder_tests {
    use super::*;

    #[test]
    fn only_windows_has_the_path_length_limit() {
        assert_eq!(path_length_problem(95, true), None);
        let long = path_length_problem(96, true).expect("96 characters is too long on Windows");
        assert!(long.contains("96 characters") && long.contains("Windows"), "{long}");
        assert_eq!(path_length_problem(96, false), None);
        assert_eq!(path_length_problem(400, false), None);
    }

    #[test]
    fn a_long_folder_with_spaces_and_non_ascii_letters_is_fine_off_windows() {
        let folder = std::env::temp_dir()
            .join(format!("rrbtd6 folder test {}", std::process::id()))
            .join("Jeux vid\u{e9}o \u{2013} \u{65e5}\u{672c}\u{8a9e} ".repeat(4).trim_end())
            .join("RustTD6");
        assert!(folder.display().to_string().chars().count() > 95);
        let problem = folder_problem(&folder);
        let _ = fs::remove_dir_all(folder.parent().unwrap().parent().unwrap());
        if cfg!(windows) {
            assert!(problem.is_some_and(|p| p.contains("Windows limits file paths")));
        } else {
            assert_eq!(problem, None);
        }
    }

    #[test]
    fn a_file_in_the_way_is_named() {
        let base = std::env::temp_dir().join(format!("rrbtd6 file in the way {}", std::process::id()));
        fs::create_dir_all(&base).unwrap();
        fs::write(base.join("Games"), b"not a folder").unwrap();
        let problem = folder_problem(&base.join("Games").join("RustTD6")).expect("a file can't hold a folder");
        let _ = fs::remove_dir_all(&base);
        assert!(problem.starts_with("RustTD6 can't write to that folder: "), "{problem}");
        if !cfg!(windows) || problem.contains("is a file") {
            assert!(problem.contains("Games is a file, not a folder"), "{problem}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_read_only_folder_says_so() {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("rrbtd6-read-only-{}", std::process::id()));
        fs::create_dir_all(&base).unwrap();
        fs::set_permissions(&base, fs::Permissions::from_mode(0o555)).unwrap();
        // (An administrator, as in some containers, can write anyway: nothing to check then.)
        let writable = fs::write(base.join("probe"), b"").is_ok();
        let problem = folder_problem(&base.join("RustTD6"));
        fs::set_permissions(&base, fs::Permissions::from_mode(0o755)).unwrap();
        let _ = fs::remove_dir_all(&base);
        if !writable {
            assert_eq!(problem.as_deref(), Some("RustTD6 can't write to that folder: you don't have permission to change files there."));
        }
    }

    #[test]
    fn the_example_folder_fits_the_system() {
        assert!(folder_tip(true).contains("C:\\Games"));
        assert!(!folder_tip(false).contains("C:\\"));
    }
}

/// Run from anywhere that isn't an install yet (a download): install into the recommended folder
/// without asking and carry on from there (shortcuts are offered when setup finishes). If that folder
/// can't be used, the player picks one.
fn standalone_install(dir: &Path) -> Result<Install> {
    let installed = dir.join("rrbtd6.json").exists() || dir.join("version.json").exists() || dir.join(GAME).exists();
    let Some(mut target) = recommended_dir() else { return Ok(Install::Here) };
    if installed || std::env::args().any(|a| a == "--from-installer" || a == "--here") || dir == target {
        return Ok(Install::Here);
    }
    // A first install asks where to go (the recommended per-user folder, or the player's own).
    if !target.join(LAUNCHER).is_file() && !unattended() {
        let text = format!("RustTD6 will be installed to:\n{}\n\nYou can move the RustTD6 folder somewhere else later (close RustTD6 first; the shortcuts then need making again).", target.display());
        match ui::ask("Install RustTD6", &text, &["Install here", "Choose another folder", "Cancel"]) {
            0 => {}
            1 => match system::pick_folder("Choose where to install RustTD6 (a RustTD6 folder is made inside it)") {
                Some(p) => target = p.join("RustTD6"),
                None => std::process::exit(0),
            },
            _ => std::process::exit(0),
        }
    }
    while let Some(problem) = folder_problem(&target) {
        let text = format!("RustTD6 can't install to {}.\n\n{problem}\n\n{}", target.display(), folder_tip(cfg!(windows)));
        if system::ask("RustTD6 Setup", &text, true) != 6 {
            std::process::exit(0);
        }
        match system::pick_folder("Choose where to install RustTD6") {
            Some(p) => target = p.join("RustTD6"),
            None => std::process::exit(0),
        }
    }
    fs::create_dir_all(&target)?;
    let me = std::env::current_exe()?;
    let copy = target.join(LAUNCHER);
    // Already installed there: keep a working, current (or newer) launcher; replace it if the
    // installed binary lacks +x, setup never completed, or this bundle is newer than what's on disk.
    let first_copy = !copy.is_file();
    let refresh_copy = should_refresh_launcher_copy(&target, &copy, APP_VERSION);
    if refresh_copy {
        if copy.is_file() {
            let _ = fs::remove_file(&copy);
        }
        fs::copy(&me, &copy).map_err(|e| format!("Couldn't copy RustTD6 into {} ({e})", target.display()))?;
        make_executable(&copy);
    }
    // On macOS, ensure RustTD6.app itself is installed in Applications (or ~/Applications) so
    // Spotlight / Finder can find it easily, and stay inside the .app unless the installed launcher
    // binary is strictly newer.
    #[cfg(target_os = "macos")]
    install_macos_app(&me, &target);
    #[cfg(target_os = "macos")]
    if !first_copy
        && setup_complete(&target)
        && let Some(app) = macos_applications_dirs().into_iter().find(|b| b.join("Contents/MacOS/RustTD6").is_file())
        && app_bundle_root(&me).as_deref() != Some(app.as_path())
    {
        let mut cmd = Command::new("open");
        cmd.arg("-n").arg(&app);
        if let Some(Some(link)) = LINK.get() {
            cmd.arg("--args").arg(link);
        }
        if cmd.spawn().is_ok() {
            return Ok(Install::HandedOver);
        }
    }
    let installed_newer = installed_launcher_is_newer(&target, APP_VERSION);
    if cfg!(target_os = "macos") && (first_copy || !setup_complete(&target) || !installed_newer) && std::env::set_current_dir(&target).is_ok() {
        return Ok(Install::CarryOnIn(target));
    }
    // --here: a folder the player chose isn't the recommended one, and that copy mustn't offer to install again.
    Command::new(&copy).arg("--here").current_dir(&target).spawn()?;
    Ok(Install::HandedOver)
}

#[cfg(any(target_os = "macos", test))]
fn app_bundle_root(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent().filter(|p| p.file_name().is_some_and(|n| n == "MacOS"))?;
    let contents = macos.parent().filter(|p| p.file_name().is_some_and(|n| n == "Contents"))?;
    let app = contents.parent().filter(|p| p.extension().is_some_and(|e| e == "app"))?;
    Some(app.to_path_buf())
}

#[cfg(target_os = "macos")]
fn macos_applications_dirs() -> Vec<PathBuf> {
    let mut out = vec![PathBuf::from("/Applications/RustTD6.app")];
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        out.push(home.join("Applications/RustTD6.app"));
    }
    out
}

#[cfg(target_os = "macos")]
fn register_macos_app(bundle: &Path) {
    let _ = Command::new("touch").arg(bundle).output();
    let lsregister = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";
    if Path::new(lsregister).is_file() {
        let _ = Command::new(lsregister).args(["-f"]).arg(bundle).output();
    }
}

#[cfg(target_os = "macos")]
fn copy_app_bundle(src: &Path, dst: &Path) -> Result<()> {
    let stage = dst.with_extension("app.new");
    let _ = fs::remove_dir_all(&stage);
    preserve_user_tree(src, &stage)?;
    let _ = Command::new("xattr").args(["-dr", "com.apple.quarantine"]).arg(&stage).output();
    for name in ["RustTD6", "rrbtd6-game"] {
        let bin = stage.join("Contents/MacOS").join(name);
        if bin.is_file() {
            make_executable(&bin);
        }
    }
    let _ = Command::new("codesign").args(["--force", "--deep", "-s", "-"]).arg(&stage).output();
    if dst.exists() {
        let _ = fs::remove_dir_all(dst);
    }
    fs::rename(stage, dst)?;
    register_macos_app(dst);
    Ok(())
}

#[cfg(target_os = "macos")]
fn install_macos_app(me: &Path, target: &Path) {
    let Some(running_app) = app_bundle_root(me) else { return };
    let candidates = macos_applications_dirs();
    if candidates.contains(&running_app) {
        return;
    }
    for dest in candidates {
        let Some(parent) = dest.parent() else { continue };
        if fs::create_dir_all(parent).is_err() {
            continue;
        }
        let installed_bin = dest.join("Contents/MacOS/RustTD6");
        let need_copy = !dest.exists()
            || !is_executable(&installed_bin)
            || should_refresh_launcher_copy(target, &installed_bin, APP_VERSION);
        if !need_copy || copy_app_bundle(&running_app, &dest).is_ok() {
            break;
        }
    }
}

#[cfg(target_os = "macos")]
fn macos_game_binary(me: Option<&Path>) -> Option<PathBuf> {
    if let Some(bundle) = me.and_then(app_bundle_root) {
        let bin = bundle.join("Contents/MacOS/rrbtd6-game");
        if is_executable(&bin) {
            return Some(bin);
        }
    }
    macos_applications_dirs()
        .into_iter()
        .map(|b| b.join("Contents/MacOS/rrbtd6-game"))
        .find(|b| is_executable(b))
}

#[cfg(target_os = "macos")]
fn sync_bundle_binary(src: &Path, dst: &Path, force: bool) -> bool {
    if !src.is_file() {
        return false;
    }
    let same = !force
        && is_executable(dst)
        && fs::metadata(src).ok().map(|m| m.len()) == fs::metadata(dst).ok().map(|m| m.len());
    if same {
        return false;
    }
    let stage = dst.with_extension("new");
    if fs::copy(src, &stage).is_ok() {
        make_executable(&stage);
        if fs::rename(&stage, dst).is_ok() {
            return true;
        }
        let _ = fs::remove_file(&stage);
    }
    false
}

#[cfg(target_os = "macos")]
fn sync_macos_app_bundles(dir: &Path, force: bool) {
    let mut bundles = macos_applications_dirs();
    if let Some(running) = std::env::current_exe().ok().as_deref().and_then(app_bundle_root)
        && !bundles.contains(&running)
    {
        bundles.push(running);
    }
    let launcher_bin = dir.join(LAUNCHER);
    let game_bin = dir.join(GAME);
    for bundle in bundles {
        let macos = bundle.join("Contents/MacOS");
        if !macos.join("RustTD6").is_file() {
            continue;
        }
        let mut changed = sync_bundle_binary(&launcher_bin, &macos.join("RustTD6"), force);
        changed |= sync_bundle_binary(&game_bin, &macos.join("rrbtd6-game"), force);
        if changed {
            let _ = Command::new("codesign").args(["--force", "--deep", "-s", "-"]).arg(&bundle).output();
            register_macos_app(&bundle);
        }
    }
}

fn installed_launcher_is_newer(target: &Path, bundled_version: &str) -> bool {
    let installed = fs::read_to_string(target.join("version.json")).ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v["version"].as_str().map(str::to_string));
    match installed {
        Some(v) => match (v.trim().parse::<f64>(), bundled_version.trim().parse::<f64>()) {
            (Ok(iv), Ok(bv)) => iv > bv,
            _ => false,
        },
        None => false,
    }
}

fn should_refresh_launcher_copy(target: &Path, copy: &Path, bundled_version: &str) -> bool {
    if !copy.is_file() || !is_executable(copy) || !setup_complete(target) {
        return true;
    }
    let installed = fs::read_to_string(target.join("version.json")).ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v["version"].as_str().map(str::to_string));
    match installed {
        Some(v) if v.trim() == bundled_version.trim() => false,
        Some(v) => match (v.trim().parse::<f64>(), bundled_version.trim().parse::<f64>()) {
            (Ok(iv), Ok(bv)) => iv < bv,
            _ => true,
        },
        None => true,
    }
}

/// What `standalone_install` decided.
enum Install {
    /// This folder is the install (or the run was told to stay): carry on here.
    Here,
    /// The installed launcher was started and takes it from here: this run ends.
    HandedOver,
    /// Just installed into this folder: this run carries on there.
    CarryOnIn(PathBuf),
}

/// "RustTD6" shortcuts to the launcher on the desktop and in the Start menu (a convenience, so
/// failures are ignored).
#[cfg(not(windows))]
fn shortcuts(launcher: &Path, dir: &Path, desktop: bool, menu: bool) {
    // Linux: a .desktop entry in the app menu and/or on the desktop.
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return };
    // RustTD6's icon (renderer/assets/icon/icon.png, tools/assets/make_icon.py) beside the launcher.
    let icon = dir.join("rusttd6.png");
    let _ = fs::write(&icon, include_bytes!("../../renderer/assets/icon/icon.png"));
    let entry = format!("[Desktop Entry]
Type=Application
Name=RustTD6
Comment=Bloons TD 6, built to go further
Exec=\"{}\"
Path={}
Icon={}
Terminal=false
Categories=Game;
",
        launcher.display(), dir.display(), icon.display());
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
    let mut places = Vec::new();
    if menu {
        places.push(data.join("applications"));
    }
    if desktop {
        places.push(home.join("Desktop"));
    }
    for place in places {
        let file = place.join("rusttd6.desktop");
        if fs::create_dir_all(&place).and_then(|_| fs::write(&file, &entry)).is_ok() {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&file, fs::Permissions::from_mode(0o755));
        }
    }
}

#[cfg(windows)]
fn shortcuts(launcher: &Path, dir: &Path, desktop: bool, start_menu: bool) {
    let places: Vec<&str> = [("'Desktop'", desktop), ("'Programs'", start_menu)].iter().filter(|p| p.1).map(|p| p.0).collect();
    if places.is_empty() {
        return;
    }
    let q = |p: &Path| p.display().to_string().replace('\'', "''");
    let script = format!(
        "foreach($f in {}){{$d=[Environment]::GetFolderPath($f);if($d){{$s=(New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path $d 'RustTD6.lnk'));$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.IconLocation='{}';$s.Save()}}}}",
        places.join(","),
        q(launcher),
        q(dir),
        q(&dir.join(GAME))
    );
    let mut ps = Command::new("powershell.exe");
    ps.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    hide_console(&mut ps);
    let _ = ps.status();
}

fn agent() -> &'static ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT.get_or_init(|| {
        let mut b = ureq::AgentBuilder::new()
            .timeout_connect(std::time::Duration::from_secs(10))
            .timeout_read(std::time::Duration::from_secs(60))
            .timeout_write(std::time::Duration::from_secs(60));
        // School / office networks: HTTPS_PROXY, or the Windows proxy setting.
        if let Some(p) = system::proxy().and_then(|p| ureq::Proxy::new(&p).ok()) {
            b = b.proxy(p);
        }
        b.build()
    })
}

fn get(url: &str) -> Result<ureq::Response> {
    Ok(agent().get(url).set("User-Agent", USER_AGENT).call()?)
}

/// A downloaded release file against the SHA-256 the release lists (version.json "sha256"; older
/// releases list none).
fn verify(remote: &serde_json::Value, name: &str, path: &Path) -> Result<()> {
    let Some(want) = remote["sha256"][name].as_str() else { return Ok(()) };
    check_sha256(name, path, want)
}

/// A downloaded file against the SHA-256 it should have; a file that doesn't match is deleted.
fn check_sha256(name: &str, path: &Path, want: &str) -> Result<()> {
    let got = system::sha256_hex(&fs::read(path)?).ok_or("could not hash the download")?;
    if !got.eq_ignore_ascii_case(want) {
        let _ = fs::remove_file(path);
        return Err(format!("{name} was damaged while downloading (checksum mismatch); try again").into());
    }
    Ok(())
}

/// Downloads `url` to `to` with `get`, then checks it with `check` (the release's SHA-256, a zip that
/// reads to the end). A file that arrives but fails its check is downloaded once more before giving
/// up, since the damage almost always happened on the way. A failed download isn't repeated here:
/// `download` already retries those. Nothing that failed its check is left at `to`.
fn fetch_checked(url: &str, to: &Path, get: &impl Fn(&str, &Path) -> Result<()>, check: impl Fn(&Path) -> Result<()>) -> Result<()> {
    get(url, to)?;
    let Err(first) = check(to) else { return Ok(()) };
    say!("  {first}; downloading it again");
    let _ = fs::remove_file(to);
    get(url, to)?;
    check(to).inspect_err(|_| {
        let _ = fs::remove_file(to);
    })
}

/// Reads every file in the zip `path` to its end, so a cut, garbled or bit-flipped download (each
/// entry's CRC-32) is found before anything is unpacked from it. `name` is the release file's name.
fn check_archive(name: &str, path: &Path) -> Result<()> {
    let damaged = |e: &dyn std::fmt::Display| -> Box<dyn std::error::Error> { format!("{name} was damaged while downloading ({e})").into() };
    let mut archive = zip::ZipArchive::new(fs::File::open(path)?).map_err(|e| damaged(&e))?;
    if archive.is_empty() {
        return Err(damaged(&"it holds no files"));
    }
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|e| damaged(&e))?;
        io::copy(&mut entry, &mut io::sink()).map_err(|e| damaged(&e))?;
    }
    Ok(())
}

/// Downloads `url` to `to`, trying up to three times (flaky Wi-Fi, a GitHub hiccup). A retry
/// carries on from the bytes the try before it saved instead of starting the file again. A 404
/// isn't retried: the file isn't there.
/// Several files downloaded as one step (an update's game, tools and launcher): the bytes of the
/// files already finished and the bytes of all of them, so the bar runs once across the step
/// instead of once per file. None: each download fills the bar by itself.
static DOWNLOAD_GROUP: Mutex<Option<(u64, u64)>> = Mutex::new(None);

/// Ends the group when the step ends, however it ends.
struct DownloadGroup;
impl DownloadGroup {
    /// `sizes`: each file's size as the release lists it. An unknown size means no group.
    fn start(sizes: &[Option<u64>]) -> Self {
        *DOWNLOAD_GROUP.lock().unwrap() = group_total(sizes).map(|t| (0, t));
        DownloadGroup
    }
}
/// The bytes of all the files, when every size is known.
fn group_total(sizes: &[Option<u64>]) -> Option<u64> {
    sizes.iter().copied().sum::<Option<u64>>().filter(|t| *t > 0)
}
impl Drop for DownloadGroup {
    fn drop(&mut self) {
        *DOWNLOAD_GROUP.lock().unwrap() = None;
    }
}

/// What the bar shows while a file downloads, as (bytes done, bytes in all): across the group when
/// there is one, else across this file when the server said its size, else nothing (the bar then
/// keeps sweeping). `saved` is how much of this file is on disk.
fn download_progress(group: Option<(u64, u64)>, saved: u64, file_total: Option<u64>) -> Option<(u64, u64)> {
    match (group, file_total) {
        (Some((finished, total)), _) if total > 0 => Some(((finished + saved).min(total), total)),
        (_, Some(total)) if total > 0 => Some((saved.min(total), total)),
        _ => None,
    }
}

fn download(url: &str, to: &Path) -> Result<()> {
    download_with(agent(), url, to, Duration::from_secs(4))
}

fn download_with(agent: &ureq::Agent, url: &str, to: &Path, pause: Duration) -> Result<()> {
    say!("  downloading {}", url.rsplit('/').next().unwrap_or(url));
    let part = to.with_extension("part");
    // A leftover from an earlier run may be another release's file: only this call's tries resume.
    let _ = fs::remove_file(&part);
    let mut last = None;
    for attempt in 0..3u32 {
        if attempt > 0 {
            std::thread::sleep(pause * attempt);
            say!("  retrying the download");
        }
        match download_part(agent, url, &part).and_then(|()| Ok(fs::rename(&part, to)?)) {
            Ok(()) => {
                // This file's bytes are done: the next file of the group starts after them.
                if let Some((finished, total)) = DOWNLOAD_GROUP.lock().unwrap().as_mut() {
                    *finished = (*finished + fs::metadata(to).map(|m| m.len()).unwrap_or(0)).min(*total);
                }
                return Ok(());
            }
            // The server's own "not found", not "404" anywhere in the message (a port, a version).
            Err(e) if e.downcast_ref::<ureq::Error>().is_some_and(|e| matches!(e, ureq::Error::Status(404, _))) => {
                let _ = fs::remove_file(&part);
                return Err(e);
            }
            Err(e) => last = Some(e),
        }
    }
    let _ = fs::remove_file(&part);
    Err(last.unwrap_or_else(|| "download failed".into()))
}

/// One try: appends to `part` when it already holds the start of the file and the server agrees
/// to send the rest (206 with a Content-Range starting where `part` ends); otherwise the whole file.
fn download_part(agent: &ureq::Agent, url: &str, part: &Path) -> Result<()> {
    let have = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    let mut request = agent.get(url).set("User-Agent", USER_AGENT);
    if have > 0 {
        request = request.set("Range", &format!("bytes={have}-"));
    }
    let response = match request.call() {
        // "Range not satisfiable": what was saved isn't a start of this file. Begin again.
        Err(ureq::Error::Status(416, _)) => {
            let _ = fs::remove_file(part);
            return Err("the server refused to continue the download; starting it again".into());
        }
        other => other?,
    };
    let resumed = have > 0 && response.status() == 206 && content_range_start(response.header("Content-Range")) == Some(have);
    if response.status() == 206 && !resumed {
        // Part of the file, but not the part asked for: nothing of it can be kept.
        let _ = fs::remove_file(part);
        return Err("the server sent a different part of the download than asked for; network error, starting it again".into());
    }
    let expected: Option<u64> = response.header("Content-Length").and_then(|n| n.trim().parse().ok());
    let mut file = if resumed {
        say!("  continuing after {:.1} MB", have as f64 / 1_048_576.0);
        fs::OpenOptions::new().append(true).open(part)?
    } else {
        fs::File::create(part)?
    };
    // The whole file's size: what this answer carries plus what was already saved.
    let file_total = expected.map(|n| n + if resumed { have } else { 0 });
    let group = *DOWNLOAD_GROUP.lock().unwrap();
    let (mut reader, mut buffer, mut copied, mut shown) = (response.into_reader(), vec![0u8; 64 << 10], 0u64, Instant::now());
    let saved = if resumed { have } else { 0 };
    if let Some((done, total)) = download_progress(group, saved, file_total) {
        ui::download(done, total);
    }
    loop {
        let n = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        };
        file.write_all(&buffer[..n])?;
        copied += n as u64;
        // The bar follows the bytes saved, a few times a second.
        if shown.elapsed() >= Duration::from_millis(100) {
            shown = Instant::now();
            if let Some((done, total)) = download_progress(group, saved + copied, file_total) {
                ui::download(done, total);
            }
        }
    }
    file.flush()?;
    if let Some((done, total)) = download_progress(group, saved + copied, file_total) {
        ui::download(done, total);
    }
    if expected.is_some_and(|n| n != copied) {
        return Err(format!("the download stopped early ({copied} of {} bytes); network connection lost", expected.unwrap_or(0)).into());
    }
    Ok(())
}

/// Downloads the game program to `to` and checks it. `packed` is the release's zipped copy of it
/// (`rrbtd6.exe.zip`: the same file, a third of the size); releases before it have none. If that
/// copy can't be downloaded, opened or checked, the plain file is downloaded instead, so a bad zip
/// never stops an update. Either way the program is checked against the release's SHA-256.
fn fetch_game(remote: &serde_json::Value, packed: Option<&str>, plain: &str, zipped: &Path, to: &Path,
    get: impl Fn(&str, &Path) -> Result<()>) -> Result<()> {
    if let Some(url) = packed {
        let smaller = get(url, zipped).and_then(|()| unpack_game(zipped, to)).and_then(|()| verify(remote, ASSETS.0, to));
        let _ = fs::remove_file(zipped);
        match smaller {
            Ok(()) => return Ok(()),
            Err(e) => {
                say!("  the smaller download did not work ({e}); downloading the full file");
                let _ = fs::remove_file(to);
            }
        }
    }
    fetch_checked(plain, to, &get, |path| verify(remote, ASSETS.0, path))
}

/// Writes the one file inside the release's zipped game to `to`. Its name inside the zip is not
/// used as a path.
fn unpack_game(zipped: &Path, to: &Path) -> Result<()> {
    let mut archive = zip::ZipArchive::new(fs::File::open(zipped)?)?;
    if archive.len() != 1 {
        return Err(format!("the zipped game holds {} files, not one", archive.len()).into());
    }
    let mut entry = archive.by_index(0)?;
    if !entry.is_file() {
        return Err("the zipped game holds a folder, not a file".into());
    }
    let mut file = fs::File::create(to)?;
    io::copy(&mut entry, &mut file)?;
    file.flush()?;
    Ok(())
}

/// The first byte a `Content-Range: bytes 100-999/1000` answer starts at.
fn content_range_start(header: Option<&str>) -> Option<u64> {
    header?.trim().strip_prefix("bytes")?.trim_start().split('-').next()?.trim().parse().ok()
}

/// Installs the latest release when it is newer than version.json. Returns whether it changed.
fn update(dir: &Path,refresh_assets:bool) -> Result<Update> {
    let latest: serde_json::Value = get(&format!("https://api.github.com/repos/{REPO}/releases/latest"))?.into_json()?;
    let assets = latest["assets"].as_array().ok_or("release has no assets")?;
    let asset = |name: &str| assets.iter().find(|a| a["name"] == name).and_then(|a| a["browser_download_url"].as_str());
    let size = |name: &str| assets.iter().find(|a| a["name"] == name).and_then(|a| a["size"].as_u64());
    let remote: serde_json::Value = get(asset("version.json").ok_or("release has no version.json")?)?.into_json()?;
    let build = remote["build"].as_u64().ok_or("release version has no valid build number")?;
    let local: serde_json::Value = fs::read_to_string(dir.join("version.json")).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    if local["build"].as_u64().is_some_and(|installed|installed>=build) && dir.join(GAME).is_file()
        && dir.join("tools/extract_all.py").is_file() && dir.join("tools/requirements.txt").is_file() {
        for bin in [dir.join(GAME), dir.join(LAUNCHER)] {
            if bin.is_file() && !is_executable(&bin) {
                make_executable(&bin);
            }
        }
        return Ok(Update::Current);
    }
    let assets:serde_json::Value=fs::read(dir.join("local_extracted/assets_version.json")).ok()
        .and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_default();
    let needs_assets=compatibility::needs_assets(&remote,&assets);
    if needs_assets && dir.join(GAME).is_file() && !refresh_assets && !compatibility::update_now(build) {
        say!("Keeping installed build until its replacement assets have been extracted.");
        return Ok(Update::KeepInstalled);
    }
    ui::open();
    ui::stage(if dir.join(GAME).is_file() { "Downloading the RustTD6 update" } else { "Downloading RustTD6" });
    say!("Installing build {}...", remote["build"]);
    let payload = transaction::prepare(dir)?;
    let staging = transaction::staging(dir);
    // One bar across the update's files, from the sizes the release lists.
    // The game comes zipped when the release has it that way: about a third of the download.
    let packed = format!("{}.zip", ASSETS.0);
    let mut sizes = vec![size(&packed).or(size(ASSETS.0)), size("rrbtd6-tools.zip")];
    if asset(ASSETS.1).is_some() {
        sizes.push(size(ASSETS.1));
    }
    let group = DownloadGroup::start(&sizes);
    fetch_game(&remote, asset(&packed), asset(ASSETS.0).ok_or("this release has no game for this system")?,
        &staging.join("game.zip"), &payload.join(GAME), download)?;
    make_executable(&payload.join(GAME));
    fetch_checked(asset("rrbtd6-tools.zip").ok_or("release has no rrbtd6-tools.zip")?, &staging.join("tools.zip"), &download,
        |path| verify(&remote, "rrbtd6-tools.zip", path).and_then(|()| check_archive("rrbtd6-tools.zip", path)))?;
    if let Some(url) = asset(ASSETS.1) {
        fetch_checked(url, &payload.join(LAUNCHER), &download, |path| verify(&remote, ASSETS.1, path))?;
        make_executable(&payload.join(LAUNCHER));
    }
    drop(group);
    // Tools: replace the folder wholesale so removed scripts disappear too.
    let tools_new = staging.join("tools_new");
    zip::ZipArchive::new(fs::File::open(staging.join("tools.zip"))?)?.extract(&tools_new)?;
    let extracted_tools = if tools_new.join("tools").exists() { tools_new.join("tools") } else { tools_new.clone() };
    fs::rename(extracted_tools, payload.join("tools"))?;
    fs::write(payload.join("version.json"), serde_json::to_string(&remote)?)?;
    let mut extracted_game = None;
    if needs_assets {
        let game = resolve_btd6(dir)?;
        ui::stage("Updating game data");
        // Extract beside the staged release: never mutate the playable asset tree on failure.
        seed_assets(dir,&payload)?;
        let python=ensure_python_from(dir,&payload.join("tools"))?;
        // The release being installed says which BTD6 it plays as (older ones don't: then ours).
        let supported=remote["btd6"].as_str().unwrap_or(compatibility::SUPPORTED_BTD6).trim().to_owned();
        extract(&payload,&python,&game,&supported)?;
        let staged:serde_json::Value=serde_json::from_slice(&fs::read(payload.join("local_extracted/assets_version.json"))?)?;
        if compatibility::needs_assets(&remote,&staged){return Err("New extraction did not satisfy this build's asset requirements".into());}
        // Preserve only user-owned state, never copy stale generated assets into the new tree.
        for name in ["settings.json","local-profile.json","local-profile.backup.json","player-name.json"] {
            let old=dir.join("local_extracted").join(name);
            if old.is_file(){fs::copy(old,payload.join("local_extracted").join(name))?;}
        }
        preserve_user_tree(&dir.join("local_extracted").join("online"),&payload.join("local_extracted").join("online"))?;
        extracted_game = Some(game);
    }
    transaction::install(dir)?;
    if let Some(g) = extracted_game {
        drop_depot_download(&g);
    }
    #[cfg(target_os = "macos")]
    sync_macos_app_bundles(dir, true);
    Ok(Update::Installed)
}

/// Copy the generated tree/checkpoints so unchanged exporter steps can be skipped.
/// Copies, not hardlinks: exporters may overwrite files in place while the old build runs.
fn seed_assets(installed:&Path,payload:&Path)->Result<()>{
    let old=installed.join("local_extracted");if !old.is_dir(){return Ok(());}
    let new=payload.join("local_extracted");fs::create_dir_all(&new)?;
    for name in ["audio","bloon_displays","data","decoded","display_plans","effects","engine_data","fonts","game","game_model","maps","models","shaders","sprites","text","ui"]{
        preserve_user_tree(&old.join(name),&new.join(name))?;
    }
    // (The catalogs too: game_data reads them whenever its step version rises; without them it wrote null
    // effect names and the game crashed on start, 0.742.)
    for name in ["all_container_paths.json","cab_index.json","asset_references_paths.json","game_version.json",".extract_state.json",
                 "catalog_guids.json","catalog_audio.json","catalog_prefabs.json","catalog_sprites.json","catalog_sprite_paths.json"]{
        if old.join(name).is_file(){fs::copy(old.join(name),new.join(name))?;}
    }
    preserve_user_tree(&installed.join("research/dumps"),&payload.join("research/dumps"))?;
    let checkpoint=new.join(".extract_state.json");
    if let Ok(bytes)=fs::read(&checkpoint)&&let Ok(mut value)=serde_json::from_slice::<serde_json::Value>(&bytes){
        // Ordinary copies lose within-tree deduplication; always compact the staged tree again.
        if let Some(done)=value["done"].as_object_mut(){done.remove("dedupe");}
        fs::write(checkpoint,serde_json::to_vec(&value)?)?;
    }
    Ok(())
}

fn preserve_user_tree(source:&Path,destination:&Path)->Result<()>{
    if !source.try_exists()?{return Ok(());}
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)?{
        let entry=entry?;let kind=entry.file_type()?;
        if kind.is_symlink(){return Err("User data contains a symbolic link; update left installed files intact".into());}
        let to=destination.join(entry.file_name());
        if kind.is_dir(){preserve_user_tree(&entry.path(),&to)?;}else if kind.is_file(){fs::copy(entry.path(),to)?;}
    }
    Ok(())
}

/// A private embeddable Python with the extraction packages (tools/requirements.txt).
fn ensure_python(dir:&Path)->Result<PathBuf>{ensure_python_from(dir,&dir.join("tools"))}
fn ensure_python_from(dir: &Path,tools:&Path) -> Result<PathBuf> {
    let root = dir.join("python");
    let python = python_bin(&root);
    let requirements = fs::read_to_string(tools.join("requirements.txt"))?;
    let stamp = root.join("requirements.installed");
    if python.exists() && fs::read_to_string(&stamp).ok().as_deref() == Some(requirements.as_str()) {
        return Ok(python);
    }
    // The release's prepared runtime first (one GitHub download, no python.org / PyPI, nothing
    // built); without it, set one up from python.org and PyPI as before.
    #[cfg(windows)]
    match bundled_python(&root, &requirements) {
        Ok(true) => return Ok(python),
        Ok(false) => {}
        Err(e) => say!("Prepared Python runtime unavailable ({e}); setting one up instead."),
    }
    // A cancelled ZIP extraction can leave python.exe present without its DLLs
    // or standard library. Probe it before treating the runtime as installed.
    let runtime_ready = python.exists() && {
        let mut probe = Command::new(&python);
        probe.args(["-X", "utf8", "-I", "-c", "import ssl, zipfile, sysconfig"]);
        hide_console(&mut probe);
        probe.output().is_ok_and(|out| out.status.success())
    };
    if !runtime_ready {
        ui::stage("Setting up Python (first time only)");
        fs::create_dir_all(&root)?;
        #[cfg(not(windows))]
        {
            // A standalone build (python-build-standalone): unpacks to python/ beside the launcher.
            let archive = dir.join("python.tgz");
            let (url, sha256) = unix_python();
            fetch_checked(&url, &archive, &download, |path| check_sha256("Python", path, sha256))?;
            check(Command::new("tar").arg("-xzf").arg(&archive).arg("-C").arg(dir))?;
            fs::remove_file(&archive)?;
        }
        #[cfg(windows)]
        {
            let archive = root.join("python.zip");
            download(&format!("https://www.python.org/ftp/python/{PYTHON_VERSION}/python-{PYTHON_VERSION}-embed-amd64.zip"), &archive)?;
            zip::ZipArchive::new(fs::File::open(&archive)?)?.extract(&root)?;
            fs::remove_file(&archive)?;
        }
        // The embeddable build ignores site-packages until `import site` is enabled in its ._pth.
        for entry in fs::read_dir(&root)? {
            let path = entry?.path();
            if path.extension().is_some_and(|e| e == "_pth") {
                let text = fs::read_to_string(&path)?.replace("#import site", "import site");
                fs::write(&path, text)?;
            }
        }
    }
    // get-pip may have been interrupted after the runtime was unpacked. Retry
    // bootstrap independently instead of getting stuck on 'No module named pip'.
    let pip_ready = {
        let mut probe = Command::new(&python);
        probe.args(["-X", "utf8", "-I", "-m", "pip", "--version"]);
        hide_console(&mut probe);
        probe.output().is_ok_and(|out| out.status.success())
    };
    if !pip_ready {
        let get_pip = root.join("get-pip.py");
        download("https://bootstrap.pypa.io/get-pip.py", &get_pip)?;
        let mut pip = Command::new(&python);
        pip.current_dir(&root).arg(&get_pip).arg("--no-warn-script-location");
        hide_console(&mut pip);
        check(&mut pip)?;
    }
    ui::stage("Installing setup packages (first time only)");
    // Embeddable Python's ._pth intentionally ignores PYTHONPATH, including
    // pip's temporary build environment. tpk_ar ships as a source distribution:
    // give its backend an explicit home instead of relying on build isolation.
    check(Command::new(&python).current_dir(&root).args(["-m", "pip", "install", "--no-warn-script-location",
        "setuptools==80.9.0", "wheel==0.45.1"]))?;
    check(Command::new(&python).current_dir(&root).args(["-m", "pip", "install", "--no-warn-script-location", "--no-build-isolation", "-r"])
        .arg(tools.join("requirements.txt")))?;
    fs::write(&stamp, requirements)?;
    Ok(python)
}

/// The Python executable inside a runtime folder.
fn python_bin(root: &Path) -> PathBuf {
    if cfg!(windows) { root.join("python.exe") } else { root.join("bin").join("python3") }
}

/// Python for macOS and Linux: python-build-standalone's install-only build of PYTHON_VERSION
/// (the same release on every system, so extraction runs the same Python everywhere), and the
/// SHA-256 its release lists for that file (its SHA256SUMS), which the download must match.
/// Changing TAG or PYTHON_VERSION means taking the four new sums from that release's SHA256SUMS.
#[cfg(not(windows))]
fn unix_python() -> (String, &'static str) {
    const TAG: &str = "20241219";
    let (triple, sha256) = if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") {
            ("aarch64-apple-darwin", "a67dd58f6290f7b932620b955145f39eaad0d240328164233a63583edccb78cb")
        } else {
            ("x86_64-apple-darwin", "ca0a5df026b84cb93a57bad021ff0fdc7c877cc0ce7e47b49a718689148a6067")
        }
    } else if cfg!(target_arch = "aarch64") {
        ("aarch64-unknown-linux-gnu", "c991fe7da0fdcdc35738169c02b966d23e69dbf3e33a6dd73d157fc9d14325ad")
    } else {
        ("x86_64-unknown-linux-gnu", "a5b258f032085bd4bd5c7c5265b52144991051ef77048a0405de80e2608ec2ec")
    };
    (format!("https://github.com/astral-sh/python-build-standalone/releases/download/{TAG}/cpython-{PYTHON_VERSION}+{TAG}-{triple}-install_only.tar.gz"), sha256)
}

/// The release tag of the prepared runtime for these requirements (release.yml makes it when
/// the requirements or the Python version change): `python-runtime-` + the first 16 hex digits
/// of SHA-256(requirements.txt + PYTHON_VERSION).
#[cfg(windows)]
fn runtime_tag(requirements: &str) -> Option<String> {
    let hex = system::sha256_hex(format!("{requirements}{PYTHON_VERSION}").as_bytes())?;
    Some(format!("python-runtime-{}", &hex[..16]))
}

/// Unpacks the prepared runtime (embeddable Python with tools/requirements.txt installed, its
/// stamp included) into `root`. Ok(false): this build has none published.
#[cfg(windows)]
fn bundled_python(root: &Path, requirements: &str) -> Result<bool> {
    let Some(tag) = runtime_tag(requirements) else { return Ok(false) };
    let url = format!("https://github.com/{REPO}/releases/download/{tag}/rrbtd6-python.zip");
    let parent = root.parent().ok_or("no install folder")?;
    let archive = parent.join("python-runtime.zip");
    ui::stage("Setting up Python (first time only)");
    if let Err(e) = download(&url, &archive) {
        let _ = fs::remove_file(&archive);
        // 404: not published for these requirements.
        return if e.to_string().contains("404") { Ok(false) } else { Err(e) };
    }
    let unpack = parent.join("python.new");
    let _ = fs::remove_dir_all(&unpack);
    let result = (|| -> Result<()> {
        zip::ZipArchive::new(fs::File::open(&archive)?)?.extract(&unpack)?;
        let mut probe = Command::new(unpack.join("python.exe"));
        probe.args(["-X", "utf8", "-I", "-c", "import ssl, zipfile, UnityPy, numpy, PIL"]);
        hide_console(&mut probe);
        let ok = probe.output().is_ok_and(|out| out.status.success());
        if !ok || fs::read_to_string(unpack.join("requirements.installed")).ok().as_deref() != Some(requirements) {
            return Err("the prepared runtime doesn't start or doesn't match these requirements".into());
        }
        if root.exists() {
            fs::remove_dir_all(root)?;
        }
        fs::rename(&unpack, root)?;
        Ok(())
    })();
    let _ = fs::remove_file(&archive);
    if result.is_err() {
        let _ = fs::remove_dir_all(&unpack);
    }
    result.map(|_| true)
}

/// Space the extraction needs on the install drive: the data (~7 GB) and, the first time, its
/// working copy of the game's bundles (~5 GB) and Python.
fn check_space(dir: &Path) -> Result<()> {
    let first = !dir.join("local_extracted/game/game.json").is_file();
    let need: u64 = if first { 15 } else { 7 } << 30;
    if let Some(free) = system::free_bytes(dir)
        && free < need
    {
        return Err(format!(
            "Not enough free disk space: setup needs about {} GB free on the drive with {} and {:.1} GB are free. Free up some space and start RustTD6 again.",
            need >> 30,
            dir.display(),
            free as f64 / (1u64 << 30) as f64
        )
        .into());
    }
    Ok(())
}

/// tools/extract_all.py skips finished steps and invalidates them by game fingerprint/output version.
fn extract(dir: &Path, python: &Path, game: &Path, supported: &str) -> Result<()> {
    btd6_version_gate(game, supported)?;
    check_space(dir)?;
    ui::stage("Reading your BTD6 files");
    say!("Checking game data (the first run extracts it from your BTD6 install; this takes a while)...");
    // -X utf8: text as UTF-8 whatever the Windows code page (-I ignores PYTHONUTF8).
    check(Command::new(python).args(["-X", "utf8", "-I"]).arg(dir.join("tools/extract_all.py"))
        .arg("--game").arg(game).arg("--root").arg(dir).current_dir(dir))
}

/// Setup reads the art from the player's own BTD6 and lays RustTD6's hosted game data over it (the
/// rules of the version it was matched against: tools/data_pack.py). An older BTD6 lacks art that
/// version added: update it first. A newer one plays exactly as the supported version (its renamed or
/// moved art is relinked), only what its update added isn't in RustTD6 yet: a note, then on. An
/// unreadable version doesn't stop setup.
fn btd6_version_gate(game: &Path, supported: &str) -> Result<()> {
    let Some(installed) = compatibility::installed_btd6(game) else {
        say!("BTD6 version: couldn't read it; continuing (RustTD6 matches {supported})");
        return Ok(());
    };
    say!("BTD6 version {installed}; RustTD6 matches {supported}");
    match compatibility::compare_btd6(&installed, supported) {
        std::cmp::Ordering::Less => Err(format!("BTD6 is out of date: this PC has version {installed}, RustTD6 needs {supported} or newer. Update BTD6 (in Steam, or the store you got it from), then run RustTD6 setup again.").into()),
        std::cmp::Ordering::Greater if !unattended() => {
            ui::ask("Your BTD6 is newer than RustTD6",
                &format!("You have BTD6 {installed}; RustTD6 is currently built for BTD6 {supported}. Everything works as it does in BTD6 {supported}: the towers, rounds and rules are RustTD6's own copy of {supported}, with the art from your game.\n\nWhat BTD6 {installed} added or changed (new towers, balance changes) won't be in RustTD6 until a RustTD6 update adds it. RustTD6 updates itself when that's released."),
                &["Continue"]);
            Ok(())
        }
        _ => Ok(()),
    }
}

/// How long setup may go without any output, or without its progress line changing, before it
/// counts as stuck. The progress line repeats every 5 s while a stage works, so silence means the
/// process itself hung; an unchanged percentage means a stage stopped moving.
const SILENT: Duration = Duration::from_secs(3 * 60);
const UNCHANGED: Duration = Duration::from_secs(30 * 60);

/// Runs a setup program with no console window: its output goes to setup.log and moves the setup
/// window's bar. Fails if it fails, or if it gets stuck (then it's stopped).
fn check(cmd: &mut Command) -> Result<()> {
    hide_console(cmd);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("Couldn't start {:?} ({e})", cmd.get_program()))?;
    CHILDREN.lock().unwrap().push(child.id());
    let (send, lines) = std::sync::mpsc::channel::<String>();
    for pipe in [child.stdout.take().map(|p| Box::new(p) as Box<dyn io::Read + Send>), child.stderr.take().map(|p| Box::new(p) as Box<dyn io::Read + Send>)].into_iter().flatten() {
        let send = send.clone();
        std::thread::spawn(move || {
            for line in io::BufReader::new(pipe).lines().map_while(std::result::Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
    }
    drop(send);
    let mut tail: Vec<String> = Vec::new();
    let (mut heard, mut moved, mut last_progress) = (Instant::now(), Instant::now(), String::new());
    loop {
        match lines.recv_timeout(Duration::from_secs(1)) {
            Ok(line) => {
                heard = Instant::now();
                log(&line);
                ui::line(&line);
                // "[###---]  12.3% | Preparing maps | ETA..." : the part that changes when work moves.
                if line.starts_with('[') {
                    let key: String = line.split('|').take(2).collect();
                    if key != last_progress {
                        last_progress = key;
                        moved = Instant::now();
                    }
                } else {
                    moved = Instant::now();
                }
                if !line.trim().is_empty() {
                    tail.push(line);
                    if tail.len() > 12 {
                        tail.remove(0);
                    }
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if heard.elapsed() > SILENT || moved.elapsed() > UNCHANGED {
            say!("No progress for a long time: stopping it.");
            let _ = child.kill();
            stop_children();
            let _ = child.wait();
            return Err("Setup got stuck".into());
        }
    }
    let status = child.wait()?;
    CHILDREN.lock().unwrap().retain(|&p| p != child.id());
    if !status.success() {
        // The last error lines say what went wrong (a Python traceback ends with it).
        let reason = tail.iter().rev().find(|l| l.contains("Error") || l.contains("error") || l.contains("Exception"))
            .cloned().unwrap_or_else(|| tail.last().cloned().unwrap_or_default());
        return Err(format!("{:?} stopped ({status}): {reason}", cmd.get_program().to_string_lossy().rsplit(['\\', '/']).next().unwrap_or("")).into());
    }
    Ok(())
}

#[cfg(test)]
mod update_tests{
    use super::*;
    #[test]
    fn staged_incremental_assets_do_not_link_to_or_modify_the_playable_install(){
        let dir=std::env::temp_dir().join(format!("rrbtd6-seed-{}",std::process::id()));
        let old=dir.join("installed");let stage=dir.join("staged");
        fs::create_dir_all(old.join("local_extracted/game")).unwrap();
        fs::write(old.join("local_extracted/game/game.json"),"original").unwrap();
        fs::write(old.join("local_extracted/.extract_state.json"),r#"{"fingerprint":"source","done":{"game_data":1,"dedupe":1}}"#).unwrap();
        seed_assets(&old,&stage).unwrap();
        fs::write(stage.join("local_extracted/game/game.json"),"updated").unwrap();
        assert_eq!(fs::read_to_string(old.join("local_extracted/game/game.json")).unwrap(),"original");
        let state:serde_json::Value=serde_json::from_slice(&fs::read(stage.join("local_extracted/.extract_state.json")).unwrap()).unwrap();
        assert_eq!(state["done"]["game_data"],1);assert!(state["done"]["dedupe"].is_null());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn problem_permission_wording_matches_platform(){
        let p=Problem::of("Permission denied (os error 13)");
        if cfg!(windows){
            assert_eq!(p.heading,"Windows blocked a file");
        }else{
            assert_eq!(p.heading,"Couldn't access a file");
        }
    }

    #[test]
    fn a_full_disk_is_reported_as_disk_space_not_as_a_download_or_generic_failure(){
        let own=Problem::of("Not enough free disk space: setup needs about 15 GB free on the drive with /x and 1.0 GB are free.");
        assert_eq!(own.heading,"Not enough disk space");
        assert!(!own.retry);
        // Python's extraction, and a download (its URL names GitHub) that ran out of room.
        for error in [
            "\"python\" stopped (exit status: 1): OSError: [Errno 28] No space left on device",
            "\"python.exe\" stopped (exit code: 1): OSError: [WinError 112] There is not enough space on the disk",
            "https://github.com/blinkywink/rrbtd6/releases/download/v1/rrbtd6-tools.zip: No space left on device",
            "Disk quota exceeded",
        ]{
            let p=Problem::of(error);
            assert_eq!(p.heading,"Not enough disk space","{error}");
            assert!(!p.retry,"{error}");
        }
        let code=if cfg!(windows){"Der Speicherplatz reicht nicht aus. (os error 112)"}else{"write failed (os error 28)"};
        assert_eq!(Problem::of(code).heading,"Not enough disk space");
        // Other failures keep their own wording.
        assert_eq!(Problem::of("connection timed out").heading,"Couldn't download RustTD6");
        assert_eq!(Problem::of("Setup got stuck").heading,"Setup got stuck");
    }

    #[test]
    fn make_executable_preserves_existing_file(){
        let dir=std::env::temp_dir().join(format!("rrbtd6-exec-{}",std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let f=dir.join("bin");
        fs::write(&f,b"test").unwrap();
        make_executable(&f);
        assert!(f.is_file());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode=fs::metadata(&f).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode & 0o111, 0o111);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn launcher_copy_refreshes_when_incomplete_or_older(){
        let dir=std::env::temp_dir().join(format!("rrbtd6-refresh-{}",std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("local_extracted/game")).unwrap();
        let copy=dir.join(LAUNCHER);
        fs::write(&copy,b"bin").unwrap();
        make_executable(&copy);
        // Setup incomplete -> always refresh even when version matches.
        fs::write(dir.join("version.json"),r#"{"version":"0.847"}"#).unwrap();
        assert!(should_refresh_launcher_copy(&dir,&copy,"0.847"));
        // Complete setup with older version -> refresh; same or newer -> keep.
        fs::write(dir.join("local_extracted/game/game.json"),"{}").unwrap();
        fs::write(dir.join("local_extracted/assets_version.json"),"{}").unwrap();
        fs::write(dir.join("version.json"),r#"{"version":"0.846"}"#).unwrap();
        assert!(should_refresh_launcher_copy(&dir,&copy,"0.847"));
        fs::write(dir.join("version.json"),r#"{"version":"0.847"}"#).unwrap();
        assert!(!should_refresh_launcher_copy(&dir,&copy,"0.847"));
        fs::write(dir.join("version.json"),r#"{"version":"0.848"}"#).unwrap();
        assert!(!should_refresh_launcher_copy(&dir,&copy,"0.847"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn shader_rebuild_detector_finds_legacy_float_temps(){
        let dir=std::env::temp_dir().join(format!("rrbtd6-shader-chk-{}",std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("local_extracted/shaders")).unwrap();
        fs::create_dir_all(dir.join("tools/assets")).unwrap();
        fs::write(dir.join("tools/assets/rebuild_shader_glsl.py"),"#").unwrap();
        let p=dir.join("local_extracted/shaders/Shader_Graphs_WaterPanning.json");
        fs::write(&p,r#"{"fs":"vec4 bmask(bvec4 b) { return uintBitsToFloat(uvec4(b) * 0xFFFFFFFFu); }"}"#).unwrap();
        assert!(shaders_need_rebuild(&dir));
        fs::write(&p,r#"{"fs":"uvec4 bmask(bvec4 b) { return uvec4(b) * 0xFFFFFFFFu; }"}"#).unwrap();
        assert!(!shaders_need_rebuild(&dir));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn app_bundle_root_recognizes_macos_bundle_paths(){
        assert_eq!(
            app_bundle_root(Path::new("/Applications/RustTD6.app/Contents/MacOS/RustTD6")).as_deref(),
            Some(Path::new("/Applications/RustTD6.app"))
        );
        assert_eq!(app_bundle_root(Path::new("/Users/x/Library/Application Support/RustTD6/rrbtd6-launcher")), None);
    }

    /// A one-thread HTTP server on this machine: answers each connection with the next entry of
    /// `answers` (the raw bytes to send before closing) and returns the requests it got.
    fn serve(answers:Vec<Vec<u8>>)->(String,std::thread::JoinHandle<Vec<String>>){
        use std::io::Read;
        let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url=format!("http://{}/file.zip",listener.local_addr().unwrap());
        let handle=std::thread::spawn(move||{
            let mut requests=Vec::new();
            for answer in answers{
                // Give up (instead of hanging the test run) when the launcher makes fewer requests.
                listener.set_nonblocking(true).unwrap();
                let started=Instant::now();
                let mut stream=loop{
                    match listener.accept(){
                        Ok((stream,_))=>break stream,
                        Err(_) if started.elapsed()<Duration::from_secs(10)=>std::thread::sleep(Duration::from_millis(5)),
                        Err(_)=>return requests,
                    }
                };
                stream.set_nonblocking(false).unwrap();
                stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
                let mut request=Vec::new();
                let mut byte=[0u8;1];
                while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0)==1{
                    request.push(byte[0]);
                }
                requests.push(String::from_utf8_lossy(&request).to_ascii_lowercase());
                let _=stream.write_all(&answer);
            }
            requests
        });
        (url,handle)
    }

    fn download_dir(name:&str)->PathBuf{
        // A folder name with a space and non-ASCII letters, as a Windows user folder can have.
        let dir=std::env::temp_dir().join(format!("rrbtd6 t\u{e9}l\u{e9}chargement {name} {}",std::process::id()));
        let _=fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A zip holding `files`, written to `path`.
    fn write_zip(path:&Path,files:&[(&str,&[u8])]){
        let mut z=zip::ZipWriter::new(fs::File::create(path).unwrap());
        for (name,bytes) in files{
            z.start_file(*name,zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(bytes).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn the_game_comes_from_the_zipped_copy_and_falls_back_to_the_plain_file(){
        let dir=download_dir("packed");
        let game:Vec<u8>=(0..200_000u32).map(|i|(i%7) as u8).collect();
        let remote=serde_json::json!({"sha256":{ASSETS.0:system::sha256_hex(&game).unwrap()}});
        fs::write(dir.join("plain"),&game).unwrap();
        write_zip(&dir.join("good.zip"),&[("../../elsewhere.exe",&game)]);
        write_zip(&dir.join("other.zip"),&[(ASSETS.0,b"another build")]);
        write_zip(&dir.join("two.zip"),&[(ASSETS.0,&game),("extra",b"x")]);
        fs::write(dir.join("cut.zip"),&fs::read(dir.join("good.zip")).unwrap()[..100]).unwrap();
        assert!(fs::metadata(dir.join("good.zip")).unwrap().len()<game.len() as u64/10,"the zip is deflated");
        let asked=std::cell::RefCell::new(Vec::new());
        // "Downloads" by copying the file named by the url; a missing one fails like a lost network.
        let get=|url:&str,to:&Path|->Result<()>{
            asked.borrow_mut().push(url.to_owned());
            fs::copy(dir.join(url),to)?;
            Ok(())
        };
        let (zipped,to)=(dir.join("game.zip"),dir.join("rrbtd6 game"));
        let run=|packed:Option<&str>|{
            asked.borrow_mut().clear();
            let _=fs::remove_file(&to);
            let result=fetch_game(&remote,packed,"plain",&zipped,&to,get);
            assert!(!zipped.exists(),"the zip is not left behind");
            (result.map_err(|e|e.to_string()),asked.borrow().clone())
        };
        // The zipped copy alone is enough, and its inner name is never used as a path.
        assert_eq!(run(Some("good.zip")),(Ok(()),vec!["good.zip".to_owned()]));
        assert_eq!(fs::read(&to).unwrap(),game);
        assert!(!dir.parent().unwrap().join("elsewhere.exe").exists());
        // A release without one, and every way the zipped copy can be bad, ends with the plain file.
        assert_eq!(run(None),(Ok(()),vec!["plain".to_owned()]));
        for bad in ["missing.zip","cut.zip","other.zip","two.zip"]{
            assert_eq!(run(Some(bad)),(Ok(()),vec![bad.to_owned(),"plain".to_owned()]),"{bad}");
            assert_eq!(fs::read(&to).unwrap(),game,"{bad}");
        }
        // A plain file that is damaged too is still an error, as before.
        fs::write(dir.join("plain"),b"damaged").unwrap();
        assert!(run(Some("cut.zip")).0.unwrap_err().contains("checksum"));
        assert!(!to.exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_download_cut_off_midway_continues_from_the_saved_bytes(){
        let dir=download_dir("resume");
        let to=dir.join("tools.zip");
        let (url,server)=serve(vec![
            b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\n0123".to_vec(),
            b"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 4-9/10\r\nContent-Length: 6\r\nConnection: close\r\n\r\n456789".to_vec(),
        ]);
        download_with(&ureq::agent(),&url,&to,Duration::from_millis(1)).unwrap();
        let requests=server.join().unwrap();
        assert!(!requests[0].contains("range:"));
        assert!(requests[1].contains("range: bytes=4-"),"{}",requests[1]);
        assert_eq!(fs::read(&to).unwrap(),b"0123456789");
        assert!(!dir.join("tools.part").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_server_that_sends_the_whole_file_again_replaces_the_saved_bytes(){
        let dir=download_dir("restart");
        let to=dir.join("tools.zip");
        // A stale file from an earlier run must not be continued either.
        fs::write(dir.join("tools.part"),b"old release").unwrap();
        let (url,server)=serve(vec![
            b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\n0123".to_vec(),
            // Wrong start: not what was asked for, so nothing may be appended.
            b"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-3/10\r\nContent-Length: 4\r\nConnection: close\r\n\r\n0123".to_vec(),
            b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\n0123456789".to_vec(),
        ]);
        download_with(&ureq::agent(),&url,&to,Duration::from_millis(1)).unwrap();
        let requests=server.join().unwrap();
        assert!(!requests[0].contains("range:"),"a leftover .part was continued: {}",requests[0]);
        assert_eq!(fs::read(&to).unwrap(),b"0123456789");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_file_is_not_retried_and_three_failures_leave_nothing_behind(){
        let dir=download_dir("fail");
        let to=dir.join("tools.zip");
        let (url,server)=serve(vec![b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()]);
        let error=download_with(&ureq::agent(),&url,&to,Duration::from_millis(1)).unwrap_err().to_string();
        assert!(error.contains("404"),"{error}");
        assert_eq!(server.join().unwrap().len(),1);
        // Any other failure is retried, even when "404" is in the address (a port, a version).
        let error_500=b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec();
        let (url,server)=serve(vec![error_500.clone(),error_500.clone(),error_500]);
        download_with(&ureq::agent(),&format!("{url}?v=0.404"),&to,Duration::from_millis(1)).unwrap_err();
        assert_eq!(server.join().unwrap().len(),3);
        let cut=b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\n".to_vec();
        let (url,server)=serve(vec![cut.clone(),cut.clone(),cut]);
        let error=download_with(&ureq::agent(),&url,&to,Duration::from_millis(1)).unwrap_err().to_string();
        assert_eq!(server.join().unwrap().len(),3);
        // Worded so the setup window shows the "check your connection" screen.
        assert_eq!(Problem::of(&error).heading,"Couldn't download RustTD6","{error}");
        assert!(!to.exists() && !dir.join("tools.part").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn server_errors_and_garbled_answers_show_the_connection_screen(){
        let dir=download_dir("server-errors");
        let to=dir.join("tools.zip");
        for answer in [
            &b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"[..],
            b"HTTP/1.1 504 Gateway Timeout\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            // Cut inside a chunked answer, and an answer that isn't HTTP.
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n4\r\nabcd\r\n",
            b"hello\r\n\r\n",
        ]{
            let (url,server)=serve(vec![answer.to_vec();3]);
            let error=download_with(&ureq::agent(),&url,&to,Duration::from_millis(1)).unwrap_err().to_string();
            assert_eq!(server.join().unwrap().len(),3,"retried: {error}");
            assert_eq!(Problem::of(&error).heading,"Couldn't download RustTD6","{error}");
            assert!(!to.exists() && !dir.join("tools.part").exists());
        }
        // A server error that clears up on the next try is just a slower download.
        let (url,server)=serve(vec![
            b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
            b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nabcd".to_vec(),
        ]);
        download_with(&ureq::agent(),&url,&to,Duration::from_millis(1)).unwrap();
        assert_eq!(server.join().unwrap().len(),2);
        assert_eq!(fs::read(&to).unwrap(),b"abcd");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_bar_follows_the_bytes_of_one_file_or_of_the_whole_update(){
        // One file whose size the server gave.
        assert_eq!(download_progress(None,0,Some(200)),Some((0,200)));
        assert_eq!(download_progress(None,50,Some(200)),Some((50,200)));
        assert_eq!(download_progress(None,250,Some(200)),Some((200,200)),"never past the end");
        // No size: nothing to show, the bar keeps sweeping.
        assert_eq!(download_progress(None,50,None),None);
        assert_eq!(download_progress(None,50,Some(0)),None);
        // An update's three files: the second starts where the first ended.
        assert_eq!(download_progress(Some((0,1000)),300,Some(600)),Some((300,1000)));
        assert_eq!(download_progress(Some((600,1000)),100,None),Some((700,1000)));
        assert_eq!(download_progress(Some((900,1000)),500,Some(500)),Some((1000,1000)));
        // A group is only used when every size is known.
        assert_eq!(group_total(&[Some(600),Some(300),Some(100)]),Some(1000));
        assert_eq!(group_total(&[Some(600),None]),None);
        assert_eq!(group_total(&[]),None);
    }

    #[test]
    #[cfg(not(windows))]
    fn the_python_download_is_pinned_to_its_checksum(){
        let (url,sha256)=unix_python();
        assert!(url.starts_with("https://github.com/astral-sh/python-build-standalone/releases/download/"),"{url}");
        assert!(url.contains(&format!("cpython-{PYTHON_VERSION}+")),"{url}");
        assert!(sha256.len()==64&&sha256.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase()),"{sha256}");
        // Every build has its own sum: a copy-paste slip would give two the same.
        let all=["a67dd58f6290f7b932620b955145f39eaad0d240328164233a63583edccb78cb","ca0a5df026b84cb93a57bad021ff0fdc7c877cc0ce7e47b49a718689148a6067",
                 "c991fe7da0fdcdc35738169c02b966d23e69dbf3e33a6dd73d157fc9d14325ad","a5b258f032085bd4bd5c7c5265b52144991051ef77048a0405de80e2608ec2ec"];
        assert!(all.contains(&sha256));
        // A Python archive that doesn't match is deleted, with the error the setup window names.
        let dir=download_dir("python-sum");
        let to=dir.join("python.tgz");
        fs::write(&to,b"not python").unwrap();
        let error=check_sha256("Python",&to,sha256).unwrap_err().to_string();
        assert!(!to.exists());
        assert_eq!(Problem::of(&error).heading,"A download arrived damaged");
        fs::write(&to,b"python").unwrap();
        check_sha256("Python",&to,&system::sha256_hex(b"python").unwrap()).unwrap();
        assert!(to.exists());
    }

    #[test]
    fn a_download_that_fails_its_check_is_downloaded_once_more(){
        let dir=download_dir("recheck");
        let to=dir.join("rrbtd6-tools.zip");
        let good:&[u8]=b"the real file";
        let remote=serde_json::json!({"sha256":{"rrbtd6-tools.zip":system::sha256_hex(good).unwrap()}});
        // "Downloads" the next entry of `arrivals` (None: the network failed).
        let fetch=|arrivals:Vec<Option<&'static [u8]>>|{
            let arrivals=std::cell::RefCell::new(arrivals.into_iter());
            let tries=std::cell::Cell::new(0);
            let get=|_:&str,to:&Path|->Result<()>{
                tries.set(tries.get()+1);
                match arrivals.borrow_mut().next().flatten(){
                    Some(bytes)=>Ok(fs::write(to,bytes)?),
                    None=>Err("connection reset".into()),
                }
            };
            let _=fs::remove_file(&to);
            let result=fetch_checked("url",&to,&get,|p|verify(&remote,"rrbtd6-tools.zip",p)).map_err(|e|e.to_string());
            (result,tries.get())
        };
        // Damaged once: the second copy is kept.
        assert_eq!(fetch(vec![Some(b"the real fil\0"),Some(good)]),(Ok(()),2));
        assert_eq!(fs::read(&to).unwrap(),good);
        // Right the first time: one download.
        assert_eq!(fetch(vec![Some(good)]),(Ok(()),1));
        // Damaged twice: an error the setup window names, and nothing damaged left behind.
        let (result,tries)=fetch(vec![Some(b"garbage"),Some(b"garbage")]);
        let error=result.unwrap_err();
        assert_eq!(tries,2);
        assert!(error.contains("damaged while downloading"),"{error}");
        assert_eq!(Problem::of(&error).heading,"A download arrived damaged");
        assert!(Problem::of(&error).retry);
        assert!(!to.exists());
        // A failed download is not repeated here (download_with retries those itself).
        assert_eq!(fetch(vec![None,Some(good)]).1,1);
        // A damaged copy, then a lost connection: the connection error is what's reported.
        let (result,tries)=fetch(vec![Some(b"garbage"),None]);
        assert_eq!((result.unwrap_err(),tries),("connection reset".to_owned(),2));
        assert!(!to.exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_cut_garbled_or_empty_tools_archive_is_found_before_unpacking(){
        let dir=download_dir("archive");
        let good=dir.join("good.zip");
        let script:Vec<u8>=(0..50_000u32).flat_map(|i|format!("print({i})\n").into_bytes()).collect();
        write_zip(&good,&[("tools/extract_all.py",&script),("tools/requirements.txt",b"numpy\n")]);
        check_archive("rrbtd6-tools.zip",&good).unwrap();
        let bytes=fs::read(&good).unwrap();
        let cases:Vec<(&str,Vec<u8>)>=vec![
            ("cut in half",bytes[..bytes.len()/2].to_vec()),
            ("cut before the end record",bytes[..bytes.len()-10].to_vec()),
            ("not a zip",b"<html>Sign in to the network</html>".to_vec()),
            ("empty file",Vec::new()),
            // One byte changed inside the compressed script: only its CRC-32 shows it.
            ("one byte changed",{let mut b=bytes.clone();b[200]^=0x55;b}),
        ];
        for (what,bytes) in cases{
            let path=dir.join("bad.zip");
            fs::write(&path,&bytes).unwrap();
            let error=check_archive("rrbtd6-tools.zip",&path).unwrap_err().to_string();
            assert!(error.starts_with("rrbtd6-tools.zip was damaged while downloading"),"{what}: {error}");
        }
        let empty=dir.join("empty.zip");
        write_zip(&empty,&[]);
        assert!(check_archive("rrbtd6-tools.zip",&empty).unwrap_err().to_string().contains("holds no files"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_read_only_drive_is_named_as_that_not_as_a_locked_file(){
        let own=if cfg!(windows){"The media is write protected. (os error 19)"}else{"Read-only file system (os error 30)"};
        for error in [own,"OSError: [Errno 30] Read-only file system: '/Volumes/RustTD6/local_extracted'"]{
            let p=Problem::of(error);
            assert_eq!(p.heading,"RustTD6's folder can't be written to","{error}");
            assert!(!p.retry,"{error}");
        }
        // One file another program holds is still the access screen, which retries.
        assert_ne!(Problem::of("Permission denied (os error 13)").heading,"RustTD6's folder can't be written to");
        assert!(Problem::of("Permission denied (os error 13)").retry);
    }

    /// A real folder the launcher may not write to (macOS and Linux; Windows has no such mode bit
    /// for folders). Setup must stop with a screen that names a file problem, before downloading.
    #[cfg(unix)]
    #[test]
    fn an_install_folder_without_write_permission_stops_setup_with_a_clear_screen(){
        use std::os::unix::fs::PermissionsExt;
        let dir=download_dir("readonly");
        fs::set_permissions(&dir,fs::Permissions::from_mode(0o555)).unwrap();
        // Root (some containers) may write anyway: then there is nothing to test.
        let writable=fs::write(dir.join("probe"),b"x").is_ok();
        let result=transaction::prepare(&dir).map(|_|()).map_err(|e|e.to_string());
        // Picking this folder for a new install is refused up front too.
        let picked=folder_problem(&dir);
        fs::set_permissions(&dir,fs::Permissions::from_mode(0o755)).unwrap();
        if !writable{
            let error=result.unwrap_err();
            assert_eq!(Problem::of(&error).heading,"Couldn't access a file","{error}");
            assert_eq!(picked.as_deref(),Some("RustTD6 can't write to that folder: you don't have permission to change files there."));
        }
        fs::remove_dir_all(dir).unwrap();
    }

    /// A disk that fills up while a file is written (Linux's /dev/full answers every write with
    /// "no space left"): the setup window shows the disk space screen, not a download failure.
    #[cfg(target_os="linux")]
    #[test]
    fn a_disk_that_fills_up_while_unpacking_shows_the_disk_space_screen(){
        let dir=download_dir("full");
        let zipped=dir.join("game.zip");
        write_zip(&zipped,&[(ASSETS.0,&vec![7u8;1<<20])]);
        let error=unpack_game(&zipped,Path::new("/dev/full")).unwrap_err().to_string();
        let p=Problem::of(&error);
        assert_eq!(p.heading,"Not enough disk space","{error}");
        assert!(!p.retry);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn content_range_start_reads_the_first_byte(){
        assert_eq!(content_range_start(Some("bytes 100-999/1000")),Some(100));
        assert_eq!(content_range_start(Some(" bytes 0-0/*")),Some(0));
        assert_eq!(content_range_start(Some("bytes */1000")),None);
        assert_eq!(content_range_start(Some("items 5-9/10")),None);
        assert_eq!(content_range_start(None),None);
    }
}
