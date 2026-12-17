//! What two players must share to play a match together: the same RustTD6 build, the same BTD6
//! version and the same simulation data. Hashed from what makes the simulation identical, not from
//! incidental bytes: data files are read as JSON and hashed canonically (key order, number spelling
//! and null fields don't count), and fields the simulation never reads, or builds the same itself
//! when they're missing, are left out. A fresh install and an updated one of the same RustTD6 and
//! BTD6 versions get the same identity.
use serde::{Deserialize,Serialize,de::{self,DeserializeSeed,MapAccess,SeqAccess,Visitor}};
use std::path::Path;

/// This copy's versions, sent with a join request so a host can say what differs.
#[derive(Clone,Debug,Default,Serialize,Deserialize,PartialEq)]
#[serde(default)]
pub struct Build{
    /// RustTD6's version (VERSION, e.g. "0.825").
    pub app:String,
    /// The release build (version.json "commit"; empty for a development build).
    pub commit:String,
    /// The BTD6 version its data was read from (game_version.json "version", e.g. "58.0").
    pub btd6:String,
    /// The system it runs on ("windows-x86_64", "macos-aarch64"): the simulation's floating point
    /// hasn't been shown to match across systems (coop/README.md), so matches stay on one.
    pub platform:String,
}

/// game.json fields left out of the identity: `grid_offsets` (CollisionGrid.orderedNeighborOffsets,
/// carried over from an older game.json only; the simulation builds the same ones when it's
/// missing: game.rs ordered_neighbor_offsets) and `overlays` (bloon overlay art, drawn only), plus
/// `notes` (comments).
pub const DERIVED_FIELDS:&[&str]=&["grid_offsets","overlays","notes"];

/// The identity: the protocol salt, the build and every data file's canonical hash (by file name).
/// Missing files are named as missing, so one player lacking a file the other has differs.
pub fn identity(salt:&str,build:&Build,files:&[&Path])->Result<String,String>{
    let mut hash=blake3::Hasher::new();
    hash.update(b"rrbtd6-identity-2\0");
    for part in [salt,&build.app,&build.commit,&build.btd6,&build.platform]{hash.update(&(part.len() as u64).to_le_bytes());hash.update(part.as_bytes());}
    for path in files{
        let name=path.file_name().and_then(|n|n.to_str()).unwrap_or_default();
        hash.update(&(name.len() as u64).to_le_bytes());hash.update(name.as_bytes());
        match std::fs::read(path){
            Ok(bytes)=>{hash.update(b"+");hash.update(&cached_data_hash(path,&bytes)?);},
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{hash.update(b"-");},
            Err(_)=>return Err("Your game data could not be read. Close RustTD6 and open it again.".into()),
        }
    }
    Ok(hash.finalize().to_hex().to_string())
}

/// data_hash, kept for the file's contents (hosting again doesn't parse 40 MB again).
fn cached_data_hash(path:&Path,bytes:&[u8])->Result<[u8;32],String>{
    /// (file, hash of its bytes, its canonical hash)
    type Entry=(std::path::PathBuf,[u8;32],[u8;32]);
    static CACHE:std::sync::Mutex<Vec<Entry>>=std::sync::Mutex::new(Vec::new());
    let raw=*blake3::hash(bytes).as_bytes();
    if let Ok(cache)=CACHE.lock()&&let Some(e)=cache.iter().find(|e|e.0==path&&e.1==raw){return Ok(e.2);}
    let skip=if path.file_name().is_some_and(|n|n=="game.json"){DERIVED_FIELDS}else{&[]};
    let canonical=data_hash(bytes,skip)?;
    if let Ok(mut cache)=CACHE.lock(){cache.retain(|e|e.0!=path);cache.push((path.to_owned(),raw,canonical));}
    Ok(canonical)
}

/// A JSON document's canonical hash: objects by sorted key with null fields left out (the
/// simulation reads a missing field and a null one alike), numbers by value (1 and 1.0 alike),
/// `skip`: top-level fields left out. Streams the document: nothing but hashes is kept.
pub fn data_hash(bytes:&[u8],skip:&[&str])->Result<[u8;32],String>{
    let mut de=serde_json::Deserializer::from_slice(bytes);
    let hash=Node{skip}.deserialize(&mut de).map_err(|_|DAMAGED.to_owned())?;
    de.end().map_err(|_|DAMAGED.to_owned())?;
    Ok(hash.unwrap_or_else(||leaf(b"z",&[])))
}

