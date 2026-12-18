//! The player's own profile picture and banner (docs/DEVIATIONS.md): a PNG or JPEG from a file
//! dialog, centre-cropped and resized to the size the game's own avatars (360x360) and banners
//! (1536x192) have, kept as a PNG of at most 64 KiB in the data folder (custom_avatar.png /
//! custom_banner.png) and in the picture cache by hash (rrbtd6_coop::pictures, which co-op fills
//! with the other players' too). A picture is a sprite named `cp_<hash>`, so it shows wherever an
//! avatar or banner name does.
use image::{imageops::FilterType,DynamicImage,GenericImageView};
use rrbtd6_coop::pictures;
use std::{collections::HashMap,path::{Path,PathBuf},sync::{atomic::{AtomicBool,Ordering},Mutex}};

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
    // Linux also takes WebP (its file dialog offers it; the build has image's WebP decoder there).
    #[cfg(target_os="linux")] const KINDS:&str="Choose a PNG, JPEG or WebP picture";
    #[cfg(not(target_os="linux"))] const KINDS:&str="Choose a PNG or JPEG picture";
    let format=image::guess_format(bytes).map_err(|_|KINDS)?;
    let accepted=matches!(format,image::ImageFormat::Png|image::ImageFormat::Jpeg)||(cfg!(target_os="linux")&&format==image::ImageFormat::WebP);
    if !accepted{return Err(KINDS.into());}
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
// (Not thread-local: the sprite index is built, and `init` run, on a loading worker, but looked up on the main thread.)
static FILES:Mutex<Option<HashMap<String,PathBuf>>>=Mutex::new(None);
fn files<R>(f:impl FnOnce(&mut HashMap<String,PathBuf>)->R)->R{f(FILES.lock().unwrap_or_else(|e|e.into_inner()).get_or_insert_with(Default::default))}
/// The sprite library's lookup (ui.rs): a custom picture's file, when it is held.
pub(crate) fn lookup(name:&str)->Option<(PathBuf,[f32;4],f32)>{
    if !pictures::is_sprite_name(name){return None;}
    files(|f|f.get(name).map(|p|(p.clone(),[0.0;4],10.8)))
}
/// Makes a cached picture a sprite.
pub fn register(root:&Path,digest:&str){
    if let Some(path)=pictures::cache_path(root,digest){files(|f|{f.insert(pictures::sprite_name(digest),path);});}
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
    #[link(name="comdlg32")] unsafe extern "system"{fn GetOpenFileNameW(o:*mut OpenFileName)->i32;fn CommDlgExtendedError()->u32;}
    #[link(name="user32")] unsafe extern "system"{
        fn GetForegroundWindow()->isize;fn GetParent(h:isize)->isize;fn SetForegroundWindow(h:isize)->i32;fn BringWindowToTop(h:isize)->i32;
        fn ShowCursor(show:i32)->i32;fn SetCursor(c:isize)->isize;fn LoadCursorW(instance:isize,name:usize)->isize;
    }
    /// The game's own window (not whatever is in front at the moment): the dialog's owner.
    pub fn owner()->isize{
        let hwnd=macroquad::miniquad::window::raw_hwnd();
        if hwnd!=0{hwnd}else{unsafe{GetForegroundWindow()}}
    }
    /// The dialog's hook: when it opens, it takes the foreground and the arrow cursor shows (the game hides the system's).
    unsafe extern "system" fn hook(dialog:isize,message:u32,_w:usize,_l:isize)->usize{
        // WM_INITDIALOG: `dialog` is the Explorer-style template's child; its parent is the dialog window.
        if message==0x110{unsafe{
            let top=GetParent(dialog);let top=if top!=0{top}else{dialog};
            BringWindowToTop(top);SetForegroundWindow(top);
            ShowCursor(1);
            SetCursor(LoadCursorW(0,32512));// IDC_ARROW
        }}
        0
    }
    pub fn pick(owner:isize)->Option<PathBuf>{
        let wide=|s:&str|s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        // "Pictures\0*.png;*.jpg;*.jpeg\0\0"
        let filter:Vec<u16>="Pictures (*.png;*.jpg;*.jpeg)\0*.png;*.jpg;*.jpeg\0\0".encode_utf16().collect();
        let title=wide("Choose a picture");let mut file=vec![0u16;32768];
        let mut o=OpenFileName{size:std::mem::size_of::<OpenFileName>() as u32,owner,instance:0,filter:filter.as_ptr(),custom_filter:std::ptr::null_mut(),max_custom:0,filter_index:1,
            file:file.as_mut_ptr(),max_file:file.len() as u32,file_title:std::ptr::null_mut(),max_title:0,initial_dir:std::ptr::null(),title:title.as_ptr(),
            // OFN_NOCHANGEDIR | OFN_ENABLEHOOK | OFN_PATHMUSTEXIST | OFN_FILEMUSTEXIST | OFN_EXPLORER
            flags:0x8|0x20|0x800|0x1000|0x80000,file_offset:0,file_extension:0,def_ext:std::ptr::null(),cust_data:0,hook:hook as *const () as usize as isize,template:std::ptr::null(),
            reserved:std::ptr::null_mut(),reserved_dword:0,flags_ex:0};
        let ok=unsafe{GetOpenFileNameW(&mut o)};
        // (Give back the cursor count the hook raised on this thread, if the dialog opened at all.)
        if ok!=0||unsafe{CommDlgExtendedError()}==0{unsafe{ShowCursor(0);}}
        if ok==0{return None;}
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
            // The panel comes to the front of the game's window, with the system cursor.
            let app:*mut Object=msg_send![class!(NSApplication),sharedApplication];
            let _:()=msg_send![app,activateIgnoringOtherApps:YES];
            let panel:*mut Object=msg_send![class!(NSOpenPanel),openPanel];
            let _:()=msg_send![panel,makeKeyAndOrderFront:std::ptr::null_mut::<Object>()];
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
/// Linux: the desktop portal's own file chooser (org.freedesktop.portal.FileChooser.OpenFile over
/// D-Bus: the GTK, KDE or other dialog the desktop has, with no helper program to start). All of
/// it runs on the picker's worker thread, so the game keeps drawing while the dialog is open.
#[cfg(target_os="linux")]
mod portal{
    use std::{collections::HashMap,future::poll_fn,path::PathBuf,pin::Pin,sync::atomic::{AtomicU32,Ordering},time::Duration};
    use zbus::{export::futures_core::Stream,message::Type,MatchRule,MessageStream,OwnedObjectPath,OwnedVariant,Variant};
    const SERVICE:&str="org.freedesktop.portal.Desktop";
    /// A dialog's `file://` URI as a path: an empty or `localhost` host, and every `%XX` decoded
    /// to its byte (a path is bytes on Linux, not always UTF-8). None for anything else.
    pub fn uri_to_path(uri:&str)->Option<PathBuf>{
        use std::os::unix::ffi::OsStringExt;
        let rest=uri.get(..5).filter(|scheme|scheme.eq_ignore_ascii_case("file:")).map(|_|&uri[5..])?;
        // file:///path and file://localhost/path (RFC 8089), and the short file:/path.
        let path=match rest.strip_prefix("//"){
            Some(after)=>{let slash=after.find('/')?;let host=&after[..slash];
                if !(host.is_empty()||host.eq_ignore_ascii_case("localhost")){return None;}
                &after[slash..]}
            None=>rest,
        };
        if !path.starts_with('/'){return None;}
        let (raw,mut bytes,mut i)=(path.as_bytes(),Vec::with_capacity(path.len()),0);
        let hex=|b:u8|(b as char).to_digit(16).map(|d|d as u8);
        while i<raw.len(){
            if raw[i]==b'%'{bytes.push(hex(*raw.get(i+1)?)?<<4|hex(*raw.get(i+2)?)?);i+=3;}
            else{bytes.push(raw[i]);i+=1;}
        }
        if bytes.contains(&0){return None;}
        Some(PathBuf::from(std::ffi::OsString::from_vec(bytes)))
    }
    /// The request object's path the portal will use for this caller and token (portal 0.9+), so
    /// the Response signal is subscribed to before the call and can't be missed.
    fn request_path(unique_name:&str,token:&str)->String{
        format!("/org/freedesktop/portal/desktop/request/{}/{token}",unique_name.trim_start_matches(':').replace('.',"_"))
    }
    async fn responses(bus:&zbus::Connection,path:&str)->zbus::Result<MessageStream>{
        let rule=MatchRule::builder().msg_type(Type::Signal).sender(SERVICE).interface("org.freedesktop.portal.Request").member("Response").path(path).build()?;
        MessageStream::for_match_rule(rule,bus,None).await
    }
    /// Ok(Some): the chosen file. Ok(None): the player closed the dialog. Err: no session bus or no
    /// portal on this system, or the call failed (the caller then tries zenity and kdialog).
    pub fn pick(title:&str,extensions:&[&str],mime_types:&[&str])->Result<Option<PathBuf>,String>{
        zbus::block_on(open_file(title,extensions,mime_types)).map_err(|e|e.to_string())
    }
    async fn open_file(title:&str,extensions:&[&str],mime_types:&[&str])->zbus::Result<Option<PathBuf>>{
        static NEXT:AtomicU32=AtomicU32::new(0);
        // The timeout is for the calls (the bus starting a stuck portal service), not for the
        // dialog: that is awaited below for as long as the player keeps it open.
        let bus=zbus::connection::Builder::session().method_timeout(Duration::from_secs(30)).build().await?;
        let unique=bus.unique_name().map(|n|n.to_string()).unwrap_or_default();
        let token=format!("rusttd6_{}_{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed));
        let expected=request_path(&unique,&token);
        let mut stream=responses(&bus,&expected).await?;
        // One filter, "Pictures": (0, glob) and (1, MIME type) entries; the MIME types also match
        // files whose extension is in capitals.
        let patterns:Vec<(u32,String)>=extensions.iter().map(|e|(0,format!("*.{e}"))).chain(mime_types.iter().map(|m|(1,m.to_string()))).collect();
        let filter=("Pictures".to_owned(),patterns);
        let mut options:HashMap<&str,Variant<'_>>=HashMap::new();
        options.insert("handle_token",Variant::from(token.as_str()));
        options.insert("multiple",Variant::from(false));
        options.insert("directory",Variant::from(false));
        options.insert("modal",Variant::from(true));
        options.insert("filters",Variant::from(vec![filter.clone()]));
        options.insert("current_filter",Variant::from(filter));
        // No parent window handle (""): the dialog is a window of its own.
        let reply=bus.call_method(Some(SERVICE),"/org/freedesktop/portal/desktop",Some("org.freedesktop.portal.FileChooser"),"OpenFile",&("",title,options)).await?;
        let handle:OwnedObjectPath=reply.body().deserialize()?;
        // Portals older than 0.9 make up the path themselves: listen on the one they returned.
        if handle.as_str()!=expected{stream=responses(&bus,handle.as_str()).await?;}
        let failed=|text:&str|zbus::Error::Failure(text.to_owned());
        loop{
            let message=poll_fn(|cx|Pin::new(&mut stream).poll_next(cx)).await.ok_or_else(||failed("the portal's connection closed"))??;
            let (code,results):(u32,HashMap<String,OwnedVariant>)=message.body().deserialize()?;
            return match code{
                0=>{let Some(uris)=results.get("uris") else{return Ok(None)};
                    let uris:Vec<String>=uris.try_clone()?.try_into()?;
                    match uris.first(){None=>Ok(None),Some(uri)=>uri_to_path(uri).map(Some).ok_or_else(||failed("the portal returned something other than a local file"))}}
                // 1: the player pressed Cancel. 2 ("ended in some other way"): the GTK portal's answer
                // to Escape and to the window's close button. Neither is a reason to open zenity next.
                _=>Ok(None),
            };
        }
    }
    #[cfg(test)]
    mod tests{
        use super::*;
        use std::path::Path;
        #[test] fn file_uris_become_paths(){
            assert_eq!(uri_to_path("file:///home/me/Pictures/monkey.png").as_deref(),Some(Path::new("/home/me/Pictures/monkey.png")));
            assert_eq!(uri_to_path("file://localhost/tmp/a.jpg").as_deref(),Some(Path::new("/tmp/a.jpg")));
            assert_eq!(uri_to_path("FILE:///tmp/a.jpg").as_deref(),Some(Path::new("/tmp/a.jpg")));
            assert_eq!(uri_to_path("file:/tmp/a.jpg").as_deref(),Some(Path::new("/tmp/a.jpg")));
        }
        #[test] fn spaces_and_percent_encoding_are_decoded(){
            assert_eq!(uri_to_path("file:///home/me/My%20Pictures/dart%20monkey.png").as_deref(),Some(Path::new("/home/me/My Pictures/dart monkey.png")));
            // A space left as it is (some dialogs don't encode it) stays a space.
            assert_eq!(uri_to_path("file:///home/me/My Pictures/a.png").as_deref(),Some(Path::new("/home/me/My Pictures/a.png")));
            // "%" itself, "#" and "?" in a file name, and both cases of hex digit.
            assert_eq!(uri_to_path("file:///tmp/100%25%20%23%3f.png").as_deref(),Some(Path::new("/tmp/100% #?.png")));
            // UTF-8 (é, 猿) arrives as its bytes.
            assert_eq!(uri_to_path("file:///tmp/caf%C3%A9/%E7%8C%BF.webp").as_deref(),Some(Path::new("/tmp/café/猿.webp")));
            // A plus is a plus (that is form encoding, not URIs), and "%2F" is a slash.
            assert_eq!(uri_to_path("file:///tmp/a+b%2Fc.png").as_deref(),Some(Path::new("/tmp/a+b/c.png")));
        }
        #[test] fn bytes_that_are_not_utf8_are_kept(){
            use std::os::unix::ffi::OsStrExt;
            assert_eq!(uri_to_path("file:///tmp/%FF%fe.png").unwrap().as_os_str().as_bytes(),b"/tmp/\xff\xfe.png");
        }
        #[test] fn other_uris_are_refused(){
            for uri in ["","/tmp/a.png","http://example.com/a.png","file://","file://otherhost/tmp/a.png","file:tmp/a.png",
                "file:///tmp/a%2","file:///tmp/a%zz.png","file:///tmp/a%00.png","file:///tmp/%"]{
                assert_eq!(uri_to_path(uri),None,"{uri:?}");
            }
        }
        /// By hand, on a Linux desktop: `cargo test -p btd6-game portal_dialog_by_hand -- --ignored --nocapture`
        /// opens the real dialog and prints what came back (the path, None for Cancel, or the error
        /// that would send the game on to zenity).
        #[test] #[ignore] fn portal_dialog_by_hand(){
            println!("{:?}",pick("Choose a picture",&["png","jpg","jpeg","webp"],&["image/png","image/jpeg","image/webp"]));
        }
        #[test] fn the_request_path_follows_the_portal_rule(){
            assert_eq!(request_path(":1.42","rusttd6_7_0"),"/org/freedesktop/portal/desktop/request/1_42/rusttd6_7_0");
        }
    }
}
/// Linux: the desktop portal first, then zenity, then kdialog (the two helper programs are slow to
/// start and missing on many systems, but they are what worked before the portal was used).
/// Other systems (the BSDs): zenity, then kdialog.
#[cfg(not(any(windows,target_os="macos")))]
mod native{
    use std::path::PathBuf;
    const TITLE:&str="Choose a picture";
    #[cfg(target_os="linux")] const EXTENSIONS:&[&str]=&["png","jpg","jpeg","webp"];
    #[cfg(not(target_os="linux"))] const EXTENSIONS:&[&str]=&["png","jpg","jpeg"];
    pub fn pick()->Option<PathBuf>{
        #[cfg(target_os="linux")]
        match super::portal::pick(TITLE,EXTENSIONS,&["image/png","image/jpeg","image/webp"]){
            Ok(picked)=>return picked,
            Err(e)=>eprintln!("picture chooser: no desktop portal ({e}); trying zenity, then kdialog"),
        }
        let globs=EXTENSIONS.iter().map(|e|format!("*.{e}")).collect::<Vec<_>>().join(" ");
        let run=|cmd:&mut std::process::Command|cmd.output().ok().filter(|o|o.status.success())
            .map(|o|String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|p|!p.is_empty()).map(PathBuf::from);
        run(std::process::Command::new("zenity").args(["--file-selection","--title",TITLE,&format!("--file-filter=Pictures | {globs}")]))
            .or_else(||run(std::process::Command::new("kdialog").args(["--getopenfilename",".",&format!("{globs}|Pictures")])))
    }
}
/// A picture being chosen: the dialog (and the resizing) run on a worker thread, so the game keeps drawing
/// (macOS: the panel is on the main thread, as AppKit needs, the resizing on the worker).
pub struct Job{pub kind:Kind,rx:std::sync::mpsc::Receiver<Result<Option<Vec<u8>>,String>>}
impl Job{
    pub fn start(kind:Kind)->Self{
        let (tx,rx)=std::sync::mpsc::channel();
        // The game draws its own cursor and hides the system's: the dialog needs the system's.
        macroquad::input::show_mouse(true);
        #[cfg(windows)] let owner=native::owner();
        #[cfg(target_os="macos")] let picked=native::pick_on_main_thread();
        #[cfg(target_os="macos")] macroquad::input::show_mouse(false);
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
    pub fn poll(&self)->Option<Result<Option<Vec<u8>>,String>>{
        let result=self.rx.try_recv().ok()?;
        // The dialog is closed: the game's own cursor again (macOS restored it as the panel closed).
        #[cfg(not(target_os="macos"))] macroquad::input::show_mouse(false);
        Some(result)
    }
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
    /// Linux only (the portal's filter offers .webp there): a 400x300 red lossless WebP (cwebp).
    #[cfg(target_os="linux")]
    #[test] fn webp_works_on_linux(){
        let webp:&[u8]=b"\x52\x49\x46\x46\x26\x00\x00\x00\x57\x45\x42\x50\x56\x50\x38\x4c\x1a\x00\x00\x00\x2f\x8f\xc1\x4a\x00\x07\x10\xfd\x8f\xfe\x07\x04\x24\x49\xff\xff\x93\x11\xfd\xcf\xf8\xcf\x7f\xfe\x9f\x29";
        let out=decode(&process(webp,Kind::Avatar).unwrap());
        assert_eq!(out.dimensions(),(360,360));let p=out.get_pixel(180,180).0;assert!(p[0]>200&&p[1]<40&&p[2]<40,"{p:?}");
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
