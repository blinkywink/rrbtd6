//! Bounded room mods: the manifest (content edits and event scripts) travels in the
//! authenticated room snapshot; a mod's custom art (its assets/ files) is listed there by hash and
//! fetched from the host on request (Wire::AssetRequest). Paths are checked segment by segment;
//! no executables or native code cross this boundary.
use serde::{Deserialize,Serialize};
use std::collections::{HashMap,HashSet};
/// One of a mod's art files, at `path` inside the mod's folder (assets/<asset>/<file>).
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AssetFile{pub path:String,pub size:u64,pub digest:String}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ModPackage{pub id:String,pub version:String,pub digest:String,pub manifest:String,#[serde(default)]pub assets:Vec<AssetFile>,
    /// The Mods page's pictures: the manifest's icon and gallery PNGs, at the paths it names
    /// (image_path_ok), fetched like the art. Left out when there are none, so a room without
    /// them reads as before.
    #[serde(default,skip_serializing_if="Vec::is_empty")]pub images:Vec<AssetFile>}
impl ModPackage{
    /// Every file the room lists for this mod: its art, then its pictures.
    pub fn files(&self)->impl Iterator<Item=&AssetFile>{self.assets.iter().chain(&self.images)}
    /// What a trusted-mods entry names: the manifest's digest and every art file's (path and
    /// hash), so a reviewed mod with any changed byte isn't trusted.
    pub fn trust_key(&self)->String{
        let mut files:Vec<String>=self.files().map(|a|format!("{}:{}",a.path,a.digest)).collect();files.sort();
        blake3::hash(format!("{}
{}",self.digest,files.join("
")).as_bytes()).to_hex().to_string()
    }
}
/// The host's art files by hash, served to players who ask.
pub type AssetStore=HashMap<String,std::sync::Arc<Vec<u8>>>;
pub const MAX_ASSET_FILES:usize=128;
/// The room's art files together, across all its mods (the 10 MiB per mod below applies to each one).
pub const MAX_ASSET_BYTES:u64=32*1024*1024;
/// A mod's size in all, manifest plus resources (art, models, sounds, Wasm modules, icon, gallery), must be
/// LESS than this. Mirrored by `MAX_MOD_BYTES` in tools/modsdk.py, `mod_catalog.rs` and `modding.rs`.
pub const MAX_MOD_BYTES:u64=10*1024*1024;
pub const MOD_TOO_BIG:&str="A mod is at most 10 MiB in all: manifest plus resources";
/// Raw bytes per Wire::AssetChunk (base64 inside the 64 KiB frame).
pub const ASSET_CHUNK:usize=40*1024;
/// A mod's pictures: its icon and up to 8 gallery images (the Mods page's limits), each at most
/// 4 MiB (a gallery image's; an icon's 1 MiB is checked where it's read).
pub const MAX_IMAGES:usize=9;
pub const IMAGE_BYTES:u64=4*1024*1024;
/// The encoded room mod set's limit.
pub const MAX_ENCODED:usize=40*1024;
impl ModPackage{
    pub fn new(manifest:String)->Result<Self,String>{Self::with_assets(manifest,Vec::new())}
    pub fn with_assets(manifest:String,assets:Vec<AssetFile>)->Result<Self,String>{Self::with_files(manifest,assets,Vec::new())}
    pub fn with_files(manifest:String,assets:Vec<AssetFile>,images:Vec<AssetFile>)->Result<Self,String>{
        let value:serde_json::Value=serde_json::from_str(&manifest).map_err(|_|"Invalid mod JSON")?;
        let id=value["id"].as_str().ok_or("Mod has no ID")?.to_owned();
        let version=value["version"].as_str().ok_or("Mod has no version")?.to_owned();
        let package=Self{id,version,digest:blake3::hash(manifest.as_bytes()).to_hex().to_string(),manifest,assets,images};
        validate(std::slice::from_ref(&package))?;Ok(package)
    }
}
/// assets/<asset>/<file>, each segment plain (no dots-only names, separators or drive letters),
/// and nothing Windows treats specially: no trailing dot, no device name (CON, NUL, COM1...,
/// with or without an extension), so a file lands where its name says on every system.
pub fn asset_path_ok(path:&str)->bool{
    let parts:Vec<&str>=path.split('/').collect();
    parts.len()==3&&parts[0]=="assets"&&parts[1..].iter().all(|s|!s.is_empty()&&s.len()<=64&&!s.bytes().all(|b|b==b'.')&&!s.ends_with('.')
        &&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))&&!windows_device(s))
}
/// A picture's path as the manifest names it (icon / gallery): a .png inside the mod's folder,
/// at most 128 characters and 4 segments, each plain as in asset_path_ok.
pub fn image_path_ok(path:&str)->bool{
    let parts:Vec<&str>=path.split('/').collect();
    path.len()<=128&&path.ends_with(".png")&&parts.len()<=4&&parts.iter().all(|s|!s.is_empty()&&s.len()<=64&&!s.bytes().all(|b|b==b'.')&&!s.ends_with('.')
        &&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))&&!windows_device(s))
}
fn windows_device(segment:&str)->bool{
    let stem=segment.split('.').next().unwrap_or("").to_ascii_uppercase();
    matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL"|"CONIN$"|"CONOUT$")
        ||((stem.starts_with("COM")||stem.starts_with("LPT"))&&stem.len()==4&&stem.as_bytes()[3].is_ascii_digit())
}
pub fn validate(mods:&[ModPackage])->Result<(),String>{
    if mods.len()>16||mods.iter().map(|m|m.manifest.len()).sum::<usize>()>24*1024{return Err("Room mods exceed the current 16-mod / 24 KiB data limit".into());}
    if mods.iter().any(|m|m.files().try_fold(m.manifest.len() as u64,|t,f|t.checked_add(f.size)).is_none_or(|t|t>=MAX_MOD_BYTES)){return Err(MOD_TOO_BIG.into());}
    let files:Vec<&AssetFile>=mods.iter().flat_map(|m|m.files()).collect();
    if files.len()>MAX_ASSET_FILES||files.iter().try_fold(0u64,|t,f|t.checked_add(f.size)).is_none_or(|t|t>MAX_ASSET_BYTES){return Err("Room mod art exceeds 128 files / 32 MiB".into());}
    let hashed=|f:&AssetFile|f.digest.len()==64&&f.digest.bytes().all(|b|b.is_ascii_hexdigit());
    if mods.iter().flat_map(|m|&m.assets).any(|f|!asset_path_ok(&f.path)||!hashed(f)){return Err("Invalid room mod art file".into());}
    if mods.iter().any(|m|m.images.len()>MAX_IMAGES||m.images.iter().any(|f|!image_path_ok(&f.path)||!hashed(f)||f.size>IMAGE_BYTES)){return Err("Invalid room mod picture".into());}
    let mut ids=HashSet::new();
    for m in mods{
        let mut paths=HashSet::new();
        if m.assets.iter().any(|f|!paths.insert(&f.path)){return Err("Duplicate room mod art file".into());}
        let mut paths=HashSet::new();
        if m.images.iter().any(|f|!paths.insert(&f.path)){return Err("Duplicate room mod picture".into());}
        if m.id.is_empty()||m.id.len()>64||!m.id.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b"._-".contains(&b))
            ||m.version.is_empty()||m.version.len()>32||!ids.insert(&m.id){return Err("Invalid or duplicate room mod".into());}
        if blake3::hash(m.manifest.as_bytes()).to_hex().as_str()!=m.digest{return Err("Room mod hash mismatch".into());}
        let v:serde_json::Value=serde_json::from_str(&m.manifest).map_err(|_|"Invalid room mod JSON")?;
        if v["id"]!=m.id||v["version"]!=m.version||!matches!(v["api_version"].as_u64(),Some(1|2)){return Err("Room mod metadata mismatch or unsupported API".into());}
    }
    if serde_json::to_vec(mods).map_err(|e|e.to_string())?.len()>MAX_ENCODED{return Err("Encoded room mod set is too large".into());}
    Ok(())
}
pub fn mode_ids(mods:&[ModPackage])->Vec<String>{
    let mut ids=Vec::new();
    for package in mods{if let Ok(v)=serde_json::from_str::<serde_json::Value>(&package.manifest){
        for op in v["content"].as_array().into_iter().flatten(){if op["op"]=="mode"{if let Some(id)=op["id"].as_str(){ids.push(id.to_owned());}}}
    }}
    ids.sort();ids.dedup();ids
}
#[cfg(test)]
mod tests{
    use super::*;
    fn package()->ModPackage{ModPackage::new(r#"{"api_version":1,"id":"example","name":"Example","version":"1"}"#.into()).unwrap()}
    #[test]
    fn packages_are_hashed_bounded_and_unique(){
        let p=package();validate(std::slice::from_ref(&p)).unwrap();
        assert!(validate(&[p.clone(),p.clone()]).is_err());
        let mut bad=p.clone();bad.manifest.push(' ');assert!(validate(&[bad]).is_err());
        let mut bad=p;bad.id="../../file".into();assert!(validate(&[bad]).is_err());
        assert!(ModPackage::new("x".repeat(25*1024)).is_err());
    }
    /// Listed art sizes that overflow a u64 sum are refused (they wrapped past the cap before).
    #[test]
    fn art_sizes_that_overflow_are_refused(){
        let m=r#"{"api_version":1,"id":"example","name":"Example","version":"1"}"#.to_string();
        let file=|p:&str,size:u64|AssetFile{path:p.into(),size,digest:"a".repeat(64)};
        let package=ModPackage::with_assets(m,vec![file("assets/robot/a.bin",1<<63),file("assets/robot/b.bin",1<<63)]);
        assert!(package.map_or(true,|p|validate(&[p]).is_err()));
    }
    #[test]
    fn art_paths_stay_inside_the_mods_assets(){
        for ok in ["assets/robot/meta.json","assets/robot/mesh_0.bin"]{assert!(asset_path_ok(ok));}
        for bad in ["robot/meta.json","assets/../x/y","assets/robot/..","assets/robot","assets/a/b/c","assets/C:/x","assets//x","assets/a\\b/c"]{assert!(!asset_path_ok(bad),"{bad}");}
        let m=r#"{"api_version":1,"id":"example","name":"Example","version":"1"}"#.to_string();
        let file=|p:&str|AssetFile{path:p.into(),size:3,digest:"a".repeat(64)};
        assert!(ModPackage::with_assets(m.clone(),vec![file("assets/robot/meta.json")]).is_ok());
        assert!(ModPackage::with_assets(m.clone(),vec![file("assets/robot/meta.json"),file("assets/robot/meta.json")]).is_err());
        assert!(ModPackage::with_assets(m,vec![file("../evil/x")]).is_err());
    }
    #[test]
    fn pictures_are_bounded_and_optional_on_the_wire(){
        let m=r#"{"api_version":1,"id":"example","name":"Example","version":"1"}"#.to_string();
        let file=|p:&str,size:u64|AssetFile{path:p.into(),size,digest:"b".repeat(64)};
        let p=ModPackage::with_files(m.clone(),Vec::new(),vec![file("icon.png",10),file("gallery/one.png",10)]).unwrap();
        assert_eq!(p.files().count(),2);
        assert_ne!(p.trust_key(),package().trust_key(),"pictures are part of the trust key");
        // A room without pictures is encoded as before, and an old room (no field) still reads.
        let plain=package();
        let json=serde_json::to_string(&plain).unwrap();
        assert!(!json.contains("images"));
        assert_eq!(serde_json::from_str::<ModPackage>(&json).unwrap(),plain);
        assert!(serde_json::to_string(&p).unwrap().contains("\"images\""));
        for bad in [vec![file("icon.jpg",1)],vec![file("../icon.png",1)],vec![file("a/../icon.png",1)],vec![file("NUL.png",1)],vec![file("icon.png",IMAGE_BYTES+1)],
            vec![file("icon.png",1),file("icon.png",1)],(0..=MAX_IMAGES).map(|i|file(&format!("g{i}.png"),1)).collect()]{
            assert!(ModPackage::with_files(m.clone(),Vec::new(),bad.clone()).is_err(),"{bad:?}");
        }
        for ok in ["icon.png","gallery/gallery1.png","art/shots/a-b_c.png"]{assert!(image_path_ok(ok),"{ok}");}
    }    #[test]
    fn a_mod_is_under_10_mib_in_all_but_a_room_may_hold_more_mods(){
        let m=r#"{"api_version":1,"id":"example","name":"Example","version":"1"}"#.to_string();
        let file=|p:&str,size:u64|AssetFile{path:p.into(),size,digest:"c".repeat(64)};
        let room=MAX_MOD_BYTES-1-m.len() as u64;
        assert!(ModPackage::with_assets(m.clone(),vec![file("assets/scripts/a.wasm",room)]).is_ok());
        assert_eq!(ModPackage::with_assets(m.clone(),vec![file("assets/scripts/a.wasm",room+1)]).unwrap_err(),MOD_TOO_BIG);
        // Art and pictures count together with the manifest.
        assert!(ModPackage::with_files(m.clone(),vec![file("assets/a/a.bin",room)],vec![file("icon.png",1)]).is_err());
        // The room's total (32 MiB of art) is a separate limit across mods.
        let mod_of=|id:&str,size:u64|ModPackage::with_assets(format!(r#"{{"api_version":1,"id":"{id}","name":"E","version":"1"}}"#),vec![file("assets/a/a.bin",size)]).unwrap();
        let nine=9*1024*1024;
        assert!(validate(&[mod_of("a",nine),mod_of("b",nine),mod_of("c",nine)]).is_ok());
        assert!(validate(&[mod_of("a",nine),mod_of("b",nine),mod_of("c",nine),mod_of("d",nine)]).is_err());
    }
}

#[cfg(test)]mod path_tests{
    use super::asset_path_ok;
    #[test]fn art_paths_refuse_windows_device_names_and_trailing_dots(){
        assert!(asset_path_ok("assets/tower/body.png"));
        for bad in ["assets/tower/CON","assets/tower/nul.json","assets/aux/x.png","assets/tower/a.","assets/tower/COM1.png","assets/lpt9/a.png","assets/tower/..","assets/../x"]{assert!(!asset_path_ok(bad),"{bad}");}
        assert!(asset_path_ok("assets/tower/COM10.png"),"only COM0-9 are devices");
    }
}