const DAMAGED:&str="Your game data couldn't be read. Close RustTD6 and open it again; if it keeps happening, ask for help on Discord (discord.gg/GBah4crmpC).";
fn leaf(tag:&[u8],bytes:&[u8])->[u8;32]{let mut h=blake3::Hasher::new();h.update(tag);h.update(bytes);*h.finalize().as_bytes()}
fn number(v:f64)->[u8;32]{leaf(b"n",&(if v==0.0{0.0f64}else{v}).to_bits().to_le_bytes())}

/// One value: its hash, or None for null.
struct Node<'a>{skip:&'a [&'a str]}
impl<'de> DeserializeSeed<'de> for Node<'_>{
    type Value=Option<[u8;32]>;
    fn deserialize<D:de::Deserializer<'de>>(self,d:D)->Result<Self::Value,D::Error>{d.deserialize_any(self)}
}
impl<'de> Visitor<'de> for Node<'_>{
    type Value=Option<[u8;32]>;
    fn expecting(&self,f:&mut std::fmt::Formatter)->std::fmt::Result{f.write_str("JSON")}
    fn visit_unit<E>(self)->Result<Self::Value,E>{Ok(None)}
    fn visit_none<E>(self)->Result<Self::Value,E>{Ok(None)}
    fn visit_bool<E>(self,v:bool)->Result<Self::Value,E>{Ok(Some(leaf(b"b",&[v as u8])))}
    fn visit_i64<E>(self,v:i64)->Result<Self::Value,E>{Ok(Some(if v.unsigned_abs()<=1<<53{number(v as f64)}else{leaf(b"i",&v.to_le_bytes())}))}
    fn visit_u64<E>(self,v:u64)->Result<Self::Value,E>{Ok(Some(if v<=1<<53{number(v as f64)}else{leaf(b"u",&v.to_le_bytes())}))}
    fn visit_f64<E>(self,v:f64)->Result<Self::Value,E>{Ok(Some(number(v)))}
    fn visit_str<E>(self,v:&str)->Result<Self::Value,E>{Ok(Some(leaf(b"s",v.as_bytes())))}
    fn visit_seq<A:SeqAccess<'de>>(self,mut seq:A)->Result<Self::Value,A::Error>{
        let mut h=blake3::Hasher::new();h.update(b"a");let mut n=0u64;
        while let Some(item)=seq.next_element_seed(Node{skip:&[]})?{h.update(&item.unwrap_or_else(||leaf(b"z",&[])));n+=1;}
        h.update(&n.to_le_bytes());Ok(Some(*h.finalize().as_bytes()))
    }
    fn visit_map<A:MapAccess<'de>>(self,mut map:A)->Result<Self::Value,A::Error>{
        let mut fields:Vec<(String,[u8;32])>=Vec::new();
        while let Some(key)=map.next_key::<String>()?{
            let value=map.next_value_seed(Node{skip:&[]})?;
            if self.skip.contains(&key.as_str()){continue;}
            if let Some(v)=value{fields.push((key,v));}
        }
        fields.sort_by(|a,b|a.0.cmp(&b.0));
        // (A repeated key: the last one, as serde_json's own maps take it.)
        fields.dedup_by(|later,earlier|later.0==earlier.0);
        let mut h=blake3::Hasher::new();h.update(b"o");
        for (k,v) in &fields{h.update(&(k.len() as u64).to_le_bytes());h.update(k.as_bytes());h.update(v);}
        Ok(Some(*h.finalize().as_bytes()))
    }
}

/// In a refusal, what this player can do: update (the Co-op screen offers it).
pub const UPDATE_HINT:&str="close RustTD6 and open it again to update it";
/// In a refusal, what the host must do instead.
pub(crate) const HOST_UPDATE:&str="the host should close RustTD6 and open it again so it updates.";

