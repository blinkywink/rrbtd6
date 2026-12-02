//! Native menu widgets for the client's content and event-script catalogue.
use crate::{modding::{self,Catalog,SandboxRules,SandboxSettings,Overrides},uitree::Node};
use macroquad::prelude::*;
use std::{collections::HashSet,path::{Path,PathBuf}};
// (58.0 dropped CreateChallengeIcon from MainMenuUiAtlas; its blueprint-and-pen
// EditChallengeIcon, the same round home-button art, is in 57.4 and 58.0.)
const MODS_BUTTON_SPRITE:&str="MainMenuUiAtlas/EditChallengeIcon";
const BASE:&str="Canvas/JukeboxScreen";
const LIST:&str="Canvas/JukeboxScreen/AvailableTracks/Scroll/Container/Content";
const DETAILS:&str="Canvas/JukeboxScreen/Playlist/Scroll/Container/Content";
const TOOLS:&str="Canvas/JukeboxScreen/AvailableTracks/BrowserTools";
const FOOTER:&str="Canvas/JukeboxScreen/TrackPlayer";
// The screen's design (canvas units around the canvas centre, y up), which `fit_scale` scales to
// the canvas: the panel (JukeboxBg), a header row (Open Mods Folder, the title, Reload Mods), the
// list and details panes side by side, and a status strip under them.
const PANEL:Vec2=Vec2::new(3900.0,2150.0);
const HEADER_Y:f32=975.0;
const PANES_TOP:f32=860.0;
const PANE_H:f32=1785.0;
const LIST_PANE:(f32,f32)=(-1900.0,-300.0);
const DETAILS_PANE:(f32,f32)=(-250.0,1900.0);
const FOOTER_Y:f32=-1000.0;
/// A pane's title strip, the gap between a pane's scroll view and its edges.
const TITLE_H:f32=125.0;
const SCROLL_INSET:f32=30.0;
/// The list's search box over its four filter buttons.
const TOOLBAR_H:f32=245.0;
/// Height taken from the bottom of the details list for the Enable All / Disable All buttons.
const BULK_STRIP:f32=180.0;
const BULK:[(&str,&str,f32);2]=[("EnableAll","Enable All",-1.0),("DisableAll","Disable All",1.0)];
/// List rows and the details' blocks (the scroll views' widths less a margin).
const ROW_W:f32=LIST_PANE.1-LIST_PANE.0-2.0*SCROLL_INSET-20.0;
const ROW_H:f32=230.0;
const DW:f32=DETAILS_PANE.1-DETAILS_PANE.0-2.0*SCROLL_INSET-80.0;
/// Canvas kept clear above the panel (the CommonPanel's back button) and at the other edges.
const TOP_RESERVE:f32=290.0;
const EDGE:f32=50.0;
/// Screen units per design unit for a canvas (canvas units): the panel as large as fits.
pub(super) fn fit_scale(canvas:Vec2)->f32{
    ((canvas.x-2.0*EDGE)/PANEL.x).min((canvas.y-TOP_RESERVE-EDGE)/PANEL.y).max(0.1)
}
/// Lines `text` takes wrapped at `per_line` characters (words kept whole).
fn wrapped_lines(text:&str,per_line:usize)->usize{
    text.split('\n').map(|para|{
        let (mut lines,mut len)=(1usize,0usize);
        for word in para.split_whitespace(){
            let n=word.chars().count();
            if len==0{len=n;}else if len+1+n<=per_line{len+=1+n;}else{lines+=1;len=n;}
            while len>per_line{lines+=1;len-=per_line;}
        }
        lines
    }).sum::<usize>().max(1)
}
/// A box tall enough for `text` at `size` in `width` (body font glyphs average under half the
/// size across; lines 1.3 sizes apart), with the box's text also shrinking to fit if not.
fn text_height(text:&str,width:f32,size:f32)->f32{
    let per_line=((width/(size*0.5)).floor() as usize).max(8);
    wrapped_lines(text,per_line) as f32*size*1.3+24.0
}
const MUTED:Color=Color::new(0.91,0.96,1.0,1.0);
const GOOD:Color=WHITE;
const BAD:Color=Color::new(1.0,0.69,0.36,1.0);
#[derive(Clone)]
struct Card {key:String,id:Option<String>,name:String,version:String,description:String,error:Option<String>,rules:SandboxRules,settings:SandboxSettings,changes:usize,missing:bool,icon:Option<PathBuf>,
    /// The author, page accent colour and gallery images (manifest; files checked as the icon).
    author:String,accent:Option<String>,gallery:Vec<PathBuf>,
    /// Utility switches (modding::UTILITY_SWITCHES order) with their current choice.
    switches:Vec<(String,bool)>,
    /// Made in RustTD6's Mod Editor: its package file (Edit Mod opens it there).
    created:Option<PathBuf>}
fn cards(root:&Path,catalog:&Catalog,enabled:&HashSet<String>,overrides:&Overrides,switch_overrides:&modding::SwitchOverrides)->Vec<Card>{
    let mut found=HashSet::new();
    let mut rows:Vec<_>=catalog.entries.iter().map(|e|match &e.manifest{
        Ok(m)=>{found.insert(m.id.clone());Card{key:m.id.clone(),id:Some(m.id.clone()),name:m.name.clone(),version:m.version.clone(),
            description:m.description.clone(),error:None,rules:m.resolved(overrides).unwrap_or_else(|_|m.on_new_sandbox.clone()),settings:m.settings.clone(),changes:m.content.len(),missing:false,icon:mod_icon(root,&e.folder,m.icon.as_deref()),
            author:m.author.clone(),accent:m.accent.clone(),gallery:mod_gallery(root,&e.folder,&m.gallery),
            switches:{let on=m.switches(switch_overrides);modding::UTILITY_SWITCHES.iter().filter_map(|(k,_,_)|on.get(*k).map(|v|(k.to_string(),*v))).collect()},
            created:mod_dir(root,&e.folder).and_then(|d|crate::mod_package::source_of_import(&d))}},
        Err(error)=>Card{key:format!("invalid:{}",e.folder),id:None,name:e.folder.clone(),version:String::new(),description:String::new(),
            error:Some(error.clone()),rules:Default::default(),settings:Default::default(),changes:0,missing:false,icon:None,switches:Vec::new(),
            author:String::new(),accent:None,gallery:Vec::new(),created:None},
    }).collect();
    let mut missing:Vec<_>=enabled.difference(&found).cloned().collect();missing.sort();
    for id in missing{rows.push(Card{key:format!("missing:{id}"),id:Some(id.clone()),name:id,version:String::new(),description:String::new(),
        error:Some("This enabled mod is missing or invalid. Restore its files, or remove it from the enabled list below.".into()),rules:Default::default(),settings:Default::default(),changes:0,missing:true,icon:None,switches:Vec::new(),
        author:String::new(),accent:None,gallery:Vec::new(),created:None});}
    // BTD6 Mod Editor mods the import couldn't convert yet: listed greyed out with the reason
    // (one made in RustTD6's own editor can be opened there again).
    for s in crate::official_mods::skipped(&modding::directory(root)){
        let created=Some(PathBuf::from(&s.source)).filter(|p|crate::mod_package::is_created_source(p)&&p.is_file());
        let made=if created.is_some(){"Made in RustTD6's Mod Editor; it can't apply yet"}else{"Made with BTD6's Mod Editor; RustTD6 can't import it yet"};
        rows.push(Card{key:format!("btd6:{}",s.source),id:None,name:s.name,version:String::new(),description:String::new(),
            error:Some(format!("{made}: {}.",s.why.join("; "))),rules:Default::default(),settings:Default::default(),changes:0,missing:false,icon:None,switches:Vec::new(),
            author:"BTD6 Mod Editor".into(),accent:None,gallery:Vec::new(),created});
    }
    rows
}
#[derive(Clone,Copy,PartialEq,Eq)]
enum ModFilter{All,Enabled,Disabled,Online,Community}
/// BTD6's Enter Code icon (ui/menu_icons), registered under this name by warm_icons.
const CODE_SPRITE:&str="mod-browser/EnterCodeIcon";
/// The list's tabs: node name, label, icon, filter.
const TABS:[(&str,&str,&str,ModFilter);5]=[("All","All",MODS_BUTTON_SPRITE,ModFilter::All),("Enabled","Enabled","TickGreenIcon",ModFilter::Enabled),
    ("Disabled","Disabled","CloseIcon",ModFilter::Disabled),("Online","Online","ShareAndroidIcon",ModFilter::Online),("Community","Community",CODE_SPRITE,ModFilter::Community)];
