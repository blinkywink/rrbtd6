//! The player's own profile picture and banner (docs/DEVIATIONS.md): a PNG or JPEG from a file
//! dialog, centre-cropped and resized to the size the game's own avatars (360x360) and banners
//! (1536x192) have, kept as a PNG of at most 64 KiB in the data folder (custom_avatar.png /
//! custom_banner.png) and in the picture cache by hash (rrbtd6_coop::pictures, which co-op fills
//! with the other players' too). A picture is a sprite named `cp_<hash>`, so it shows wherever an
//! avatar or banner name does.
use image::{imageops::FilterType,DynamicImage,GenericImageView};
use rrbtd6_coop::pictures;
use std::{cell::RefCell,collections::HashMap,path::{Path,PathBuf},sync::atomic::{AtomicBool,Ordering}};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Kind{Avatar,Banner}
impl Kind{
    /// The size of the game's own artwork (ProfileAvatarNN is 360x360, ProfileBannerN 1536x192).
    pub const fn size(self)->(u32,u32){match self{Kind::Avatar=>(360,360),Kind::Banner=>(1536,192)}}
    pub const fn file(self)->&'static str{match self{Kind::Avatar=>"custom_avatar.png",Kind::Banner=>"custom_banner.png"}}
    pub const fn default_name(self)->&'static str{match self{Kind::Avatar=>"ProfileAvatar01",Kind::Banner=>"BannerDefault"}}
}
/// The most a chosen file may be, and the most pixels it may decode to.
const MAX_INPUT:u64=48*1024*1024;
const MAX_PIXELS:u64=64_000_000;

/// The middle part of `(w,h)` with the aspect of `(tw,th)`: left, top, width, height.
pub fn crop_rect(w:u32,h:u32,tw:u32,th:u32)->(u32,u32,u32,u32){
    let (w,h,tw,th)=(w as u64,h as u64,tw as u64,th as u64);
    // The image is wider than the target (w/h > tw/th) when w*th > tw*h.
    let (cw,ch)=if w*th>tw*h{((h*tw/th).max(1),h)}else{(w,(w*th/tw).max(1))};
    (((w-cw)/2) as u32,((h-ch)/2) as u32,cw as u32,ch as u32)
}
/// Decodes a PNG or JPEG, crops its middle to the kind's aspect, resizes it to the exact size and
/// encodes a PNG of at most MAX_PICTURE bytes (fewer colours, then fewer pixels, until it fits).
pub fn process(bytes:&[u8],kind:Kind)->Result<Vec<u8>,String>{
    if bytes.len() as u64>MAX_INPUT{return Err("That file is too big".into());}
    let format=image::guess_format(bytes).map_err(|_|"Choose a PNG or JPEG picture")?;
    if !matches!(format,image::ImageFormat::Png|image::ImageFormat::Jpeg){return Err("Choose a PNG or JPEG picture".into());}
    let (w,h)=image::io::Reader::with_format(std::io::Cursor::new(bytes),format).into_dimensions().map_err(|_|"That picture can't be read")?;
    if w==0||h==0||w as u64*h as u64>MAX_PIXELS{return Err("That picture is too large".into());}
    let img=image::load_from_memory_with_format(bytes,format).map_err(|_|"That picture can't be read")?;
    let (tw,th)=kind.size();
    let (x,y,cw,ch)=crop_rect(w,h,tw,th);
    let full=img.crop_imm(x,y,cw,ch).resize_exact(tw,th,FilterType::Lanczos3);
    fit(&full)
}
/// A PNG of the picture within the limit: all colours at full size first, then coarser colours,
/// then smaller sizes (the game stretches the sprite into its slot, so a smaller one still fills it).
fn fit(full:&DynamicImage)->Result<Vec<u8>,String>{
    let alpha=full.to_rgba8().pixels().any(|p|p.0[3]!=255);
    let (tw,th)=full.dimensions();
    for scale in [1.0f32,0.75,0.5,0.35,0.25]{
        let (w,h)=(((tw as f32*scale) as u32).max(1),((th as f32*scale) as u32).max(1));
        let scaled=if scale==1.0{full.clone()}else{full.resize_exact(w,h,FilterType::Lanczos3)};
        for bits in [8u8,7,6,5,4,3]{
            let png=encode(&scaled,alpha,bits)?;
            if png.len()<=pictures::MAX_PICTURE{return Ok(png);}
        }
    }
    Err("That picture can't be made small enough".into())
}
fn encode(img:&DynamicImage,alpha:bool,bits:u8)->Result<Vec<u8>,String>{
    use image::codecs::png::{CompressionType,FilterType as Filter,PngEncoder};
    use image::ImageEncoder;
    let drop=8-bits;
    // Keeping the top `bits` of each channel (and filling the rest by repeating them) leaves
    // fewer distinct values, which PNG's filters and deflate shrink well.
    let q=|v:u8|if drop==0{v}else{let t=v>>drop;(t<<drop)|(t>>(bits.saturating_sub(drop)).min(7))};
    let mut out=Vec::new();let enc=PngEncoder::new_with_quality(&mut out,CompressionType::Best,Filter::Adaptive);
    if alpha{
        let mut rgba=img.to_rgba8();for p in rgba.pixels_mut(){for c in &mut p.0[..3]{*c=q(*c);}}
        enc.write_image(rgba.as_raw(),rgba.width(),rgba.height(),image::ColorType::Rgba8)
    }else{
        let mut rgb=img.to_rgb8();for p in rgb.pixels_mut(){for c in &mut p.0{*c=q(*c);}}
        enc.write_image(rgb.as_raw(),rgb.width(),rgb.height(),image::ColorType::Rgb8)
    }.map_err(|e|e.to_string())?;
    Ok(out)
}