/// Why a join was refused for a differing identity, for the joining player (`guest`: their
/// versions; None from an older client that doesn't send them).
pub fn mismatch(host:&Build,guest:Option<&Build>)->String{
    let Some(guest)=guest else{
        return format!("You and the host are on different RustTD6 versions (the host has {}). Both players need the same version: {UPDATE_HINT}.",shown(&host.app));
    };
    if guest.app!=host.app{
        let fix=if newer(&guest.app,&host.app){HOST_UPDATE.to_owned()}else{format!("{UPDATE_HINT}.")};
        return format!("You're on RustTD6 {}, the host is on RustTD6 {}. Both players need the same version: {fix}",shown(&guest.app),shown(&host.app));
    }
    if guest.commit!=host.commit{
        return format!("You and the host have different builds of RustTD6 {}. Both players need the released build: {UPDATE_HINT} (the host too).",shown(&host.app));
    }
    if guest.platform!=host.platform{
        return format!("You're on {}, the host is on {}. Co-op works only between players on the same kind of system for now.",system(&guest.platform),system(&host.platform));
    }
    if guest.btd6!=host.btd6{
        return format!("Your RustTD6 data is from BTD6 {}, the host's is from BTD6 {}. Both players need the same BTD6 version: update BTD6 in Steam or Epic, then open RustTD6 again so it reads the new version.",shown(&guest.btd6),shown(&host.btd6));
    }
    format!("Your game data differs from the host's, though you're both on RustTD6 {} and BTD6 {}. Both of you: close RustTD6 and open it again. If it keeps happening, ask for help on Discord (discord.gg/GBah4crmpC).",shown(&host.app),shown(&host.btd6))
}
fn shown(v:&str)->&str{if v.is_empty(){"(unknown)"}else{v}}
fn system(platform:&str)->String{
    let (os,arch)=platform.split_once('-').unwrap_or((platform,""));
    let os=match os{"windows"=>"Windows","macos"=>"macOS","linux"=>"Linux","ios"=>"iOS",""=>"(unknown)",o=>o};
    if arch.is_empty(){os.to_owned()}else{format!("{os} ({arch})")}
}
/// Whether version `a` is newer than `b` (dotted numbers).
fn newer(a:&str,b:&str)->bool{
    let parse=|v:&str|v.split('.').map(|p|p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    parse(a)>parse(b)
}

#[cfg(test)] mod tests{
    use super::*;
    fn temp(name:&str)->std::path::PathBuf{
        let dir=std::env::temp_dir().join(format!("rrbtd6-identity-{}-{name}",std::process::id()));std::fs::create_dir_all(&dir).unwrap();dir
    }
    fn build(app:&str,btd6:&str)->Build{Build{app:app.into(),commit:"c".into(),btd6:btd6.into(),platform:"windows-x86_64".into()}}
    #[test]fn canonical_json_ignores_key_order_number_spelling_nulls_and_derived_fields(){
        let a=br#"{"towers":{"Dart":{"cost":200,"range":32.0,"hover":null}},"bloons":[1,2.5,null],"grid_offsets":[0,0,1,0]}"#;
        let b=br#"{ "bloons" : [1.0, 2.5, null], "towers": {"Dart": {"range": 32, "cost": 200.0}}, "overlays": {"Glue": {}} }"#;
        assert_eq!(data_hash(a,DERIVED_FIELDS).unwrap(),data_hash(b,DERIVED_FIELDS).unwrap());
        // ...but not values, array order, nulls in arrays, nor derived fields elsewhere than the top.
        for c in [&br#"{"towers":{"Dart":{"cost":201,"range":32}},"bloons":[1,2.5,null]}"#[..],
                  br#"{"towers":{"Dart":{"cost":200,"range":32}},"bloons":[2.5,1,null]}"#,
                  br#"{"towers":{"Dart":{"cost":200,"range":32}},"bloons":[1,2.5]}"#,
                  br#"{"towers":{"Dart":{"cost":200,"range":32,"grid_offsets":[1]}},"bloons":[1,2.5,null]}"#,
                  br#"{"towers":{"Dart":{"cost":"200","range":32}},"bloons":[1,2.5,null]}"#]{
            assert_ne!(data_hash(a,DERIVED_FIELDS).unwrap(),data_hash(c,DERIVED_FIELDS).unwrap(),"{}",String::from_utf8_lossy(c));
        }
        assert!(data_hash(b"{\"a\":",&[]).is_err());assert!(data_hash(b"{} x",&[]).is_err());
    }
    #[test]fn a_fresh_and_an_updated_install_of_the_same_versions_share_an_identity(){
        // The updated install's game.json kept grid_offsets and overlays from an older one, was
        // written with another key order and indent, and spells some numbers differently.
        let (fresh,updated)=(temp("fresh"),temp("updated"));
        std::fs::write(fresh.join("game.json"),r#"{"towers":{"DartMonkey":{"cost":200.0,"scrapper":null}},"start":{"cash":650}}"#).unwrap();
        std::fs::write(updated.join("game.json"),"{\n \"start\": {\"cash\": 650.0},\n \"towers\": {\"DartMonkey\": {\"cost\": 200}},\n \"grid_offsets\": [0, 0],\n \"overlays\": {}\n}").unwrap();
        for dir in [&fresh,&updated]{std::fs::write(dir.join("powers.json"),r#"{"CashDrop":{"cash":500}}"#).unwrap();}
        let files=|d:&Path|[d.join("game.json"),d.join("powers.json")];
        let (f,u)=(files(&fresh),files(&updated));
        let id=|files:&[std::path::PathBuf;2],b:&Build|identity("salt",b,&files.iter().map(|p|p.as_path()).collect::<Vec<_>>()).unwrap();
        let b=build("0.825","58.0");
        assert_eq!(id(&f,&b),id(&u,&b));
        // A different BTD6 version, RustTD6 version, build or salt: a different identity.
        assert_ne!(id(&f,&b),id(&f,&build("0.825","58.1")));
        assert_ne!(id(&f,&b),id(&f,&build("0.826","58.0")));
        assert_ne!(id(&f,&b),id(&f,&Build{commit:"d".into(),..b.clone()}));
        assert_ne!(id(&f,&b),id(&f,&Build{platform:"macos-aarch64".into(),..b.clone()}));
        assert_ne!(id(&f,&b),identity("other",&b,&f.iter().map(|p|p.as_path()).collect::<Vec<_>>()).unwrap());
        // Different simulation data, or a file one player lacks: different.
        std::fs::write(updated.join("powers.json"),r#"{"CashDrop":{"cash":501}}"#).unwrap();
        assert_ne!(id(&f,&b),id(&u,&b));
        std::fs::remove_file(updated.join("powers.json")).unwrap();
        assert_ne!(id(&f,&b),id(&u,&b));
        let _=std::fs::remove_dir_all(fresh);let _=std::fs::remove_dir_all(updated);
    }
    /// The real game.json (a checkout's, with grid_offsets and overlays carried over), and the same
    /// data re-written compactly without them (as a fresh install's): one hash. Heavy, so run by
    /// hand: cargo test --release -p rrbtd6-coop -- --ignored real_game_data
    #[test]#[ignore]fn real_game_data_hashes_alike_rewritten_and_without_derived_fields(){
        let path=std::env::var_os("RRBTD6_GAME_JSON").map(std::path::PathBuf::from).unwrap_or_else(||Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/game/game.json"));
        let Ok(bytes)=std::fs::read(&path) else{return};
        let t=std::time::Instant::now();let a=data_hash(&bytes,DERIVED_FIELDS).unwrap();
        eprintln!("{} bytes hashed in {:?}",bytes.len(),t.elapsed());
        let mut v:serde_json::Value=serde_json::from_slice(&bytes).unwrap();drop(bytes);
        for k in DERIVED_FIELDS{v.as_object_mut().unwrap().remove(*k);}
        assert_eq!(a,data_hash(&serde_json::to_vec(&v).unwrap(),DERIVED_FIELDS).unwrap());
    }
    #[test]fn mismatch_says_what_differs(){
        let host=build("0.825","58.0");
        let m=mismatch(&host,Some(&build("0.824","58.0")));assert!(m.contains("You're on RustTD6 0.824, the host is on RustTD6 0.825")&&m.contains(UPDATE_HINT),"{m}");
        let m=mismatch(&host,Some(&build("0.826","58.0")));assert!(m.contains("the host should")&&!m.contains(UPDATE_HINT),"{m}");
        assert!(!mismatch(&host,Some(&build("0.825","57.1"))).contains(UPDATE_HINT));
        assert!(mismatch(&host,Some(&build("0.825","57.1"))).contains("BTD6 57.1, the host's is from BTD6 58.0"));
        assert!(mismatch(&host,Some(&Build{commit:"x".into(),..host.clone()})).contains("different builds"));
        assert!(mismatch(&host,Some(&Build{platform:"macos-aarch64".into(),..host.clone()})).contains("You're on macOS (aarch64), the host is on Windows (x86_64)"));
        assert!(mismatch(&host,Some(&host)).contains("game data differs"));
        assert!(mismatch(&host,None).contains("different RustTD6 versions"));
        assert!(newer("0.1000","0.999")&&!newer("0.825","0.825"));
    }
}