/// The Online tab (mod_catalog.rs) and the gallery's place.
#[derive(Default)]
struct Extra{
    /// The gallery image shown (both tabs).
    gallery_at:usize,
    /// The catalogue: None until fetched (or while fetching), else its index or why not.
    index:Option<Result<crate::mod_catalog::Index,String>>,fetching:bool,
    worker:Option<crate::mod_catalog::Worker>,
    /// The listed mod shown.
    online_focus:usize,
    /// Catalogue images: asked for, and ready as sprites (and those to register).
    art_asked:HashSet<String>,art_ready:HashSet<String>,art_new:Vec<(String,PathBuf)>,
    /// The mod being installed.
    installing:Option<String>,
    /// The Community tab (community_mods.rs): the Add job, the code field, the listed download
    /// shown, and the import runs already reflected in the list.
    community:crate::community_mods::Worker,
    code:String,code_focus:bool,code_select_all:bool,community_focus:usize,imports_seen:u64,
    /// The browsable list (community.json from the catalogue repo; community_mods.rs): None until
    /// fetched, its order, how many rows show, and the listed mod shown (by code) when one is picked.
    listing:Option<Result<crate::community_mods::Listing,String>>,listing_fetch:crate::community_mods::ListingFetch,
    listing_sort:crate::community_mods::Sort,listing_limit:usize,listing_pick:Option<String>,
    /// Create Mod / Edit Mod asked for RustTD6's Mod Editor: a mod made there (Some(file)) or a new one (None).
    editor:Option<Option<PathBuf>>,
}
/// Listed mods shown at first, and added per Show More.
const LISTING_PAGE:usize=50;
struct NumberEdit {id:String,key:String,text:String,select_all:bool}
pub(super) struct Browser {
    root:PathBuf,catalog:Catalog,selected:HashSet<String>,overrides:Overrides,rows:Vec<Card>,focus:Option<usize>,
    query:String,search_focus:bool,search_select_all:bool,filter:ModFilter,pub reset_list:bool,edit:Option<NumberEdit>,icons_dirty:bool,template:Node,button:Node,body:Node,title:Node,notice:Option<String>,pub reset_details:bool,pub pending:Option<Vec<String>>,pub pending_settings:Option<Overrides>,switch_overrides:modding::SwitchOverrides,pub pending_switches:Option<modding::SwitchOverrides>,room:Option<(bool,Vec<String>)>,
    extra:Extra,
    /// BTD6's carousel arrows and page pips (the gallery's), and each centred part of the
    /// screen's design position (`fit`).
    carousel:crate::welcome_popup::Carousel,design:Vec<(String,Vec2)>,
}
fn text_all(node:&mut Node,text:&str){if let Some(t)=&mut node.txt{t.text=text.into();}for child in &mut node.children{text_all(child,text);}}
fn place(node:&mut Node,anchor:Vec2,pivot:Vec2,pos:Vec2,size:Vec2){
    node.rt.amin=anchor;node.rt.amax=anchor;node.rt.pivot=pivot;node.rt.pos=pos;node.rt.size=size;node.rt.scale=Vec2::ONE;
}
fn replace_children(node:&mut Node,mut children:Vec<Node>){
    fn retain_rect(old:&Node,new:&mut Node){new.screen=old.screen;
        for child in &mut new.children{if let Some(previous)=old.children.iter().find(|n|n.name==child.name){retain_rect(previous,child);}}
    }
    for child in &mut children{if let Some(old)=node.children.iter().find(|n|n.name==child.name){retain_rect(old,child);}}
    node.children=children;
}
fn block()->Node{Node::from_json(&serde_json::json!({"name":"Block","active":true}))}
fn panel(name:&str,size:Vec2,color:Color)->Node{
    Node::from_json(&serde_json::json!({"name":name,"active":true,"rect":{"anchor_min":[0.5,0.5],"anchor_max":[0.5,0.5],"pivot":[0.5,0.5],"size":[size.x,size.y],"scale":[1,1]},
        "comps":[{"type":"Image","enabled":true,"sprite":"SmallSquareWhiteRound","m_Type":1,"color":[color.r,color.g,color.b,color.a]}]}))
}
/// Original Extras toggle geometry and ToggleOn/ToggleOff endpoint colors.
fn native_switch(on:bool)->Node{
    let mut toggle=block();toggle.name="Toggle".into();
    let mut track=panel("Bg",vec2(250.0,85.0),if on{Color::from_rgba(129,255,0,255)}else{Color::from_rgba(56,32,15,255)});
    if let Some(img)=&mut track.img{img.sprite=Some("SmallSquareWhite".into());}
    let mut knob=panel("BtnOn",vec2(150.0,150.0),WHITE);
    if let Some(img)=&mut knob.img{img.sprite=Some("BlueBtnCircleSmall".into());img.kind=0;img.preserve=true;}
    knob.rt.pos.x=if on{80.0}else{-80.0};toggle.children=vec![track,knob];toggle
}
fn native_button(node:&mut Node){
    if let Some(img)=&mut node.img{img.sprite=Some("BlueBtnLong".into());img.color=WHITE;img.kind=1;}
    if let Some(label)=node.find_mut("Text").and_then(|n|n.txt.as_mut()){label.color=WHITE;}
}
fn card_sprite(card:&Card)->String{if card.icon.is_some(){format!("mod-browser/{}/icon",card.key)}else{MODS_BUTTON_SPRITE.into()}}
/// The mod's folder, if it's inside the mods folder.
fn mod_dir(root:&Path,folder:&str)->Option<PathBuf>{
    let base=modding::directory(root).canonicalize().ok()?;
    let dir=base.join(folder).canonicalize().ok()?;dir.starts_with(&base).then_some(dir)
}
/// The manifest's icon (icon.png when not named): a PNG in the mod's folder, at most 512 x 512
/// and 1 MiB. Never read outside the mod folder.
fn mod_icon(root:&Path,folder:&str,icon:Option<&str>)->Option<PathBuf>{
    modding::mod_png(&mod_dir(root,folder)?,icon.unwrap_or("icon.png"),1024*1024,512)
}
/// The manifest's gallery images that pass (modding::mod_png with the gallery limits).
fn mod_gallery(root:&Path,folder:&str,paths:&[String])->Vec<PathBuf>{
    let Some(dir)=mod_dir(root,folder) else{return Vec::new()};
    paths.iter().take(modding::MAX_GALLERY).filter_map(|p|modding::mod_png(&dir,p,modding::GALLERY_BYTES,modding::GALLERY_SIDE)).collect()
}
/// A mod page's accent colour (modding::ACCENTS), or the screen's own.
fn accent(name:Option<&str>)->Color{
    name.and_then(|a|modding::ACCENTS.iter().find(|(n,_)|*n==a)).map_or(GOOD,|(_,c)|Color::from_rgba(c[0],c[1],c[2],255))
}
fn short_preview(text:&str,limit:usize)->String{
    let text=text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count()<=limit{return text;}
    let mut preview:String=text.chars().take(limit.saturating_sub(1)).collect();
    if let Some(space)=preview.rfind(' '){if space>preview.len()/2{preview.truncate(space);}}
    preview.push('\u{2026}');preview
}
fn native_theme(node:&mut Node){
    for path in ["Panel (1)","Panel (2)"]{node.set_active(&format!("{BASE}/{path}"),false);}
    for (path,sprite) in [("JukeboxBg","MainBGPanelBlue"),("TopInfo/Panel","MainBGPanelBlue"),
        ("AvailableTracks/InnerBg","BlueInsertPanelRound"),("Playlist/InnerBg","BlueInsertPanelRound"),("TrackPlayer","BlueInsertPanelRound")]{
        node.set_sprite(&format!("{BASE}/{path}"),Some(sprite));
        if let Some(img)=node.find_mut(&format!("{BASE}/{path}")).and_then(|n|n.img.as_mut()){img.color=WHITE;img.kind=1;}
    }
    node.set_active(&format!("{BASE}/TopInfo/Panel"),false);
    let centre=vec2(0.5,0.5);
    if let Some(bg)=node.find_mut(&format!("{BASE}/JukeboxBg")){place(bg,centre,centre,Vec2::ZERO,PANEL);}
    if let Some(header)=node.find_mut(&format!("{BASE}/TopInfo")){header.rt.pos=vec2(0.0,HEADER_Y);}
    // The title starts just right of the Mods icon.
    if let Some(title)=node.find_mut(&format!("{BASE}/TopInfo/Title")){title.rt.pos.x=230.0;title.rt.size.x=650.0;if let Some(t)=&mut title.txt{t.h=1;}}
    let top=vec2(0.5,1.0);
    for (path,(x0,x1),list) in [("AvailableTracks",LIST_PANE,true),("Playlist",DETAILS_PANE,false)]{
        let w=x1-x0;
        if let Some(pane)=node.find_mut(&format!("{BASE}/{path}")){place(pane,centre,centre,vec2((x0+x1)*0.5,PANES_TOP-PANE_H*0.5),vec2(w,PANE_H));}
        if let Some(n)=node.find_mut(&format!("{BASE}/{path}/Title")){place(n,top,centre,vec2(0.0,-TITLE_H*0.5),vec2(w-80.0,110.0));}
        if let Some(n)=node.find_mut(&format!("{BASE}/{path}/InnerBg")){place(n,top,top,vec2(0.0,-TITLE_H),vec2(w,PANE_H-TITLE_H));}
        // The list's scroll view starts under its toolbar; the details' ends over the
        // Enable All / Disable All strip.
        let (from,to)=if list{(TITLE_H+20.0+TOOLBAR_H+20.0,25.0)}else{(TITLE_H+20.0,BULK_STRIP)};
        if let Some(n)=node.find_mut(&format!("{BASE}/{path}/Scroll")){place(n,top,top,vec2(0.0,-from),vec2(w-2.0*SCROLL_INSET,PANE_H-from-to));}
        if let Some(n)=node.find_mut(&format!("{BASE}/{path}/Scroll/Container/Content")){n.rt.size.x=w-2.0*SCROLL_INSET;}
    }
    // Open Mods Folder and Reload Mods at either end of the header row.
    for (path,x) in [("AvailableTracks/AddAllBtn",LIST_PANE.0+50.0+330.0-(LIST_PANE.0+LIST_PANE.1)*0.5),("Playlist/RemoveAllBtn",DETAILS_PANE.1-50.0-330.0-(DETAILS_PANE.0+DETAILS_PANE.1)*0.5)]{
        let inner=path.rsplit('/').next().unwrap_or_default().to_owned();
        if let Some(n)=node.find_mut(&format!("{BASE}/{path}")){
            place(n,top,centre,vec2(x,HEADER_Y-PANES_TOP),vec2(660.0,150.0));
            if let Some(b)=n.find_mut(&inner){place(b,centre,centre,Vec2::ZERO,vec2(660.0,150.0));
                if let Some(t)=b.find_mut("Text"){t.rt.size=vec2(600.0,120.0);if let Some(t)=&mut t.txt{t.auto=true;t.min=36.0;t.max=56.0;}}}
        }
    }
    // Create Mod (RustTD6's Mod Editor) left of Reload Mods.
    if let Some(side)=node.find_mut(&format!("{BASE}/Playlist")){
        if let Some(mut b)=side.children.iter().find(|c|c.name=="RemoveAllBtn").cloned(){
            b.name="CreateModBtn".into();b.rt.pos.x-=700.0;
            if let Some(inner)=b.find_mut("RemoveAllBtn"){inner.name="CreateModBtn".into();}
            side.children.retain(|c|c.name!="CreateModBtn");side.children.push(b);
        }
    }
    if let Some(footer)=node.find_mut(FOOTER){place(footer,centre,centre,vec2(0.0,FOOTER_Y),vec2(PANEL.x-100.0,120.0));}
    if let Some(base)=node.find_mut(BASE){
        let mut icon=panel("ModsIcon",vec2(220.0,220.0),WHITE);
        if let Some(img)=&mut icon.img{img.sprite=Some(MODS_BUTTON_SPRITE.into());img.preserve=true;}
        place(&mut icon,centre,centre,vec2(-185.0,HEADER_Y+10.0),vec2(150.0,150.0));base.children.push(icon);
    }
    if let Some(title)=node.find_mut(&format!("{BASE}/TopInfo/Title")).and_then(|n|n.txt.as_mut()){title.color=GOOD;}
    for part in ["AvailableTracks/Title","Playlist/Title"]{
        if let Some(t)=node.find_mut(&format!("{BASE}/{part}")).and_then(|n|n.txt.as_mut()){t.color=GOOD;t.size=66.0;}
    }
}
impl Browser {
    pub fn load(root:&Path,node:&mut Node)->Option<Self>{
        let template=Node::load(&root.join("ui/prefabs/JukeboxTrack.json"))?;
        let mut button=node.find(&format!("{BASE}/AvailableTracks/AddAllBtn/AddAllBtn"))?.clone();native_button(&mut button);
        let body=template.find("TrackName")?.clone();let title=node.find(&format!("{BASE}/AvailableTracks/Title"))?.clone();
        for path in ["BlockClicks","JewelBar","Playlist/EditTrack","AvailableTracks/FoundNothingTxt","Playlist/FoundNothingTxt"]{node.set_active(&format!("{BASE}/{path}"),false);}
        node.set_text(&format!("{BASE}/TopInfo/Title"),"MODS");
        node.set_text(&format!("{BASE}/AvailableTracks/Title"),"INSTALLED");
        node.set_text(&format!("{BASE}/Playlist/Title"),"DETAILS");
        for (path,text) in [("AvailableTracks/AddAllBtn/AddAllBtn","Open Mods Folder"),("Playlist/RemoveAllBtn/RemoveAllBtn","Reload Mods")]{
            if let Some(b)=node.find_mut(&format!("{BASE}/{path}")){text_all(b,text);native_button(b);b.rt.size.x=600.0;
                if let Some(t)=b.find_mut("Text"){t.rt.size.x=550.0;}}
        }
        native_theme(node);
        // Enable All / Disable All, side by side in the strip under the details list.
        if let Some(side)=node.find_mut(&format!("{BASE}/Playlist")){
            side.children.retain(|c|!BULK.iter().any(|(name,_,_)|c.name==*name));
            let quarter=(DETAILS_PANE.1-DETAILS_PANE.0-2.0*SCROLL_INSET)*0.25;
            for (name,text,side_x) in BULK{
                let mut b=button.clone();b.name=name.into();b.active=true;text_all(&mut b,text);native_button(&mut b);
                place(&mut b,vec2(0.5,0.0),vec2(0.5,0.5),vec2(side_x*quarter,BULK_STRIP*0.5),vec2(760.0,140.0));
                if let Some(t)=b.find_mut("Text"){t.rt.size=vec2(700.0,115.0);if let Some(t)=&mut t.txt{t.auto=true;t.min=36.0;t.max=56.0;}}
                side.children.push(b);
            }
        }
        let mut browser=Self{root:root.to_owned(),catalog:Catalog::scan(&modding::directory(root)),selected:modding::enabled(root),overrides:modding::overrides(root),
            rows:Vec::new(),focus:None,query:String::new(),search_focus:false,search_select_all:false,filter:ModFilter::All,reset_list:false,edit:None,icons_dirty:true,template,button,body,title,notice:None,reset_details:false,pending:None,pending_settings:None,switch_overrides:modding::switch_overrides(root),pending_switches:None,room:None,extra:Extra::default(),
            carousel:crate::welcome_popup::Carousel::load(&root.join("ui/prefabs")),design:Vec::new()};
        browser.extra.imports_seen=crate::official_mods::finished();
        // Autotest: RRBTD6_MODS_TAB=community opens the Community tab, RRBTD6_MODS_CODE=<text>
        // types into its code field (no request is sent).
        if std::env::var_os("RRBTD6_AUTOTEST").is_some(){
            if std::env::var("RRBTD6_MODS_TAB").is_ok_and(|t|t.eq_ignore_ascii_case("community")){browser.filter=ModFilter::Community;}
            if let Ok(code)=std::env::var("RRBTD6_MODS_CODE"){browser.extra.code=code;browser.extra.code_focus=true;}
            // RRBTD6_MOD_EDITOR=<screen> opens the Mod Editor on a new mod (mod_editor.rs).
            if std::env::var_os("RRBTD6_MOD_EDITOR").is_some(){browser.extra.editor=Some(None);}
        }
        // (A 16:9 window's canvas until the first frame says otherwise.)
        browser.fit(node,vec2(4622.0,2600.0));
        browser.rebuild(node);Some(browser)
    }
    /// Scales the screen's design to the canvas (canvas units): each centred part of the screen
    /// by the same factor about the canvas centre, the panel's top kept under the back button.
    /// (JukeboxScreen's own scale is its open animation's.)
    pub fn fit(&mut self,node:&mut Node,canvas:Vec2){
        let k=fit_scale(canvas);let dy=-(TOP_RESERVE-EDGE)*0.5;
        let Some(base)=node.find_mut(BASE) else{return};
        for c in &mut base.children{
            if c.rt.amin!=Vec2::splat(0.5)||c.rt.amax!=Vec2::splat(0.5){continue;}
            let design=match self.design.iter().find(|(n,_)|*n==c.name){Some((_,p))=>*p,None=>{self.design.push((c.name.clone(),c.rt.pos));c.rt.pos}};
            c.rt.pos=design*k+vec2(0.0,dy);c.rt.scale=Vec2::splat(k);
        }
    }
    pub fn reopen(&mut self,node:&mut Node){
        node.set_text(&format!("{BASE}/TopInfo/Title"),"MODS");
        node.set_text(&format!("{BASE}/AvailableTracks/Title"),"INSTALLED");
        node.set_active(&format!("{BASE}/AvailableTracks/AddAllBtn"),true);node.set_active(&format!("{BASE}/Playlist/RemoveAllBtn"),true);
        node.set_active(&format!("{BASE}/Playlist/CreateModBtn"),true);
        self.catalog=Catalog::scan(&modding::directory(&self.root));self.selected=modding::enabled(&self.root);self.overrides=modding::overrides(&self.root);
        self.edit=None;self.search_focus=false;self.reset_list=true;self.room=None;self.notice=None;self.icons_dirty=true;self.rebuild(node);
    }
    pub fn bind_room(&mut self,node:&mut Node,room:Option<(&[rrbtd6_coop::ModPackage],bool)>){
        let Some((packages,host))=room else{
            if self.room.take().is_some(){self.reopen(node);}return;
        };
        let mut signature=(host,packages.iter().map(|p|p.digest.clone()).collect::<Vec<_>>());
        // A guest's pictures arrive after the room (coop_mods_popup): the page refreshes as they land.
        if !host&&packages.iter().any(|p|!p.images.is_empty()){
            let dir=modding::directory(&self.root);
            let landed=packages.iter().flat_map(|p|p.images.iter().map(move|f|(p,f)))
                .filter(|(p,f)|std::fs::metadata(dir.join(&p.id).join(&f.path)).is_ok_and(|m|m.len()==f.size)).count();
            signature.1.push(format!("pictures:{landed}"));
        }
        if self.room.as_ref()==Some(&signature){return;}
        self.edit=None;self.room=Some(signature);self.overrides=Overrides::new();
        self.catalog=if host{Catalog::scan(&modding::directory(&self.root))}else{Catalog{entries:packages.iter().map(|p|crate::modding::Entry{
            folder:p.id.clone(),manifest:crate::modding::Manifest::parse(p.manifest.as_bytes())}).collect()}};
        self.selected=packages.iter().map(|p|p.id.clone()).collect();self.notice=None;self.icons_dirty=true;self.rebuild(node);
        node.set_text(&format!("{BASE}/TopInfo/Title"),"MODS");
        node.set_text(&format!("{BASE}/AvailableTracks/Title"),if host{"AVAILABLE MODS"}else{"HOST'S MODS"});
        node.set_active(&format!("{BASE}/AvailableTracks/AddAllBtn"),host);
        node.set_active(&format!("{BASE}/Playlist/RemoveAllBtn"),host);
        node.set_active(&format!("{BASE}/Playlist/CreateModBtn"),false);
    }
    pub fn report_error(&mut self,node:&mut Node,error:String){self.notice=Some(error);self.footer(node);}
    /// Create Mod / Edit Mod was clicked: open the Mod Editor on this (None: a new mod).
    pub fn take_editor_request(&mut self)->Option<Option<PathBuf>>{self.extra.editor.take()}
    fn editable(&self)->bool{self.room.as_ref().is_none_or(|(host,_)|*host)}
    fn text(&self,name:&str,value:&str,height:f32,title:bool)->Node{
        let mut n=if title{self.title.clone()}else{self.body.clone()};n.name=name.into();n.active=true;
        place(&mut n,vec2(0.5,1.0),vec2(0.5,1.0),Vec2::ZERO,vec2(DW,height));
        n.le_pref=vec2(DW,height);n.le_min=vec2(-1.0,height);n.le_flex=vec2(-1.0,-1.0);
        if let Some(t)=&mut n.txt{t.text=value.into();t.h=1;t.v=512;t.wrap=true;t.auto=false;t.size=if title{66.0}else{55.0};t.color=if title{GOOD}else{MUTED};if !title{t.style=Default::default();}}
        n
    }
    /// A paragraph of the details, `width` across (DW when 0) and as tall as its text needs at
    /// `size` (shrinking a little rather than overflowing if the estimate is short).
    fn para(&self,name:&str,value:&str,size:f32,width:f32)->Node{
        let width=if width>0.0{width}else{DW};
        let height=text_height(value,width,size);
        let mut n=self.text(name,value,height,false);
        n.rt.size.x=width;n.le_pref.x=width;
        if let Some(t)=&mut n.txt{t.size=size;t.max=size;t.min=(size*0.7).round();t.auto=true;t.v=256;}
        n
    }
    /// A list row (the Jukebox track item, rethemed): the icon, the name on top and a two-line
    /// summary under it (`summary`: its node name, text, colour), and a switch at the right end.
    fn list_row(&self,name:String,selected:bool,icon:&str,title:&str,summary:Option<(&str,String,Color)>,switch:Option<Node>)->Node{
        let mut row=self.template.clone();row.name=name;row.active=true;
        row.rt.size=vec2(ROW_W,ROW_H);row.le_pref=vec2(ROW_W,ROW_H);
        if let Some(img)=&mut row.img{img.sprite=Some(if selected{"MainBGPanelYellow"}else{"MainBGPanelBlue"}.into());img.color=WHITE;img.kind=1;}
        if selected{
            let mut inset=panel("SelectionFill",Vec2::ZERO,WHITE);
            inset.rt.amin=Vec2::ZERO;inset.rt.amax=Vec2::ONE;inset.rt.size=vec2(-14.0,-14.0);
            if let Some(img)=&mut inset.img{img.sprite=Some("MainBGPanelBlue".into());}
            row.children.insert(0,inset);
        }
        for path in ["TrackEQ","TrophyLockBtn","AddButton","RemoveButton","SelectTrackButton/BtnImg"]{row.set_active(path,false);}
        row.set_sprite("TrackIcon",Some(icon));
        if let Some(n)=row.find_mut("TrackIcon"){place(n,vec2(0.0,0.5),vec2(0.5,0.5),vec2(115.0,0.0),vec2(150.0,150.0));if let Some(img)=&mut n.img{img.preserve=true;}}
        let text_w=ROW_W-215.0-if switch.is_some(){365.0}else{40.0};
        row.set_text("TrackName",&short_preview(title,52));
        if let Some(n)=row.find_mut("TrackName"){
            if summary.is_some(){place(n,vec2(0.0,1.0),vec2(0.0,1.0),vec2(215.0,-28.0),vec2(text_w,80.0));}
            else{place(n,vec2(0.0,0.5),vec2(0.0,0.5),vec2(215.0,0.0),vec2(text_w,90.0));}
            if let Some(t)=&mut n.txt{t.style=Default::default();t.size=58.0;t.auto=true;t.min=36.0;t.max=58.0;t.wrap=false;t.h=1;t.v=512;t.color=WHITE;}
        }
        if let Some((name,text,color))=summary{
            let mut line=self.text(name,&short_preview(&text,96),96.0,false);
            place(&mut line,vec2(0.0,1.0),vec2(0.0,1.0),vec2(215.0,-112.0),vec2(text_w,96.0));
            if let Some(t)=&mut line.txt{t.size=36.0;t.max=36.0;t.min=26.0;t.auto=true;t.wrap=true;t.v=256;t.color=color;}
            row.children.push(line);
        }
        if let Some(mut switch)=switch{
            place(&mut switch,vec2(1.0,0.5),vec2(1.0,0.5),vec2(-40.0,0.0),vec2(300.0,165.0));
            row.children.push(switch);
        }
        row
    }
    fn matches(&self,card:&Card)->bool{
        let enabled=card.id.as_ref().is_some_and(|id|self.selected.contains(id));
        if (self.filter==ModFilter::Enabled&&!enabled)||(self.filter==ModFilter::Disabled&&enabled){return false;}
        if self.query.trim().is_empty(){return true;}
        let haystack=format!("{} {} {}",card.name,card.id.as_deref().unwrap_or(""),card.description).to_lowercase();
        self.query.to_lowercase().split_whitespace().all(|term|haystack.contains(term))
    }
    fn ensure_toolbar(&self,node:&mut Node){
        if node.find(TOOLS).is_some(){return;}
        let mut tools=block();tools.name="BrowserTools".into();
        // The search box across the pane, the four filters under it.
        let width=LIST_PANE.1-LIST_PANE.0-2.0*SCROLL_INSET;
        place(&mut tools,vec2(0.5,1.0),vec2(0.5,1.0),vec2(0.0,-(TITLE_H+20.0)),vec2(width,TOOLBAR_H));
        let mut search=panel("Search",vec2(width,110.0),Color::from_rgba(118,172,230,255));search.clip=true;
        place(&mut search,vec2(0.0,1.0),vec2(0.0,1.0),Vec2::ZERO,vec2(width,110.0));
        if let Some(img)=&mut search.img{img.ppum=3.0;}
        let mut backing=panel("Backing",Vec2::ZERO,Color::from_rgba(42,76,120,255));
        backing.rt.amin=Vec2::ZERO;backing.rt.amax=Vec2::ONE;backing.rt.size=vec2(-8.0,-8.0);
        if let Some(img)=&mut backing.img{img.ppum=3.0;}search.children.push(backing);
        let mut icon=panel("Icon",vec2(55.0,55.0),WHITE);
        if let Some(img)=&mut icon.img{img.sprite=Some("SearchIcon".into());img.kind=0;img.preserve=true;}
        place(&mut icon,vec2(0.0,0.5),vec2(0.5,0.5),vec2(55.0,0.0),vec2(55.0,55.0));search.children.push(icon);
        let mut caption=self.text("Text","Search mods...",85.0,false);
        place(&mut caption,vec2(0.0,0.5),vec2(0.0,0.5),vec2(100.0,0.0),vec2(width-190.0,85.0));
        if let Some(t)=&mut caption.txt{t.size=48.0;t.min=34.0;t.max=48.0;t.auto=true;t.wrap=false;}search.children.push(caption);
        let mut clear=panel("Clear",vec2(55.0,55.0),WHITE);
        if let Some(img)=&mut clear.img{img.sprite=Some("CloseIcon".into());img.kind=0;img.preserve=true;}
        place(&mut clear,vec2(1.0,0.5),vec2(0.5,0.5),vec2(-45.0,0.0),vec2(55.0,55.0));clear.active=false;search.children.push(clear);tools.children.push(search);
        let gap=12.0;let n=TABS.len() as f32;let each=(width-(n-1.0)*gap)/n;
        for (i,(name,label,sprite,_)) in TABS.into_iter().enumerate(){
            let mut button=self.control_button(name,label,vec2(each,115.0));
            place(&mut button,Vec2::ZERO,Vec2::ZERO,vec2(i as f32*(each+gap),0.0),vec2(each,115.0));
            if let Some(label)=button.find_mut("Text"){
                label.rt.pos.x=24.0;label.rt.size=vec2(each-92.0,90.0);
                if let Some(t)=&mut label.txt{t.size=44.0;t.min=28.0;t.max=44.0;}
            }
            let mut icon=panel("Icon",vec2(54.0,54.0),WHITE);
            if let Some(img)=&mut icon.img{img.sprite=Some(sprite.into());img.kind=0;img.preserve=true;}
            place(&mut icon,vec2(0.0,0.5),vec2(0.5,0.5),vec2(48.0,0.0),vec2(54.0,54.0));button.children.push(icon);tools.children.push(button);
        }
        if let Some(pane)=node.find_mut(&format!("{BASE}/AvailableTracks")){pane.children.push(tools);}
    }
    fn paint_toolbar(&self,node:&mut Node){
        // Keep the full query for matching; only the displayed portion scrolls/truncates.
        let count=self.query.chars().count();
        let shown=if self.search_focus&&count>52{format!("...{}",self.query.chars().skip(count-49).collect::<String>())}else{short_preview(&self.query,52)};
        let text=if self.query.is_empty(){"Search mods...".into()}else if self.search_focus{format!("{shown} |")}else{shown};
        node.set_text(&format!("{TOOLS}/Search/Text"),&text);
        node.set_active(&format!("{TOOLS}/Search/Clear"),!self.query.is_empty());
        node.set_img_color(&format!("{TOOLS}/Search"),if self.search_focus{YELLOW}else{Color::from_rgba(118,172,230,255)});
        for (name,_,_,filter) in TABS{
            node.set_sprite(&format!("{TOOLS}/{name}"),Some(if self.filter==filter{"GreenBtnLong"}else{"BlueBtnLong"}));
        }
        // (Browsing online and adding by code are the local player's: not while viewing a room's mods.)
        node.set_active(&format!("{TOOLS}/Online"),self.room.is_none());
        node.set_active(&format!("{TOOLS}/Community"),self.room.is_none());
    }
    fn search_text(&mut self,node:&mut Node,text:&str,erase:bool,select_all:bool){
        let previous=self.query.clone();
        if select_all{self.search_select_all=true;}
        if erase{if self.search_select_all{self.query.clear();}else{self.query.pop();}self.search_select_all=false;}
        for c in text.chars().filter(|c|!c.is_control()){
            if self.search_select_all{self.query.clear();self.search_select_all=false;}
            if self.query.chars().count()<128{self.query.push(c);}
        }
        if self.query!=previous{self.reset_list=true;self.refresh_list(node);}else{self.paint_toolbar(node);}
    }
    pub fn dismiss(&mut self,node:&mut Node)->bool{
        if self.cancel_edit(node){return true;}
        if self.extra.code_focus{self.extra.code_focus=false;self.refresh_community(node);return true;}
        if self.search_focus{self.search_focus=false;self.paint_toolbar(node);return true;}false
    }
    fn rebuild(&mut self,node:&mut Node){
        let key=self.focus.and_then(|i|self.rows.get(i)).map(|r|r.key.clone());
        self.rows=cards(&self.root,&self.catalog,&self.selected,&self.overrides,&self.switch_overrides);
        self.focus=key.and_then(|k|self.rows.iter().position(|r|r.key==k)).or_else(||(!self.rows.is_empty()).then_some(0));
        self.refresh_list(node);
    }
    fn refresh_list(&mut self,node:&mut Node){
        self.ensure_toolbar(node);self.paint_toolbar(node);
        // (Enable All / Disable All act on installed mods: not under the Community tab's downloads.)
        for (name,_,_) in BULK{node.set_active(&format!("{BASE}/Playlist/{name}"),self.filter!=ModFilter::Community);}
        if self.filter==ModFilter::Online{self.refresh_online(node);return;}
        if self.filter==ModFilter::Community{self.refresh_community(node);return;}
        let visible:Vec<_>=self.rows.iter().enumerate().filter(|(_,card)|self.matches(card)).map(|(i,_)|i).collect();
        let previous=self.focus;
        if self.focus.is_none_or(|i|!visible.contains(&i)){self.focus=visible.first().copied();}
        self.reset_details|=previous!=self.focus;
        let mut list=Vec::new();
        for &i in &visible{let card=&self.rows[i];
            let on=card.id.as_ref().is_some_and(|id|self.selected.contains(id));
            let summary=if card.key.starts_with("btd6:"){Some(("Warning","BTD6 mod \u{2022} can't import yet".to_owned(),BAD))}
                else if card.error.is_some(){Some(("Warning","Needs attention".to_owned(),BAD))}
                else if !card.description.trim().is_empty()||!card.author.is_empty(){
                    let by=if card.author.is_empty(){String::new()}else{format!("by {} \u{2022} ",card.author)};
                    Some(("Summary",format!("{by}{}",card.description),Color::from_rgba(212,230,250,255)))
                }else{None};
            let mut switch=native_switch(on);
            switch.button=self.editable()&&card.id.is_some()&&(card.error.is_none()||on);
            if !self.editable()||card.id.is_none()||(card.error.is_some()&&!on){switch.alpha=0.35;}
            list.push(self.list_row(format!("Mod{i}"),self.focus==Some(i),&card_sprite(card),&card.name,summary,Some(switch)));
        }
        if list.is_empty(){let message=if self.rows.is_empty(){"No mods installed yet.\nOpen the Mods folder, add a mod, then press Reload Mods."}else if !self.query.trim().is_empty(){"No mods match your search."}else if self.filter==ModFilter::Enabled{"No enabled mods."}else{"No disabled mods."};list.push(self.para("Empty",message,55.0,ROW_W));}
        if let Some(content)=node.find_mut(LIST){replace_children(content,list);}
        self.details(node);
        self.footer(node);
    }
    /// The details' header: the icon, the name (in the page's accent) and a version / author line,
    /// with `button` (Reset to Defaults, Install) at the line's right end.
    fn detail_header(&self,icon:&str,name:&str,accent:Color,line:&str,button:Option<Node>)->Node{
        let mut header=block();header.name="Header".into();header.rt.size=vec2(DW,300.0);header.le_pref=vec2(DW,300.0);
        if let Some(mut n)=self.template.find("TrackIcon").cloned(){
            n.name="Icon".into();
            if let Some(img)=&mut n.img{img.sprite=Some(icon.into());img.preserve=true;}
            place(&mut n,vec2(0.0,1.0),vec2(0.5,0.5),vec2(140.0,-150.0),vec2(230.0,230.0));header.children.push(n);
        }
        let mut title=self.text("Name",name,150.0,true);
        place(&mut title,vec2(0.0,1.0),vec2(0.0,0.5),vec2(300.0,-90.0),vec2(DW-320.0,150.0));
        if let Some(t)=&mut title.txt{t.auto=true;t.min=42.0;t.max=80.0;t.wrap=true;t.color=accent;}
        header.children.push(title);
        let mut sub=self.text("Version",line,90.0,false);
        place(&mut sub,vec2(0.0,1.0),vec2(0.0,0.5),vec2(300.0,-235.0),vec2(DW-320.0-if button.is_some(){620.0}else{0.0},90.0));
        if let Some(t)=&mut sub.txt{t.size=50.0;t.max=50.0;t.min=32.0;t.auto=true;t.wrap=false;}
        header.children.push(sub);
        if let Some(mut b)=button{
            place(&mut b,vec2(0.0,1.0),vec2(0.5,0.5),vec2(DW-290.0,-235.0),vec2(560.0,120.0));
            if let Some(t)=b.find_mut("Text").and_then(|n|n.txt.as_mut()){t.size=52.0;t.min=36.0;t.max=52.0;}
            header.children.push(b);
        }
        header
    }
    fn details(&self,node:&mut Node){
        let mut children=Vec::new();
        if let Some(card)=self.focus.and_then(|i|self.rows.get(i)){
            if !card.gallery.is_empty(){
                let sprites:Vec<Option<String>>=(0..card.gallery.len()).map(|g|Some(format!("mod-browser/{}/g{g}",card.key))).collect();
                children.push(self.gallery_block(&sprites));
            }
            let can_reset=self.room.is_none()&&card.error.is_none()&&(card.settings.starting_cash.is_some()||card.settings.starting_lives.is_some()||card.id.as_ref().is_some_and(|id|self.overrides.contains_key(id)));
            let mut version=if card.version.is_empty(){"Local mod".to_owned()}else{format!("Version {}",card.version)};
            if !card.author.is_empty(){version.push_str(&format!(" \u{2022} by {}",card.author));}
            let reset=can_reset.then(||self.control_button("ResetSettings","Reset to Defaults",vec2(560.0,120.0)))
                .or_else(||(card.created.is_some()&&self.room.is_none()).then(||self.control_button("EditMod","Edit Mod",vec2(560.0,120.0))));
            children.push(self.detail_header(&card_sprite(card),&card.name,accent(card.accent.as_deref()),&version,reset));
            let description=card.error.as_deref().unwrap_or(&card.description);
            if !description.is_empty(){
                let mut desc=self.para("Description",description,52.0,0.0);
                if card.error.is_some(){if let Some(t)=&mut desc.txt{t.color=BAD;}}
                children.push(desc);
            }
            if card.error.is_none(){
                let mut effects=Vec::new();
                if let Some(cash)=card.rules.starting_cash.filter(|_|card.settings.starting_cash.is_none()){effects.push(format!("Starting cash: ${}",super::account_preview::number(cash)));}
                if let Some(lives)=card.rules.starting_lives.filter(|_|card.settings.starting_lives.is_none()){effects.push(format!("Starting lives: {}",super::account_preview::number(lives)));}
                if effects.is_empty()&&card.rules==SandboxRules::default()&&card.changes==0&&card.switches.is_empty(){effects.push("No gameplay changes in this mod.".into());}
                if !effects.is_empty(){
                    children.push(self.text("EffectsTitle","WHAT IT CHANGES",110.0,true));
                    children.push(self.para("Effects",&effects.join("\n"),52.0,0.0));
                }
                let controls=[("starting_cash","Starting cash",&card.settings.starting_cash,card.rules.starting_cash),
                    ("starting_lives","Starting lives",&card.settings.starting_lives,card.rules.starting_lives)];
                if self.room.is_none()&&(controls.iter().any(|(_,_,control,_)|control.is_some())||card.id.as_ref().is_some_and(|id|self.overrides.contains_key(id))) {
                    children.push(self.text("SettingsTitle","SETTINGS",110.0,true));
                    if let Some(error)=self.catalog.entries.iter().filter_map(|e|e.manifest.as_ref().ok())
                        .find(|m|Some(&m.id)==card.id.as_ref()).and_then(|m|m.resolved(&self.overrides).err()) {
                        let mut warning=self.para("SettingsError",&error,52.0,0.0);
                        if let Some(t)=&mut warning.txt{t.color=BAD;}children.push(warning);
                    }
                    let mut section:Option<&str>=None;
                    for (key,label,control,value) in controls {
                        let (Some(control),Some(value))=(control,value) else{continue;};
                        // The author's section heading, label and line under it (manifest).
                        if control.section.is_some()&&control.section.as_deref()!=section{
                            section=control.section.as_deref();
                            let mut head=self.text(&format!("Section_{key}"),section.unwrap_or_default(),100.0,true);
                            if let Some(t)=&mut head.txt{t.color=accent(card.accent.as_deref());t.size=56.0;t.auto=true;t.min=40.0;t.max=56.0;}
                            children.push(head);
                        }
                        let label=control.label.as_deref().unwrap_or(label);
                        // The label, the number field and - / + at the right end.
                        let mut row=block();row.name=key.into();row.rt.size=vec2(DW,170.0);row.le_pref=row.rt.size;
                        let input_x=DW-710.0;
                        let mut label=self.text("Value",label,160.0,false);
                        place(&mut label,vec2(0.0,0.5),vec2(0.0,0.5),Vec2::ZERO,vec2(input_x-300.0-40.0,160.0));
                        if let Some(t)=&mut label.txt{t.auto=true;t.min=38.0;t.max=55.0;}row.children.push(label);
                        let mut input=panel("Input",vec2(600.0,140.0),Color::from_rgba(118,172,230,255));
                        if let Some(img)=&mut input.img{img.ppum=3.0;}
                        place(&mut input,vec2(0.0,0.5),vec2(0.5,0.5),vec2(input_x,0.0),vec2(600.0,140.0));
                        let mut backing=panel("Backing",Vec2::ZERO,Color::from_rgba(42,76,120,255));
                        backing.rt.amin=Vec2::ZERO;backing.rt.amax=Vec2::ONE;backing.rt.size=vec2(-10.0,-10.0);
                        if let Some(img)=&mut backing.img{img.ppum=3.0;}input.children.push(backing);
                        let mut number=self.text("Text",&super::account_preview::number(value),120.0,false);
                        place(&mut number,vec2(0.5,0.5),vec2(0.5,0.5),Vec2::ZERO,vec2(550.0,120.0));
                        if let Some(t)=&mut number.txt{t.h=2;t.auto=true;t.min=36.0;t.max=60.0;}
                        input.children.push(number);row.children.push(input);
                        for (name,text,x,allowed) in [("Minus","-",DW-260.0,value>control.min),("Plus","+",DW-90.0,value<control.max)] {
                            let mut button=self.control_button(name,text,vec2(140.0,140.0));
                            place(&mut button,vec2(0.0,0.5),vec2(0.5,0.5),vec2(x,0.0),vec2(140.0,140.0));
                            if !allowed{button.alpha=0.45;}row.children.push(button);
                        }
                        children.push(row);
                        if let Some(about)=&control.description{
                            let mut line=self.para(&format!("About_{key}"),about,42.0,0.0);
                            if let Some(t)=&mut line.txt{t.color=Color::from_rgba(212,230,250,255);}
                            children.push(line);
                        }
                    }
                }
                // Utility switches: each a row with its icon, name and what it does, and the
                // Extras-style switch (RustTD6 Utility). Local choices, so not shown while viewing a
                // room's mod set.
                if self.room.is_none()&&!card.switches.is_empty() {
                    children.push(self.text("SwitchesTitle","SWITCHES",110.0,true));
                    for (key,on) in &card.switches {
                        let Some((_,label,what))=modding::UTILITY_SWITCHES.iter().find(|(k,_,_)|k==key) else{continue};
                        children.push(self.switch_row(key,label,what,*on));
                    }
                }
            }
        }else{children.push(self.para("EmptyDetails","Select a mod to see its description and effects.",55.0,0.0));}
        if let Some(content)=node.find_mut(DETAILS){replace_children(content,children);}
    }
    /// A Utility switch's row: a dark strip with its icon, its name over what it does, and the
    /// switch (`Toggle`) at the right end.
    fn switch_row(&self,key:&str,label:&str,what:&str,on:bool)->Node{
        let (text_x,right)=(190.0,380.0);
        let text_w=DW-text_x-right;
        let what_h=text_height(what,text_w,42.0);
        let height=(15.0+72.0+what_h+15.0).max(180.0);
        let mut row=block();row.name=format!("sw_{key}");row.rt.size=vec2(DW,height);row.le_pref=row.rt.size;
        let mut strip=panel("Strip",Vec2::ZERO,Color::new(0.0,0.0,0.0,0.16));
        strip.rt.amin=Vec2::ZERO;strip.rt.amax=Vec2::ONE;strip.rt.size=Vec2::ZERO;row.children.push(strip);
        if let Some(sprite)=crate::welcome_popup::switch_icon(key){
            let mut icon=panel("Icon",vec2(130.0,130.0),WHITE);
            if let Some(img)=&mut icon.img{img.sprite=Some(sprite.into());img.kind=0;img.preserve=true;}
            place(&mut icon,vec2(0.0,0.5),vec2(0.5,0.5),vec2(95.0,0.0),vec2(130.0,130.0));row.children.push(icon);
        }
        let mut name=self.text("Value",label,72.0,false);
        place(&mut name,vec2(0.0,1.0),vec2(0.0,1.0),vec2(text_x,-15.0),vec2(text_w,72.0));
        if let Some(t)=&mut name.txt{t.size=56.0;t.max=56.0;t.min=40.0;t.auto=true;t.wrap=false;t.color=WHITE;}
        row.children.push(name);
        let mut about=self.para("About",what,42.0,text_w);
        place(&mut about,vec2(0.0,1.0),vec2(0.0,1.0),vec2(text_x,-87.0),vec2(text_w,what_h));
        if let Some(t)=&mut about.txt{t.color=Color::from_rgba(212,230,250,255);}
        row.children.push(about);
        let mut toggle=native_switch(on);toggle.button=true;
        place(&mut toggle,vec2(1.0,0.5),vec2(1.0,0.5),vec2(-40.0,0.0),vec2(300.0,165.0));
        row.children.push(toggle);
        row
    }
    fn control_button(&self,name:&str,text:&str,size:Vec2)->Node {
        let mut button=self.button.clone();button.name=name.into();button.active=true;
        place(&mut button,vec2(0.5,1.0),vec2(0.5,1.0),Vec2::ZERO,size);
        text_all(&mut button,text);
        native_button(&mut button);
        if matches!(name,"Minus"|"Plus"){if let Some(img)=&mut button.img{img.sprite=Some("BlueBtnSquareSmall".into());}}
        if let Some(label)=button.find_mut("Text") {
            label.rt.size=vec2(size.x-40.0,size.y-20.0);
            if let Some(t)=&mut label.txt{t.size=64.0;t.min=42.0;t.max=64.0;t.auto=true;}
        }
        button
    }
    fn footer(&self,node:&mut Node){
        let issue=self.notice.clone().or_else(||if self.room.is_none(){self.catalog.compile_with(&self.selected,&self.overrides).err()}else{None});
        // (Left of where Create Match's Continue sits, at the strip's right end.)
        let mut status=self.text("Status",issue.as_deref().unwrap_or(""),110.0,false);
        place(&mut status,vec2(0.0,0.5),vec2(0.0,0.5),vec2(60.0,0.0),vec2(PANEL.x-100.0-60.0-700.0,110.0));
        if let Some(t)=&mut status.txt{t.size=44.0;t.max=44.0;t.min=28.0;t.auto=true;t.color=BAD;}
        let mut action=block();action.name="Action".into();action.active=false;
        if let Some(footer)=node.find_mut(FOOTER){footer.active=issue.is_some();footer.children=vec![status,action];}
    }
    pub fn warm_icons(&mut self,sprites:&mut crate::ui::Sprites){
        for (name,path) in self.extra.art_new.drain(..){sprites.register_file(&name,&path,MODS_BUTTON_SPRITE);self.extra.art_ready.insert(name);}
        if !sprites.has(CODE_SPRITE){
            let icon=self.root.join("ui/menu_icons/EnterCodeIcon.png");
            if icon.is_file(){sprites.register_file(CODE_SPRITE,&icon,"ShareAndroidIcon");}
        }
        if !std::mem::take(&mut self.icons_dirty){return;}
        for card in &self.rows{
            if let Some(path)=&card.icon{sprites.register_file(&card_sprite(card),path,MODS_BUTTON_SPRITE);}
            for (g,path) in card.gallery.iter().enumerate(){sprites.register_file(&format!("mod-browser/{}/g{g}",card.key),path,MODS_BUTTON_SPRITE);}
        }
    }
    fn begin_edit(&mut self,node:&mut Node,key:&str){
        if self.room.is_some(){return;}
        self.search_focus=false;self.paint_toolbar(node);
        let Some(card)=self.focus.and_then(|i|self.rows.get(i)) else{return;};
        let Some(id)=card.id.clone() else{return;};
        let value=match key{"starting_cash"=>card.rules.starting_cash,_=>card.rules.starting_lives};
        let Some(value)=value else{return;};
        self.edit=Some(NumberEdit{id,key:key.into(),text:format!("{value:.0}"),select_all:true});
        self.notice=None;self.paint_edit(node);self.footer(node);
    }
    fn paint_edit(&self,node:&mut Node){
        if let Some(edit)=&self.edit{
            let field=format!("{DETAILS}/{}/Input",edit.key);
            node.set_img_color(&field,Color::from_rgba(255,213,56,255));
            let path=format!("{field}/Text");
            node.set_text(&path,&format!("{} |",edit.text));
            if let Some(t)=node.find_mut(&path).and_then(|n|n.txt.as_mut()){t.color=YELLOW;}
        }
    }
    fn edit_text(&mut self,node:&mut Node,text:&str,erase:bool,select_all:bool){
        let Some(edit)=&mut self.edit else{return;};
        if select_all{edit.select_all=true;}
        if erase{if edit.select_all{edit.text.clear();}else{edit.text.pop();}edit.select_all=false;}
        for c in text.chars().filter(char::is_ascii_digit){
            if edit.select_all{edit.text.clear();edit.select_all=false;}
            if edit.text.len()<20{edit.text.push(c);}
        }
        self.paint_edit(node);
    }
    pub fn cancel_edit(&mut self,node:&mut Node)->bool{
        if self.edit.take().is_none(){return false;}
        self.notice=None;self.details(node);self.footer(node);true
    }
    fn commit_edit(&mut self,node:&mut Node)->bool{
        let Some(edit)=&self.edit else{return true;};
        let Some(card)=self.focus.and_then(|i|self.rows.get(i)).filter(|c|c.id.as_deref()==Some(edit.id.as_str())) else{return self.cancel_edit(node);};
        let control=match edit.key.as_str(){"starting_cash"=>card.settings.starting_cash.as_ref(),_=>card.settings.starting_lives.as_ref()};
        let Some(control)=control else{return self.cancel_edit(node);};
        let value=edit.text.parse::<f64>().ok().filter(|v|control.accepts(*v));
        let Some(value)=value else{
            self.notice=Some(format!("Enter a whole number from {} to {}, in steps of {}. Press Esc to cancel.",control.min,control.max,control.step));
            self.footer(node);return false;
        };
        let mut rules=card.rules.clone();
        match edit.key.as_str(){"starting_cash"=>rules.starting_cash=Some(value),_=>rules.starting_lives=Some(value)}
        let saved=serde_json::json!({"starting_cash":card.settings.starting_cash.as_ref().and(rules.starting_cash),
            "starting_lives":card.settings.starting_lives.as_ref().and(rules.starting_lives)});
        self.overrides.insert(edit.id.clone(),saved);self.edit=None;
        self.pending_settings=Some(self.overrides.clone());self.notice=None;self.rebuild(node);true
    }
    pub fn input(&mut self,node:&mut Node){
        let (w,h)=(screen_width(),screen_height());
        self.fit(node,vec2(w,h)/crate::render3d::canvas_scale(w,h));
        self.poll_catalog(node);
        self.poll_community(node);
        if self.extra.code_focus{
            let ctrl=is_key_down(KeyCode::LeftControl)||is_key_down(KeyCode::RightControl);
            let mut text=String::new();while let Some(c)=get_char_pressed(){if !ctrl{text.push(c);}}
            if ctrl&&is_key_pressed(KeyCode::V){text=macroquad::miniquad::window::clipboard_get().unwrap_or_default();}
            let erase=crate::text_input::backspace_repeat()||is_key_pressed(KeyCode::Delete);
            let all=ctrl&&is_key_pressed(KeyCode::A);
            if !text.is_empty()||erase||all{self.code_text(&text,erase,all);self.refresh_community(node);}
            if is_key_pressed(KeyCode::Enter)||is_key_pressed(KeyCode::KpEnter){self.submit_code(node);}
            return;
        }
        if self.search_focus{
            let ctrl=is_key_down(KeyCode::LeftControl)||is_key_down(KeyCode::RightControl);
            let mut text=String::new();while let Some(c)=get_char_pressed(){if !ctrl{text.push(c);}}
            if ctrl&&is_key_pressed(KeyCode::V){text=macroquad::miniquad::window::clipboard_get().unwrap_or_default();}
            let erase=crate::text_input::backspace_repeat()||is_key_pressed(KeyCode::Delete);
            let all=ctrl&&is_key_pressed(KeyCode::A);
            if !text.is_empty()||erase||all{self.search_text(node,&text,erase,all);}
            if is_key_pressed(KeyCode::Enter)||is_key_pressed(KeyCode::KpEnter){self.search_focus=false;self.paint_toolbar(node);}return;
        }
        if self.edit.is_none(){return;}
        let ctrl=is_key_down(KeyCode::LeftControl)||is_key_down(KeyCode::RightControl);
        let mut typed=String::new();while let Some(c)=get_char_pressed(){if !ctrl{typed.push(c);}}
        if ctrl&&is_key_pressed(KeyCode::V){
            let pasted=macroquad::miniquad::window::clipboard_get().unwrap_or_default();
            if pasted.chars().any(|c|!c.is_ascii_digit()&&!c.is_whitespace()&&c!=','){
                self.notice=Some("Paste a whole number, without decimals or other text.".into());self.footer(node);return;
            }
            typed=pasted;
        }
        let erase=crate::text_input::backspace_repeat()||is_key_pressed(KeyCode::Delete);
        if !typed.is_empty()||erase||(ctrl&&is_key_pressed(KeyCode::A)){self.edit_text(node,&typed,erase,ctrl&&is_key_pressed(KeyCode::A));}
        if is_key_pressed(KeyCode::Enter)||is_key_pressed(KeyCode::KpEnter){self.commit_edit(node);}
    }
    fn toggle(&mut self,node:&mut Node,index:usize){
        if !self.editable(){return;}
        let Some(card)=self.rows.get(index) else{return;};
        let Some(id)=card.id.clone() else{return;};
        if card.error.is_some()&&!self.selected.contains(&id){return;}
        if !self.selected.remove(&id){self.selected.insert(id);}
        let mut ids:Vec<_>=self.selected.iter().cloned().collect();ids.sort();
        self.pending=Some(ids);self.notice=None;self.reset_list|=self.filter!=ModFilter::All;self.rebuild(node);
    }
    pub fn click(&mut self,node:&mut Node,pointer:Vec2)->bool{
        if node.rect(&format!("{DETAILS}/Header/ResetSettings")).is_some_and(|r|r.contains(pointer)){self.edit=None;}
        let input=["starting_cash","starting_lives"].into_iter().find(|key|node.rect(&format!("{DETAILS}/{key}/Input")).is_some_and(|r|r.contains(pointer)));
        if let Some(edit)=&self.edit{
            if input==Some(edit.key.as_str()){return true;}
            if !self.commit_edit(node){return true;}
        }
        if let Some(key)=input{self.begin_edit(node,key);return true;}
        if node.rect(&format!("{TOOLS}/Search/Clear")).is_some_and(|r|r.contains(pointer)){
            self.query.clear();self.search_focus=true;self.search_select_all=true;self.reset_list=true;self.refresh_list(node);return true;
        }
        if node.rect(&format!("{TOOLS}/Search")).is_some_and(|r|r.contains(pointer)){
            if self.extra.code_focus{self.extra.code_focus=false;if self.filter==ModFilter::Community{self.refresh_community(node);}}
            self.search_focus=true;self.search_select_all=true;self.paint_toolbar(node);return true;
        }
        if self.search_focus{self.search_focus=false;self.paint_toolbar(node);}
        for (name,_,_,filter) in TABS{
            if node.rect(&format!("{TOOLS}/{name}")).is_some_and(|r|r.contains(pointer)){
                if matches!(filter,ModFilter::Online|ModFilter::Community)&&self.room.is_some(){return true;}
                self.extra.code_focus=false;
                // (The catalogue is fetched when first opened, and again after a failure.)
                if filter==ModFilter::Online&&!self.extra.fetching&&!matches!(self.extra.index,Some(Ok(_))){self.fetch_index();}
                if filter==ModFilter::Community&&!self.extra.listing_fetch.busy&&!matches!(self.extra.listing,Some(Ok(_))){self.extra.listing=None;self.extra.listing_fetch.fetch();}
                self.filter=filter;self.extra.gallery_at=0;self.reset_list=true;self.refresh_list(node);return true;
            }
        }
        if self.filter==ModFilter::Online{return self.click_online(node,pointer);}
        if self.filter==ModFilter::Community&&self.click_community(node,pointer){return true;}
        if let Some(n)=self.focus.and_then(|i|self.rows.get(i)).map(|c|c.gallery.len()).filter(|&n|n>1){
            if self.gallery_click(node,pointer,n){return true;}
        }
        let hit=|path:&str|node.rect(path).is_some_and(|r|r.contains(pointer));
        if self.editable()&&hit(&format!("{BASE}/AvailableTracks/AddAllBtn/AddAllBtn")){
            self.notice=open_folder(&modding::directory(&self.root)).err();self.footer(node);return true;
        }
        if self.room.is_none()&&hit(&format!("{BASE}/Playlist/CreateModBtn/CreateModBtn")){self.extra.editor=Some(None);return true;}
        if self.room.is_none()&&hit(&format!("{DETAILS}/Header/EditMod")){
            if let Some(path)=self.focus.and_then(|i|self.rows.get(i)).and_then(|c|c.created.clone()){self.extra.editor=Some(Some(path));}
            return true;
        }
        if self.editable()&&hit(&format!("{BASE}/Playlist/RemoveAllBtn/RemoveAllBtn")){
            // (Reload Mods also re-imports BTD6 Mod Editor mods; they list on the next reload.)
            crate::official_mods::refresh_in_background(&self.root);
            self.catalog=Catalog::scan(&modding::directory(&self.root));self.notice=None;self.reset_details=true;self.reset_list=true;self.icons_dirty=true;
            let mut ids:Vec<_>=self.selected.iter().cloned().collect();ids.sort();self.pending=Some(ids);
            self.rebuild(node);return true;
        }
        if let Some(i)=(0..self.rows.len()).find(|i|hit(&format!("{LIST}/Mod{i}/Toggle"))){self.toggle(node,i);return true;}
        if let Some(enable)=[true,false].into_iter().find(|&on|hit(&format!("{BASE}/Playlist/{}",if on{"EnableAll"}else{"DisableAll"}))){
            if !self.editable(){return true;}
            // Every mod that loads (as a toggle allows), or none.
            if enable{self.selected.extend(self.rows.iter().filter(|c|c.error.is_none()).filter_map(|c|c.id.clone()));}else{self.selected.clear();}
            let mut ids:Vec<_>=self.selected.iter().cloned().collect();ids.sort();
            self.pending=Some(ids);self.notice=None;self.reset_list|=self.filter!=ModFilter::All;self.rebuild(node);return true;
        }
        if let Some(card)=self.focus.and_then(|i|self.rows.get(i)).cloned().filter(|c|c.error.is_none()) {
            if self.room.is_none() {
                if let Some((key,on))=card.switches.iter().find(|(k,_)|hit(&format!("{DETAILS}/sw_{k}/Toggle"))) {
                    let id=card.id.clone().unwrap_or_default();
                    self.switch_overrides.entry(id).or_default().insert(key.clone(),!on);
                    self.pending_switches=Some(self.switch_overrides.clone());self.notice=None;self.rebuild(node);return true;
                }
            }
            if hit(&format!("{DETAILS}/Header/ResetSettings")) {
                if let Some(id)=&card.id{self.overrides.remove(id);}
                self.pending_settings=Some(self.overrides.clone());self.notice=None;self.rebuild(node);return true;
            }
            for (key,control,value) in [("starting_cash",&card.settings.starting_cash,card.rules.starting_cash),
                ("starting_lives",&card.settings.starting_lives,card.rules.starting_lives)] {
                let (Some(control),Some(value))=(control,value) else{continue;};
                for (action,direction) in [("Minus",-1.0),("Plus",1.0)] {
                    if hit(&format!("{DETAILS}/{key}/{action}")) {
                        let next=control.adjust(value,direction);
                        if next!=value {
                            let id=card.id.as_ref().unwrap();
                            // Normalize stale settings through the same resolver used by gameplay.
                            let mut rules=card.rules.clone();
                            match key{"starting_cash"=>rules.starting_cash=Some(next),_=>rules.starting_lives=Some(next)}
                            let saved=serde_json::json!({
                                "starting_cash":card.settings.starting_cash.as_ref().and(rules.starting_cash),
                                "starting_lives":card.settings.starting_lives.as_ref().and(rules.starting_lives)});
                            self.overrides.insert(id.clone(),saved);
                            self.pending_settings=Some(self.overrides.clone());self.notice=None;self.rebuild(node);
                        }
                        return true;
                    }
                }
            }
        }
        if self.editable()&&hit(&format!("{FOOTER}/Action")){
            let Some(id)=self.focus.and_then(|i|self.rows.get(i)).and_then(|r|r.id.clone()) else{return true;};
            if !self.selected.remove(&id){self.selected.insert(id);}
            let mut ids:Vec<_>=self.selected.iter().cloned().collect();ids.sort();self.pending=Some(ids);self.notice=None;self.rebuild(node);return true;
        }
        if let Some(i)=(0..self.rows.len()).find(|i|hit(&format!("{LIST}/Mod{i}"))){self.reset_details=self.focus!=Some(i);if self.focus!=Some(i){self.extra.gallery_at=0;}self.focus=Some(i);self.rebuild(node);return true;}
        false
    }