// ---- the sprites: `cp_<hash>` names resolve to files in the picture cache ----
thread_local!{static FILES:RefCell<HashMap<String,PathBuf>>=Default::default();}
/// The sprite library's lookup (ui.rs): a custom picture's file, when it is held.
pub(crate) fn lookup(name:&str)->Option<(PathBuf,[f32;4],f32)>{
    if !pictures::is_sprite_name(name){return None;}
    FILES.with(|f|f.borrow().get(name).map(|p|(p.clone(),[0.0;4],10.8)))
}
/// Makes a cached picture a sprite.
pub fn register(root:&Path,digest:&str){
    if let Some(path)=pictures::cache_path(root,digest){FILES.with(|f|{f.borrow_mut().insert(pictures::sprite_name(digest),path);});}
}
/// At start: the player's own picture files go into the cache, and every cached picture is a sprite.
pub fn init(root:&Path){
    for kind in [Kind::Avatar,Kind::Banner]{
        if let Ok(bytes)=std::fs::read(root.join(kind.file())){let _=pictures::cache_put(root,&bytes);}
    }
    for digest in pictures::cache_list(root){register(root,&digest);}
}
/// Saves the player's chosen picture: the data folder's copy, the cache's, and the sprite. The hash.
pub fn save_own(root:&Path,kind:Kind,png:&[u8])->Result<String,String>{
    let digest=pictures::cache_put(root,png)?;
    let file=root.join(kind.file());let temporary=file.with_extension("tmp");
    std::fs::write(&temporary,png).and_then(|_|std::fs::rename(&temporary,&file)).map_err(|e|e.to_string())?;
    register(root,&digest);Ok(digest)
}

// ---- other players' pictures ----
static SHOW_OTHERS:AtomicBool=AtomicBool::new(true);
/// Advanced > Show Other Players' Custom Pictures.
pub fn set_show_others(on:bool){SHOW_OTHERS.store(on,Ordering::Relaxed);}
/// The avatar / banner name to draw for a player: another player's custom picture shows the
/// default art instead when the setting is off. (This player's own always shows.)
pub fn shown<'a>(name:&'a str,mine:bool,kind:Kind)->&'a str{shown_with(SHOW_OTHERS.load(Ordering::Relaxed),name,mine,kind)}
fn shown_with<'a>(show_others:bool,name:&'a str,mine:bool,kind:Kind)->&'a str{
    if !mine&&pictures::is_sprite_name(name)&&!show_others{kind.default_name()}else{name}
}

