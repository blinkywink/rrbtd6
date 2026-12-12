//! Prebuilt local model tables. Only data-only tier mods use this path.
//! Room packages still go through the authoritative room compiler.
use super::{Manifest, content};
use crate::data::GameData;
use std::{
    io::Read,
    path::Path,
    sync::{Arc, Mutex},
};

pub enum Models {
    Json(String),
    Ready(Box<GameData>),
}

type Entry = (blake3::Hash, Arc<GameData>);
static LAST: Mutex<Option<Entry>> = Mutex::new(None);
const MAX_BYTES: u64 = 512 * 1024 * 1024;

fn key(json: &str, mods: &[&Manifest]) -> Result<blake3::Hash, String> {
    let mut hash = blake3::Hasher::new();
    hash.update(b"tier-pack-v1");
    for bytes in [
        include_bytes!("mod_tiers.rs").as_slice(),
        include_bytes!("mod_content.rs").as_slice(),
        include_bytes!("mod_rules.rs").as_slice(),
        include_bytes!("data.rs").as_slice(),
        json.as_bytes(),
    ] {
        hash.update(blake3::hash(bytes).as_bytes());
    }
    for m in mods {
        // Resolved edits in application order. UI choices outside content don't affect tiers.
        serde_json::to_writer(&mut hash, &(&m.id, &m.content)).map_err(|e| e.to_string())?;
    }
    Ok(hash.finalize())
}

fn read(path: &Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    let mut reader = zstd::stream::read::Decoder::new(file)
        .ok()?
        .take(MAX_BYTES + 33);
    let mut digest = [0; 32];
    reader.read_exact(&mut digest).ok()?;
    let mut text = String::new();
    reader.read_to_string(&mut text).ok()?;
    (text.len() as u64 <= MAX_BYTES && blake3::hash(text.as_bytes()).as_bytes() == &digest)
        .then_some(text)
}

fn save(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::create_dir_all(path.parent().unwrap())?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut out = zstd::stream::write::Encoder::new(std::fs::File::create(&temp)?, 1)?;
    out.write_all(blake3::hash(text.as_bytes()).as_bytes())?;
    out.write_all(text.as_bytes())?;
    out.finish()?.sync_all()?;
    std::fs::rename(temp, path)
}

fn decode(text: &str) -> Result<GameData, String> {
    let data = serde_json::from_str(text).map_err(|e| format!("Invalid prebuilt content: {e}"))?;
    content::validate_data(&data)?;
    Ok(data)
}

pub fn load(
    root: &Path,
    json: &str,
    mods: &[&Manifest],
    needs_json: bool,
) -> Result<Models, String> {
    let mut tiers = false;
    for edit in mods.iter().flat_map(|m| &m.content) {
        match edit {
            content::Edit::GenerateTiers(_) => tiers = true,
            content::Edit::UpgradeRules(_) => (),
            _ => return content::compile(json, mods).map(Models::Json),
        }
    }
    if !tiers {
        return content::compile(json, mods).map(Models::Json);
    }
    let start = std::time::Instant::now();
    let key = key(json, mods)?;
    let log = |source: &str| {
        if std::env::var_os("RRBTD6_TIMING").is_some() {
            eprintln!(
                "tier tables: {source} in {:.1} ms",
                start.elapsed().as_secs_f64() * 1000.
            );
        }
    };
    // Serialize cold builds so two loading workers cannot independently expand the same data.
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if !needs_json
        && let Some((id, data)) = last.as_ref()
        && *id == key
    {
        let result = Models::Ready(Box::new((**data).clone()));
        log("memory");
        return Ok(result);
    }
    let path = root.join("cache/mod-tiers").join(format!("{key}.zst"));
    let (text, data, source) =
        match read(&path).and_then(|text| decode(&text).ok().map(|data| (text, data))) {
            Some((text, data)) => (text, data, "prebuilt"),
            None => {
                let text = content::compile(json, mods)?;
                let data = decode(&text)?;
                if text.len() as u64 <= MAX_BYTES
                    && let Err(e) = save(&path, &text)
                {
                    eprintln!("Cannot save prebuilt tier tables: {e}");
                }
                (text, data, "first build")
            }
        };
    let result = if needs_json {
        Models::Json(text)
    } else {
        drop(text);
        let result = Models::Ready(Box::new(data.clone()));
        *last = Some((key, Arc::new(data)));
        result
    };
    log(source);
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_rejects_corrupted_data() {
        let path =
            std::env::temp_dir().join(format!("rrbtd6-tier-test-{}.zst", std::process::id()));
        save(&path, "test").unwrap();
        assert_eq!(read(&path).as_deref(), Some("test"));
        std::fs::write(&path, zstd::encode_all(&[0u8; 40][..], 1).unwrap()).unwrap();
        assert!(read(&path).is_none());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn tier_key_tracks_input_and_resolved_settings() {
        let m =
            Manifest::parse(include_bytes!("../../mods/ultimate-crosspathing/mod.json")).unwrap();
        let mut settings = m.default_values();
        let full = m.with_settings(&settings).unwrap();
        settings.insert("max_tiers".into(), 7.);
        let limited = m.with_settings(&settings).unwrap();
        let k = key("base", &[&full]).unwrap();
        assert_ne!(k, key("knowledge", &[&full]).unwrap());
        assert_ne!(k, key("base", &[&limited]).unwrap());
    }

    #[test]
    #[ignore = "requires local_extracted/game/game.json"]
    fn repeated_games_share_only_immutable_tier_models() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        let json = std::fs::read_to_string(root.join("game/game.json")).unwrap();
        let m =
            Manifest::parse(include_bytes!("../../mods/ultimate-crosspathing/mod.json")).unwrap();
        let m = m.with_settings(&m.default_values()).unwrap();
        let run = || match load(&root, &json, &[&m], false).unwrap() {
            Models::Ready(data) => data,
            _ => panic!("expected a prepared model"),
        };
        let mut first = run();
        first.shop.clear();
        let second = run();
        assert!(!second.shop.is_empty());
        assert!(Arc::ptr_eq(
            &first.tower_tiers["SpikeFactory"].tiers["555"],
            &second.tower_tiers["SpikeFactory"].tiers["555"]
        ));
    }
}