    /// The gallery: the image shown (a sprite, or None while it downloads), BTD6's carousel
    /// arrows either side and its page pips under it.
    fn gallery_block(&self,sprites:&[Option<String>])->Node{
        const FRAME_H:f32=860.0;const PIPS_H:f32=100.0;
        let at=self.extra.gallery_at.min(sprites.len().saturating_sub(1));
        let mut g=block();g.name="Gallery".into();g.rt.size=vec2(DW,FRAME_H+PIPS_H);g.le_pref=g.rt.size;
        let mut frame=panel("Frame",vec2(DW,FRAME_H),Color::from_rgba(42,76,120,255));
        place(&mut frame,vec2(0.5,1.0),vec2(0.5,1.0),Vec2::ZERO,vec2(DW,FRAME_H));frame.clip=true;
        match &sprites[at]{
            Some(sprite)=>{
                let mut shot=panel("Shot",vec2(DW-40.0,FRAME_H-40.0),WHITE);
                if let Some(img)=&mut shot.img{img.sprite=Some(sprite.clone());img.kind=0;img.preserve=true;}
                place(&mut shot,vec2(0.5,0.5),vec2(0.5,0.5),Vec2::ZERO,vec2(DW-40.0,FRAME_H-40.0));frame.children.push(shot);
            }
            None=>{
                let mut wait=self.text("Loading","Loading image...",120.0,false);
                place(&mut wait,vec2(0.5,0.5),vec2(0.5,0.5),Vec2::ZERO,vec2(1200.0,120.0));
                if let Some(t)=&mut wait.txt{t.h=2;}frame.children.push(wait);
            }
        }
        g.children.push(frame);
        if sprites.len()>1{
            for (next,name,x) in [(false,"GalleryPrev",110.0),(true,"GalleryNext",DW-110.0)]{
                g.children.push(self.carousel.arrow(next,name,vec2(0.0,1.0),vec2(x,-FRAME_H*0.5),140.0,vec2(200.0,420.0)));
            }
            let mut pips=self.carousel.pips("GalleryPips",sprites.len(),at);
            place(&mut pips,vec2(0.5,0.0),vec2(0.5,0.0),vec2(0.0,18.0),vec2(DW*0.8,64.0));
            g.children.push(pips);
        }
        g
    }
    /// Prev / next or a pip on the gallery of `n` images; true when one was pressed.
    fn gallery_click(&mut self,node:&mut Node,pointer:Vec2,n:usize)->bool{
        let hit=|path:&str|node.rect(path).is_some_and(|r|r.contains(pointer));
        let at=self.extra.gallery_at%n.max(1);
        let to=if hit(&format!("{DETAILS}/Gallery/GalleryPrev")){(at+n-1)%n}else if hit(&format!("{DETAILS}/Gallery/GalleryNext")){(at+1)%n}
            else if let Some(i)=(0..n).find(|i|hit(&format!("{DETAILS}/Gallery/GalleryPips/Pip{i}"))){i}else{return false};
        self.extra.gallery_at=to;
        if self.filter==ModFilter::Online{self.refresh_online(node);}else{self.details(node);}
        true
    }

