//! Links our app icon (assets/icon/icon.res, made by tools/assets/make_icon.py) into the EXE on
//! Windows MSVC builds; elsewhere the window icon alone (main.rs) carries it.
fn main() {
    // The game's version (window title, crash log): VERSION at the repository root.
    let version_file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../VERSION");
    println!("cargo:rerun-if-changed={}", version_file.display());
    let version = std::fs::read_to_string(&version_file).map(|v| v.trim().to_string()).unwrap_or_else(|_| "dev".into());
    println!("cargo:rustc-env=RRBTD6_VERSION={version}");
    // Tests that load the extracted game data (local_extracted/game/game.json, made by setup from
    // the player's own BTD6) are #[cfg_attr(not(rrbtd6_game_data), ignore)]: a checkout without the
    // data (CI, a fresh clone) reports them as ignored instead of failing. A missing path given to
    // rerun-if-changed would rerun this script (and rebuild the crate) on every build, so only an
    // existing path is watched; after the first setup on a fresh clone, `touch renderer/build.rs`.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let game_data = root.join("local_extracted/game/game.json");
    println!("cargo::rustc-check-cfg=cfg(rrbtd6_game_data)");
    if game_data.exists() {
        println!("cargo:rerun-if-changed={}", game_data.display());
        println!("cargo:rustc-cfg=rrbtd6_game_data");
    } else if let Some(dir) = [root.join("local_extracted/game"), root.join("local_extracted")].into_iter().find(|d| d.is_dir()) {
        println!("cargo:rerun-if-changed={}", dir.display());
    }
    let res = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/icon/icon.res");
    println!("cargo:rerun-if-changed={}", res.display());
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins={}", res.display());
        // Switchable-graphics laptops: the drivers read these exports (src/platform.rs).
        println!("cargo:rustc-link-arg-bins=/EXPORT:NvOptimusEnablement");
        println!("cargo:rustc-link-arg-bins=/EXPORT:AmdPowerXpressRequestHighPerformance");
        // The main thread's stack (Windows' default 1 MiB): the game's state and the sim's deep
        // calls outgrew it ("thread 'main' has overflowed its stack" at start). 64 MiB reserved.
        println!("cargo:rustc-link-arg-bins=/STACK:67108864");
    }
}