// ---- the file dialog: the system's own, called directly ----
/// Windows: GetOpenFileNameW (comdlg32), parented to the game's window, on the worker thread.
#[cfg(windows)]
mod native{
    use std::{ffi::c_void,path::PathBuf};
    #[repr(C)] struct OpenFileName{
        size:u32,owner:isize,instance:isize,filter:*const u16,custom_filter:*mut u16,max_custom:u32,filter_index:u32,
        file:*mut u16,max_file:u32,file_title:*mut u16,max_title:u32,initial_dir:*const u16,title:*const u16,
        flags:u32,file_offset:u16,file_extension:u16,def_ext:*const u16,cust_data:isize,hook:isize,template:*const u16,
        reserved:*mut c_void,reserved_dword:u32,flags_ex:u32}
    #[link(name="comdlg32")] unsafe extern "system"{fn GetOpenFileNameW(o:*mut OpenFileName)->i32;}
    #[link(name="user32")] unsafe extern "system"{fn GetForegroundWindow()->isize;}
    /// The window in front (the game's, when its player just clicked): take it on the main thread.
    pub fn owner()->isize{unsafe{GetForegroundWindow()}}
    pub fn pick(owner:isize)->Option<PathBuf>{
        let wide=|s:&str|s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        // "Pictures\0*.png;*.jpg;*.jpeg\0\0"
        let filter:Vec<u16>="Pictures (*.png;*.jpg;*.jpeg)\0*.png;*.jpg;*.jpeg\0\0".encode_utf16().collect();
        let title=wide("Choose a picture");let mut file=vec![0u16;32768];
        let mut o=OpenFileName{size:std::mem::size_of::<OpenFileName>() as u32,owner,instance:0,filter:filter.as_ptr(),custom_filter:std::ptr::null_mut(),max_custom:0,filter_index:1,
            file:file.as_mut_ptr(),max_file:file.len() as u32,file_title:std::ptr::null_mut(),max_title:0,initial_dir:std::ptr::null(),title:title.as_ptr(),
            // OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | OFN_FILEMUSTEXIST | OFN_EXPLORER
            flags:0x8|0x800|0x1000|0x80000,file_offset:0,file_extension:0,def_ext:std::ptr::null(),cust_data:0,hook:0,template:std::ptr::null(),
            reserved:std::ptr::null_mut(),reserved_dword:0,flags_ex:0};
        if unsafe{GetOpenFileNameW(&mut o)}==0{return None;}
        let n=file.iter().position(|&c|c==0).unwrap_or(0);
        (n>0).then(||PathBuf::from(String::from_utf16_lossy(&file[..n])))
    }
}
/// macOS: NSOpenPanel, which AppKit only allows on the main thread (the game stands still while it is open).
#[cfg(target_os="macos")]
mod native{
    use objc::{class,msg_send,runtime::{Object,BOOL,NO,YES},sel,sel_impl};
    use std::{ffi::{CStr,CString},os::raw::c_char,path::PathBuf};
    pub fn pick_on_main_thread()->Option<PathBuf>{
        unsafe{
            let string=|s:&str|{let c=CString::new(s).unwrap();let o:*mut Object=msg_send![class!(NSString),stringWithUTF8String:c.as_ptr()];o};
            let types:Vec<*mut Object>=["png","jpg","jpeg"].iter().map(|t|string(t)).collect();
            let array:*mut Object=msg_send![class!(NSArray),arrayWithObjects:types.as_ptr() count:types.len()];
            let panel:*mut Object=msg_send![class!(NSOpenPanel),openPanel];
            let _:()=msg_send![panel,setCanChooseFiles:YES];
            let _:()=msg_send![panel,setCanChooseDirectories:NO];
            let _:()=msg_send![panel,setAllowsMultipleSelection:NO as BOOL];
            let _:()=msg_send![panel,setAllowedFileTypes:array];
            let _:()=msg_send![panel,setMessage:string("Choose a picture")];
            // NSModalResponseOK
            let response:isize=msg_send![panel,runModal];
            if response!=1{return None;}
            let url:*mut Object=msg_send![panel,URL];if url.is_null(){return None;}
            let path:*mut Object=msg_send![url,path];if path.is_null(){return None;}
            let c:*const c_char=msg_send![path,UTF8String];if c.is_null(){return None;}
            Some(PathBuf::from(CStr::from_ptr(c).to_string_lossy().into_owned()))
        }
    }
}
/// Linux and others: zenity or kdialog when installed (no D-Bus library is in the build for the
/// desktop portal's FileChooser).
#[cfg(not(any(windows,target_os="macos")))]
mod native{
    use std::path::PathBuf;
    pub fn pick()->Option<PathBuf>{
        let run=|cmd:&mut std::process::Command|cmd.output().ok().filter(|o|o.status.success())
            .map(|o|String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|p|!p.is_empty()).map(PathBuf::from);
        run(std::process::Command::new("zenity").args(["--file-selection","--title","Choose a picture","--file-filter=Pictures | *.png *.jpg *.jpeg"]))
            .or_else(||run(std::process::Command::new("kdialog").args(["--getopenfilename",".","*.png *.jpg *.jpeg|Pictures"])))
    }
}
/// A picture being chosen: the dialog (and the resizing) run on a worker thread, so the game keeps drawing
/// (macOS: the panel is on the main thread, as AppKit needs, the resizing on the worker).
pub struct Job{pub kind:Kind,rx:std::sync::mpsc::Receiver<Result<Option<Vec<u8>>,String>>}
impl Job{
    pub fn start(kind:Kind)->Self{
        let (tx,rx)=std::sync::mpsc::channel();
        #[cfg(windows)] let owner=native::owner();
        #[cfg(target_os="macos")] let picked=native::pick_on_main_thread();
        std::thread::spawn(move||{
            let result=(||{
                #[cfg(windows)] let picked=native::pick(owner);
                #[cfg(target_os="macos")] let picked=picked;
                #[cfg(not(any(windows,target_os="macos")))] let picked=native::pick();
                let Some(path)=picked else{return Ok(None)};
                if std::fs::metadata(&path).map_err(|_|"That file can't be read")?.len()>MAX_INPUT{return Err("That file is too big".to_owned());}
                let bytes=std::fs::read(&path).map_err(|_|"That file can't be read")?;
                process(&bytes,kind).map(Some)
            })();
            let _=tx.send(result);
        });
        Self{kind,rx}
    }
    /// The finished picture (Ok(None): cancelled), once there is one.
    pub fn poll(&self)->Option<Result<Option<Vec<u8>>,String>>{self.rx.try_recv().ok()}
}