    fn worker(&mut self)->&crate::mod_catalog::Worker{
        let root=self.root.clone();
        self.extra.worker.get_or_insert_with(||crate::mod_catalog::Worker::new(&root))
    }
    fn fetch_index(&mut self){self.extra.fetching=true;self.extra.index=None;self.worker().fetch_index();}
    /// A catalogue image as a sprite name, asked for once (None until it's in the cache).
    fn catalog_art(&mut self,sprite:String,art:&crate::mod_catalog::Art)->Option<String>{
        if self.extra.art_ready.contains(&sprite){return Some(sprite);}
        if self.extra.art_asked.insert(sprite.clone()){let a=art.clone();self.worker().art(sprite,a);}
        None
    }
    fn poll_catalog(&mut self,node:&mut Node){
        let Some(worker)=&self.extra.worker else{return};
        let done=worker.poll();
        if done.is_empty(){return;}
        for d in done{
            match d{
                crate::mod_catalog::Done::Index(r)=>{self.extra.fetching=false;self.extra.index=Some(r);self.extra.online_focus=0;}
                crate::mod_catalog::Done::Art(sprite,Ok(path))=>self.extra.art_new.push((sprite,path)),
                crate::mod_catalog::Done::Art(_,Err(_))=>{}
                crate::mod_catalog::Done::Installed(id,r)=>{
                    self.extra.installing=None;
                    self.catalog=Catalog::scan(&modding::directory(&self.root));self.icons_dirty=true;
                    self.notice=Some(match r{Ok(v)=>format!("Installed {id} {v}. Turn it on in the All tab."),Err(e)=>format!("Couldn't install {id}: {e}")});
                    // (An enabled mod that changed is reloaded, as Reload Mods does.)
                    let mut ids:Vec<_>=self.selected.iter().cloned().collect();ids.sort();self.pending=Some(ids);
                }
            }
        }
        // (Art that just arrived is registered by warm_icons first: paint on the next frame.)
        if self.filter==ModFilter::Online{self.refresh_online(node);}
    }
    fn refresh_online(&mut self,node:&mut Node){
        let mut list=Vec::new();
        let entries=match &self.extra.index{Some(Ok(i))=>i.mods.clone(),_=>Vec::new()};
        let message=match &self.extra.index{
            None=>Some("Loading the mod catalogue...".to_owned()),
            Some(Err(e))=>Some(format!("The mod catalogue couldn't be loaded: {e}\nYour installed mods still work. Press Online to try again.")),
            Some(Ok(_)) if entries.is_empty()=>Some("The catalogue has no mods for this version yet.".to_owned()),
            _=>None,
        };
        if self.extra.online_focus>=entries.len(){self.extra.online_focus=0;}
        let query=self.query.to_lowercase();
        for (i,m) in entries.iter().enumerate(){
            let hay=format!("{} {} {} {}",m.name,m.id,m.author,m.description).to_lowercase();
            if !query.split_whitespace().all(|t|hay.contains(t)){continue;}
            let icon=m.icon.as_ref().and_then(|a|self.catalog_art(format!("mod-catalog/{}/icon",m.id),a)).unwrap_or_else(||MODS_BUTTON_SPRITE.into());
            let standing=crate::mod_catalog::standing(m,&self.catalog);
            let state=match standing{crate::mod_catalog::Standing::Installed=>"Installed",crate::mod_catalog::Standing::Update=>"Update available",_=>"Not installed"};
            let by=if m.author.is_empty(){String::new()}else{format!("by {} \u{2022} ",m.author)};
            let color=if standing==crate::mod_catalog::Standing::Update{YELLOW}else{Color::from_rgba(212,230,250,255)};
            list.push(self.list_row(format!("Cat{i}"),self.extra.online_focus==i,&icon,&m.name,Some(("Summary",format!("{by}v{} \u{2022} {state}",m.version),color)),None));
        }
        if let Some(message)=&message{list.push(self.para("Empty",message,55.0,ROW_W));}
        if let Some(content)=node.find_mut(LIST){replace_children(content,list);}
        // The selected listing's page.
        let mut children=Vec::new();
        if let Some(m)=entries.get(self.extra.online_focus).cloned(){
            if !m.gallery.is_empty(){
                let sprites:Vec<Option<String>>=m.gallery.iter().enumerate().map(|(g,a)|self.catalog_art(format!("mod-catalog/{}/g{g}",m.id),a)).collect();
                children.push(self.gallery_block(&sprites));
            }
            let icon=m.icon.as_ref().and_then(|a|self.catalog_art(format!("mod-catalog/{}/icon",m.id),a)).unwrap_or_else(||MODS_BUTTON_SPRITE.into());
            let mut v=format!("Version {}",m.version);if !m.author.is_empty(){v.push_str(&format!(" \u{2022} by {}",m.author));}
            let standing=crate::mod_catalog::standing(&m,&self.catalog);
            let label=if self.extra.installing.as_deref()==Some(m.id.as_str()){"Installing..."}else{match standing{
                crate::mod_catalog::Standing::Installed=>"Installed",crate::mod_catalog::Standing::Update=>"Update",_=>"Install"}};
            let mut action=self.control_button("CatalogAction",label,vec2(560.0,120.0));
            if standing==crate::mod_catalog::Standing::Installed||self.extra.installing.is_some(){action.alpha=0.5;}
            children.push(self.detail_header(&icon,&m.name,GOOD,&v,Some(action)));
            if !m.description.is_empty(){children.push(self.para("Description",&m.description,52.0,0.0));}
            if !m.tags.is_empty(){children.push(self.para("Tags",&format!("Tags: {}",m.tags.join(", ")),48.0,0.0));}
            children.push(self.para("Safety","Downloads are checked against the catalogue's size and checksum, and installed only if the mod is valid. A mod changes the game only once you turn it on.",44.0,0.0));
        }
        if let Some(content)=node.find_mut(DETAILS){replace_children(content,children);}
        self.footer(node);
    }
    fn click_online(&mut self,node:&mut Node,pointer:Vec2)->bool{
        let hit=|n:&Node,path:&str|n.rect(path).is_some_and(|r|r.contains(pointer));
        let entries=match &self.extra.index{Some(Ok(i))=>i.mods.clone(),_=>return false};
        if let Some(m)=entries.get(self.extra.online_focus){
            if self.gallery_click(node,pointer,m.gallery.len().max(1)){return true;}
            if hit(node,&format!("{DETAILS}/Header/CatalogAction")){
                if self.extra.installing.is_none()&&crate::mod_catalog::standing(m,&self.catalog)!=crate::mod_catalog::Standing::Installed{
                    self.extra.installing=Some(m.id.clone());self.notice=None;let e=m.clone();self.worker().install(e);self.refresh_online(node);
                }
                return true;
            }
        }
        if let Some(i)=(0..entries.len()).find(|i|hit(node,&format!("{LIST}/Cat{i}"))){
            if self.extra.online_focus!=i{self.extra.gallery_at=0;}
            self.extra.online_focus=i;self.reset_details=true;self.refresh_online(node);return true;
        }
        false
    }

