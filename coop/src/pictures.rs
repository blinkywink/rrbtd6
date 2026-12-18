//! Players' custom profile pictures (avatar and banner; docs/DEVIATIONS.md): a PNG of at most
//! 64 KiB each. A player's room entry lists them by hash (PlayerProfile.avatar_pic / banner_pic);
//! the others fetch them with Wire::AssetRequest / AssetChunk (a guest's from the host, the host's
//! copies of the guests' from the guests), check the hash and the limit, and keep them on disk by
//! hash. The game's own avatars and banners are named sprites and never cross this boundary.
use std::path::{Path,PathBuf};
/// The largest picture, in bytes (checked on receive, and when a player makes one).
pub const MAX_PICTURE:usize=64*1024;
/// Raw bytes per chunk (a picture is at most two).
pub const CHUNK:usize=crate::mods::ASSET_CHUNK;
/// Pictures kept in the cache folder: the oldest others go beyond this.
pub const CACHE_LIMIT:usize=64;
const PNG:&[u8]=b"\x89PNG\r\n\x1a\n";
/// A picture fetch with no answer this long is given up (and may be asked for again).
pub const STALE:std::time::Duration=std::time::Duration::from_secs(10);

/// A picture's hash: 64 lowercase hex digits (blake3 of its bytes).
pub fn valid_digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
pub fn digest(bytes:&[u8])->String{blake3::hash(bytes).to_hex().to_string()}
/// What a profile stores as the avatar / banner name for a custom picture: it resolves like any
/// sprite name (the 32 first hex digits of the hash are enough to tell pictures apart).
pub fn sprite_name(digest:&str)->String{format!("cp_{}",&digest[..32.min(digest.len())])}
pub fn is_sprite_name(name:&str)->bool{name.strip_prefix("cp_").is_some_and(|d|d.len()==32&&d.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)))}
/// A picture that may be kept and shown: within the limit and a PNG.
pub fn valid_bytes(bytes:&[u8])->bool{bytes.len()<=MAX_PICTURE&&bytes.len()>PNG.len()&&bytes.starts_with(PNG)}

/// The part of `bytes` a chunk request at `offset` asks for (empty past the end).
pub fn slice(bytes:&[u8],offset:u64)->&[u8]{
    let start=(offset.min(bytes.len() as u64)) as usize;&bytes[start..(start+CHUNK).min(bytes.len())]
}

/// What a received chunk led to.
#[derive(Debug,PartialEq)]
pub enum Step{
    /// Not for the picture being fetched (a mod file's chunk, or none is wanted).
    Foreign,
    /// Ask for the next chunk, at this offset.
    Ask(u64),
    /// The whole picture: within the limit, a PNG and matching its hash.
    Done(Vec<u8>),
    /// The other side doesn't have it (yet); ask again later.
    Missing,
    /// A chunk it already has (an answer to a request sent twice): nothing to do.
    Duplicate,
}
/// One picture download at a time from one peer. Its size isn't known up front: chunks go on
/// while they are full, and the total may never pass MAX_PICTURE.
#[derive(Default)]
pub struct Fetch{active:Option<(String,Vec<u8>)>,since:Option<std::time::Instant>}
impl Fetch{
    pub fn active(&self)->Option<&str>{self.active.as_ref().map(|a|a.0.as_str())}
    /// Starts fetching `digest` (false when it isn't a hash or another one is in progress).
    pub fn start(&mut self,digest:&str)->bool{
        if self.active.is_some()||!valid_digest(digest){return false;}
        self.active=Some((digest.to_owned(),Vec::new()));self.since=Some(std::time::Instant::now());true
    }
    pub fn cancel(&mut self){self.active=None;}
    /// Asked long ago and never answered (an older client ignores the request, or the peer left).
    pub fn stale(&self)->bool{self.stale_at(std::time::Instant::now())}
    pub fn stale_at(&self,now:std::time::Instant)->bool{self.active.is_some()&&self.since.is_some_and(|t|now.saturating_duration_since(t)>STALE)}
    pub fn chunk(&mut self,digest:&str,offset:u64,data:&[u8])->Result<Step,String>{
        let Some((wanted,bytes))=&mut self.active else{return Ok(Step::Foreign)};
        if wanted!=digest{return Ok(Step::Foreign);}
        // Sent twice: ignored. Past what it has (one lost on the way): asked for again.
        if offset<bytes.len() as u64{return Ok(Step::Duplicate);}
        if offset>bytes.len() as u64{return Ok(Step::Ask(bytes.len() as u64));}
        if data.is_empty()&&offset==0{self.active=None;return Ok(Step::Missing);}
        if bytes.len()+data.len()>MAX_PICTURE{self.active=None;return Err("A picture is larger than 64 KiB".into());}
        bytes.extend_from_slice(data);
        if data.len()==CHUNK{return Ok(Step::Ask(bytes.len() as u64));}
        let (wanted,bytes)=self.active.take().unwrap();
        if self::digest(&bytes)!=wanted{return Err("A picture didn't match its hash".into());}
        if !valid_bytes(&bytes){return Err("A picture isn't a PNG within 64 KiB".into());}
        Ok(Step::Done(bytes))
    }
}

