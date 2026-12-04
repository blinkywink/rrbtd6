//! Storage packed with zstd (tools/assets/pack_storage.py): `X.zst` stands in for a missing `X`
//! (`*.bct` textures, `effect.json`, `motion.json`). A file that exists unpacked wins, so a fresh
//! developer export is never shadowed by an older packed copy. Decoded bytes are identical.
use std::{io::{self, Read}, path::{Path, PathBuf}};

fn zst(p: &Path) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(".zst");
    PathBuf::from(s)
}

/// The file or its packed copy exists.
pub fn exists(p: &Path) -> bool {
    p.exists() || zst(p).exists()
}

/// The stored size of the file or of its packed copy (an identity for texture caches, not the decoded size).
pub fn len(p: &Path) -> Option<u64> {
    std::fs::metadata(p).or_else(|_| std::fs::metadata(zst(p))).ok().map(|m| m.len())
}

pub fn read(p: &Path) -> io::Result<Vec<u8>> {
    match std::fs::read(p) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let f = std::fs::File::open(zst(p)).map_err(|_| e)?;
            let mut out = Vec::new();
            zstd::stream::read::Decoder::new(f)?.read_to_end(&mut out)?;
            Ok(out)
        }
        r => r,
    }
}

/// The first `n` bytes (fewer for a shorter file).
pub fn read_head(p: &Path, n: usize) -> io::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(n);
    match std::fs::File::open(p) {
        Ok(f) => { f.take(n as u64).read_to_end(&mut out)?; }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let f = std::fs::File::open(zst(p)).map_err(|_| e)?;
            zstd::stream::read::Decoder::new(f)?.take(n as u64).read_to_end(&mut out)?;
        }
        Err(e) => return Err(e),
    }
    Ok(out)
}

pub fn read_to_string(p: &Path) -> io::Result<String> {
    String::from_utf8(read(p)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packed_copy_stands_in_and_unpacked_wins() {
        let d = std::env::temp_dir().join(format!("rrbtd6_packed_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("a.bct");
        let data: Vec<u8> = (0..5000u32).map(|i| (i % 7) as u8).collect();
        std::fs::write(zst(&p), zstd::encode_all(&data[..], 3).unwrap()).unwrap();
        assert!(exists(&p));
        assert_eq!(read(&p).unwrap(), data);
        assert_eq!(read_head(&p, 20).unwrap(), data[..20]);
        std::fs::write(&p, b"fresh").unwrap();
        assert_eq!(read(&p).unwrap(), b"fresh");
        assert_eq!(read_head(&p, 3).unwrap(), b"fre");
        assert!(read(&d.join("none")).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