#[cfg(test)]
mod tests{
    use super::*;
    use image::{ImageBuffer,Rgb};
    fn png_of(img:&ImageBuffer<Rgb<u8>,Vec<u8>>)->Vec<u8>{let mut o=Vec::new();img.write_to(&mut std::io::Cursor::new(&mut o),image::ImageFormat::Png).unwrap();o}
    fn decode(b:&[u8])->image::RgbImage{image::load_from_memory(b).unwrap().to_rgb8()}
    #[test] fn crop_takes_the_middle_with_the_targets_aspect(){
        assert_eq!(crop_rect(200,100,360,360),(50,0,100,100));
        assert_eq!(crop_rect(100,200,360,360),(0,50,100,100));
        assert_eq!(crop_rect(1536,192,1536,192),(0,0,1536,192));
        assert_eq!(crop_rect(800,800,1536,192),(0,350,800,100));
        assert_eq!(crop_rect(3000,100,1536,192),(1100,0,800,100));
    }
    #[test] fn avatar_is_the_centre_resized_to_360(){
        // Green sides, a red square in the middle: a centre crop is all red, a stretch isn't.
        let img=ImageBuffer::from_fn(200,100,|x,_|if (50..150).contains(&x){Rgb([200u8,0,0])}else{Rgb([0,200,0])});
        let out=decode(&process(&png_of(&img),Kind::Avatar).unwrap());
        assert_eq!(out.dimensions(),(360,360));
        for (x,y) in [(0,0),(359,0),(0,359),(359,359),(180,180)]{let p=out.get_pixel(x,y).0;assert!(p[0]>150&&p[1]<60,"{x},{y} {p:?}");}
    }
    #[test] fn banner_is_the_middle_band_at_1536x192(){
        let img=ImageBuffer::from_fn(400,400,|_,y|if (150..250).contains(&y){Rgb([0u8,0,220])}else{Rgb([220,0,0])});
        let out=decode(&process(&png_of(&img),Kind::Banner).unwrap());
        assert_eq!(out.dimensions(),(1536,192));
        for (x,y) in [(0,0),(1535,0),(0,191),(768,96)]{let p=out.get_pixel(x,y).0;assert!(p[2]>150&&p[0]<60,"{x},{y} {p:?}");}
    }
    #[test] fn a_noisy_picture_still_fits_64_kib(){
        let mut s=12345u32;
        let noise=|s:&mut u32|{*s=s.wrapping_mul(1664525).wrapping_add(1013904223);(*s>>24) as u8};
        for (w,h,kind) in [(1200,900,Kind::Avatar),(2000,700,Kind::Banner)]{
            let img=ImageBuffer::from_fn(w,h,|_,_|Rgb([noise(&mut s),noise(&mut s),noise(&mut s)]));
            let out=process(&png_of(&img),kind).unwrap();
            assert!(out.len()<=pictures::MAX_PICTURE,"{} bytes",out.len());
            assert!(pictures::valid_bytes(&out));let d=decode(&out);let (tw,th)=kind.size();
            // Smaller than the game's size when it had to be, in the same shape.
            assert!(d.width()<=tw&&d.height()<=th&&d.width()*th/tw.max(1)>=d.height()-2);
        }
    }
    #[test] fn a_plain_picture_keeps_the_exact_size_and_jpeg_works(){
        let flat=ImageBuffer::from_pixel(360,360,Rgb([10u8,120,200]));
        assert_eq!(decode(&process(&png_of(&flat),Kind::Avatar).unwrap()).dimensions(),(360,360));
        let mut jpeg=Vec::new();DynamicImage::ImageRgb8(flat).write_to(&mut std::io::Cursor::new(&mut jpeg),image::ImageFormat::Jpeg).unwrap();
        assert_eq!(decode(&process(&jpeg,Kind::Banner).unwrap()).dimensions(),(1536,192));
    }
    #[test] fn other_files_are_refused(){
        assert!(process(b"not a picture",Kind::Avatar).is_err());
        assert!(process(b"GIF89a\x01\x00\x01\x00\x00\x00\x00;",Kind::Avatar).is_err());
        assert!(process(&[],Kind::Banner).is_err());
    }
    #[test] fn others_pictures_follow_the_setting_and_mine_always_show(){
        let name=pictures::sprite_name(&pictures::digest(b"a"));
        assert_eq!(shown_with(true,&name,false,Kind::Avatar),name);
        assert_eq!(shown_with(false,&name,false,Kind::Avatar),"ProfileAvatar01");assert_eq!(shown_with(false,&name,false,Kind::Banner),"BannerDefault");
        assert_eq!(shown_with(false,&name,true,Kind::Avatar),name);assert_eq!(shown_with(false,"ProfileAvatar07",false,Kind::Avatar),"ProfileAvatar07");
    }
    #[test] fn saved_pictures_become_sprites_by_hash(){
        let root=std::env::temp_dir().join(format!("rrbtd6-custom-picture-{}",std::process::id()));let _=std::fs::remove_dir_all(&root);std::fs::create_dir_all(&root).unwrap();
        let png=process(&png_of(&ImageBuffer::from_pixel(10,10,Rgb([1u8,2,3]))),Kind::Avatar).unwrap();
        let d=save_own(&root,Kind::Avatar,&png).unwrap();
        assert_eq!(std::fs::read(root.join("custom_avatar.png")).unwrap(),png);
        assert!(lookup(&pictures::sprite_name(&d)).is_some()&&lookup("cp_00000000000000000000000000000000").is_none());
        let _=std::fs::remove_dir_all(&root);
    }
}