    // ---- The Community tab: BTD6 community mods added by code (community_mods.rs) ----
    fn code_text(&mut self,text:&str,erase:bool,select_all:bool){
        let e=&mut self.extra;
        if select_all{e.code_select_all=true;}
        if erase{if e.code_select_all{e.code.clear();}else{e.code.pop();}e.code_select_all=false;}
        for c in text.chars().filter(|c|!c.is_control()){
            if e.code_select_all{e.code.clear();e.code_select_all=false;}
            // (Room for a pasted share link with some text around it.)
            if e.code.chars().count()<200{e.code.push(c);}
        }
    }
    /// Add: the code checked as BTD6 checks it, then one background request (or a cached answer).
    fn submit_code(&mut self,node:&mut Node){
        self.extra.code_focus=false;
        match crate::community_mods::parse_code(&self.extra.code){
            Err(e)=>self.notice=Some(e),
            Ok(code)=>{
                let root=self.root.clone();
                self.notice=Some(match self.extra.community.add(&root,code.clone()){Ok(())=>format!("Adding {code}..."),Err(e)=>e});
            }
        }
        self.refresh_community(node);
    }
    fn poll_community(&mut self,node:&mut Node){
        let mut changed=false;
        if let Some(r)=self.extra.listing_fetch.poll(){self.extra.listing=Some(r);changed=true;}
        if let Some((code,r))=self.extra.community.poll(){
            use crate::community_mods::Outcome;
            let name=crate::community_mods::list(&self.root).into_iter().enumerate().find(|(_,m)|m.code==code);
            if let Some((i,_))=&name{self.extra.community_focus=*i;}
            let name=name.map_or(code.clone(),|(_,m)|m.name);
            self.notice=Some(match r{
                Ok(Outcome::Downloaded)=>{self.extra.code.clear();format!("Added {name} ({code}). Importing it...")}
                Ok(Outcome::Unchanged)=>{self.extra.code.clear();format!("{name} ({code}) is up to date.")}
                Ok(Outcome::Recent(_))=>{self.extra.code.clear();format!("{name} ({code}) was checked less than 20 minutes ago; using the downloaded copy.")}
                Err(e)=>e,
            });
            // (The import skips packages it already converted, so a re-run is quick.)
            crate::official_mods::refresh_in_background(&self.root);
            changed=true;
        }
        let finished=crate::official_mods::finished();
        if finished!=self.extra.imports_seen{
            self.extra.imports_seen=finished;
            self.catalog=Catalog::scan(&modding::directory(&self.root));self.icons_dirty=true;
            // (Rows, the greyed BTD6 mods included, come from the new import.)
            let key=self.focus.and_then(|i|self.rows.get(i)).map(|r|r.key.clone());
            self.rows=cards(&self.root,&self.catalog,&self.selected,&self.overrides,&self.switch_overrides);
            self.focus=key.and_then(|k|self.rows.iter().position(|r|r.key==k)).or_else(||(!self.rows.is_empty()).then_some(0));
            changed=true;
        }
        if changed{if self.filter==ModFilter::Community{self.refresh_community(node);}else if self.filter!=ModFilter::Online{self.refresh_list(node);}}
    }
    fn refresh_community(&mut self,node:&mut Node){
        use crate::community_mods::{self as cm,Import};
        self.ensure_toolbar(node);self.paint_toolbar(node);
        let query=self.query.to_lowercase();
        let all=cm::list(&self.root);
        if self.extra.community_focus>=all.len(){self.extra.community_focus=0;}
        let mut list=Vec::new();
        // The code field and Add, over the downloaded mods.
        let mut entry=block();entry.name="CodeEntry".into();entry.rt.size=vec2(ROW_W,250.0);entry.le_pref=entry.rt.size;
        let mut caption=self.text("Caption","Add a mod by its BTD6 code",80.0,false);
        place(&mut caption,vec2(0.0,1.0),vec2(0.0,1.0),vec2(10.0,0.0),vec2(ROW_W-20.0,80.0));
        if let Some(t)=&mut caption.txt{t.size=46.0;t.max=46.0;t.min=32.0;t.auto=true;t.wrap=false;t.color=WHITE;}
        entry.children.push(caption);
        let field_w=ROW_W-400.0;
        let focus=self.extra.code_focus;
        let mut field=panel("Code",vec2(field_w,130.0),if focus{Color::from_rgba(255,213,56,255)}else{Color::from_rgba(118,172,230,255)});
        if let Some(img)=&mut field.img{img.ppum=3.0;}
        place(&mut field,vec2(0.0,0.0),vec2(0.0,0.0),vec2(0.0,15.0),vec2(field_w,130.0));
        let mut backing=panel("Backing",Vec2::ZERO,Color::from_rgba(42,76,120,255));
        backing.rt.amin=Vec2::ZERO;backing.rt.amax=Vec2::ONE;backing.rt.size=vec2(-10.0,-10.0);
        if let Some(img)=&mut backing.img{img.ppum=3.0;}field.children.push(backing);
        let mut icon=panel("Icon",vec2(70.0,70.0),WHITE);
        if let Some(img)=&mut icon.img{img.sprite=Some(CODE_SPRITE.into());img.kind=0;img.preserve=true;}
        place(&mut icon,vec2(0.0,0.5),vec2(0.5,0.5),vec2(65.0,0.0),vec2(70.0,70.0));field.children.push(icon);
        let count=self.extra.code.chars().count();
        let shown=if count>40{format!("...{}",self.extra.code.chars().skip(count-37).collect::<String>())}else{self.extra.code.clone()};
        let (label,color)=if focus{(format!("{shown} |"),YELLOW)}else if shown.is_empty(){("Mod code, e.g. ABCDEFG".to_owned(),MUTED)}else{(shown,WHITE)};
        let mut typed=self.text("Text",&label,100.0,false);
        place(&mut typed,vec2(0.0,0.5),vec2(0.0,0.5),vec2(120.0,0.0),vec2(field_w-150.0,100.0));
        if let Some(t)=&mut typed.txt{t.size=54.0;t.max=54.0;t.min=34.0;t.auto=true;t.wrap=false;t.color=color;}
        field.children.push(typed);entry.children.push(field);
        let busy=self.extra.community.busy.is_some();
        let mut add=self.control_button("AddCode",if busy{"Adding..."}else{"Add"},vec2(370.0,130.0));
        place(&mut add,vec2(1.0,0.0),vec2(1.0,0.0),vec2(0.0,15.0),vec2(370.0,130.0));
        if busy{add.alpha=0.5;}
        entry.children.push(add);list.push(entry);
        let mut shown_any=false;
        for (i,m) in all.iter().enumerate(){
            let hay=format!("{} {} {}",m.name,m.code,m.description).to_lowercase();
            if !query.split_whitespace().all(|t|hay.contains(t)){continue;}
            shown_any=true;
            let (state,color)=match cm::import_state(&self.root,&m.code){
                Import::Imported(_)=>("Imported".to_owned(),Color::from_rgba(212,230,250,255)),
                Import::Skipped(_)=>("can't import yet".to_owned(),BAD),
                Import::Pending=>(if crate::official_mods::running(){"Importing..."}else{"Not imported yet"}.to_owned(),YELLOW),
            };
            list.push(self.list_row(format!("Com{i}"),self.extra.community_focus==i,MODS_BUTTON_SPRITE,&m.name,Some(("Summary",format!("Code {} \u{2022} {state}",m.code),color)),None));
        }
        if !shown_any{
            let message=if all.is_empty(){"No community mods added yet.\nPick one from the list below, or paste the 7-letter code of a mod someone shared from BTD6 (or its join.btd6.com/Mod link) and press Add."}else{"No added mods match your search."};
            list.push(self.para("Empty",message,50.0,ROW_W));
        }
        self.listing_rows(&mut list);
        if let Some(content)=node.find_mut(LIST){replace_children(content,list);}
        // The picked listed mod's page, else the selected download's.
        let mut children=Vec::new();
        let picked=self.extra.listing_pick.as_ref().and_then(|code|match &self.extra.listing{Some(Ok(l))=>l.mods.iter().find(|m|&m.id==code).cloned(),_=>None});
        if let Some(m)=picked{
            let added=all.iter().any(|d|d.code==m.id);
            let busy=self.extra.community.busy.as_deref()==Some(m.id.as_str());
            let mut add=self.control_button("AddListed",if busy{"Adding..."}else if added{"Added"}else{"Add"},vec2(560.0,120.0));
            if added||self.extra.community.busy.is_some(){add.alpha=0.5;}
            let mut line=format!("Code {}",m.id);
            if !m.author.is_empty(){line.push_str(&format!(" \u{2022} by {}",m.author));}
            if !m.game_version.is_empty(){line.push_str(&format!(" \u{2022} BTD6 {}",m.game_version));}
            children.push(self.detail_header(MODS_BUTTON_SPRITE,&m.name,GOOD,&line,Some(add)));
            let mut stats=vec![format!("{} plays, {} upvotes in BTD6.",cm::count(m.plays),cm::count(m.upvotes))];
            if !m.mod_type.is_empty(){stats.push(format!("Type: {}.",m.mod_type));}
            if let Some(day)=m.created.get(..10){stats.push(format!("Published {day}."));}
            children.push(self.para("ListedStats",&stats.join(" "),50.0,0.0));
            children.push(self.para("About",&format!("From BTD6's Content Browser (Mods). Add downloads it once from Ninja Kiwi's public content server (no account), keeps it on this PC and imports it like a mod made with BTD6's Mod Editor.{}",if added{" It's in your added mods above."}else{""}),42.0,0.0));
        }else if let Some(m)=all.get(self.extra.community_focus){
            let mut line=format!("Code {}",m.code);
            if !m.version.is_empty(){line.push_str(&format!(" \u{2022} Version {}",m.version));}
            if !m.game_version.is_empty(){line.push_str(&format!(" \u{2022} BTD6 {}",m.game_version));}
            let remove=self.control_button("RemoveCommunity","Remove",vec2(560.0,120.0));
            children.push(self.detail_header(MODS_BUTTON_SPRITE,&m.name,GOOD,&line,Some(remove)));
            if !m.description.is_empty(){children.push(self.para("Description",&m.description,52.0,0.0));}
            children.push(self.text("ImportTitle","IN RUSTTD6",110.0,true));
            let (status,bad)=match cm::import_state(&self.root,&m.code){
                Import::Imported(id)=>(format!("Imported as the mod \"{id}\". Switch it on in the All tab."),false),
                Import::Skipped(why)=>(format!("RustTD6 can't import this mod exactly yet, so it's greyed out in the All tab: {}.",why.join("; ")),true),
                Import::Pending if crate::official_mods::running()=>("Importing...".to_owned(),false),
                Import::Pending if !self.root.join("game_model/sim_guids.bytes").is_file()=>("Not imported: this install's game data is older than BTD6 58.0. Run setup again.".to_owned(),true),
                Import::Pending=>("Not imported yet. Press Reload Mods.".to_owned(),false),
            };
            let mut p=self.para("ImportState",&status,50.0,0.0);
            if bad{if let Some(t)=&mut p.txt{t.color=BAD;}}
            children.push(p);
            let when=if m.fetched==0{String::new()}else{let ago=crate::community_mods::now().saturating_sub(m.fetched)/60;
                if ago<2{" just now".into()}else if ago<120{format!(" {ago} minutes ago")}else{format!(" {} hours ago",ago/60)}};
            let icon=if m.icon_layers>0{format!(" Its Icon Studio icon ({} layer{}) isn't drawn yet.",m.icon_layers,if m.icon_layers==1{""}else{"s"})}else{String::new()};
            children.push(self.para("About",&format!("Downloaded from Ninja Kiwi's public content server{when}; kept only on this PC. BTD6 shows the maker's name from Ninja Kiwi's account service, which RustTD6 doesn't use, so it isn't shown here.{icon}"),42.0,0.0));
        }else{
            children.push(self.para("About","Pick a mod from BTD6's community list, or add one someone shared by its 7-letter code. RustTD6 downloads it once from Ninja Kiwi's public content server (no account, no login), keeps it on this PC and imports it like a mod made with BTD6's Mod Editor.\n\nThe search box above searches the list too.",48.0,0.0));
        }
        if let Some(content)=node.find_mut(DETAILS){replace_children(content,children);}
        self.footer(node);
    }
    /// The community list under the added mods: how many of BTD6's mods it holds, the sort
    /// buttons, a page of rows (`Lst{k}`, k in the sorted, searched order) and Show More.
    fn listing_rows(&self,list:&mut Vec<Node>){
        use crate::community_mods as cm;
        let mut title=self.text("BrowseTitle","BTD6 COMMUNITY MODS",110.0,true);
        if let Some(t)=&mut title.txt{t.size=60.0;t.max=60.0;t.min=40.0;t.auto=true;}
        list.push(title);
        let l=match &self.extra.listing{
            Some(Ok(l))=>l,
            Some(Err(e))=>{list.push(self.para("BrowseState",&format!("The community list couldn't be loaded: {e}\nAdding by code still works. Press Community to try again."),46.0,ROW_W));return;}
            None=>{list.push(self.para("BrowseState","Loading the community list...",46.0,ROW_W));return;}
        };
        list.push(self.para("BrowseState",&cm::indexed_line(l),44.0,ROW_W));
        let mut sorts=block();sorts.name="Sorts".into();sorts.rt.size=vec2(ROW_W,150.0);sorts.le_pref=sorts.rt.size;
        let w=(ROW_W-40.0)/3.0;
        for (i,(sort,name,label)) in cm::Sort::ALL.iter().enumerate(){
            let mut b=self.control_button(name,label,vec2(w,130.0));
            place(&mut b,vec2(0.0,0.5),vec2(0.0,0.5),vec2(i as f32*(w+20.0),0.0),vec2(w,130.0));
            if let Some(t)=b.find_mut("Text").and_then(|n|n.txt.as_mut()){t.size=48.0;t.max=48.0;t.min=30.0;}
            if *sort==self.extra.listing_sort{if let Some(img)=&mut b.img{img.sprite=Some("GreenBtnLong".into());}}
            sorts.children.push(b);
        }
        list.push(sorts);
        let shown=cm::view(l,&self.query,self.extra.listing_sort);
        let limit=self.extra.listing_limit.max(LISTING_PAGE);
        for (k,m) in shown.iter().take(limit).enumerate(){
            let picked=self.extra.listing_pick.as_deref()==Some(m.id.as_str());
            list.push(self.list_row(format!("Lst{k}"),picked,MODS_BUTTON_SPRITE,&m.name,Some(("Summary",cm::summary(m),Color::from_rgba(212,230,250,255))),None));
        }
        if shown.is_empty(){list.push(self.para("BrowseEmpty",if l.mods.is_empty(){"The community list is empty for now."}else{"No listed mods match your search."},46.0,ROW_W));}
        if shown.len()>limit{
            let mut more=self.control_button("ShowMore",&format!("Show more ({} left)",cm::count((shown.len()-limit) as u64)),vec2(ROW_W*0.6,130.0));
            more.le_pref=vec2(ROW_W,150.0);list.push(more);
        }
    }
    /// Sort buttons, Show More, a listed row, and the picked mod's Add.
    fn click_listing(&mut self,node:&mut Node,pointer:Vec2)->bool{
        use crate::community_mods as cm;
        let hit=|n:&Node,path:&str|n.rect(path).is_some_and(|r|r.contains(pointer));
        let Some(Ok(l))=&self.extra.listing else{return false};
        let shown:Vec<String>=cm::view(l,&self.query,self.extra.listing_sort).into_iter().take(self.extra.listing_limit.max(LISTING_PAGE)).map(|m|m.id.clone()).collect();
        for (sort,name,_) in cm::Sort::ALL{
            if hit(node,&format!("{LIST}/Sorts/{name}")){
                self.extra.listing_sort=sort;self.extra.listing_limit=LISTING_PAGE;self.reset_list=true;self.refresh_community(node);return true;
            }
        }
        if hit(node,&format!("{LIST}/ShowMore")){
            self.extra.listing_limit=self.extra.listing_limit.max(LISTING_PAGE)+LISTING_PAGE;self.refresh_community(node);return true;
        }
        if let Some(k)=(0..shown.len()).find(|k|hit(node,&format!("{LIST}/Lst{k}"))){
            self.reset_details|=self.extra.listing_pick.as_deref()!=Some(shown[k].as_str());
            self.extra.code_focus=false;self.extra.listing_pick=Some(shown[k].clone());self.refresh_community(node);return true;
        }
        if let Some(code)=self.extra.listing_pick.clone(){
            if hit(node,&format!("{DETAILS}/Header/AddListed")){
                let added=cm::list(&self.root).iter().any(|d|d.code==code);
                if !added&&self.extra.community.busy.is_none(){
                    let root=self.root.clone();
                    self.notice=Some(match self.extra.community.add(&root,code.clone()){Ok(())=>format!("Adding {code}..."),Err(e)=>e});
                    self.refresh_community(node);
                }
                return true;
            }
        }
        false
    }
    fn click_community(&mut self,node:&mut Node,pointer:Vec2)->bool{
        let hit=|n:&Node,path:&str|n.rect(path).is_some_and(|r|r.contains(pointer));
        if hit(node,&format!("{LIST}/CodeEntry/AddCode")){
            if self.extra.community.busy.is_none(){self.submit_code(node);}
            return true;
        }
        if hit(node,&format!("{LIST}/CodeEntry/Code")){
            self.search_focus=false;self.extra.code_focus=true;self.extra.code_select_all=true;self.refresh_community(node);return true;
        }
        if self.click_listing(node,pointer){return true;}
        let was=std::mem::take(&mut self.extra.code_focus);
        let all=crate::community_mods::list(&self.root);
        if let Some(m)=all.get(self.extra.community_focus).filter(|_|self.extra.listing_pick.is_none()){
            if hit(node,&format!("{DETAILS}/Header/RemoveCommunity")){
                match crate::community_mods::remove(&self.root,&m.code){
                    Ok(ids)=>{
                        let before=self.selected.len();
                        for id in &ids{self.selected.remove(id);}
                        if self.selected.len()!=before{let mut v:Vec<_>=self.selected.iter().cloned().collect();v.sort();self.pending=Some(v);}
                        self.catalog=Catalog::scan(&modding::directory(&self.root));self.icons_dirty=true;
                        self.rows=cards(&self.root,&self.catalog,&self.selected,&self.overrides,&self.switch_overrides);
                        self.notice=Some(format!("Removed {} ({}).",m.name,m.code));
                    }
                    Err(e)=>self.notice=Some(e),
                }
                self.reset_details=true;self.refresh_community(node);return true;
            }
        }
        if let Some(i)=(0..all.len()).find(|i|hit(node,&format!("{LIST}/Com{i}"))){
            self.reset_details|=self.extra.community_focus!=i||self.extra.listing_pick.is_some();
            self.extra.community_focus=i;self.extra.listing_pick=None;self.refresh_community(node);return true;
        }
        if was{self.refresh_community(node);}
        false
    }
}
fn open_folder(path:&Path)->Result<(),String>{
    std::fs::create_dir_all(path).map_err(|_|"Could not create the Mods folder.".to_owned())?;
    #[cfg(target_os="windows")] let mut command=std::process::Command::new("explorer.exe");
    #[cfg(target_os="macos")] let mut command=std::process::Command::new("open");
    #[cfg(not(any(target_os="windows",target_os="macos")))] let mut command=std::process::Command::new("xdg-open");
    command.arg(path).spawn().map(|_|()).map_err(|_|"Could not open the Mods folder. It is next to BTD6.exe.".into())
}