/// The cache folder inside the game's data folder.
pub fn cache_dir(root:&Path)->PathBuf{root.join("picture_cache")}
fn cache_file(root:&Path,digest:&str)->Option<PathBuf>{valid_digest(digest).then(||cache_dir(root).join(format!("{digest}.png")))}
/// The cached picture with this hash, checked again on reading.
pub fn cache_get(root:&Path,digest:&str)->Option<Vec<u8>>{
    let bytes=std::fs::read(cache_file(root,digest)?).ok()?;
    (valid_bytes(&bytes)&&self::digest(&bytes)==digest).then_some(bytes)
}
/// The cached file's path, when there is one.
pub fn cache_path(root:&Path,digest:&str)->Option<PathBuf>{cache_file(root,digest).filter(|p|p.is_file())}
/// Keeps a picture under its hash. Err when it is over the limit or no PNG.
pub fn cache_put(root:&Path,bytes:&[u8])->Result<String,String>{
    if !valid_bytes(bytes){return Err("A picture is a PNG of at most 64 KiB".into());}
    let digest=self::digest(bytes);let path=cache_file(root,&digest).ok_or("Invalid picture hash")?;
    if path.is_file(){return Ok(digest);}
    std::fs::create_dir_all(cache_dir(root)).map_err(|e|e.to_string())?;
    let temporary=path.with_extension("tmp");
    std::fs::write(&temporary,bytes).and_then(|_|std::fs::rename(&temporary,&path)).map_err(|e|e.to_string())?;
    Ok(digest)
}
/// Every cached picture's hash.
pub fn cache_list(root:&Path)->Vec<String>{
    std::fs::read_dir(cache_dir(root)).into_iter().flatten().flatten()
        .filter_map(|f|f.file_name().to_str()?.strip_suffix(".png").filter(|d|valid_digest(d)).map(str::to_owned)).collect()
}
/// Deletes the oldest cached pictures beyond CACHE_LIMIT, never one in `keep`.
pub fn cache_prune(root:&Path,keep:&[String]){
    let mut files:Vec<(std::time::SystemTime,String)>=cache_list(root).into_iter()
        .filter_map(|d|Some((std::fs::metadata(cache_file(root,&d)?).ok()?.modified().ok()?,d))).collect();
    if files.len()<=CACHE_LIMIT{return;}
    files.sort();
    let extra=files.len()-CACHE_LIMIT;
    for (_,d) in files.into_iter().filter(|(_,d)|!keep.contains(d)).take(extra){if let Some(p)=cache_file(root,&d){let _=std::fs::remove_file(p);}}
}

