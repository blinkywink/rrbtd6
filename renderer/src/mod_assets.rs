//! Author-owned baked models. Imported once; native meshes/animation run in-game.
use std::{path::{Path,PathBuf},collections::HashMap};

pub(crate) fn segments(key:&str)->Option<(&str,&str)>{
    let (owner,asset)=key.strip_prefix("mod:")?.split_once('/')?;
    let valid=|s:&str|!s.is_empty()&&s.len()<=64&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_');
    (valid(owner)&&valid(asset)).then_some((owner,asset))
}
pub(crate) fn valid_seg(s:&str)->bool{
    !s.is_empty()&&s.len()<=64&&s.chars().any(|c|c!='.')&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"._-".contains(&b))
}
/// Validate a `mod:<owner>/<rel>.png` sprite/icon key.
pub(crate) fn sprite_key_ok(key:&str)->bool{
    let Some((owner,rel))=key.strip_prefix("mod:").and_then(|s|s.split_once('/')) else{return false;};
    if !segments(&format!("mod:{owner}/ok")).is_some()||rel.is_empty()||rel.len()>128||rel.starts_with('/'){return false;}
    rel.split('/').all(valid_seg)
}
pub(crate) fn model(root:&Path,key:&str)->PathBuf{
    if let Some((owner,asset))=segments(key){return crate::modding::directory(root).join(owner).join("assets").join(asset);}
    if key.starts_with("mod:"){return root.join("models/__invalid_mod_asset");}
    root.join("models").join(key)
}
pub(crate) fn tier(root:&Path,base:&str,key:&str)->PathBuf{
    if key.starts_with("mod:"){model(root,key)}else{model(root,base).join("tiers").join(key)}
}
pub(crate) fn projectile(root:&Path,key:&str)->PathBuf{
    if key.starts_with("mod:"){model(root,key)}else{root.join("models/projectiles").join(key)}
}
pub(crate) fn extra(root:&Path,key:&str)->PathBuf{
    if key.starts_with("mod:"){model(root,key)}else{root.join("models").join("extra").join(key)}
}
/// Index names only at load/reload. Meshes and PNGs retain the normal lazy caches.
pub(crate) fn register(root:&Path,index:&mut HashMap<String,String>){
    index.retain(|k,_|!k.starts_with("mod:"));
    for owner in std::fs::read_dir(crate::modding::directory(root)).into_iter().flatten().flatten().take(256){
        for asset in std::fs::read_dir(owner.path().join("assets")).into_iter().flatten().flatten().take(256){
            let key=format!("mod:{}/{}",owner.file_name().to_string_lossy(),asset.file_name().to_string_lossy());
            if segments(&key).is_some()&&asset.path().join("meta.json").is_file(){index.insert(key.clone(),key);}
        }
    }
}
/// Index mod PNG icons/portraits under `mods/<owner>/assets/` as `mod:<owner>/<rel>` (with and without `.png`).
pub(crate) fn register_sprites(root:&Path,index:&mut HashMap<String,(PathBuf,[f32;4],f32)>){
    index.retain(|k,_|!k.starts_with("mod:"));
    fn walk(dir:&Path,rel_prefix:&str,owner:&str,depth:u8,out:&mut HashMap<String,(PathBuf,[f32;4],f32)>){
        if depth>3{return;}
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten().take(256){
            let name=entry.file_name().to_string_lossy().into_owned();
            if !valid_seg(&name){continue;}
            let rel=if rel_prefix.is_empty(){name.clone()}else{format!("{rel_prefix}/{name}")};
            if entry.file_type().is_ok_and(|t|t.is_dir()){
                walk(&entry.path(),&rel,owner,depth+1,out);
            }else if let Some(stem)=name.strip_suffix(".png"){
                let full=format!("mod:{owner}/{rel}");
                let no_ext=format!("mod:{owner}/{}",if rel_prefix.is_empty(){stem.to_owned()}else{format!("{rel_prefix}/{stem}")});
                out.insert(full,(entry.path(),[0.0;4],10.8));
                out.insert(no_ext,(entry.path(),[0.0;4],10.8));
            }
        }
    }
    for owner in std::fs::read_dir(crate::modding::directory(root)).into_iter().flatten().flatten().take(256){
        let oname=owner.file_name().to_string_lossy().into_owned();
        if segments(&format!("mod:{oname}/ok")).is_some(){
            walk(&owner.path().join("assets"),"",&oname,0,index);
        }
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn model_references_cannot_escape_the_author_assets_folder(){
        for bad in ["mod:../bad","mod:x/../../secret","mod:C:/bad","mod:x/a/b","mod:x/..","mod:/x"]{assert!(segments(bad).is_none());}
        assert_eq!(segments("mod:example/robot"),Some(("example","robot")));
        assert_eq!(model(Path::new("game/local_extracted"),"mod:example/robot"),Path::new("game/mods/example/assets/robot"));
        assert!(sprite_key_ok("mod:portal_monkey/icons/base.png"));
        assert!(!sprite_key_ok("mod:portal_monkey/../escape.png"));
    }
}