/// Add one native-looking menu button once; no images are decoded per frame.
pub(super) fn add_home_button(node:&mut Node,runtime:&mut serde_json::Value){
    const MAIN:&str="MainMenuCanvas/MainMenu";
    if node.find(&format!("{MAIN}/Mods")).is_some(){return;}
    let Some(mut button)=node.find(&format!("{MAIN}/Settings")).cloned() else{return;};
    button.name="Mods".into();button.set_active("Flag",false);button.set_active("NewTowerDot",false);
    // Selected original clipboard/pencil artwork, with native hover/press feedback.
    button.rt.amin=vec2(1.0,0.0);button.rt.amax=button.rt.amin;button.rt.pivot=vec2(1.0,0.0);
    button.rt.pos=vec2(-60.0,75.0);button.rt.size=vec2(315.0,315.0);
    let button_size=button.rt.size;
    if let Some(image)=button.find_mut("Button"){
        image.rt.amin=vec2(0.5,0.5);image.rt.amax=image.rt.amin;image.rt.pivot=vec2(0.5,0.5);
        image.rt.pos=Vec2::ZERO;image.rt.size=button_size;
    }
    button.set_sprite("Button",Some(MODS_BUTTON_SPRITE));
    // Use the same outlined title font and material as the other home captions.
    if let Some(mut label)=node.find(&format!("{MAIN}/BottomButtonGroup/Knowledge/KnowledgeAnim/Button/Text")).cloned(){
        label.name="Text".into();label.active=true;
        label.rt.amin=vec2(0.5,0.0);label.rt.amax=label.rt.amin;label.rt.pivot=vec2(0.5,0.5);
        // Keep the native 90-unit font, 200-unit text box, bottom alignment and
        // character spacing. Fit the caption beside Knowledge on the same baseline.
        label.rt.pos=vec2(0.0,52.5);label.rt.size=vec2(360.0,200.0);
        label.rt.scale=node.find(&format!("{MAIN}/BottomButtonGroup")).map(|n|n.rt.scale).unwrap_or(Vec2::ONE);
        if let Some(text)=&mut label.txt{text.text="MODS".into();}
        if let Some(image)=button.find_mut("Button"){image.children.push(label);}
    }
    button.active=false;
    if let Some(main)=node.find_mut(MAIN){main.children.push(button);}
    // Reuse the authored hover/press clips too; alias bindings just once at load.
    if let Some(animators)=runtime["animators"].as_array_mut(){
        let from=format!("{MAIN}/Settings/Button");let to=format!("{MAIN}/Mods/Button");
        let copies:Vec<_>=animators.iter().filter(|a|a["path"].as_str()==Some(from.as_str())).cloned().map(|mut a|{
            a["path"]=serde_json::json!(to);
            for clip in a["clips"].as_array_mut().into_iter().flatten(){
                for binding in clip["bindings"].as_array_mut().into_iter().flatten(){
                    if let Some(path)=binding["path"].as_str().filter(|p|p.starts_with(&from)){
                        binding["path"]=serde_json::json!(format!("{to}{}",&path[from.len()..]));
                    }
                }
            }
            a
        }).collect();animators.extend(copies);
        // Home captions rise in with the authored Knowledge bounce. Offset the curve
        // to our bottom-right resting position; keep its timing and tangents intact.
        for animator in animators.iter_mut().filter(|a|a["controller"]=="HomeScreen") {
            for clip in animator["clips"].as_array_mut().into_iter().flatten(){
                let copies:Vec<_>=clip["bindings"].as_array().into_iter().flatten()
                    .filter(|b|b["path"]==format!("{MAIN}/BottomButtonGroup/Knowledge/KnowledgeAnim") && b["property"]=="m_AnchoredPosition.y")
                    .cloned().map(|mut b|{
                        b["path"]=serde_json::json!(format!("{MAIN}/Mods"));
                        for key in ["start","end"] {for v in b[key].as_array_mut().into_iter().flatten(){if let Some(x)=v.as_f64(){*v=serde_json::json!(x+75.0);}}}
                        for curve in b["curves"].as_array_mut().into_iter().flatten(){for key in curve.as_array_mut().into_iter().flatten(){if let Some(x)=key[4].as_f64(){key[4]=serde_json::json!(x+75.0);}}}
                        b
                    }).collect();
                if let Some(bindings)=clip["bindings"].as_array_mut(){bindings.extend(copies);}
            }
        }

    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::modding::{Entry,Manifest};
    use serde_json::json;
    #[test]
    fn selected_button_is_slightly_larger_in_bottom_right_corner(){
        let mut node=Node::from_json(&json!({"name":"Scene","active":true,"children":[{"name":"MainMenuCanvas","active":true,"children":[
            {"name":"MainMenu","active":true,"children":[{"name":"Settings","active":true,"children":[
                {"name":"Button","active":true,"comps":[{"type":"Image","enabled":true,"sprite":"OptionsBtn"}]}]}]}]}]}));
        add_home_button(&mut node,&mut json!({"animators":[]}));
        let button=node.find("MainMenuCanvas/MainMenu/Mods").unwrap();
        assert_eq!(button.rt.amin,vec2(1.0,0.0));assert_eq!(button.rt.pivot,vec2(1.0,0.0));
        assert_eq!(button.rt.pos,vec2(-60.0,75.0));assert_eq!(button.rt.size,vec2(315.0,315.0));
        let image=button.find("Button").unwrap();assert_eq!(image.rt.size,button.rt.size);
        assert_eq!(image.img.as_ref().unwrap().sprite.as_deref(),Some(MODS_BUTTON_SPRITE));
    }
    #[test]
    fn search_matches_case_insensitive_names_ids_and_descriptions_without_changing_enabled_mods(){
        let mut alpha=entry("alpha");alpha.manifest.as_mut().unwrap().description="Healing towers and custom rounds".into();
        let (mut browser,mut node)=fixture(vec![alpha,entry("beta")],HashSet::from(["alpha".into()]));
        browser.search_focus=true;browser.search_text(&mut node,"HEALING rounds",false,true);
        assert!(node.find(&format!("{LIST}/Mod0")).is_some());assert!(node.find(&format!("{LIST}/Mod1")).is_none());
        assert_eq!(browser.focus,Some(0));assert!(browser.reset_list);assert!(browser.pending.is_none());
        browser.search_text(&mut node,"BETA",false,true);
        assert_eq!(browser.focus,Some(1));assert!(node.find(&format!("{LIST}/Mod0")).is_none());
        browser.search_text(&mut node,"no such mod",false,true);assert!(browser.focus.is_none());
        assert!(node.find(&format!("{LIST}/Empty")).is_some());
        click(&mut browser,&mut node,&format!("{TOOLS}/Search/Clear"));
        assert!(browser.query.is_empty());assert_eq!(browser.focus,Some(0));
        assert_eq!(browser.selected,HashSet::from(["alpha".into()]));assert!(browser.pending.is_none());
        let long="x".repeat(100);browser.search_text(&mut node,&long,false,true);
        assert_eq!(browser.query,long);assert!(node.find(&format!("{TOOLS}/Search/Text")).unwrap().txt.as_ref().unwrap().text.chars().count()<=56);
    }
    #[test]
    fn status_filters_combine_with_search_and_toggling_does_not_drop_hidden_enabled_mods(){
        let (mut browser,mut node)=fixture(vec![entry("alpha"),entry("beta"),entry("gamma")],HashSet::from(["alpha".into(),"gamma".into()]));
        click(&mut browser,&mut node,&format!("{TOOLS}/Enabled"));
        assert!(node.find(&format!("{LIST}/Mod1")).is_none());assert!(node.find(&format!("{LIST}/Mod2")).is_some());
        browser.search_text(&mut node,"alpha",false,true);
        click(&mut browser,&mut node,&format!("{LIST}/Mod0/Toggle"));
        assert_eq!(browser.pending.take().unwrap(),vec!["gamma"]);assert!(browser.focus.is_none());
        click(&mut browser,&mut node,&format!("{TOOLS}/Disabled"));
        assert_eq!(browser.focus,Some(0));assert!(node.find(&format!("{LIST}/Mod1")).is_none());
        browser.search_text(&mut node,"",true,true);
        assert!(node.find(&format!("{LIST}/Mod0")).is_some());assert!(node.find(&format!("{LIST}/Mod1")).is_some());
        assert!(node.find(&format!("{LIST}/Mod2")).is_none());
        click(&mut browser,&mut node,&format!("{TOOLS}/All"));assert!(node.find(&format!("{LIST}/Mod2")).is_some());
    }
    #[test]
    fn leaving_search_for_a_number_field_moves_keyboard_focus_without_clearing_the_query(){
        let manifest=Manifest::parse(include_bytes!("../../mods/practice-start/mod.json")).unwrap();
        let (mut browser,mut node)=fixture(vec![Entry{folder:"practice".into(),manifest:Ok(manifest)}],HashSet::new());
        click(&mut browser,&mut node,&format!("{TOOLS}/Search"));browser.search_text(&mut node,"practice",false,false);
        assert!(browser.search_focus);assert!(browser.dismiss(&mut node));assert!(!browser.search_focus);
        assert_eq!(browser.query,"practice");
        click(&mut browser,&mut node,&format!("{TOOLS}/Search"));
        click(&mut browser,&mut node,&format!("{DETAILS}/starting_cash/Input"));
        assert!(!browser.search_focus);assert!(browser.edit.is_some());assert_eq!(browser.query,"practice");
    }
    #[test]
    fn clicking_another_field_or_switch_commits_once_and_performs_the_click(){
        let manifest=Manifest::parse(include_bytes!("../../mods/practice-start/mod.json")).unwrap();
        let (mut browser,mut node)=fixture(vec![Entry{folder:"practice".into(),manifest:Ok(manifest)}],HashSet::new());
        click(&mut browser,&mut node,&format!("{DETAILS}/starting_cash/Input"));
        browser.edit_text(&mut node,"250000",false,false);
        click(&mut browser,&mut node,&format!("{DETAILS}/starting_lives/Input"));
        assert_eq!(browser.edit.as_ref().unwrap().key,"starting_lives");
        assert_eq!(browser.pending_settings.take().unwrap()["practice-start"]["starting_cash"],json!(250000.0));
        browser.edit_text(&mut node,"300",false,false);
        click(&mut browser,&mut node,&format!("{LIST}/Mod0/Toggle"));
        assert!(browser.edit.is_none());assert_eq!(browser.pending.take().unwrap(),vec!["practice-start"]);
        assert_eq!(browser.pending_settings.take().unwrap()["practice-start"]["starting_lives"],json!(300.0));
    }
    #[test]
    fn typed_settings_validate_commit_and_cancel_without_enabling_the_mod(){
        let manifest=Manifest::parse(include_bytes!("../../mods/practice-start/mod.json")).unwrap();
        let (mut browser,mut node)=fixture(vec![Entry{folder:"practice".into(),manifest:Ok(manifest)}],HashSet::new());
        browser.begin_edit(&mut node,"starting_cash");browser.edit_text(&mut node,"250000",false,false);
        assert!(browser.commit_edit(&mut node));
        assert_eq!(browser.pending_settings.take().unwrap()["practice-start"]["starting_cash"],json!(250000.0));
        assert!(browser.selected.is_empty());assert!(browser.pending.is_none());
        browser.begin_edit(&mut node,"starting_cash");browser.edit_text(&mut node,"250001",false,false);
        assert!(!browser.commit_edit(&mut node));assert!(browser.pending_settings.is_none());assert!(browser.edit.is_some());
        assert!(node.find(FOOTER).unwrap().active);assert!(browser.cancel_edit(&mut node));
        assert_eq!(browser.rows[0].rules.starting_cash,Some(250000.0));
        browser.begin_edit(&mut node,"starting_lives");browser.edit_text(&mut node,"",true,false);
        assert!(!browser.commit_edit(&mut node));browser.edit_text(&mut node,"300",false,true);
        assert!(browser.commit_edit(&mut node));assert_eq!(browser.rows[0].rules.starting_lives,Some(300.0));
        browser.begin_edit(&mut node,"starting_cash");browser.edit_text(&mut node,"250001",false,false);
        assert!(!browser.commit_edit(&mut node));
        click(&mut browser,&mut node,&format!("{DETAILS}/Header/ResetSettings"));
        assert!(browser.edit.is_none());assert!(browser.overrides.is_empty());
        assert!(browser.pending_settings.take().unwrap().is_empty());
    }
    #[test]
    fn local_icons_require_bounded_png_inside_the_mod_folder(){
        let unique=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let base=std::env::temp_dir().join(format!("rusttd6-mod-icon-{}-{unique}",std::process::id()));
        let root=base.join("local_extracted");let folder=base.join("mods/sample");
        std::fs::create_dir_all(&root).unwrap();std::fs::create_dir_all(&folder).unwrap();
        let file=folder.join("icon.png");
        assert!(mod_icon(&root,"sample",None).is_none());
        let png:&[u8]=&[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,1,0,0,0,1,8,6,0,0,0,31,21,196,137,0,0,0,13,73,68,65,84,120,156,99,80,120,80,240,31,0,5,4,2,112,97,176,11,51,0,0,0,0,73,69,78,68,174,66,96,130];
        std::fs::write(&file,png).unwrap();assert_eq!(mod_icon(&root,"sample",None),Some(file.canonicalize().unwrap()));
        assert!(mod_icon(&root,"..",None).is_none());
        let mut oversized=png.to_vec();oversized[16..20].copy_from_slice(&513u32.to_be_bytes());
        std::fs::write(&file,oversized).unwrap();assert!(mod_icon(&root,"sample",None).is_none());
        std::fs::write(&file,b"not a png").unwrap();assert!(mod_icon(&root,"sample",None).is_none());
        std::fs::remove_file(file).unwrap();std::fs::remove_dir(folder).unwrap();
        std::fs::remove_dir(base.join("mods")).unwrap();std::fs::remove_dir(root).unwrap();std::fs::remove_dir(base).unwrap();
    }
    fn fixture(entries:Vec<Entry>,selected:HashSet<String>)->(Browser,Node){
        fn chain(parts:&[&str])->serde_json::Value{
            let mut n=json!({"name":parts[0],"active":true});
            if parts.len()>1{n["children"]=json!([chain(&parts[1..])]);}n
        }
        let mut canvas=chain(&["Scene","Canvas","JukeboxScreen"]);
        canvas["children"][0]["children"][0]["children"]=json!([
            chain(&["AvailableTracks","Scroll","Container","Content"]),chain(&["Playlist","Scroll","Container","Content"]),
            {"name":"TrackPlayer","active":true}]);
        let node=Node::from_json(&canvas);
        let body=Node::from_json(&json!({"name":"Text","active":true,"comps":[{"type":"TextMeshProUGUI","enabled":true,"m_text":"","m_fontSize":55}]}));
        let mut template=block();template.children=vec![body.clone()];template.children[0].name="TrackName".into();
        let button=block();
        let mut browser=Browser{root:PathBuf::new(),catalog:Catalog{entries},selected,overrides:Overrides::new(),rows:Vec::new(),focus:None,
            query:String::new(),search_focus:false,search_select_all:false,filter:ModFilter::All,reset_list:false,edit:None,icons_dirty:true,template,button,body:body.clone(),title:body,notice:None,reset_details:false,pending:None,pending_settings:None,switch_overrides:Default::default(),pending_switches:None,room:None,extra:Extra::default(),
            carousel:crate::welcome_popup::Carousel::built(),design:Vec::new()};
        let mut node=node;browser.rebuild(&mut node);(browser,node)
    }
    fn entry(id:&str)->Entry{
        Entry{folder:id.into(),manifest:Manifest::parse(&serde_json::to_vec(&json!({"api_version":1,"id":id,"name":id,"version":"1",
            "on_new_sandbox":{"starting_cash":100000}})).unwrap())}
    }
    fn click(browser:&mut Browser,node:&mut Node,path:&str){
        node.find_mut(path).unwrap().screen=Rect::new(10.0,10.0,40.0,40.0);
        assert!(browser.click(node,vec2(20.0,20.0)));
        // A real layout replaces every rect after the action.
        if let Some(n)=node.find_mut(path){n.screen=Rect::default();}
    }
    #[test]
    fn community_tab_checks_codes_lists_downloads_and_removes_them_with_their_import(){
        let base=std::env::temp_dir().join(format!("rusttd6-community-tab-{}",std::process::id()));
        let _=std::fs::remove_dir_all(&base);
        let root=base.join("local_extracted");std::fs::create_dir_all(&root).unwrap();
        let dir=crate::community_mods::folder(&root);std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ABCDEFG.json"),json!({"modPackage":{"manifest":{"id":"fast-darts","name":"Fast Darts","version":"3","gameVersion":"58.0","description":"Darts fly faster."}}}).to_string()).unwrap();
        // What the import made of it (official_mods.py): mods/btd6-fast-darts, switched on.
        let made=modding::directory(&root).join("btd6-fast-darts");std::fs::create_dir_all(&made).unwrap();
        std::fs::write(made.join(".btd6_official.json"),json!({"source":dir.join("ABCDEFG.json").to_string_lossy()}).to_string()).unwrap();
        let (mut browser,mut node)=fixture(vec![entry("btd6-fast-darts")],HashSet::from(["btd6-fast-darts".to_owned()]));
        browser.root=root.clone();
        click(&mut browser,&mut node,&format!("{TOOLS}/Community"));
        assert!(browser.filter==ModFilter::Community);
        assert!(node.find(&format!("{LIST}/CodeEntry/AddCode")).is_some());
        assert!(node.find(&format!("{LIST}/Com0/TrackName")).unwrap().txt.as_ref().unwrap().text.contains("Fast Darts"));
        assert_eq!(node.find(&format!("{DETAILS}/Header/Name")).unwrap().txt.as_ref().unwrap().text,"Fast Darts");
        assert!(node.find(&format!("{DETAILS}/ImportState")).unwrap().txt.as_ref().unwrap().text.contains("btd6-fast-darts"));
        // The field takes typing; a bad code or a map link is refused before any request.
        click(&mut browser,&mut node,&format!("{LIST}/CodeEntry/Code"));
        assert!(browser.extra.code_focus);
        browser.code_text("ABC",false,false);
        click(&mut browser,&mut node,&format!("{LIST}/CodeEntry/AddCode"));
        assert!(browser.notice.as_deref().unwrap().contains("7 letters"));assert!(browser.extra.community.busy.is_none());
        browser.code_text("https://join.btd6.com/Map/ZFVDWEO",false,true);browser.submit_code(&mut node);
        assert!(browser.notice.as_deref().unwrap().contains("map"));assert!(browser.extra.community.busy.is_none());
        // Remove: the download, the imported mod, and its place in the enabled list.
        click(&mut browser,&mut node,&format!("{DETAILS}/Header/RemoveCommunity"));
        assert!(!dir.join("ABCDEFG.json").exists());assert!(!made.exists());
        assert_eq!(browser.pending.take().unwrap(),Vec::<String>::new());
        assert!(node.find(&format!("{LIST}/Com0")).is_none());
        // (Adding by code is the local player's: hidden while viewing a room's mods.)
        browser.room=Some((true,Vec::new()));browser.paint_toolbar(&mut node);
        assert!(!node.find(&format!("{TOOLS}/Community")).unwrap().active);
        let _=std::fs::remove_dir_all(&base);
    }
    #[test]
    fn community_tab_lists_sorts_searches_and_pages_the_catalogue(){
        let base=std::env::temp_dir().join(format!("rusttd6-community-list-{}",std::process::id()));
        let _=std::fs::remove_dir_all(&base);
        let root=base.join("local_extracted");std::fs::create_dir_all(&root).unwrap();
        let (mut browser,mut node)=fixture(Vec::new(),HashSet::new());
        browser.root=root.clone();
        let text=|node:&Node,path:&str|node.find(&format!("{LIST}/{path}")).and_then(|n|n.txt.as_ref().map(|t|t.text.clone()).or_else(||n.find("TrackName").and_then(|t|t.txt.as_ref()).map(|t|t.text.clone()))).unwrap_or_default();
        // Opening the tab asks for the list (no request in unit tests) and says so.
        click(&mut browser,&mut node,&format!("{TOOLS}/Community"));
        assert!(text(&node,"BrowseState").contains("Loading"));
        // 120 synthetic mods: upvotes fall with i, plays rise with i, newest last.
        let mods:Vec<_>=(0..120u64).map(|i|json!({"id":format!("MOD{}{}{}{}",(b'A'+(i/26%26) as u8) as char,(b'A'+(i%26) as u8) as char,'X','Y'),"name":format!("Mod {i}"),
            "author":if i==7{"Seven"}else{""},"created":format!("2026-11-{:02}T00:00:00Z",1+i%28),"plays":i*10,"upvotes":1000-i})).collect();
        let listing=crate::community_mods::parse_listing(json!({"community_version":1,"updated":"2026-12-02T00:00:00Z","total":4321,"mods":mods}).to_string().as_bytes()).unwrap();
        browser.extra.listing=Some(Ok(listing));browser.refresh_community(&mut node);
        assert_eq!(text(&node,"BrowseState"),"Indexed 120 of 4,321 BTD6 community mods (updated 2026-12-02)");
        // Most upvoted first, a page of 50, then Show More.
        assert_eq!(text(&node,"Lst0"),"Mod 0");assert!(node.find(&format!("{LIST}/Lst49")).is_some());assert!(node.find(&format!("{LIST}/Lst50")).is_none());
        assert!(text(&node,"ShowMore/Text").contains("70 left")||node.find(&format!("{LIST}/ShowMore")).is_some());
        click(&mut browser,&mut node,&format!("{LIST}/ShowMore"));
        assert!(node.find(&format!("{LIST}/Lst99")).is_some());
        click(&mut browser,&mut node,&format!("{LIST}/Sorts/SortPlayed"));
        assert_eq!(text(&node,"Lst0"),"Mod 119");assert!(node.find(&format!("{LIST}/Lst50")).is_none());
        // The toolbar search filters the list (name, author, code).
        browser.search_text(&mut node,"seven",false,false);
        assert_eq!(text(&node,"Lst0"),"Mod 7");assert!(node.find(&format!("{LIST}/Lst1")).is_none());
        // Picking a row shows its page with Add (and no Remove).
        click(&mut browser,&mut node,&format!("{LIST}/Lst0"));
        assert_eq!(browser.extra.listing_pick.as_deref(),Some("MODAHXY"));
        assert_eq!(node.find(&format!("{DETAILS}/Header/Name")).unwrap().txt.as_ref().unwrap().text,"Mod 7");
        assert!(node.find(&format!("{DETAILS}/Header/AddListed")).is_some());assert!(node.find(&format!("{DETAILS}/Header/RemoveCommunity")).is_none());
        assert!(node.find(&format!("{DETAILS}/Header/Version")).unwrap().txt.as_ref().unwrap().text.contains("by Seven"));
        // Already downloaded: Add says Added and sends nothing.
        let dir=crate::community_mods::folder(&root);std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("MODAHXY.json"),json!({"modPackage":{"manifest":{"name":"Mod 7"}}}).to_string()).unwrap();
        browser.refresh_community(&mut node);
        click(&mut browser,&mut node,&format!("{DETAILS}/Header/AddListed"));
        assert!(browser.extra.community.busy.is_none());
        // A failed fetch still leaves adding by code.
        browser.extra.listing=Some(Err("offline".into()));browser.refresh_community(&mut node);
        assert!(text(&node,"BrowseState").contains("couldn't be loaded"));assert!(node.find(&format!("{LIST}/CodeEntry/AddCode")).is_some());
        let _=std::fs::remove_dir_all(&base);
    }
    #[test]
    fn selecting_a_mod_is_separate_from_enabling_it_and_conflicts_are_visible(){
        let (mut browser,mut node)=fixture(vec![entry("a"),entry("b")],HashSet::new());
        click(&mut browser,&mut node,&format!("{LIST}/Mod1"));
        assert_eq!(browser.focus,Some(1));assert!(std::mem::take(&mut browser.reset_details));assert!(browser.pending.is_none());assert!(browser.selected.is_empty());
        click(&mut browser,&mut node,&format!("{LIST}/Mod1/Toggle"));
        assert_eq!(browser.pending.take().unwrap(),vec!["b"]);
        click(&mut browser,&mut node,&format!("{LIST}/Mod0"));
        click(&mut browser,&mut node,&format!("{LIST}/Mod0/Toggle"));
        assert_eq!(browser.pending.take().unwrap(),vec!["a","b"]);
        assert!(node.find(&format!("{FOOTER}/Status")).unwrap().txt.as_ref().unwrap().text.contains("More than one"));
        click(&mut browser,&mut node,&format!("{LIST}/Mod0/Toggle"));
        assert_eq!(browser.pending.take().unwrap(),vec!["b"]);
        assert!(!node.find(&format!("{FOOTER}/Status")).unwrap().txt.as_ref().unwrap().text.contains("More than one"));
    }
    #[test]
    fn row_switch_is_instant_and_does_not_change_the_inspected_mod(){
        let (mut browser,mut node)=fixture(vec![entry("a"),entry("b")],HashSet::new());
        assert_eq!(browser.focus,Some(0));
        assert!(node.find(&format!("{LIST}/Mod0/Toggle/Label")).is_none());
        assert!(node.find(&format!("{LIST}/Mod0/State")).is_none());
        assert!(node.find(&format!("{DETAILS}/Status")).is_none());
        assert!(!node.find(FOOTER).unwrap().active);
        click(&mut browser,&mut node,&format!("{LIST}/Mod1/Toggle"));
        assert_eq!(browser.pending.take().unwrap(),vec!["b"]);assert_eq!(browser.focus,Some(0));
        assert!(node.find(&format!("{LIST}/Mod0/Toggle/Label")).is_none());
        assert!(node.find(&format!("{LIST}/Mod0/State")).is_none());
        assert!(node.find(&format!("{DETAILS}/Status")).is_none());
        assert!(!node.find(FOOTER).unwrap().active);
        click(&mut browser,&mut node,&format!("{LIST}/Mod1/Toggle"));
        assert!(browser.pending.take().unwrap().is_empty());assert_eq!(browser.focus,Some(0));
    }
    #[test]
    fn missing_enabled_mod_can_be_removed_and_invalid_mod_cannot_be_enabled(){
        let (mut browser,mut node)=fixture(vec![],HashSet::from(["gone".into()]));
        assert!(browser.rows[0].missing);assert!(node.find(&format!("{LIST}/Mod0/Toggle")).is_some());
        click(&mut browser,&mut node,&format!("{LIST}/Mod0/Toggle"));
        assert!(browser.pending.take().unwrap().is_empty());assert!(browser.rows.is_empty());
        let (_,node)=fixture(vec![Entry{folder:"broken".into(),manifest:Err("Invalid JSON".into())}],HashSet::new());
        assert!(!node.find(&format!("{FOOTER}/Action")).unwrap().active);
    }
    #[test]
    fn mod_settings_buttons_update_preview_and_emit_persistence_without_enabling(){
        let manifest=Manifest::parse(include_bytes!("../../mods/practice-start/mod.json")).unwrap();
        let (mut browser,mut node)=fixture(vec![Entry{folder:"practice".into(),manifest:Ok(manifest.clone())}],HashSet::new());
        click(&mut browser,&mut node,&format!("{DETAILS}/starting_cash/Plus"));
        assert!(browser.pending.is_none());assert!(browser.selected.is_empty());
        let saved=browser.pending_settings.take().unwrap();
        assert_eq!(saved["practice-start"]["starting_cash"].as_f64(),Some(110000.0));
        assert_eq!(browser.rows[0].rules,manifest.resolved(&saved).unwrap());
        assert!(node.find(&format!("{DETAILS}/starting_cash/Input/Text")).unwrap().txt.as_ref().unwrap().text.contains("110,000"));
        click(&mut browser,&mut node,&format!("{DETAILS}/starting_lives/Minus"));
        assert_eq!(browser.pending_settings.take().unwrap()["practice-start"]["starting_lives"].as_f64(),Some(199.0));
        click(&mut browser,&mut node,&format!("{DETAILS}/Header/ResetSettings"));
        assert!(browser.pending_settings.take().unwrap().is_empty());
        assert_eq!(browser.rows[0].rules,manifest.on_new_sandbox);
    }
    #[test]
    fn mod_settings_can_recover_after_author_removes_controls(){
        let (mut browser,mut node)=fixture(vec![entry("a")],HashSet::from(["a".into()]));
        browser.overrides.insert("a".into(),json!({"starting_cash":200000}));browser.rebuild(&mut node);
        assert!(node.find(&format!("{DETAILS}/SettingsError")).is_some());
        click(&mut browser,&mut node,&format!("{DETAILS}/Header/ResetSettings"));
        assert!(browser.overrides.is_empty());
        assert!(browser.catalog.compile_with(&browser.selected,&browser.overrides).is_ok());
    }

    #[test]
    fn guest_room_mod_manager_is_read_only_and_does_not_persist_local_ids(){
        let manifest=Manifest::parse(include_bytes!("../../mods/practice-start/mod.json")).unwrap();
        let package=rrbtd6_coop::ModPackage::new(serde_json::to_string(&manifest).unwrap()).unwrap();
        let (mut browser,mut node)=fixture(vec![],HashSet::new());
        browser.bind_room(&mut node,Some((&[package],false)));
        assert_eq!(browser.rows.len(),1);assert!(!browser.editable());assert!(!node.find(&format!("{FOOTER}/Action")).unwrap().active);
        assert!(browser.selected.contains("practice-start"));assert!(browser.pending.is_none());assert!(browser.pending_settings.is_none());
        click(&mut browser,&mut node,&format!("{LIST}/Mod0/Toggle"));
        assert!(browser.selected.contains("practice-start"));assert!(browser.pending.is_none());
    }

    use crate::welcome_popup::{inside,local_rect,overlaps};
    /// `n`'s rect in its parent's, offset into the parent's own frame.
    fn within(n:&Node,parent:Rect)->Rect{let r=local_rect(n,parent.size());Rect::new(parent.x+r.x,parent.y+r.y,r.w,r.h)}
    fn apart(rects:&[(&str,Rect)]){
        for (i,(a,ra)) in rects.iter().enumerate(){for (b,rb) in &rects[i+1..]{assert!(!overlaps(*ra,*rb),"{a} overlaps {b}: {ra:?} {rb:?}");}}
    }
    fn utility()->(Browser,Node){
        let manifest=Manifest::parse(include_bytes!("../../mods/rusttd6-utility/mod.json")).unwrap();
        fixture(vec![Entry{folder:"rusttd6-utility".into(),manifest:Ok(manifest)},entry("beta")],HashSet::new())
    }
    #[test]
    fn list_rows_keep_name_summary_and_switch_apart(){
        let mut broken=entry("broken");broken.manifest=Err("Invalid JSON".into());
        let utility=Entry{folder:"rusttd6-utility".into(),manifest:Manifest::parse(include_bytes!("../../mods/rusttd6-utility/mod.json"))};
        let (_,node)=fixture(vec![utility,entry("plain"),broken],HashSet::new());
        for (i,summary) in [(0,"Summary"),(2,"Warning")]{
            let row=node.find(&format!("{LIST}/Mod{i}")).unwrap();
            let r=Rect::new(0.0,0.0,row.rt.size.x,row.rt.size.y);
            assert_eq!(r.size(),vec2(ROW_W,ROW_H));
            let parts:Vec<(&str,Rect)>=["TrackName",summary,"Toggle"].into_iter().map(|p|(p,within(row.find(p).unwrap(),r))).collect();
            for (p,pr) in &parts{assert!(inside(*pr,r),"{p} {pr:?}");}
            apart(&parts);
        }
        // Without a summary the name sits in the middle; rows fit the list's scroll view.
        let plain=node.find(&format!("{LIST}/Mod1/TrackName")).unwrap();
        assert_eq!(plain.rt.amin.y,0.5);assert!(node.find(&format!("{LIST}/Mod1/Summary")).is_none());
        assert!(ROW_W<=LIST_PANE.1-LIST_PANE.0-2.0*SCROLL_INSET);
    }
    #[test]
    fn utility_switches_are_iconed_slide_switches_in_rows_that_fit_their_text(){
        let (mut browser,mut node)=utility();
        let details=node.find(DETAILS).unwrap();
        assert!(details.children.iter().all(|c|c.rt.size.x<=DW+0.01),"blocks fit the details");
        for (key,_,what) in modding::UTILITY_SWITCHES{
            let row=node.find(&format!("{DETAILS}/sw_{key}")).unwrap();
            let r=Rect::new(0.0,0.0,row.rt.size.x,row.rt.size.y);
            let toggle=row.find("Toggle").unwrap();
            // The Extras switch (track and knob), not an ON / OFF button.
            assert!(toggle.find("Bg").is_some()&&toggle.find("BtnOn").is_some()&&toggle.txt.is_none()&&toggle.button);
            assert_eq!(row.find("Icon").unwrap().img.as_ref().unwrap().sprite.as_deref(),crate::welcome_popup::switch_icon(key));
            let parts:Vec<(&str,Rect)>=["Icon","Value","About","Toggle"].into_iter().map(|p|(p,within(row.find(p).unwrap(),r))).collect();
            for (p,pr) in &parts{assert!(inside(*pr,r),"{key} {p} {pr:?} in {r:?}");}
            apart(&parts);
            assert!(row.find("About").unwrap().rt.size.y>=text_height(what,DW-570.0,42.0)-0.01);
        }
        // Each switch still flips its choice.
        click(&mut browser,&mut node,&format!("{DETAILS}/sw_infinite_cash/Toggle"));
        assert_eq!(browser.pending_switches.take().unwrap()["rusttd6-utility"]["infinite_cash"],true);
        // The header's name / line / icon don't overlap, nor does the Reset button.
        let (_,node)=fixture(vec![Entry{folder:"p".into(),manifest:Manifest::parse(include_bytes!("../../mods/practice-start/mod.json"))}],HashSet::new());
        let header=node.find(&format!("{DETAILS}/Header")).unwrap();
        let r=Rect::new(0.0,0.0,header.rt.size.x,header.rt.size.y);
        let parts:Vec<(&str,Rect)>=["Name","Version","ResetSettings"].into_iter().map(|p|(p,within(header.find(p).unwrap(),r))).collect();
        for (p,pr) in &parts{assert!(inside(*pr,r),"{p}");}
        apart(&parts);
        // Number rows: label, field, - and + side by side inside the row.
        let row=node.find(&format!("{DETAILS}/starting_cash")).unwrap();
        let r=Rect::new(0.0,0.0,row.rt.size.x,row.rt.size.y);
        let parts:Vec<(&str,Rect)>=["Value","Input","Minus","Plus"].into_iter().map(|p|(p,within(row.find(p).unwrap(),r))).collect();
        for (p,pr) in &parts{assert!(inside(*pr,r),"{p} {pr:?}");}
        apart(&parts);
    }
    #[test]
    fn long_descriptions_get_room_and_the_gallery_uses_btd6_arrows_and_pips(){
        assert_eq!(wrapped_lines("one two three",7),2);assert_eq!(wrapped_lines("a\nb",80),2);
        let (mut browser,mut node)=utility();
        let desc=node.find(&format!("{DETAILS}/Description")).unwrap();
        let text=&desc.txt.as_ref().unwrap().text;
        // At least as many lines as the text needs at half a size per character.
        let lines=(text.chars().count() as f32*26.0/DW).ceil();
        assert!(desc.rt.size.y>=lines*52.0*1.3,"{} for {lines} lines",desc.rt.size.y);
        browser.rows[0].gallery=vec![PathBuf::from("a.png"),PathBuf::from("b.png"),PathBuf::from("c.png")];
        browser.details(&mut node);
        let g=format!("{DETAILS}/Gallery");
        assert!(node.find(&format!("{g}/GalleryNext/Image")).unwrap().img.as_ref().unwrap().sprite.as_deref()==Some("NextArrowSmallYellow"));
        for step in 0..4{
            let at=step%3;
            for i in 0..3{assert_eq!(node.find(&format!("{g}/GalleryPips/Pip{i}/On")).unwrap().active,i==at,"step {step}");}
            click(&mut browser,&mut node,&format!("{g}/GalleryNext"));
        }
        click(&mut browser,&mut node,&format!("{g}/GalleryPips/Pip2"));assert_eq!(browser.extra.gallery_at,2);
        click(&mut browser,&mut node,&format!("{g}/GalleryPrev"));assert_eq!(browser.extra.gallery_at,1);
    }
    #[test]
    fn the_panel_fills_the_canvas_below_the_back_button(){
        for canvas in [vec2(4622.0,2600.0),vec2(4160.0,2600.0),vec2(3840.0,2880.0),vec2(6000.0,2600.0)]{
            let k=fit_scale(canvas);
            let (w,h)=(PANEL.x*k,PANEL.y*k);
            let top=canvas.y*0.5-(TOP_RESERVE-EDGE)*0.5+h*0.5;
            assert!(w<=canvas.x-2.0*EDGE+0.5&&top<=canvas.y-TOP_RESERVE+0.5&&top-h>=EDGE-0.5,"{canvas}");
            // One of the two limits is reached: no more room is left unused.
            assert!((w-(canvas.x-2.0*EDGE)).abs()<1.0||(h-(canvas.y-TOP_RESERVE-EDGE)).abs()<1.0,"{canvas}");
        }
        assert!(fit_scale(vec2(4622.0,2600.0))>1.0,"a 16:9 window shows it larger than the prefab's 3660 x 1904 panel");
    }
    #[test]
    fn real_screen_parts_sit_apart_inside_the_panel(){
        let root=Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        let Some(mut node)=Node::load(&root.join("ui/prefabs/JukeboxUI.json")) else{return};
        let mut browser=Browser::load(&root,&mut node).unwrap();
        browser.fit(&mut node,vec2(4622.0,2600.0));
        // Design rects (before `fit` scales them) of the screen's parts, around the centre.
        let base=node.find(BASE).unwrap();
        let design=|name:&str|{let n=base.find(name).unwrap();let p=browser.design.iter().find(|(d,_)|d==name).unwrap().1;
            Rect::new(p.x-n.rt.size.x*0.5,p.y-n.rt.size.y*0.5,n.rt.size.x,n.rt.size.y)};
        let panel=design("JukeboxBg");
        assert_eq!(panel.size(),PANEL);
        let (list,details,footer)=(design("AvailableTracks"),design("Playlist"),design(FOOTER.rsplit('/').next().unwrap()));
        for (n,r) in [("list",list),("details",details),("footer",footer),("icon",design("ModsIcon"))]{assert!(inside(r,panel),"{n} {r:?}");}
        let open=within(base.find("AvailableTracks/AddAllBtn").unwrap(),list);
        let reload=within(base.find("Playlist/RemoveAllBtn").unwrap(),details);
        let top=design("TopInfo");let title=within(base.find("TopInfo/Title").unwrap(),top);
        for (n,r) in [("open",open),("reload",reload),("title",title)]{assert!(inside(r,panel),"{n} {r:?}");}
        apart(&[("list",list),("details",details),("footer",footer),("open",open),("reload",reload),("title",title),("icon",design("ModsIcon"))]);
        // Inside the panes: the title, toolbar / bulk buttons and scroll view.
        let tools=within(base.find("AvailableTracks/BrowserTools").unwrap(),list);
        let parts=|pane:&str,r:Rect,extra:&[&str]|{
            let mut v:Vec<(String,Rect)>=["Title","Scroll"].iter().chain(extra).map(|p|(p.to_string(),within(base.find(&format!("{pane}/{p}")).unwrap(),r))).collect();
            if pane=="AvailableTracks"{v.push(("tools".into(),tools));}v};
        for (pane,r,extra) in [("AvailableTracks",list,&[][..]),("Playlist",details,&["EnableAll","DisableAll"][..])]{
            let v=parts(pane,r,extra);
            for (p,pr) in &v{assert!(inside(*pr,r),"{pane}/{p} {pr:?} in {r:?}");}
            let named:Vec<(&str,Rect)>=v.iter().map(|(p,r)|(p.as_str(),*r)).collect();apart(&named);
        }
        // The toolbar's search box and filters don't overlap.
        let t=Rect::new(0.0,0.0,tools.w,tools.h);
        let named:Vec<(&str,Rect)>=["Search","All","Enabled","Disabled","Online","Community"].into_iter().map(|p|(p,within(base.find(&format!("AvailableTracks/BrowserTools/{p}")).unwrap(),t))).collect();
        for (p,pr) in &named{assert!(inside(*pr,t),"{p}");}
        apart(&named);
        // Scaled: the panel is centred under the back button's strip.
        let bg=base.find("JukeboxBg").unwrap();let k=fit_scale(vec2(4622.0,2600.0));
        assert_eq!(bg.rt.scale,Vec2::splat(k));assert!(bg.rt.pos.y+PANEL.y*k*0.5<=1300.0-TOP_RESERVE+0.5);
    }

}