#[cfg(test)] mod tests{
    use super::*;
    fn png(extra:usize)->Vec<u8>{let mut b=PNG.to_vec();b.extend((0..extra).map(|i|(i*7%251) as u8));b}
    fn temp(name:&str)->PathBuf{let d=std::env::temp_dir().join(format!("rrbtd6-pictures-{name}-{}",std::process::id()));let _=std::fs::remove_dir_all(&d);std::fs::create_dir_all(&d).unwrap();d}
    #[test] fn digests_and_names(){
        let d=digest(b"x");assert!(valid_digest(&d));assert!(!valid_digest("ABC")&&!valid_digest(&d.to_uppercase()));
        let n=sprite_name(&d);assert!(is_sprite_name(&n)&&n.len()==35);assert!(!is_sprite_name("ProfileAvatar01")&&!is_sprite_name("cp_xyz"));
    }
    #[test] fn fetch_whole_picture_in_chunks(){
        let bytes=png(CHUNK+5000);let d=digest(&bytes);let mut f=Fetch::default();assert!(f.start(&d)&&!f.start(&d));
        assert_eq!(f.chunk(&d,0,slice(&bytes,0)).unwrap(),Step::Ask(CHUNK as u64));
        assert_eq!(f.chunk(&d,CHUNK as u64,slice(&bytes,CHUNK as u64)).unwrap(),Step::Done(bytes.clone()));
        assert!(f.active().is_none());
    }
    #[test] fn fetch_exact_multiple_ends_on_an_empty_chunk(){
        let bytes=png(CHUNK-PNG.len());assert_eq!(bytes.len(),CHUNK);let d=digest(&bytes);let mut f=Fetch::default();f.start(&d);
        assert_eq!(f.chunk(&d,0,slice(&bytes,0)).unwrap(),Step::Ask(CHUNK as u64));
        assert_eq!(f.chunk(&d,CHUNK as u64,slice(&bytes,CHUNK as u64)).unwrap(),Step::Done(bytes));
    }
    #[test] fn receive_limit_hash_and_order_are_enforced(){
        // Over 64 KiB: refused as soon as it passes the limit.
        let big=png(MAX_PICTURE+10);let d=digest(&big);let mut f=Fetch::default();f.start(&d);
        assert_eq!(f.chunk(&d,0,&big[..CHUNK]).unwrap(),Step::Ask(CHUNK as u64));
        assert!(f.chunk(&d,CHUNK as u64,&big[CHUNK..]).is_err());assert!(f.active().is_none());
        // Exactly 64 KiB is fine.
        let ok=png(MAX_PICTURE-PNG.len());assert_eq!(ok.len(),MAX_PICTURE);let d=digest(&ok);f.start(&d);
        f.chunk(&d,0,&ok[..CHUNK]).unwrap();
        assert_eq!(f.chunk(&d,CHUNK as u64,&ok[CHUNK..]).unwrap(),Step::Done(ok));
        // Wrong bytes for the hash, not a PNG, a chunk out of order.
        let a=png(100);let d=digest(&a);f.start(&d);assert!(f.chunk(&d,0,&png(101)).is_err());
        let junk=vec![1u8;100];let d=digest(&junk);f.start(&d);assert!(f.chunk(&d,0,&junk).is_err());
        // A chunk past what it has (one lost): asked for again; one it has: ignored.
        let d=digest(&a);f.start(&d);assert_eq!(f.chunk(&d,5,&a).unwrap(),Step::Ask(0));
        let b=png(CHUNK+10);let d=digest(&b);f.cancel();f.start(&d);
        assert_eq!(f.chunk(&d,0,&b[..CHUNK]).unwrap(),Step::Ask(CHUNK as u64));
        assert_eq!(f.chunk(&d,0,&b[..CHUNK]).unwrap(),Step::Duplicate);
        assert_eq!(f.chunk(&d,CHUNK as u64,&b[CHUNK..]).unwrap(),Step::Done(b));
    }
    #[test] fn fetch_ignores_other_files_and_reports_missing(){
        let mut f=Fetch::default();assert_eq!(f.chunk(&digest(b"a"),0,b"zz").unwrap(),Step::Foreign);
        let d=digest(b"a");f.start(&d);assert_eq!(f.chunk(&digest(b"b"),0,b"zz").unwrap(),Step::Foreign);
        assert_eq!(f.chunk(&d,0,&[]).unwrap(),Step::Missing);assert!(f.active().is_none());
        assert!(!f.start("not a hash"));
    }
    #[test] fn cache_is_by_hash_and_checked(){
        let root=temp("cache");let a=png(500);let d=cache_put(&root,&a).unwrap();assert_eq!(d,digest(&a));
        assert_eq!(cache_get(&root,&d),Some(a.clone()));assert!(cache_path(&root,&d).is_some());assert_eq!(cache_list(&root),vec![d.clone()]);
        assert_eq!(cache_put(&root,&a).unwrap(),d);
        assert!(cache_put(&root,&png(MAX_PICTURE)).is_err()&&cache_put(&root,b"not a png at all").is_err());
        // A file changed on disk is no longer served under its hash.
        std::fs::write(cache_path(&root,&d).unwrap(),png(501)).unwrap();assert_eq!(cache_get(&root,&d),None);
        assert_eq!(cache_get(&root,"../../x"),None);
        let _=std::fs::remove_dir_all(&root);
    }
    #[test] fn cache_prunes_the_oldest_but_keeps_listed(){
        let root=temp("prune");let mut all=Vec::new();
        for i in 0..CACHE_LIMIT+3{all.push(cache_put(&root,&png(100+i)).unwrap());std::thread::sleep(std::time::Duration::from_millis(15));}
        cache_prune(&root,&[all[0].clone()]);
        let left=cache_list(&root);assert_eq!(left.len(),CACHE_LIMIT);assert!(left.contains(&all[0])&&!left.contains(&all[1]));
        let _=std::fs::remove_dir_all(&root);
    }
}
