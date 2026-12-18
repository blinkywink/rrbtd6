//! Native menu widgets for the client's content and event-script catalogue.
use crate::{modding::{self,Catalog,SandboxRules,SandboxSettings,Overrides},uitree::Node};
use macroquad::prelude::*;
use std::{collections::HashSet,path::{Path,PathBuf}};
// (58.0 dropped CreateChallengeIcon from MainMenuUiAtlas; its blueprint-and-pen
// EditChallengeIcon, the same round home-button art, is in 57.4 and 58.0.)
const MODS_BUTTON_SPRITE:&str="MainMenuUiAtlas/EditChallengeIcon";
const BASE:&str="Canvas/JukeboxScreen";
/// How long "Successfully updated!" shows over the mod page's button (its TimedInfoPopup).
const UPDATED_FOR:std::time::Duration=std::time::Duration::from_secs(2);
/// A Mod Manager row's newer version (mod_updates.rs): an NK download's, or a catalogue mod's.
enum NewerOf{Nk(crate::mod_updates::NkNewer),Catalog(crate::mod_catalog::CatalogMod)}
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
/// The list's search box over its three section tabs.
const TOOLBAR_H:f32=245.0;
/// List rows and the details' blocks (the scroll views' widths less a margin).
const ROW_W:f32=LIST_PANE.1-LIST_PANE.0-2.0*SCROLL_INSET-20.0;
const ROW_H:f32=230.0;
/// 58.0's Mod Manager sub-header blue (ModManagerUI.prefab: Panel/SubHeader).
const MM_SUBHEADER:Color=Color::new(0.0702,0.3671,0.6302,1.0);
/// The Mod Manager's own list order (`.mod_order.json` in the mods folder: card keys, top first).
const ORDER_FILE:&str=".mod_order.json";
/// The Content Browser's cards drawn at this scale, so a page's two rows fit without scrolling.
const CB_SCALE:f32=0.9;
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
struct Card {key:String,id:Option<String>,name:String,version:String,description:String,error:Option<String>,rules:SandboxRules,settings:SandboxSettings,changes:usize,#[allow(dead_code)] missing:bool,icon:Option<PathBuf>,
    /// The author, page accent colour and gallery images (manifest; files checked as the icon).
    author:String,accent:Option<String>,gallery:Vec<PathBuf>,
    /// Utility switches (modding::UTILITY_SWITCHES order) with their current choice.
    switches:Vec<(String,bool)>,
    /// Made in RustTD6's Mod Editor: its package file (Edit Mod opens it there).
    created:Option<PathBuf>,
    /// A BTD6-format mod (imported from a Mod Editor package: BTD6's saves, a community download
    /// or RustTD6's own editor), listed under Mod Manager; the rest are RustTD6 mods.
    btd6:bool,
    /// Downloaded from the community list by this code (Remove deletes the download).
    community:Option<String>,
    /// A community download the import hasn't reached yet.
    pending:bool,
    /// Its Icon Studio icon (community downloads; mod_icon.rs draws it).
    studio:Option<crate::mod_icon::Icon>,
    /// Mod shaders: its `about` (shader_guard: on unless the player turns them off).
    shaders:Option<String>,
    /// Its shader problems the Mods screen can tell before a match (`mod_shaders::static_problems`).
    shader_problems:Vec<String>,
    /// Mod API 2: its key and mouse claims (`mod_input`).
    input:Option<crate::mod_input::Decl>}
impl Card{
    fn blank(key:String,name:String)->Self{
        Card{key,id:None,name,version:String::new(),description:String::new(),error:None,rules:Default::default(),settings:Default::default(),changes:0,missing:false,icon:None,
            author:String::new(),accent:None,gallery:Vec::new(),switches:Vec::new(),created:None,btd6:false,community:None,pending:false,studio:None,shaders:None,shader_problems:Vec::new(),input:None}
    }
    /// Its shader problems: the last match load's, else what the Mods screen can check itself.
    fn shader_problems(&self)->Vec<String>{
        let last=self.id.as_deref().map(crate::mod_shaders::problems).unwrap_or_default();
        if last.is_empty(){self.shader_problems.clone()}else{last}
    }
    /// Can't be switched on (and isn't): greyed with its reason.
    fn blocked(&self)->bool{self.id.is_none()||self.error.is_some()}
}
/// The code of a community download, from the source path the import recorded.
fn community_code(source:&Path)->Option<String>{
    let parent=source.parent().and_then(Path::file_name)?;
    if parent.to_string_lossy()!=crate::community_mods::FOLDER{return None;}
    let stem=source.file_stem()?.to_string_lossy().into_owned();
    (stem.len()==crate::community_mods::CODE_LEN).then_some(stem)
}
/// A game script's field in a prefab dump (the first component of type `script`): what the
/// uitree doesn't keep, like ContentBrowser.createBtnIconSprites.
fn script_field(path:&Path,script:&str,field:&str)->Option<serde_json::Value>{
    fn find(n:&serde_json::Value,script:&str,field:&str)->Option<serde_json::Value>{
        if let Some(c)=n["comps"].as_array().and_then(|cs|cs.iter().find(|c|c["type"]==script)){return c.get(field).cloned();}
        n["children"].as_array()?.iter().find_map(|c|find(c,script,field))
    }
    find(&serde_json::from_slice(&std::fs::read(path).ok()?).ok()?,script,field)
}
/// The package an imported mod came from (official_mods.py's `.btd6_official.json` marker).
fn import_source(dir:&Path)->Option<PathBuf>{
    let marker:serde_json::Value=serde_json::from_slice(&std::fs::read(dir.join(".btd6_official.json")).ok()?).ok()?;
    Some(PathBuf::from(marker["source"].as_str()?))
}
/// The Mod Manager's play-blocked text (ModItemViewModel.PlayBlockReason): "ModNeedsNewerGame"
/// when the package needs capabilities this game lacks (PackageCapabilities.CanUse), else
/// "ThisModHasErrorsAndCannot" (English.xml). The mod's own page says why in plain words.
fn play_block_reason(card:&Card)->&'static str{
    let why=card.error.as_deref().unwrap_or_default().to_lowercase();
    if why.contains("newer btd6")||why.contains("newer version of the game"){"This mod needs a newer version of the game."}
    else{"This mod has errors and cannot play."}
}
/// The Content Browser's mod page node (under `{BASE}/ContentBrowser`).
const MOD_PAGE:&str="ModPage";
/// 58.0's mod page (ModPackageView.prefab) as the Content Browser shows a published mod someone
/// else made (CreationHubService.ShowPublishedModAsync over the browser): its Mod Info panel
/// (PlayModeStuff), no editing, sharing, versions, report, stats, accolades, permissions or
/// owner actions (Delete / Duplicate / Export / Import), and Add / Remove (BindBrowserActions).
/// Preview (the content viewer), Play and the like / favourite toggles need the game's editor
/// session or an NK account and are left out.
fn mod_page(root:&Path)->Option<Node>{
    let mut mp=Node::load(&root.join("ui/prefabs/ModPackageView.json"))?;
    for p in ["Background/TopInfo/ReportButton","Background/TopInfo/EditModNameIcon","Content/AccoladeDisplayButtons","Content/VersionHistoryBtn",
              "Content/SubmissionStates","Content/CreateModeStuff","Content/SecondaryActionsLeft","Content/SecondaryActionsRight","Content/StatsPopup",
              "Content/ModImage/Permissions","Content/ModImage/DownloadsGroup","Content/ModImage/Thumbnail/EditThumbnail",
              "Content/DescriptionColumn/ModDescription/EditDescriptionIcon","Content/DescriptionColumn/ModDescription/DoneDescriptionIcon",
              "Content/ButtonGroup/PreviewContentBtn","Content/ButtonGroup/EditBtn","Content/ButtonGroup/PlayBtn","Content/ButtonGroup/PickBtn",
              "Content/ButtonGroup/ModEnabledToggle","Content/ButtonGroup/RestoreBtn","Content/ButtonGroup/SandboxBtn"]{
        mp.set_active(&format!("Panel/{p}"),false);
    }
    mp.set_active("ModReportConfirmPopup",false);
    mp.set_active("Panel/Content/PlayModeStuff",true);
    let info="Panel/Content/PlayModeStuff/PlayerContentInfo";
    // (No avatars, follows, likes, favourites or stats offline; the copy button, not the phones'
    // share buttons.)
    for p in ["AuthorGroup/CustomBanner","AuthorGroup/LoadingStatsSpinner","AuthorGroup/AvatarFrameOld","AuthorGroup/AvatarFrame","AuthorGroup/AvatarImg",
              "AuthorGroup/VerifiedUser","AuthorGroup/OpenPlayerStatsBtn","AuthorGroup/NameStarGroup/FollowingImg","LikeGroup/Available",
              "LikeGroup/LikeToggle/Background/Checkmark","FavouriteToggle","OverallStats","OldVersionPanel","VersionHistoryBtn",
              "CodeAndCopy/Tick","CodeAndCopy/SocialShareBtn/IosShareImg","CodeAndCopy/SocialShareBtn/AndroidShareImg"]{
        mp.set_active(&format!("{info}/{p}"),false);
    }
    // (A page over the browser: its dark backdrop.)
    mp.set_active("BrowserBackdrop",true);
    // (The thumbnail is its AspectRatioFitter's, FitInParent 1.72 inside ModImage.)
    if let Some(img)=mp.find_mut("Panel/Content/ModImage/Thumbnail/Icon").and_then(|n|n.img.as_mut()){img.preserve=true;}
    if let Some(l)=mp.find_mut("Panel/Content/ModContent/ModContentPreview/ContentLayout"){
        for c in &mut l.children{c.name="Template".into();c.active=false;}
        l.children.truncate(1);
    }
    mp.set_text("Panel/Content/ButtonGroup/AddBtn/Text","Add");
    mp.name=MOD_PAGE.into();mp.active=false;
    Some(mp)
}
/// The Content Browser's challenge rules node (under `{BASE}/ContentBrowser`).
const CHAL_RULES:&str="ChallengeRules";
/// BTD6's ChallengeRulesScreen (ChallengeRulesUI) as the rules of a community challenge opened
/// from the Content Browser: its click blocker as the backdrop, no jewel bar or relics (no
/// odysseys / boss relics here), plus the challenge card's Play button (ChallengePanel.playBtn)
/// at the bottom right and a line for the challenge's mode, map, counts and code.
fn rules_page(root:&Path,card:&Node)->Option<Node>{
    let scene=Node::load(&root.join("ui/prefabs/ChallengeRulesUI.json"))?;
    let mut rules=scene.find("Canvas/ChallengeRulesScreen")?.clone();
    rules.common=None;
    for p in ["JewelBar","Content/RelicPopupInfo","Content/RelicPopupPoint","Content/RightPanel/RelicsScroll"]{rules.set_active(p,false);}
    let mut play=card.find("PlayButton")?.clone();
    play.name="PlayChallenge".into();play.active=true;
    for (p,on) in [("ContinueBtn",false),("ReplayBtn",false),("PlayBtn",true),("LoadingIcon",false)]{play.set_active(p,on);}
    play.rt.amin=vec2(1.0,0.0);play.rt.amax=vec2(1.0,0.0);play.rt.pivot=vec2(1.0,0.0);play.rt.pos=vec2(-90.0,90.0);play.rt.scale=Vec2::splat(1.6);
    if let Some(l)=play.find_mut("LoadingIcon"){l.spin_rate=-270.0;}
    let mut info=card.find("Background/ChalNameTxt")?.clone();
    info.name="ChallengeInfo".into();info.active=true;info.children.clear();
    info.rt.amin=vec2(0.0,0.0);info.rt.amax=vec2(1.0,0.0);info.rt.pivot=vec2(0.0,0.0);info.rt.pos=vec2(120.0,70.0);info.rt.size=vec2(-900.0,150.0);info.rt.scale=Vec2::ONE;
    if let Some(t)=&mut info.txt{t.text=String::new();t.auto=true;t.max=48.0;t.min=26.0;t.wrap=true;}
    let content=rules.find_mut("Content")?;
    content.children.push(info);content.children.push(play);
    rules.name=CHAL_RULES.into();rules.active=false;
    Some(rules)
}
/// ui/mapset.json: each map's id and its map select sprite (MapDetails).
/// Whether the card's challenge answer is kept (its win rate is then known).
fn cached_known(root:&Path,code:&str)->bool{crate::community_index::cached(&crate::community_index::challenge_folder(root),code).is_some()}
fn map_sprites(root:&Path)->Vec<(String,Option<String>)>{
    std::fs::read(root.join("ui/mapset.json")).ok().and_then(|b|serde_json::from_slice::<Vec<serde_json::Value>>(&b).ok()).unwrap_or_default().into_iter()
        .filter_map(|r|Some((r["id"].as_str()?.to_owned(),r["sprite"].as_str().map(str::to_owned)))).collect()
}
/// The Open Data body as the rules screen reads it: "not set" start values (below 0; lives,
/// max lives and max towers at 0) left out, so they show as Default / Unlimited.
fn rules_view(body:&serde_json::Value)->serde_json::Value{
    let mut v=body.clone();
    for (key,zero) in [("startingCash",false),("lives",true),("maxLives",true),("startRound",true),("endRound",true),("maxTowers",true)]{
        if v[key].as_i64().is_some_and(|n|n<0||(zero&&n==0)){v[key]=serde_json::Value::Null;}
    }
    // (Multipliers below 0 are "not set": the game's default, no modifier row.)
    for key in ["removeableCostMultiplier","abilityCooldownReductionMultiplier"]{
        if v[key].as_f64().is_some_and(|x|x<0.0){v[key]=serde_json::Value::Null;}
    }
    v
}
/// The notice pip's popup (ModItemView.ShowPlayBlockReason -> PopupScreen.ShowOkPopup(reason)):
/// no title, so Popup.SetTitle hides the banner; the reason and OK.
fn show_blocked(node:&mut Node,card:&Card){
    node.set_active(&format!("{BASE}/BlockedPopup/AnimatedObject/Layout/Banner"),false);
    node.set_text(&format!("{BASE}/BlockedPopup/AnimatedObject/Layout/Body"),play_block_reason(card));
    node.set_active(&format!("{BASE}/BlockedPopup"),true);
}
/// The Creator Hub's node (under `{BASE}`) and its rail rows (CreationKind order in the scene).
const HUB:&str="CreatorHub";
const HUB_ROWS:[&str;4]=["Mods","Challenges","Odyssey","Maps"];
/// CreatorHubText.Ago: how long ago a draft was saved (TimeUtil.OnlineTime minus the date) in
/// the form AgeKey picks: 0 a draft cell's, 1 a rail row's "Last edited", 2 the Continue header.
/// Under an hour, under 24 hours, under 2 / 7 / 14 / 31 / 61 days, else months of 30 days.
fn hub_ago(secs:u64,form:usize)->String{
    const KEYS:[[&str;8];3]=[
        ["Just now","{0}h ago","Yesterday","{0} days ago","Last Week","{0} weeks ago","Last Month","{0} months ago"],
        ["Last edited just now","Last edited {0}h ago","Last edited yesterday","Last edited {0} days ago","Last edited last week",
         "Last edited {0} weeks ago","Last edited last month","Last edited {0} months ago"],
        ["CONTINUE - LAST EDITED just now","CONTINUE - LAST EDITED {0}h ago","CONTINUE - LAST EDITED yesterday","CONTINUE - LAST EDITED {0} days ago",
         "CONTINUE - LAST EDITED last week","CONTINUE - LAST EDITED {0} weeks ago","CONTINUE - LAST EDITED last month","CONTINUE - LAST EDITED {0} months ago"]];
    let hours=secs as f64/3600.0;let days=hours/24.0;
    let (kind,n)=if hours<1.0{(0,0.0)}else if hours<24.0{(1,hours)}else if days<2.0{(2,0.0)}else if days<7.0{(3,days)}
        else if days<14.0{(4,0.0)}else if days<31.0{(5,days/7.0)}else if days<61.0{(6,0.0)}else{(7,days/30.0)};
    KEYS[form.min(2)][kind].replace("{0}",&(n as i64).to_string())
}
/// CreatorHubText.Drafts ("None" / "1 draft" / "{0} drafts") and Assets ("1 asset" / "{0} assets").
fn hub_drafts_text(n:usize)->String{match n{0=>"None".into(),1=>"1 draft".into(),n=>format!("{n} drafts")}}
fn hub_assets_text(n:usize)->String{if n==1{"1 asset".into()}else{format!("{n} assets")}}
/// The mods made in RustTD6's Mod Editor (its packages in mods_btd6_created), the last saved
/// first: (file, name, version, entities changed, seconds since saved).
fn hub_drafts(root:&Path)->Vec<(PathBuf,String,u32,usize,u64)>{
    let now=std::time::SystemTime::now();
    let mut out:Vec<_>=std::fs::read_dir(crate::mod_package::created_dir(root)).into_iter().flatten().flatten().map(|e|e.path())
        .filter(|p|p.extension().is_some_and(|x|x=="json"))
        .filter_map(|p|{
            let d=crate::mod_package::Draft::load(&p)?;
            let age=std::fs::metadata(&p).and_then(|m|m.modified()).ok().and_then(|t|now.duration_since(t).ok()).map_or(0,|d|d.as_secs());
            Some((p,d.name.clone(),d.version,d.edited().len(),age))
        }).collect();
    out.sort_by(|a,b|a.4.cmp(&b.4).then_with(||a.1.cmp(&b.1)));
    out
}
/// An import's reason, said plainly (official_mods.py writes them for its own log).
fn plain_reason(why:&str)->String{
    let w=why.trim().trim_end_matches('.');
    let lower=w.to_lowercase();
    if lower.contains("crc")||lower.contains("decode")||lower.contains("corrupt"){return "Its package file is damaged. Remove it and add it again.".into();}
    if lower.contains("newer")&&lower.contains("game"){return "It was made for a newer BTD6 than this install's data. Update BTD6, then run setup again.".into();}
    if lower.contains("towerfamily"){return "It adds or changes a whole new tower (a tower family), which RustTD6 can't import yet.".into();}
    if lower.contains("doesn't resolve")||lower.contains("no guid")||lower.contains("no such field")||lower.contains("isn't a shipped"){return format!("It changes something this BTD6 version's data doesn't have ({w}).");}
    if lower.contains("supported")||lower.contains("ported"){return format!("It uses a Mod Editor feature RustTD6 can't reproduce exactly yet ({w}).");}
    let mut s=w.to_owned();if let Some(c)=s.get_mut(..1){c.make_ascii_uppercase();}s.push('.');s
}
/// How many reasons a greyed-out mod lists before "and N more".
const MAX_REASONS:usize=8;
/// The bullet list of an import's reasons: said plainly, each once (the importer words one reason
/// per operation, so a big mod repeats), the first few only.
fn plain_reasons(why:&[String])->String{
    let mut seen:Vec<String>=Vec::new();
    for w in why{let p=plain_reason(w);if !seen.contains(&p){seen.push(p);}}
    let more=seen.len().saturating_sub(MAX_REASONS);
    let mut lines:Vec<String>=seen.iter().take(MAX_REASONS).map(|p|format!("\u{2022} {p}")).collect();
    if more>0{lines.push(format!("\u{2022} ...and {more} more."));}
    lines.join("\n")
}
fn cards(root:&Path,catalog:&Catalog,downloads:&[crate::community_mods::Info],enabled:&HashSet<String>,overrides:&Overrides,switch_overrides:&modding::SwitchOverrides)->Vec<Card>{
    let mut found=HashSet::new();
    let studio=|code:&Option<String>|code.as_ref().and_then(|c|downloads.iter().find(|d|&d.code==c)).and_then(|d|d.icon.clone());
    let mut rows:Vec<_>=catalog.entries.iter().map(|e|{
        let source=mod_dir(root,&e.folder).and_then(|d|import_source(&d));
        let community=source.as_deref().and_then(community_code);
        match &e.manifest{
        Ok(m)=>{found.insert(m.id.clone());Card{key:m.id.clone(),id:Some(m.id.clone()),name:m.name.clone(),version:m.version.clone(),
            description:m.description.clone(),error:None,rules:m.resolved(overrides).unwrap_or_else(|_|m.on_new_sandbox.clone()),settings:m.settings.clone(),changes:m.content.len(),missing:false,icon:mod_icon(root,&e.folder,m.icon.as_deref()),
            author:m.author.clone(),accent:m.accent.clone(),gallery:mod_gallery(root,&e.folder,&m.gallery),
            switches:{let on=m.switches(switch_overrides);modding::UTILITY_SWITCHES.iter().filter_map(|(k,_,_)|on.get(*k).map(|v|(k.to_string(),*v))).collect()},
            created:source.clone().filter(|p|crate::mod_package::is_created_source(p)),btd6:source.is_some(),studio:studio(&community),community,pending:false,
            shaders:m.shaders.as_ref().map(|s|s.about.clone()),
            shader_problems:m.shaders.as_ref().and_then(|s|Some(crate::mod_shaders::static_problems(&mod_dir(root,&e.folder)?,s))).unwrap_or_default(),
            input:m.input.clone()}},
        Err(error)=>{
            // (An imported mod whose result doesn't load: the import's output, not the player's file.)
            let error=if source.is_some(){format!("RustTD6 imported this mod but can't load the result ({error}). Press Reload Mods to import it again.")}else{error.clone()};
            Card{error:Some(error),btd6:source.is_some(),studio:studio(&community),community,..Card::blank(format!("invalid:{}",e.folder),e.folder.clone())}
        }
    }}).collect();
    let mut missing:Vec<_>=enabled.difference(&found).cloned().collect();missing.sort();
    for id in missing{rows.push(Card{id:Some(id.clone()),missing:true,btd6:id.starts_with("btd6-"),
        error:Some("This mod is switched on but its files are missing or invalid. Restore them, or switch it off here.".into()),..Card::blank(format!("missing:{id}"),id)});}
    // BTD6 Mod Editor mods the import couldn't convert yet: listed greyed out with the reasons
    // (one made in RustTD6's own editor can be opened there again).
    for s in crate::official_mods::skipped(&modding::directory(root)){
        let created=Some(PathBuf::from(&s.source)).filter(|p|crate::mod_package::is_created_source(p)&&p.is_file());
        let community=community_code(Path::new(&s.source));
        let head=if created.is_some(){"RustTD6 can't apply this mod yet. Edit Mod to change or remove what it can't apply:"}
            else{"RustTD6 can't apply this mod yet; it stays here greyed out until it can:"};
        rows.push(Card{error:Some(format!("{head}\n{}",plain_reasons(&s.why))),author:"BTD6 Mod Editor".into(),created,btd6:true,studio:studio(&community),community,
            ..Card::blank(format!("btd6:{}",s.source),s.name)});
    }
    // Community downloads the import hasn't reached yet.
    for d in downloads{
        if rows.iter().any(|c|c.community.as_deref()==Some(d.code.as_str())){continue;}
        if !matches!(crate::community_mods::import_state(root,&d.code),crate::community_mods::Import::Pending){continue;}
        rows.push(Card{description:d.description.clone(),version:d.version.clone(),btd6:true,pending:true,community:Some(d.code.clone()),studio:d.icon.clone(),
            ..Card::blank(format!("pending:{}",d.code),d.name.clone())});
    }
    rows
}
/// Ranks rows by the saved order (unlisted ones after, as found).
fn apply_order(rows:&mut [Card],order:&[String]){
    let rank=|c:&Card|order.iter().position(|k|*k==c.key).unwrap_or(usize::MAX);
    rows.sort_by_key(|c|rank(c));
}
fn read_order(root:&Path)->Vec<String>{
    // (A damaged order file is kept aside as .mod_order.damaged.json; the list falls back to its default order.)
    crate::save_file::load_json(&modding::directory(root).join(ORDER_FILE)).unwrap_or_default()
}
/// The Mods page's sections (its list's tabs): 58.0's Mod Manager (BTD6-format mods), its Content
/// Browser's mods (the community list and add by code), and RustTD6's own mods (with the online
/// catalogue).
#[derive(Clone,Copy,PartialEq,Eq,Debug)]
enum ModFilter{Manager,Browse,RustTD6}
/// BTD6's Enter Code icon (ui/menu_icons), registered under this name by warm_icons.
const CODE_SPRITE:&str="mod-browser/EnterCodeIcon";
/// The list's tabs: node name, label, icon, section.
const TABS:[(&str,&str,&str,ModFilter);3]=[("Manager","Mod Manager",MODS_BUTTON_SPRITE,ModFilter::Manager),
    ("Browse","Browse Mods","SearchIcon",ModFilter::Browse),("RustTD6","RustTD6 Mods","ShareAndroidIcon",ModFilter::RustTD6)];
/// The online catalogue (mod_catalog.rs) and the gallery's place.
#[path = "browser_favourites.rs"]
mod favourites;

#[derive(Default)]
struct Extra{
    favourites: favourites::Favourites,
    /// A version being taken (mod_updates.rs): the download it replaces (TakeVersionAsync), the
    /// catalogue mod being updated from the Mod Manager, when "Successfully updated!" showed, and
    /// the update notes' generation last drawn.
    taking:Option<String>,updating:Option<String>,updated_at:Option<std::time::Instant>,updates_seen:u64,
    // Snapshot refreshed with the manager after installs, removals and imports.
    downloads: Vec<crate::community_mods::Info>,
    /// The gallery image shown (both tabs).
    gallery_at:usize,
    /// The catalogue: None until fetched (or while fetching), else its index or why not.
    index:Option<Result<crate::mod_catalog::Index,String>>,fetching:bool,
    worker:Option<crate::mod_catalog::Worker>,
    /// The listed mod shown, and whether the RustTD6 section shows it (else an installed mod).
    online_focus:usize,online_picked:bool,
    /// The saved list order (card keys, top first) and when the import status was last painted.
    order:Vec<String>,status_tick:Option<std::time::Instant>,
    /// 58.0's Mod Manager popup (ModManagerUI.prefab, grafted as `{BASE}/ModManager`): its row
    /// (SubscribedModItem), whether it is the view shown (else RustTD6's full Mods screen), the
    /// list parts' own layout in either view, and OK / the dimmed background was pressed.
    mm_row:Option<Node>,popup:bool,views:Vec<(String,[crate::uitree::Rt;2],[Option<crate::uitree::Layout>;2],[[i64;2];2])>,close:bool,
    /// 58.0's Content Browser (ContentBrowserUI, grafted as `{BASE}/ContentBrowser`) on its Mods
    /// tab: its mod card (ContentBrowserModPanel), whether it shows, its page, the Library tab
    /// (the mods added here) and its search field's text and focus.
    cb_card:Option<Node>,cb:bool,cb_page:usize,cb_library:bool,cb_query:String,cb_focus:bool,
    /// The listed mod whose page (ModPackageView, grafted as `{BASE}/ModPage`) shows over the
    /// Content Browser, and whether that page was grafted.
    cb_page_of:Option<String>,mod_page:bool,
    /// Catalogue images: asked for, and ready as sprites (and those to register).
    art_asked:HashSet<String>,art_ready:HashSet<String>,art_new:Vec<(String,PathBuf)>,
    /// The mod being installed.
    installing:Option<String>,
    /// The Community tab (community_mods.rs): the Add job, the code field, the listed download
    /// shown, and the import runs already reflected in the list.
    community:crate::community_mods::Worker,
    code:String,code_focus:bool,code_select_all:bool,imports_seen:u64,
    /// The browsable list (community.json from the catalogue repo; community_mods.rs): None until
    /// fetched, its order, how many rows show, and the listed mod shown (by code) when one is picked.
    /// (`listing` is what the chunked mods index has loaded of the sort shown, community_index.rs;
    /// `listing_file`: an autotest's community.json instead.)
    listing:Option<Result<crate::community_mods::Listing,String>>,mods_index:crate::community_index::Loader,listing_file:bool,
    listing_sort:crate::community_mods::Sort,listing_limit:usize,listing_pick:Option<String>,
    /// Listed mods' packages (description, changes, icon), fetched as their rows come into view,
    /// and their Icon Studio icons composed from the player's own art (mod_icon.rs): the icon
    /// keys asked for, those registered as sprites, and those waiting to be.
    previews:crate::community_mods::Previews,painter:crate::mod_icon::Painter,
    icons_ready:HashSet<String>,icons_new:Vec<(String,PathBuf)>,icons_repaint:bool,preview_tick:Option<std::time::Instant>,
    /// Create Mod / Edit Mod asked for RustTD6's Mod Editor: a mod made there (Some(file)) or a new one (None).
    editor:Option<Option<PathBuf>>,
    /// 58.0's Creator Hub (CreatorHubUI, grafted as `{BASE}/CreatorHub`): its draft cell, whether
    /// it shows (and the page's parts it hid), the drafts shown (the latest first: the Continue
    /// card, then the cells from `hub_at`), and whether it opened the Mod Editor (closing that
    /// comes back to it).
    hub_cell:Option<Node>,hub:bool,hub_hid:Vec<String>,hub_drafts:Vec<(PathBuf,String,u32,usize,u64)>,hub_at:usize,hub_section:usize,hub_editing:bool,
    /// The Content Browser's Challenges tab (community_index.rs): whether it is the tab shown, its
    /// card (ContentBrowserChallengePanel), the chunked index and its sort (community_index::SORTS),
    /// the challenges fetched by code from NK, the one whose rules show (ChallengeRulesScreen,
    /// grafted as `{BASE}/ContentBrowser/{CHAL_RULES}`) with its answer, Play waiting for that
    /// answer, Play's reason when it can't start, and the game Play asks for (frontend.rs).
    cb_ody:bool,cb_chal:bool,chal_card:Option<Node>,map_card:Option<Node>,chal_index:Option<crate::community_index::Loader>,chal_sort:usize,
    chal_fetch:crate::community_index::ChallengeFetch,chal_open:Option<String>,chal_body:Option<Result<serde_json::Value,String>>,
    chal_play:bool,chal_error:Option<String>,chal_rules:bool,rules_detail:Option<super::event_details::Detail>,
    play:Option<crate::community_index::Planned>,
    /// The cards' creator names, avatars, banners and win rates (card_info.rs), fetched for the cards shown.
    card_fetch:crate::card_info::Cards,
    /// The Maps tab (cb_chal is on with it: the cards and paging are the challenges'): its
    /// chunked index, the map being downloaded for Play (code and answer) and why one couldn't start.
    cb_maps:bool,nk_maps:crate::nk_maps::Lists,maps_index:Option<crate::community_index::Loader>,
    map_choice:Option<String>,map_job:Option<(String,std::sync::mpsc::Receiver<Result<serde_json::Value,String>>)>,map_error:Option<String>,
}
/// Listed mods shown at first, and added per Show More.
const LISTING_PAGE:usize=50;
struct NumberEdit {id:String,key:String,text:String,select_all:bool}
pub(super) struct Browser {
    root:PathBuf,catalog:Catalog,selected:HashSet<String>,overrides:Overrides,rows:Vec<Card>,focus:Option<usize>,
    query:String,search_focus:bool,search_select_all:bool,filter:ModFilter,pub reset_list:bool,edit:Option<NumberEdit>,icons_dirty:bool,template:Node,button:Node,body:Node,title:Node,notice:Option<String>,pub reset_details:bool,pub pending:Option<Vec<String>>,pub pending_settings:Option<Overrides>,switch_overrides:modding::SwitchOverrides,pub pending_switches:Option<modding::SwitchOverrides>,room:Option<(bool,Vec<String>)>,
    extra:Extra,
    /// How the page opens (set_entry).
    entry:u8,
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
/// How far left of the panel's centre the header's icon and title sit (clear of Create Mod).
const TITLE_SHIFT:f32=-420.0;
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
    // The title starts just right of the Mods icon, the two centred between Open Mods Folder and
    // Create Mod.
    if let Some(title)=node.find_mut(&format!("{BASE}/TopInfo/Title")){title.rt.pos.x=230.0+TITLE_SHIFT;title.rt.size.x=650.0;if let Some(t)=&mut title.txt{t.h=1;t.auto=true;t.min=48.0;t.max=t.size.max(48.0);t.wrap=false;}}
    let top=vec2(0.5,1.0);
    for (path,(x0,x1),list) in [("AvailableTracks",LIST_PANE,true),("Playlist",DETAILS_PANE,false)]{
        let w=x1-x0;
        if let Some(pane)=node.find_mut(&format!("{BASE}/{path}")){place(pane,centre,centre,vec2((x0+x1)*0.5,PANES_TOP-PANE_H*0.5),vec2(w,PANE_H));}
        if let Some(n)=node.find_mut(&format!("{BASE}/{path}/Title")){place(n,top,centre,vec2(0.0,-TITLE_H*0.5),vec2(w-80.0,110.0));}
        if let Some(n)=node.find_mut(&format!("{BASE}/{path}/InnerBg")){place(n,top,top,vec2(0.0,-TITLE_H),vec2(w,PANE_H-TITLE_H));}
        // The list's scroll view starts under its toolbar.
        let (from,to)=if list{(TITLE_H+20.0+TOOLBAR_H+20.0,25.0)}else{(TITLE_H+20.0,25.0)};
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
            text_all(&mut b,"Create Mod");
            side.children.retain(|c|c.name!="CreateModBtn");side.children.push(b);
        }
    }
    if let Some(footer)=node.find_mut(FOOTER){place(footer,centre,centre,vec2(0.0,FOOTER_Y),vec2(PANEL.x-100.0,120.0));}
    if let Some(base)=node.find_mut(BASE){
        base.children.retain(|c|c.name!="ModsIcon");
        let mut icon=panel("ModsIcon",vec2(220.0,220.0),WHITE);
        if let Some(img)=&mut icon.img{img.sprite=Some(MODS_BUTTON_SPRITE.into());img.preserve=true;}
        place(&mut icon,centre,centre,vec2(-185.0+TITLE_SHIFT,HEADER_Y+10.0),vec2(150.0,150.0));base.children.push(icon);
    }
    if let Some(title)=node.find_mut(&format!("{BASE}/TopInfo/Title")).and_then(|n|n.txt.as_mut()){title.color=GOOD;}
    for part in ["AvailableTracks/Title","Playlist/Title"]{
        if let Some(t)=node.find_mut(&format!("{BASE}/{part}")).and_then(|n|n.txt.as_mut()){t.color=GOOD;t.size=66.0;}
    }
}
/// The prototypes the Mod Manager's details are built from: its title and body text and its
/// button (the Jukebox page's). The Custom Rules editor builds its per-match settings page with
/// the same rows (`setting_rows`).
pub struct RowProtos<'a>{pub title:&'a Node,pub body:&'a Node,pub button:&'a Node}
/// The details' width.
pub const SETTINGS_W:f32=DW;
impl RowProtos<'_>{
    pub fn text(&self,name:&str,value:&str,height:f32,title:bool)->Node{
        let mut n=if title{self.title.clone()}else{self.body.clone()};n.name=name.into();n.active=true;
        place(&mut n,vec2(0.5,1.0),vec2(0.5,1.0),Vec2::ZERO,vec2(DW,height));
        n.le_pref=vec2(DW,height);n.le_min=vec2(-1.0,height);n.le_flex=vec2(-1.0,-1.0);
        if let Some(t)=&mut n.txt{t.text=value.into();t.h=1;t.v=512;t.wrap=true;t.auto=false;t.size=if title{66.0}else{55.0};t.color=if title{GOOD}else{MUTED};if !title{t.style=Default::default();}}
        n
    }
    pub fn para(&self,name:&str,value:&str,size:f32,width:f32)->Node{
        let width=if width>0.0{width}else{DW};
        let height=text_height(value,width,size);
        let mut n=self.text(name,value,height,false);
        n.rt.size.x=width;n.le_pref.x=width;
        if let Some(t)=&mut n.txt{t.size=size;t.max=size;t.min=(size*0.7).round();t.auto=true;t.v=256;}
        n
    }
    pub fn button(&self,name:&str,text:&str,size:Vec2)->Node {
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
    /// A mod's settings as the Mod Manager shows them: the author's section headings, then per
    /// control a row `{key}` (its label, the number field, `{key}/Minus` and `{key}/Plus`) and the
    /// author's line under it. `value_of`: each control's current value (none: no row).
    pub fn setting_rows(&self,controls:&[(String,String,&modding::NumberSetting)],value_of:&dyn Fn(&str)->Option<f64>,accent:Color)->Vec<Node>{
        let mut children=Vec::new();
        let mut section:Option<&str>=None;
        for (key,label,control) in controls {
            let Some(value)=value_of(key) else{continue;};
            let (key,label)=(key.as_str(),label.as_str());
            // The author's section heading, label and line under it (manifest).
            if control.section.is_some()&&control.section.as_deref()!=section{
                section=control.section.as_deref();
                let mut head=self.text(&format!("Section_{key}"),section.unwrap_or_default(),100.0,true);
                if let Some(t)=&mut head.txt{t.color=accent;t.size=56.0;t.auto=true;t.min=40.0;t.max=56.0;}
                children.push(head);
            }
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
                let mut button=self.button(name,text,vec2(140.0,140.0));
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
        children
    }
}
impl Browser {
    pub fn load(root:&Path,node:&mut Node)->Option<Self>{
        let template=Node::load(&root.join("ui/prefabs/JukeboxTrack.json"))?;
        let mut button=node.find(&format!("{BASE}/AvailableTracks/AddAllBtn/AddAllBtn"))?.clone();native_button(&mut button);
        let body=template.find("TrackName")?.clone();let title=node.find(&format!("{BASE}/AvailableTracks/Title"))?.clone();
        for path in ["BlockClicks","JewelBar","Playlist/EditTrack","AvailableTracks/FoundNothingTxt","Playlist/FoundNothingTxt"]{node.set_active(&format!("{BASE}/{path}"),false);}
        node.set_text(&format!("{BASE}/TopInfo/Title"),"\u{E000} Mods");
        node.set_text(&format!("{BASE}/Playlist/Title"),"DETAILS");
        for (path,text) in [("AvailableTracks/AddAllBtn/AddAllBtn","Open Mods Folder"),("Playlist/RemoveAllBtn/RemoveAllBtn","Reload Mods")]{
            if let Some(b)=node.find_mut(&format!("{BASE}/{path}")){text_all(b,text);native_button(b);b.rt.size.x=600.0;
                if let Some(t)=b.find_mut("Text"){t.rt.size.x=550.0;}}
        }
        native_theme(node);
        let mut browser=Self{root:root.to_owned(),catalog:Catalog::scan(&modding::directory(root)),selected:modding::enabled(root),overrides:modding::overrides(root),
            rows:Vec::new(),focus:None,query:String::new(),search_focus:false,search_select_all:false,filter:ModFilter::Manager,reset_list:false,edit:None,icons_dirty:true,template,button,body,title,notice:None,reset_details:false,pending:None,pending_settings:None,switch_overrides:modding::switch_overrides(root),pending_switches:None,room:None,extra:Extra::default(),entry:0,
            carousel:crate::welcome_popup::Carousel::load(&root.join("ui/prefabs")),design:Vec::new()};
        browser.extra.favourites=favourites::Favourites::load(root);
        browser.extra.imports_seen=crate::official_mods::finished();
        browser.extra.order=read_order(root);
        // The Mods page opens on 58.0's Mod Manager popup (its prefab, when setup exported it).
        let popup=browser.graft_manager(node);
        browser.graft_browser(node);
        browser.graft_hub(node);
        browser.set_view(node,popup);
        // Autotest: RRBTD6_MODS_TAB=browse (or community) / rusttd6 / manager opens that section
        // of RustTD6's screen, RRBTD6_MODS_CODE=<text> types into the code field (no request is sent).
        if std::env::var_os("RRBTD6_AUTOTEST").is_some(){
            if std::env::var_os("RRBTD6_MODS_TAB").is_some(){browser.set_view(node,false);}
            match std::env::var("RRBTD6_MODS_TAB").unwrap_or_default().to_ascii_lowercase().as_str(){
                "community"|"browse"=>browser.filter=ModFilter::Browse,
                "rusttd6"|"online"=>{browser.filter=ModFilter::RustTD6;browser.fetch_index();}
                // (The game's Content Browser; RRBTD6_COMMUNITY_LISTING lists a file instead.)
                "content"=>{
                    if let Some(f)=std::env::var_os("RRBTD6_COMMUNITY_LISTING"){browser.extra.listing_file=true;browser.extra.listing=Some(std::fs::read(f).map_err(|e|e.to_string()).and_then(|b|crate::community_mods::parse_listing(&b)));}
                    // (RRBTD6_MODS_CHALLENGES: its Challenges tab; RRBTD6_CHALLENGE_PICK=<code>: that challenge's rules.)
                    if std::env::var_os("RRBTD6_MODS_CHALLENGES").is_some(){browser.extra.cb_chal=true;}
                    // (RRBTD6_MODS_MAPS: its Maps tab.)
                    if std::env::var_os("RRBTD6_MODS_MAPS").is_some(){browser.extra.cb_chal=true;browser.extra.cb_maps=true;}
                    // (RRBTD6_MODS_ODYSSEYS: its Odysseys tab; RRBTD6_MODS_LIBRARY: the Library tab.)
                    if std::env::var_os("RRBTD6_MODS_ODYSSEYS").is_some(){browser.extra.cb_ody=true;}
                    if std::env::var_os("RRBTD6_MODS_LIBRARY").is_some(){browser.extra.cb_library=true;}
                    if let Ok(code)=std::env::var("RRBTD6_CHALLENGE_PICK"){browser.extra.cb_chal=true;browser.open_challenge(&code,false);}
                    // (RRBTD6_MODS_QUERY=<text>: typed in the search; RRBTD6_MODS_SORT=<n>: that sort of the tab;
                    // RRBTD6_MODS_PAGE=<n>: that page, from 1.)
                    if let Ok(q)=std::env::var("RRBTD6_MODS_QUERY"){browser.extra.cb_query=q;}
                    if let Some(n)=std::env::var("RRBTD6_MODS_SORT").ok().and_then(|v|v.parse::<usize>().ok()){
                        browser.extra.chal_sort=n.min(crate::community_index::SORTS.len()-1);
                        if let Some(&(sort,_,_))=crate::community_mods::Sort::ALL.get(n){browser.extra.listing_sort=sort;}
                    }
                    if let Some(n)=std::env::var("RRBTD6_MODS_PAGE").ok().and_then(|v|v.parse::<usize>().ok()){browser.extra.cb_page=n.saturating_sub(1);}
                    // (RRBTD6_MODS_PICK=<code>: that card's mod page.)
                    if let Ok(code)=std::env::var("RRBTD6_MODS_PICK"){browser.extra.cb_page_of=Some(code);}
                    browser.show_browser(node);
                }
                _=>{}
            }
            if let Ok(code)=std::env::var("RRBTD6_MODS_CODE"){browser.extra.code=code;browser.extra.code_focus=true;}
            // RRBTD6_MODS_PICK=<code> shows that listed mod's page once the list arrives.
            if let Ok(code)=std::env::var("RRBTD6_MODS_PICK"){browser.extra.listing_pick=Some(code);}
            // RRBTD6_COMMUNITY_LISTING=<community.json> lists that file instead of downloading it.
            if browser.filter==ModFilter::Browse{
                match std::env::var_os("RRBTD6_COMMUNITY_LISTING"){
                    Some(f)=>{browser.extra.listing_file=true;browser.extra.listing=Some(std::fs::read(f).map_err(|e|e.to_string()).and_then(|b|crate::community_mods::parse_listing(&b)));}
                    // (The chunks come as the list asks for them: poll_community.)
                    None=>{}
                }
            }
            // RRBTD6_MOD_EDITOR=<screen> opens the Mod Editor on a new mod (mod_editor.rs).
            if std::env::var_os("RRBTD6_MOD_EDITOR").is_some(){browser.extra.editor=Some(None);}
        }
        // (A 16:9 window's canvas until the first frame says otherwise.)
        browser.fit(node,vec2(4622.0,2600.0));
        browser.rebuild(node);
        // Autotest: RRBTD6_MODS_BLOCKED shows the first greyed mod's blocked-reason popup.
        if std::env::var_os("RRBTD6_AUTOTEST").is_some()&&std::env::var_os("RRBTD6_MODS_BLOCKED").is_some(){
            if let Some(card)=browser.rows.iter().find(|c|c.btd6&&c.blocked()&&!c.pending){show_blocked(node,card);}
        }
        // Autotest: RRBTD6_MODS_HUB opens the Creator Hub.
        if std::env::var_os("RRBTD6_AUTOTEST").is_some()&&std::env::var_os("RRBTD6_MODS_HUB").is_some(){browser.show_hub(node);}
        Some(browser)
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
    /// How the page opens next (frontend `mods_entry`): 0 the Mod Manager popup (the map select's
    /// Mod Manager button), 1 the Content Browser, 2 the Creator Hub (Social's Play / Create).
    /// `now`: a page just made, which shows it at once.
    pub fn set_entry(&mut self,node:&mut Node,entry:u8,now:bool){
        self.entry=entry;
        if now{self.apply_entry(node);}
    }
    fn apply_entry(&mut self,node:&mut Node){
        // RustTD6's own mods screen (the home screen's Mods button) is for RustTD6 mods only: its
        // Manager and Browse tabs (BTD6's mods: the Mod Manager popup and the Content Browser) are not shown.
        for tab in ["Manager","Browse","RustTD6"]{node.set_active(&format!("{TOOLS}/{tab}"),self.entry!=3);}
        // (No tab row: the list starts right under the search box.)
        if self.entry==3{
            let from=TITLE_H+20.0+110.0+20.0;
            if let Some(n)=node.find_mut(&format!("{BASE}/AvailableTracks/Scroll")){n.rt.pos.y=-from;n.rt.size.y=PANE_H-from-25.0;}
        }
        if self.entry==3&&self.room.is_none(){
            self.set_view(node,false);self.filter=ModFilter::RustTD6;self.reset_list=true;
            if self.extra.index.is_none()&&!self.extra.fetching{self.fetch_index();}
            self.refresh_list(node);return;
        }
        if self.entry==0||self.room.is_some(){return;}
        self.show_browser(node);
        if self.entry==2&&self.extra.cb{self.entry=1;self.show_hub(node);}
    }
    pub fn drop_deleted(&mut self, ids: &[String], node: &mut Node) {
        let before = self.selected.len();
        for id in ids {
            self.selected.remove(id);
        }
        if self.selected.len() != before {
            let mut v: Vec<_> = self.selected.iter().cloned().collect();
            v.sort();
            self.pending = Some(v);
        }
        self.reopen(node);
    }
    pub fn reopen(&mut self,node:&mut Node){
        // (Back from the Mod Editor the hub opened: the hub again.)
        let hub=std::mem::take(&mut self.extra.hub_editing)&&self.extra.hub;
        self.close_hub(node);
        self.reopen_page(node);
        if hub{self.show_hub(node);}
    }
    fn reopen_page(&mut self,node:&mut Node){
        node.set_text(&format!("{BASE}/TopInfo/Title"),"\u{E000} Mods");
        node.set_active(&format!("{BASE}/AvailableTracks/AddAllBtn"),true);node.set_active(&format!("{BASE}/Playlist/RemoveAllBtn"),true);
        node.set_active(&format!("{BASE}/Playlist/CreateModBtn"),true);
        self.catalog=Catalog::scan(&modding::directory(&self.root));self.selected=modding::enabled(&self.root);self.overrides=modding::overrides(&self.root);
        self.extra.order=read_order(&self.root);
        self.room=None;self.set_view(node,true);
        self.edit=None;self.search_focus=false;self.reset_list=true;self.room=None;self.notice=None;self.icons_dirty=true;self.rebuild(node);
        self.apply_entry(node);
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
        // (The room's mods: Mod Manager and RustTD6 Mods only, no browsing.)
        if self.filter==ModFilter::Browse{self.filter=ModFilter::Manager;}
        // (A room's mods: RustTD6's screen, which shows them read-only to a guest.)
        if self.extra.popup{self.set_view(node,false);}
        self.selected=packages.iter().map(|p|p.id.clone()).collect();self.notice=None;self.icons_dirty=true;self.rebuild(node);
        node.set_text(&format!("{BASE}/TopInfo/Title"),"\u{E000} Mods");
        node.set_active(&format!("{BASE}/AvailableTracks/AddAllBtn"),host);
        node.set_active(&format!("{BASE}/Playlist/RemoveAllBtn"),host);
        node.set_active(&format!("{BASE}/Playlist/CreateModBtn"),false);
    }
    /// OK or the dimmed background of the Mod Manager popup was pressed: close the page as Back does.
    pub fn take_close(&mut self)->bool{std::mem::take(&mut self.extra.close)}
    /// Grafts 58.0's Mod Manager popup (ModManagerUI.prefab) into the page as `{BASE}/ModManager`,
    /// its own list emptied (rows are SubscribedModItem clones in the page's scroll view, which
    /// takes the list's place while the popup shows). False when setup didn't export it.
    fn graft_manager(&mut self,node:&mut Node)->bool{
        let Some(mut mm)=Node::load(&self.root.join("ui/prefabs/ModManagerUI.json")) else{return false};
        let row=mm.find("Panel/List/Mask/Sorter/SubscribedModItem").cloned();
        let Some(row)=row else{return false};
        // (List/Mask/Sorter: its rect and layout are the scroll content's in the popup view.)
        let parts:Vec<(&str,&str)>=vec![("AvailableTracks","Panel"),("AvailableTracks/Scroll","Panel/List"),
            ("AvailableTracks/Scroll/Container","Panel/List/Mask"),("AvailableTracks/Scroll/Container/Content","Panel/List/Mask/Sorter")];
        let mut views=Vec::new();
        for (ours,theirs) in parts{
            let (Some(a),Some(b))=(node.find(&format!("{BASE}/{ours}")),mm.find(theirs)) else{return false};
            views.push((ours.to_owned(),[a.rt,b.rt],[a.layout.clone(),b.layout.clone()],[a.fit,b.fit]));
        }
        if let Some(s)=mm.find_mut("Panel/List/Mask/Sorter"){s.children.clear();}
        // ("All Mods" on one line, as the game shows it; this font's glyphs run a little wider.)
        if let Some(t)=mm.find_mut("Panel/AllModsToggle/Anim/TxtOn").and_then(|n|n.txt.as_mut()){t.wrap=false;t.min=36.0;}
        mm.name="ModManager".into();mm.active=false;
        let Some(base)=node.find_mut(BASE) else{return false};
        base.children.retain(|c|c.name!="ModManager");
        // (Under the scroll view, so the rows draw over the list's blue.)
        let at=base.children.iter().position(|c|c.name=="AvailableTracks").unwrap_or(base.children.len());
        base.children.insert(at,mm);
        self.extra.mm_row=Some(row);self.extra.views=views;
        // The play-blocked notice pip's popup (ModItemView.ShowPlayBlockReason): the game's
        // CommonPopup with OK, over the Mod Manager.
        if let Some(mut p)=Node::load(&self.root.join("ui/prefabs/CommonPopup.json")){
            p.hide_named(&["Jewel","CashInfo","UserId","GameVersion","Cross","Tick","Spinner"]);
            p.set_active("AnimatedObject/Layout/Buttons/CancelButton",false);
            p.set_text("AnimatedObject/Layout/Buttons/ConfirmButton/ConfirmText","OK");
            if let Some(a)=p.find_mut("AnimatedObject"){a.rt.scale=Vec2::ONE;}
            let mut dim=panel("Dim",Vec2::ZERO,Color::new(0.0,0.0,0.0,0.45));
            dim.rt.amin=Vec2::ZERO;dim.rt.amax=Vec2::ONE;if let Some(img)=&mut dim.img{img.sprite=Some("SmallSquareWhite".into());}
            p.children.insert(0,dim);
            p.name="BlockedPopup".into();p.active=false;p.rt.amin=Vec2::ZERO;p.rt.amax=Vec2::ONE;p.rt.size=Vec2::ZERO;p.rt.pos=Vec2::ZERO;
            if let Some(base)=node.find_mut(BASE){base.children.retain(|c|c.name!="BlockedPopup");base.children.push(p);}
        }
        true
    }
    /// Shows the Mod Manager popup (`popup`) or RustTD6's full Mods screen.
    fn set_view(&mut self,node:&mut Node,popup:bool){
        let popup=popup&&self.extra.mm_row.is_some()&&self.room.is_none();
        self.extra.popup=popup;
        if std::mem::take(&mut self.extra.cb){
            self.extra.cb_page_of=None;self.extra.chal_open=None;self.extra.chal_play=false;
            node.set_active(&format!("{BASE}/ContentBrowser"),false);node.set_active(&format!("{BASE}/AvailableTracks"),true);
            if self.extra.mm_row.is_none(){for part in ["JukeboxBg","TopInfo","Playlist","TrackPlayer","ModsIcon"]{node.set_active(&format!("{BASE}/{part}"),true);}}
        }
        if popup{self.filter=ModFilter::Manager;self.search_focus=false;self.extra.code_focus=false;
            // (ModManagerViewModel.SetService: CheckSubscriptionsAsync and MarkNewerVersionsSeen.)
            if self.room.is_none(){crate::mod_updates::manager_opened(&self.root);}}
        if self.extra.mm_row.is_none(){return;}
        let k=usize::from(popup);
        for (path,rt,layout,fit) in &self.extra.views{
            if let Some(n)=node.find_mut(&format!("{BASE}/{path}")){n.rt=rt[k];n.layout=layout[k].clone();n.fit=fit[k];}
        }
        node.set_active(&format!("{BASE}/ModManager"),popup);
        for part in ["JukeboxBg","TopInfo","Playlist","TrackPlayer","ModsIcon"]{node.set_active(&format!("{BASE}/{part}"),!popup);}
        for part in ["Title","InnerBg","BrowserTools","AddAllBtn"]{node.set_active(&format!("{BASE}/AvailableTracks/{part}"),!popup);}
        if !popup{self.design.retain(|(n,_)|n!="AvailableTracks");}
        self.reset_list=true;
    }
    /// The Mod Manager's rows, indices into `rows`: BTD6-format mods first, then RustTD6's own
    /// (each in the list's order). One place to enable both kinds (DEVIATIONS.md 7).
    fn popup_ids(&self)->Vec<usize>{
        let mut ids:Vec<usize>=self.rows.iter().enumerate().filter(|(_,c)|c.btd6).map(|(i,_)|i).collect();
        ids.extend(self.rows.iter().enumerate().filter(|(_,c)|!c.btd6).map(|(i,_)|i));
        ids
    }
    /// The Mod Manager's rows (BTD6-format mods, in the list's order): SubscribedModItem clones.
    fn refresh_popup(&mut self,node:&mut Node){
        let Some(template)=self.extra.mm_row.clone() else{return};
        let mut list=Vec::new();
        if let Some((text,bad,spin))=self.import_status(){
            let mut s=self.status_row(&text,bad,spin);
            let w=template.rt.size.x;s.rt.size.x=w;s.le_pref.x=w;
            if let Some(t)=s.find_mut("Text"){t.rt.size.x=w-200.0;}
            list.push(s);
        }
        let ids=self.popup_ids();
        for (k,&i) in ids.iter().enumerate(){
            // (Both kinds present: a plain line names each group.)
            if k==0||(self.rows[ids[k-1]].btd6&&!self.rows[i].btd6){
                let mut h=self.para("Group",if self.rows[i].btd6{"BTD6 mods"}else{"RustTD6 mods"},56.0,template.rt.size.x);
                if let Some(t)=&mut h.txt{t.color=WHITE;t.h=0;}
                list.push(h);
            }
            let card=&self.rows[i];
            let on=card.id.as_ref().is_some_and(|id|self.selected.contains(id));
            let mut row=template.clone();row.name=format!("Mod{i}");row.active=true;
            let b="Button";
            row.set_text(&format!("{b}/Content/ModNameTxt"),&card.name);
            let icon=if card.studio.is_some(){self.icon_sprite(card.studio.as_ref())}else{card_sprite(card)};
            // (The spinner while an Icon Studio icon is still being drawn, as the game's while it loads.)
            let loading=card.studio.is_some()&&icon==MODS_BUTTON_SPRITE;
            row.set_sprite(&format!("{b}/Content/ImageGroup/Mask/Img"),Some(if loading{"ModLoadingImage"}else{icon.as_str()}));
            if let Some(img)=row.find_mut(&format!("{b}/Content/ImageGroup/Mask/Img")).and_then(|n|n.img.as_mut()){img.preserve=true;}
            row.set_active(&format!("{b}/Content/ImageGroup/Mask/LoadingSpinner"),loading||card.pending);
            if let Some(n)=row.find_mut(&format!("{b}/Content/ImageGroup/Mask/LoadingSpinner")){n.spin_rate=-270.0;}
            // (No likes offline; the notice pip is the game's play-blocked button: why it can't apply.)
            row.set_active(&format!("{b}/Content/FavouriteIcon"),false);
            row.set_active(&format!("{b}/Content/NotificationPip"),card.blocked()&&!card.pending);
            row.set_active(&format!("{b}/EditMod"),card.created.is_some());
            row.set_active(&format!("{b}/ActionButtons/ExpandBtn"),false);
            // ModItemView's updateGroup: HasNewerVersion (ModItemViewModel.ShowNewerVersion).
            row.set_active(&format!("{b}/ActionButtons/UpdateMod"),self.room.is_none()&&self.newer_of(card).is_some());
            row.set_active(&format!("{b}/ActionButtons/CosmeticSlot"),false);
            row.set_active(&format!("{b}/SelectedBg"),false);
            row.set_active("AllAssets",false);
            let usable=card.id.is_some()&&(card.error.is_none()||on);
            row.set_active(&format!("{b}/ActionButtons/ModEnabledToggle/InsertImage/Tick"),on);
            row.set_text(&format!("{b}/ActionButtons/ModEnabledToggle/Text"),if on{"Enabled"}else{"Enable"});
            if let Some(t)=row.find_mut(&format!("{b}/ActionButtons/ModEnabledToggle")){if !usable{t.alpha=0.45;if let Some(img)=&mut t.img{img.gray=true;}}}
            for (name,allowed) in [("MoveUpButton",k>0&&self.rows[ids[k-1]].btd6==card.btd6),("MoveDownButton",k+1<ids.len()&&self.rows[ids[k+1]].btd6==card.btd6)]{
                if let Some(n)=row.find_mut(&format!("{b}/ListOrderButtons/{name}")){n.button=allowed;if !allowed{n.alpha=0.4;}}
            }
            list.push(row);
        }
        if ids.is_empty(){
            let mut p=self.para("Empty","No mods yet. Mods you add from Social's Browse + Play, RustTD6's own mods (the Mods button on the home screen), or made in BTD6 itself show here.",56.0,template.rt.size.x);
            if let Some(t)=&mut p.txt{t.color=WHITE;t.h=2;}
            list.push(p);
        }
        if let Some(content)=node.find_mut(LIST){replace_children(content,list);}
        // All Mods: on when every mod that can be is on (ExtraSettingsPanel's switch).
        let all=self.rows.iter().filter(|c|!c.blocked()).collect::<Vec<_>>();
        let on=!all.is_empty()&&all.iter().all(|c|c.id.as_ref().is_some_and(|id|self.selected.contains(id)));
        let toggle=format!("{BASE}/ModManager/Panel/AllModsToggle/Anim");
        if let Some(n)=node.find_mut(&format!("{toggle}/BtnOn")){n.rt.pos.x=if on{90.0}else{-90.0};}
        node.set_img_color(&format!("{toggle}/Bg"),if on{Color::from_rgba(129,255,0,255)}else{Color::new(0.2196,0.1255,0.0588,1.0)});
        self.footer(node);
    }
    /// The popup's clicks: OK / the background, All Mods, a row's Enable / order / Edit / notice
    /// pip / the row itself (its page, in RustTD6's screen), RustTD6 Mods.
    fn click_popup(&mut self,node:&mut Node,pointer:Vec2)->bool{
        let hit=|n:&Node,path:&str|n.rect(path).is_some_and(|r|r.contains(pointer));
        let p=format!("{BASE}/ModManager");
        // (The blocked-reason popup takes every click until OK.)
        if node.find(&format!("{BASE}/BlockedPopup")).is_some_and(|n|n.active){
            if hit(node,&format!("{BASE}/BlockedPopup/AnimatedObject/Layout/Buttons/ConfirmButton")){node.set_active(&format!("{BASE}/BlockedPopup"),false);}
            return true;
        }
        if hit(node,&format!("{p}/Panel/Buttons/OkButton")){self.extra.close=true;return true;}
        if hit(node,&format!("{p}/Panel/AllModsToggle")){
            let on=self.rows.iter().filter(|c|!c.blocked()).all(|c|c.id.as_ref().is_some_and(|id|self.selected.contains(id)));
            let ids:Vec<String>=self.rows.iter().filter_map(|c|c.id.clone()).collect();
            if on{for id in &ids{self.selected.remove(id);}}
            else{self.selected.extend(self.rows.iter().filter(|c|!c.blocked()).filter_map(|c|c.id.clone()));}
            let mut v:Vec<_>=self.selected.iter().cloned().collect();v.sort();self.pending=Some(v);self.notice=None;self.rebuild(node);return true;
        }
        let in_list=node.in_view(&format!("{p}/Panel/List/Mask"),pointer);
        let ids=self.popup_ids();
        for (k,&i) in ids.iter().enumerate(){
            if !in_list{break;}
            let row=format!("{LIST}/Mod{i}/Button");
            if hit(node,&format!("{row}/ActionButtons/ModEnabledToggle")){self.toggle(node,i);return true;}
            for (name,up) in [("MoveUpButton",true),("MoveDownButton",false)]{
                if hit(node,&format!("{row}/ListOrderButtons/{name}")){
                    let j=if up{k.checked_sub(1)}else{Some(k+1).filter(|j|*j<ids.len())};
                    if let Some(j)=j.filter(|j|self.rows[ids[*j]].btd6==self.rows[i].btd6){self.swap_rows(ids[k],ids[j]);self.refresh_popup(node);}
                    return true;
                }
            }
            if hit(node,&format!("{row}/Content/NotificationPip"))&&node.find(&format!("{BASE}/BlockedPopup")).is_some(){
                show_blocked(node,&self.rows[i]);
                return true;
            }
            if hit(node,&format!("{row}/ActionButtons/UpdateMod/UpdateButton"))&&self.room.is_none(){
                self.update_row(node,i);
                return true;
            }
            if hit(node,&format!("{row}/EditMod/EditButton")){
                if let Some(path)=self.rows[i].created.clone(){self.extra.editor=Some(Some(path));}
                return true;
            }
            if hit(node,&row){
                // (The game's own screen has no page behind a row either: RustTD6's full mods screen is gone, DEVIATIONS.md 7.)
                return true;
            }
        }
        // (Outside the panel: the dimmed background closes the popup.)
        if hit(node,&format!("{p}/Close"))&&!hit(node,&format!("{p}/Panel/BG")){self.extra.close=true;return true;}
        false
    }
    /// Swaps two rows' places in the list order and saves it (`.mod_order.json`).
    fn swap_rows(&mut self,a:usize,b:usize){
        let focus=self.focus.map(|f|if f==a{b}else if f==b{a}else{f});
        self.rows.swap(a,b);self.focus=focus;
        self.extra.order=self.rows.iter().map(|c|c.key.clone()).collect();
        if self.room.is_none(){
            let dir=modding::directory(&self.root);
            let _=crate::save_file::write_json(&dir.join(ORDER_FILE),&self.extra.order);
        }
    }
    /// Grafts 58.0's Content Browser (ContentBrowserUI's ContentBrowser, its mod card from
    /// ContentBrowserModPanel) as `{BASE}/ContentBrowser`, on its Mods tab: the other content
    /// types, advanced search, accolades and the Nexus / curation buttons are left out (no NK
    /// account). False when setup didn't export it.
    fn graft_browser(&mut self,node:&mut Node)->bool{
        let Some(scene)=Node::load(&self.root.join("ui/prefabs/ContentBrowserUI.json")) else{return false};
        let Some(card)=Node::load(&self.root.join("ui/prefabs/ContentBrowserModPanel.json")) else{return false};
        let Some(mut cb)=scene.find("Canvas/ContentBrowser").cloned() else{return false};
        cb.common=None;cb.active=false;
        cb.children.retain(|c|c.name!="AccoladeNotificationsPanel");
        let c="Container";let vl=format!("{c}/CenterGroup/VerticalLayout");
        for part in ["JewelBar","CenterGroup/AdvancedSearchPanel","ButtonsGroup/ContinueBtn","ButtonsGroup/CurationBtn","FlavorDropdown/FeaturedImage"]{cb.set_active(&format!("{c}/{part}"),false);}
        for part in ["SearchBar/ModType","ScrollArea/RequiresInternetTxt"]{cb.set_active(&format!("{vl}/{part}"),false);}
        // The filter tabs: FiltersLayout's children expand (childForceExpandWidth), so it is
        // flexible in FiltersBar and fills the bar, a quarter for each tab. Mods and Challenges
        // (when setup exported its card) are the ones this browser has: the others show dimmed
        // and don't switch.
        if let Some(f)=cb.find_mut(&format!("{vl}/FiltersBar/FiltersLayout")){f.le_flex.x=1.0;}
        // (ContentBrowser.chalPanelTemplate.)
        self.extra.chal_card=Node::load(&self.root.join("ui/prefabs/ContentBrowserChallengePanel.json"));
        self.extra.map_card=Node::load(&self.root.join("ui/prefabs/ContentBrowserMapPanel.json"));
        for tab in ["ChallengesTog","OdysseysTog","MapsTog"]{
            if (tab!="OdysseysTog"&&self.extra.chal_card.is_some())||tab=="OdysseysTog"{continue;}
            if let Some(t)=cb.find_mut(&format!("{vl}/FiltersBar/FiltersLayout/{tab}")){t.alpha=0.5;}
        }
        // Create's icon for the Mods tab (ContentBrowser.ShowCreateIcon: createBtnIconSprites,
        // one per tab; Mods is the fourth).
        if let Some(icon)=script_field(&self.root.join("ui/prefabs/ContentBrowserUI.json"),"ContentBrowser","createBtnIconSprites").and_then(|v|v.get(3).and_then(|s|s.as_str()).map(str::to_owned)){
            cb.set_sprite(&format!("{c}/ButtonsGroup/CreateBtn"),Some(&icon));
        }
        if let Some(g)=cb.find_mut(&format!("{vl}/ScrollArea/Viewport/GridLayoutGroup")){
            g.children.clear();
            // (ContentBrowser sets the cell to its panel template's size.)
            if let Some(crate::uitree::Layout::Grid{cell,spacing,..})=&mut g.layout{*cell=card.rt.size;if spacing.x<20.0{*spacing=vec2(40.0,40.0);}}
        }
        // A card's page over the browser (ModPanel.OnOpenClicked -> ShowPublishedModAsync).
        if let Some(page)=mod_page(&self.root){cb.children.push(page);self.extra.mod_page=true;}
        // A challenge's rules over the browser (ChallengeRulesScreen), with the card's Play.
        if let Some(rules)=self.extra.chal_card.as_ref().and_then(|card|rules_page(&self.root,card)){cb.children.push(rules);self.extra.chal_rules=true;}
        let Some(base)=node.find_mut(BASE) else{return false};
        base.children.retain(|c|c.name!="ContentBrowser");cb.name="ContentBrowser".into();base.children.push(cb);
        self.extra.cb_card=Some(card);
        true
    }
    /// Grafts 58.0's Creator Hub (CreatorHubUI's CreatorHub, which the Content Browser's Create
    /// opens on the Mods tab) as `{BASE}/CreatorHub`: the rail of creation kinds, the Continue
    /// card and the draft grid. Accolades, Nexus, the info popup, Play, sharing and deleting
    /// (NK account, the game's editor session) are left out.
    fn graft_hub(&mut self,node:&mut Node){
        let Some(scene)=Node::load(&self.root.join("ui/prefabs/CreatorHubUI.json")) else{return};
        let Some(mut hub)=scene.find("Canvas/CreatorHub").cloned() else{return};
        hub.common=None;hub.active=false;hub.name=HUB.into();
        hub.children.retain(|c|c.name!="AccoladeNotificationsPanel"&&c.name!="PopupLayer");
        for p in ["Content/TopInfo/InfoPanelButton","Content/AccoladeNexusBtnGroup"]{hub.set_active(p,false);}
        let root="Content/Panel/HubRoot";
        if let Some(rail)=hub.find_mut(&format!("{root}/Rail")){for (c,name) in rail.children.iter_mut().zip(HUB_ROWS){c.name=name.into();}}
        let card=format!("{root}/Detail/Content/ContinueCard");
        for p in ["Thumb/Fit/SharedGroup","Thumb/Fit/DeleteButton","Thumb/AccoladeDisplay","Buttons/PlayButton"]{hub.set_active(&format!("{card}/{p}"),false);}
        let Some(grid)=hub.find_mut(&format!("{root}/Detail/Content/DraftGrid")) else{return};
        let Some(mut cell)=grid.children.iter().find(|c|c.name=="CreatorHubDraftCell").cloned() else{return};
        grid.children.retain(|c|c.name!="CreatorHubDraftCell");
        for p in ["Thumb/AccoladeDisplay","Thumb/DeleteButton","Thumb/Fit/SharedGroup"]{cell.set_active(p,false);}
        let Some(base)=node.find_mut(BASE) else{return};
        base.children.retain(|c|c.name!=HUB);base.children.push(hub);
        self.extra.hub_cell=Some(cell);
    }
    /// Opens the Creator Hub over the page (RustTD6's Mod Editor when setup didn't export it).
    fn show_hub(&mut self,node:&mut Node){
        if self.extra.hub_cell.is_none(){self.extra.editor=Some(None);return;}
        if !self.extra.hub{
            let Some(base)=node.find_mut(BASE) else{return};
            self.extra.hub_hid=base.children.iter().filter(|c|c.active&&c.name!=HUB).map(|c|c.name.clone()).collect();
            for c in &mut base.children{c.active=c.name==HUB;}
            self.extra.hub=true;self.extra.hub_at=0;self.extra.hub_section=0;
        }
        // (Autotest: RRBTD6_HUB_SECTION=2 (Odysseys) or 3 (Maps).)
        if cfg!(not(test))&&std::env::var_os("RRBTD6_AUTOTEST").is_some(){if let Some(n)=std::env::var("RRBTD6_HUB_SECTION").ok().and_then(|v|v.parse::<usize>().ok()){self.extra.hub_section=n.min(3);}}
        self.refresh_hub(node);
    }
    fn close_hub(&mut self,node:&mut Node){
        if !std::mem::take(&mut self.extra.hub){return;}
        node.set_active(&format!("{BASE}/{HUB}"),false);
        for n in std::mem::take(&mut self.extra.hub_hid){node.set_active(&format!("{BASE}/{n}"),true);}
    }
    /// The hub's Mods row (selected: its drafts and when the last was saved; the other kinds
    /// dimmed), the Continue card (the last saved, Edit Mod) and the draft grid (New, the drafts,
    /// More when they don't fit: it pages on).
    fn refresh_hub(&mut self,node:&mut Node){
        let Some(template)=self.extra.hub_cell.clone() else{return};
        self.extra.hub_drafts=hub_drafts(&self.root);
        let drafts=&self.extra.hub_drafts;
        let h=format!("{BASE}/{HUB}/Content/Panel/HubRoot");
        for (i,row) in HUB_ROWS.iter().enumerate(){
            let r=format!("{h}/Rail/{row}");
            node.set_active(&format!("{r}/BgSelected"),i==self.extra.hub_section);
            let (count,last)=if i==0{(drafts.len(),drafts.first().map(|d|hub_ago(d.4,1)).unwrap_or_default())}else{(0,String::new())};
            node.set_text(&format!("{r}/Content/TextCol/Row/CountPill/Text"),&hub_drafts_text(count));
            node.set_text(&format!("{r}/Content/TextCol/LastEdited"),&last);
            if i>0&&i!=self.extra.hub_section{if let Some(n)=node.find_mut(&r){n.alpha=0.5;}}else if let Some(n)=node.find_mut(&r){n.alpha=1.0;}
        }
        let section=self.extra.hub_section;
        let msg=match section{1=>"RustTD6 does not save challenges yet. A co-op lobby's Custom match rules are edited there.",2=>"RustTD6 does not support Odysseys yet.",3=>"RustTD6 does not support the Map Maker yet.",_=>""};
        let mut note=self.para("SectionMsg",msg,48.0,1200.0);
        note.rt.amin=Vec2::new(0.5,0.5);note.rt.amax=Vec2::new(0.5,0.5);note.rt.pos=Vec2::ZERO;note.layout=None;
        if let Some(t)=&mut note.txt{t.color=WHITE;}
        if let Some(d)=node.find_mut(&format!("{h}/Detail")){
            d.children.retain(|c|c.name!="SectionMsg");
            if section>0{d.children.push(note);}
        }
        node.set_active(&format!("{h}/Detail/Content"),section==0);
        let c=format!("{h}/Detail/Content/ContinueCard");
        node.set_active(&c,!drafts.is_empty());
        if let Some(d)=drafts.first(){
            node.set_text(&format!("{c}/TextCol/Header"),&hub_ago(d.4,2));
            node.set_text(&format!("{c}/TextCol/Name"),&d.1);
            node.set_text(&format!("{c}/TextCol/MetaRow/Meta"),&hub_assets_text(d.3));
        }
        // (A 4 x 2 grid: New, then up to 7 drafts, or 6 and More.)
        let at=self.extra.hub_at.min(drafts.len());
        let rest=&drafts[at..];
        let show_more=drafts.len()>7;
        let has_more=show_more&&rest.len()>6;
        let cells:Vec<Node>=rest.iter().take(if show_more{6}else{7}).enumerate().map(|(k,d)|{
            let mut cell=template.clone();cell.name=format!("Draft{k}");cell.active=true;
            cell.set_text("Row/Name",&d.1);cell.set_text("Row/When",&hub_ago(d.4,0));
            cell
        }).collect();
        let more_count=rest.len().saturating_sub(6);
        if let Some(g)=node.find_mut(&format!("{h}/Detail/Content/DraftGrid")){
            let new=g.children.iter().find(|c|c.name=="NewCellBtn").cloned();
            let mut more_cell=g.children.iter().find(|c|c.name=="MoreCell").cloned();
            if let Some(m)=&mut more_cell{
                m.active=show_more;
                m.set_text("Count",&if has_more{format!("+{more_count} more")}else{"First page".into()});
            }
            g.children=new.into_iter().chain(cells).chain(more_cell).collect();
        }
    }
    /// Clicks on the Creator Hub (it covers the page): Continue / Edit Mod and a draft open it in
    /// the Mod Editor, New a new mod, More the next drafts.
    fn click_hub(&mut self,node:&mut Node,pointer:Vec2)->bool{
        let hit=|n:&Node,path:&str|n.rect(path).is_some_and(|r|r.contains(pointer));
        let rail=format!("{BASE}/{HUB}/Content/Panel/HubRoot/Rail");
        for (i,row) in HUB_ROWS.iter().enumerate(){
            if hit(node,&format!("{rail}/{row}")){self.extra.hub_section=i;self.refresh_hub(node);return true;}
        }
        if self.extra.hub_section>0{return true;}
        let h=format!("{BASE}/{HUB}/Content/Panel/HubRoot/Detail/Content");
        let at=self.extra.hub_at.min(self.extra.hub_drafts.len());
        let mut open=None;
        if hit(node,&format!("{h}/ContinueCard")){open=self.extra.hub_drafts.first().map(|d|Some(d.0.clone()));}
        else if hit(node,&format!("{h}/DraftGrid/NewCellBtn")){open=Some(None);}
        else if hit(node,&format!("{h}/DraftGrid/MoreCell")){
            self.extra.hub_at=if self.extra.hub_at+6>=self.extra.hub_drafts.len(){0}else{self.extra.hub_at+6};
            self.refresh_hub(node);
            return true;
        }
        else if let Some(d)=self.extra.hub_drafts[at..].iter().take(if self.extra.hub_drafts.len()>7{6}else{7}).enumerate().find(|(k,_)|hit(node,&format!("{h}/DraftGrid/Draft{k}"))).map(|(_,d)|d){open=Some(Some(d.0.clone()));}
        if let Some(path)=open{self.extra.editor=Some(path);self.extra.hub_editing=true;}
        true
    }
    /// The listed mod `cb_page_of` on the game's mod page: name, icon, description, maker,
    /// upvotes, code and version, and Add (or Remove once added; "Adding" while it downloads).
    fn refresh_mod_page(&mut self,node:&mut Node){
        use crate::community_mods as cm;
        let p=format!("{BASE}/ContentBrowser/{MOD_PAGE}");
        let code = self.extra.cb_page_of.clone();
        node.set_active(&p, code.is_some());
        let Some(code) = code else { return };
        let (preview, icon) = self.listed_icon(&code);
        let record = self.extra.previews.record(&self.root, &code);
        let listed = self.extra.listing.as_ref().and_then(|r| r.as_ref().ok()).and_then(|l| l.find(&code))
            .or_else(|| self.extra.favourites.mods.get(&code));
        let installed = self.extra.downloads.iter().find(|mod_info| mod_info.code == code);
        let title = listed.map(|m| m.name.as_str())
            .or_else(|| installed.as_ref().map(|m| m.name.as_str()))
            .or_else(|| preview.as_ref().map(|p| p.name.as_str()).filter(|s| !s.is_empty()))
            .unwrap_or(&code);
        let c = format!("{p}/Panel/Content");
        node.set_text(&format!("{p}/Panel/Background/TopInfo/ModNameInput/Text Area/Text"), title);
        let sprite = if icon == MODS_BUTTON_SPRITE && record.is_none() && preview.is_none() { "ModLoadingImage" } else { &icon };
        node.set_sprite(&format!("{c}/ModImage/Thumbnail/Icon"), Some(sprite));
        let desc=match (&preview,&record){
            (Some(p),_)=>p.description.clone(),
            (None,Some(r)) if r.missing=>"Ninja Kiwi's content server no longer has this mod.".to_owned(),
            (None, _) => installed.as_ref().map(|m| m.description.clone()).unwrap_or_else(|| {
                if record.is_some() { "Preview unavailable. You can still try adding this mod.".to_owned() }
                else { "Loading mod preview...".to_owned() }
            }),
        };
        node.set_text(&format!("{c}/DescriptionColumn/ModDescription/DescriptionInput/Text Area/Text"),&desc);
        // Mod Info (PlayerContentInfo): the maker, the version, the upvotes and the share code.
        let info=format!("{c}/PlayModeStuff/PlayerContentInfo");
        node.set_text(&format!("{info}/AuthorGroup/NameStarGroup/AuthorNameTxt"),listed.map(|m| m.author.as_str()).unwrap_or(""));
        // ModPackageViewModel.RefreshFromPackage: GameEditorHelpers.ModVersionLabel (VX / VXGameX).
        let version=preview.as_ref().filter(|p|!p.version.is_empty()).map(|p|crate::mod_updates::version_label(&p.version,&p.game_version));
        node.set_active(&format!("{info}/VersionTxt"),version.is_some());
        if let Some(v)=&version{node.set_text(&format!("{info}/VersionTxt"),v);}
        let likes = listed.map(|m| cm::count(m.upvotes)).unwrap_or_else(|| "Unknown".to_owned());
        node.set_text(&format!("{info}/LikeGroup/RatingTxt"), &likes);
        node.set_text(&format!("{info}/CodeAndCopy/Code/Text"), &code);
        // Content: what the package changes, as its items' labels (no per-item icons offline).
        let changes=preview.as_ref().map(|p|p.changes.clone()).unwrap_or_default();
        if let Some(t)=node.find(&format!("{c}/ModContent/ModContentPreview/ContentLayout/Template")).cloned(){
            let mut items:Vec<Node>=changes.iter().filter(|(k,_)|!matches!(k.as_str(),"operations"|"rules")).enumerate().map(|(i,(k,n))|{
                let mut it=t.clone();it.name=format!("I{i}");it.active=true;
                let label=match k.as_str(){"rounds"=>"Round sets","knowledge"=>"Knowledge","towers"=>"Towers","bloons"=>"Bloons","heroes"=>"Heroes","powers"=>"Powers",o=>o};
                it.set_text("ItemLbl",&format!("{label}: {n}"));
                it.set_sprite("Icon",Some(match k.as_str(){"towers"=>"000-DartMonkey","bloons"=>"Red","heroes"=>"QuincyIcon","powers"=>"MonkeyBoostIcon","knowledge"=>"KnowledgeIcon",_=>MODS_BUTTON_SPRITE}));
                it
            }).collect();
            items.insert(0,t);
            if let Some(l)=node.find_mut(&format!("{c}/ModContent/ModContentPreview/ContentLayout")){l.children=items;}
        }
        node.set_active(&format!("{c}/ModContent"),changes.iter().any(|(k,_)|!matches!(k.as_str(),"operations"|"rules")));
        // Add / Remove (BindBrowserActions: AddBtn while not added, RemoveBtn once added; ShowAdding
        // makes both non-interactable while it downloads).
        let added = installed.is_some();
        let unavailable = record.as_ref().is_some_and(|r| r.missing);
        let adding=self.extra.community.busy.is_some();
        // PublishedModActions.AddAction by RelationOf: Add, Update (the newer version noted for a
        // download), Select (another version of a downloaded mod); ModPackageView.ShowAddAction
        // @0x180775eb0 reads the keys "Add" / "ModUpdate" / "Select".
        if let Some(p)=&preview{crate::mod_updates::note_live(&self.root,&self.extra.downloads,&code,p);}
        // ("Successfully updated!": the button's UpdatedPopUpPanel, TimedInfoPopup, over Update.)
        let updated=self.extra.updated_at.is_some_and(|t|t.elapsed()<UPDATED_FOR);
        let label=match crate::mod_updates::relation(&self.root,&self.extra.downloads,&code,preview.as_ref()){
            _ if updated=>"Update",
            crate::mod_updates::Relation::Newer=>"Update",crate::mod_updates::Relation::Other=>"Select",_=>"Add"};
        node.set_text(&format!("{c}/ButtonGroup/AddBtn/Text"),label);
        node.set_active(&format!("{c}/ButtonGroup/AddBtn/UpdatedPopUpPanel"),updated);
        if updated{node.set_text(&format!("{c}/ButtonGroup/AddBtn/UpdatedPopUpPanel/PopUpDescription"),&crate::lang::ours("Successfully updated!"));}
        node.set_active(&format!("{c}/ButtonGroup/AddBtn"),(!added && !unavailable)||updated);
        node.set_active(&format!("{c}/ButtonGroup/RemoveBtn"),added&&!updated);
        node.set_active(&format!("{c}/ButtonGroup/AddBtn/UpdateSpinner"),adding&&!added);
        for b in ["AddBtn","RemoveBtn"]{if let Some(n)=node.find_mut(&format!("{c}/ButtonGroup/{b}")){n.alpha=if adding{0.5}else{1.0};}}
        if let Some(panel)=node.find_mut(&format!("{p}/Panel")) {
            panel.children.retain(|c|c.name!="Notice");
            if let Some(msg)=&self.notice {
                let mut n=self.para("Notice",msg,42.0,3000.0);
                place(&mut n,vec2(0.5,0.0),vec2(0.5,0.0),vec2(0.0,14.0),vec2(3000.0,70.0));
                if let Some(t)=&mut n.txt{t.h=2;t.color=BAD;}
                panel.children.push(n);
            }
        }
    }
    /// Clicks while a mod's page shows: Add, Remove, Copy (the code); clicking outside the
    /// card closes it instead of leaving the player trapped on the page.
    fn click_mod_page(&mut self,node:&mut Node,pointer:Vec2){
        let hit=|n:&Node,path:&str|n.rect(path).is_some_and(|r|r.contains(pointer));
        let Some(code)=self.extra.cb_page_of.clone() else{return};
        if node.rect(&format!("{BASE}/ContentBrowser/{MOD_PAGE}/Panel/Background")).filter(|r|r.w>0.0&&r.h>0.0).is_some_and(|r|!r.contains(pointer)) {
            self.extra.cb_page_of=None;
            self.notice=None;
            self.refresh_browser(node);
            return;
        }
        let c=format!("{BASE}/ContentBrowser/{MOD_PAGE}/Panel/Content");
        let adding=self.extra.community.busy.is_some();
        if hit(node,&format!("{c}/ButtonGroup/AddBtn"))&&!adding&&!crate::community_mods::installed(&self.root,&code){
            let root=self.root.clone();
            // (Update / Switch: TakeVersionAsync, the old version goes once this one is here.)
            let preview=self.extra.previews.get(&root,&code);
            let old=crate::mod_updates::replaces(&root,&self.extra.downloads,&code,preview.as_ref());
            self.notice=Some(match self.extra.community.add(&root,code.clone()){
                Ok(())=>{self.extra.taking=old.clone();if old.is_some(){"Updating...".to_owned()}else{format!("Adding {code}...")}}
                Err(e)=>e});
        }else if hit(node,&format!("{c}/ButtonGroup/RemoveBtn"))&&!adding{
            let name=match &self.extra.listing{Some(Ok(l))=>l.find(&code).map_or(code.clone(),|m|m.name.clone()),_=>code.clone()};
            self.remove_download(&code,&name);self.load_rows();
        }else if hit(node,&format!("{c}/PlayModeStuff/PlayerContentInfo/CodeAndCopy/SocialShareBtn")){
            macroquad::miniquad::window::clipboard_set(&code);
            self.notice=Some(format!("Copied {code}."));
        }
        self.refresh_browser(node);
    }
    /// Shows the Content Browser (its Mods tab), or not.
    fn show_browser(&mut self,node:&mut Node){
        if self.extra.cb_card.is_none()||self.room.is_some(){self.set_view(node,false);self.filter=ModFilter::Browse;self.refresh_list(node);return;}
        // (Already open: keep the page and the challenge that picked it.)
        if !self.extra.cb{self.set_view(node,false);}
        self.extra.cb=true;
        for part in ["JukeboxBg","TopInfo","Playlist","TrackPlayer","ModsIcon","AvailableTracks"]{node.set_active(&format!("{BASE}/{part}"),false);}
        node.set_active(&format!("{BASE}/ContentBrowser"),true);
        // (After a failure, opening it again tries again.)
        self.extra.mods_index.retry();self.chal_index().retry();self.sync_listing();
        self.refresh_browser(node);
    }
    /// The mods list shown: what the chunked index has loaded of the sort (unless an autotest
    /// listed a file).
    fn sync_listing(&mut self){
        if self.extra.listing_file{return;}
        self.extra.listing=crate::community_mods::listing_from(&self.extra.mods_index.pager,self.extra.listing_sort);
    }
    /// The index of the tab shown (Challenges or Maps).
    fn chal_index(&mut self)->&mut crate::community_index::Loader{
        use crate::community_index::{Kind,Loader};
        if self.extra.cb_maps{self.extra.maps_index.get_or_insert_with(||Loader::new(Kind::Maps))}
        else{self.extra.chal_index.get_or_insert_with(||Loader::new(Kind::Challenges))}
    }
    /// The Maps tab while the community maps index isn't there: NK's public lists (nk_maps.rs).
    fn maps_fallback(&self)->bool{
        self.extra.cb_maps&&!self.extra.cb_library&&matches!(self.extra.maps_index.as_ref().map(|i|&i.pager.meta),Some(Some(Err(_))))
    }
    fn shown_index(&self)->&Option<crate::community_index::Loader>{if self.extra.cb_maps{&self.extra.maps_index}else{&self.extra.chal_index}}
    /// The challenges the Challenges tab lists: the sort's loaded rows matching every word of the
    /// search (name, map, code), or on Library the ones opened before (kept on this PC).
    fn chal_list(&self)->Vec<crate::community_index::Item>{
        let mut rows=self.available_items();
        if self.extra.cb_library {
            let q=self.extra.cb_query.to_lowercase();
            let fav=self.extra.favourites.items(self.extra.cb_maps);
            rows.retain(|m|!fav.contains_key(&m.id));
            rows.extend(fav.values().cloned());
            rows.retain(|m|{
                let hay=format!("{} {} {}",m.name,m.map,m.id).to_lowercase();
                q.split_whitespace().all(|word|hay.contains(word))
            });
            rows.sort_by(|a,b|b.created.cmp(&a.created).then(a.name.cmp(&b.name)).then(a.id.cmp(&b.id)));
        }
        rows
    }
    fn available_items(&self)->Vec<crate::community_index::Item>{
        use crate::community_index as ci;
        if self.extra.cb_library&&self.extra.cb_maps{
            // (Maps downloaded here to play: custom_maps' folder.)
            let q=self.extra.cb_query.to_lowercase();
            let mut out:Vec<ci::Item>=std::fs::read_dir(crate::custom_maps::folder(&self.root)).into_iter().flatten().flatten().filter_map(|e|{
                let path=e.path();
                let code=path.file_stem()?.to_string_lossy().into_owned();
                if path.extension()? != "json"||!ci::Kind::Maps.valid_id(&code){return None;}
                let doc=crate::custom_maps::parse_document(&std::fs::read(&path).ok()?).ok()?;
                Some(ci::Item{author:String::new(),creator:String::new(),name:doc["name"].as_str().unwrap_or(&code).chars().take(80).collect(),map:String::new(),created:String::new(),plays:0,upvotes:0,id:code})
            }).filter(|m|q.split_whitespace().all(|t|format!("{} {}",m.name,m.id).to_lowercase().contains(t))).collect();
            out.sort_by(|a,b|a.name.cmp(&b.name));
            return out;
        }
        if self.extra.cb_library{
            let dir=ci::challenge_folder(&self.root);
            return ci::cached_codes(&dir).into_iter().filter_map(|code|{
                let (b,_)=ci::cached(&dir,&code)?;
                let n=|k:&str|b[k].as_u64().unwrap_or(0);
                Some(ci::Item{author:String::new(),creator:b["creator"].as_str().unwrap_or_default().to_owned(),name:b["name"].as_str().unwrap_or(&code).chars().take(80).collect(),map:b["map"].as_str().unwrap_or("").to_owned(),
                    created:String::new(),plays:n("plays"),upvotes:n("upvotes"),id:code})
            }).collect();
        }
        if self.maps_fallback(){
            let q=self.extra.cb_query.to_lowercase();
            return self.extra.nk_maps.rows(ci::SORTS[self.extra.chal_sort].0).iter().filter(|m|{
                let hay=format!("{} {}",m.name,m.id).to_lowercase();q.split_whitespace().all(|t|hay.contains(t))
            }).cloned().collect();
        }
        let Some(index)=self.shown_index() else{return Vec::new()};
        let q=self.extra.cb_query.to_lowercase();
        index.pager.rows(ci::SORTS[self.extra.chal_sort].0).into_iter().filter(|m|{
            let hay=format!("{} {} {}",m.name,m.map,m.id).to_lowercase();
            q.split_whitespace().all(|t|hay.contains(t))
        }).cloned().collect()
    }
    /// A map's Play: its document (custom_maps::download, one request unless kept) on a worker,
    /// then the game on the map it names with the difficulty and mode it sets (poll_community).
    fn play_map(&mut self,code:&str){
        if self.extra.map_job.is_some(){return;}
        self.extra.map_error=None;
        if !crate::community_index::Kind::Maps.valid_id(code){self.extra.map_error=Some("A map code is letters and digits.".into());return;}
        let (tx,rx)=std::sync::mpsc::channel();
        let (root,c)=(self.root.clone(),code.to_owned());
        std::thread::spawn(move||{let _=tx.send(crate::custom_maps::download(&root,&c));});
        self.extra.map_job=Some((code.to_ascii_uppercase(),rx));
    }
    /// A map downloaded for Play: its code, for the frontend to open the difficulty and mode choice on.
    pub fn take_map_request(&mut self)->Option<String>{self.extra.map_choice.take()}
    /// Opens a challenge's rules (and starts it when `play`): its kept copy, else one request to
    /// NK's Open Data (community_index::ChallengeFetch paces them).
    fn open_challenge(&mut self,code:&str,play:bool){
        if !crate::community_index::Kind::Challenges.valid_id(code){return;}
        self.extra.chal_open=Some(code.to_owned());self.extra.chal_play=play;self.extra.chal_error=None;self.extra.chal_body=None;
        let root=self.root.clone();
        if let Some(r)=self.extra.chal_fetch.request(&root,code){self.got_challenge(code,r);}
    }
    fn got_challenge(&mut self,code:&str,r:Result<serde_json::Value,String>){
        if self.extra.chal_open.as_deref()!=Some(code){return;}
        let ok=r.is_ok();
        self.extra.chal_body=Some(r);
        if ok&&std::mem::take(&mut self.extra.chal_play){self.play_challenge();}
        self.extra.chal_play=false;
    }
    /// Play: the open challenge's rules as RustTD6's (community_index::plan), for the frontend to
    /// start; else why not, on its rules screen.
    fn play_challenge(&mut self){
        let Some(Ok(body))=&self.extra.chal_body else{return};
        let maps:Vec<String>=map_sprites(&self.root).into_iter().map(|(id,_)|id).collect();
        match crate::community_index::plan(body,&maps){
            Ok(p)=>{self.extra.play=Some(p);self.extra.chal_error=None;}
            Err(e)=>self.extra.chal_error=Some(e),
        }
    }
    /// The Challenges tab: a page of challenge cards (ContentBrowserChallengePanel: name, map,
    /// upvotes, Play), its pages, and the open challenge's rules.
    fn refresh_challenges(&mut self,node:&mut Node){
        use crate::community_index as ci;
        // (The Maps tab's own card, ContentBrowser.mapPanelTemplate, when setup extracted it; else the challenge's.)
        let Some(template)=(if self.extra.cb_maps{self.extra.map_card.clone().or_else(||self.extra.chal_card.clone())}else{self.extra.chal_card.clone()}) else{return};
        let c=format!("{BASE}/ContentBrowser/Container");let vl=format!("{c}/CenterGroup/VerticalLayout");
        let sort=ci::SORTS[self.extra.chal_sort].0;
        let list=self.chal_list();
        let (count,pending,error)=if self.maps_fallback(){
            let sort=ci::SORTS[self.extra.chal_sort].0;
            let have=self.extra.nk_maps.rows(sort).len();
            (have+if self.extra.nk_maps.more(sort){Self::CB_PAGE}else{0},self.extra.nk_maps.pending()||self.extra.nk_maps.more(sort),self.extra.nk_maps.error(sort).map(str::to_owned))
        }else{match self.shown_index(){
            Some(i)=>(i.pager.count(sort),i.pager.pending(sort,(self.extra.cb_page+1)*Self::CB_PAGE),i.pager.error(sort).map(|e|e.to_string())),
            None=>(0,true,None),
        }};
        let listed=if self.extra.cb_library||!self.extra.cb_query.trim().is_empty(){0}else{count};
        let pages=list.len().max(listed).div_ceil(Self::CB_PAGE).max(1);
        // (Until the index has answered the page asked for stays: the autotest switch, or a page
        // the list is still loading.)
        let pages=if count==0&&pending{pages.max(self.extra.cb_page+1)}else{pages};
        self.extra.cb_page=self.extra.cb_page.min(pages-1);
        let at=self.extra.cb_page*Self::CB_PAGE;
        let maps=map_sprites(&self.root);
        let busy=self.extra.chal_fetch.pending().map(str::to_owned);
        let mut cards=Vec::new();
        for (k,m) in list.iter().enumerate().skip(at).take(Self::CB_PAGE){
            let mut card=template.clone();card.name=format!("Card{k}");card.active=true;
            let b="Background";
            card.set_text(&format!("{b}/ChalNameTxt"),&m.name);
            // (The map's map select art, as ChallengePanel shows the challenge's map.)
            // (A map that isn't in the map list, the Challenge Editor's own base map: its map select art by name, as NK's mapURL names it.)
            let sprite=maps.iter().find(|(id,_)|id.eq_ignore_ascii_case(&m.map)).and_then(|(_,s)|s.clone())
                .or_else(||(maps.iter().any(|(id,_)|id.eq_ignore_ascii_case(&m.map))||m.map=="BaseEditorMap").then(||format!("MapSelect{}Button",m.map)));
            // (A map that isn't in the map list is a custom one: the Challenge Editor's base map art.)
            let sprite=sprite.or_else(||Some("MapSelectBaseEditorMapButton".to_owned()));
            card.set_sprite(&format!("{b}/MapGroup/MapMask/MapImg"),sprite.as_deref());
            // (The map card's MapImg is tinted dark blue until its thumbnail loads, MapPanel.LoadMapThumbnailAsync:
            // a Maps card shows that tint and the spinner until its preview is in.)
            if self.extra.cb_maps&&self.extra.map_card.is_some(){
                card.set_sprite(&format!("{b}/MapGroup/MapMask/MapImg"),None);
            }
            for part in ["MapGroup/MapMask/MapLoadingSpinner","MapGroup/CompletedImg","MapGroup/Modded","OldChallengePanel","LeftSideIcons/Featured","LeftSideIcons/DeleteButton","RightSideIcons/AccoladeDisplay",
                         "CreatorGroup/CustomBanner","CreatorGroup/AvatarImg","CreatorGroup/AvatarFrame"]{
                card.set_active(&format!("{b}/{part}"),false);
            }
            // (The maker, their pictures and the win rate come from Ninja Kiwi per card as it is
            // shown (card_info.rs); until then the game's empty placeholders: no name, no pictures.)
            let maps_tab=self.extra.cb_maps;
            let info=crate::card_info::info_with_creator(&self.root,&m.id,maps_tab,&m.creator);
            card.set_text(&format!("{b}/CreatorGroup/AuthorNameTxt"),info.creator.as_deref().unwrap_or(""));
            for (part,path,fallback) in [("CreatorGroup/AvatarImg",&info.avatar,&info.avatar_sprite),("CreatorGroup/CustomBanner",&info.banner,&info.banner_sprite)]{
                // (The downloaded picture once it is in; until then, or when NK has none, the game's own sprite.)
                let down=path.as_ref().map(|p|crate::card_info::sprite_name(p));
                let name=match &down{Some(n) if self.extra.art_ready.contains(n)=>Some(n.clone()),_=>fallback.clone()};
                if let (Some(n),Some(p))=(&down,path){if !self.extra.art_ready.contains(n)&&self.extra.art_asked.insert(n.clone()){self.extra.art_new.push((n.clone(),p.clone()));}}
                let Some(name)=name.filter(|_|info.creator.is_some())else{continue};
                let target=if part.ends_with("AvatarImg"){part.to_owned()}else{format!("{part}/Image")};
                card.set_active(&format!("{b}/{part}"),true);
                if part.ends_with("AvatarImg"){card.set_active(&format!("{b}/CreatorGroup/AvatarFrame"),true);card.set_active(&format!("{b}/CreatorGroup/AvatarImg/Verified"),false);card.set_active(&format!("{b}/CreatorGroup/AvatarImg/FollowingImg"),false);}
                card.set_sprite(&format!("{b}/{target}"),Some(&name));
                if let Some(img)=card.find_mut(&format!("{b}/{target}")).and_then(|n|n.img.as_mut()){img.preserve=true;}
            }
            if maps_tab&&self.extra.map_card.is_some()&&info.map_image.is_none()&&!self.extra.card_fetch.preview_unavailable(&m.id){
                card.set_active(&format!("{b}/MapGroup/MapMask/MapLoadingSpinner"),true);
                if let Some(n)=card.find_mut(&format!("{b}/MapGroup/MapMask/MapLoadingSpinner")){n.spin_rate=-270.0;}
            }
            // (A map's own preview once fetched; until then the editor's art stands in.)
            if let Some(path)=&info.map_image{
                let name=crate::card_info::sprite_name(path);
                if self.extra.art_ready.contains(&name){
                    card.set_sprite(&format!("{b}/MapGroup/MapMask/MapImg"),Some(&name));
                    card.set_img_color(&format!("{b}/MapGroup/MapMask/MapImg"),WHITE);
                    card.set_active(&format!("{b}/MapGroup/MapMask/MapLoadingSpinner"),false);
                }
                else if self.extra.art_asked.insert(name.clone()){self.extra.art_new.push((name,path.clone()));}
            }
            card.set_text(&format!("{b}/SecondaryActions/WinPercTxt"),&info.win_percent());
            let known=info.plays>0||(!maps_tab&&cached_known(&self.root,&m.id));
            card.set_active(&format!("{b}/SecondaryActions/WinPercTxt"),known);
            card.set_active(&format!("{b}/SecondaryActions/TrophyImgTgl"),known);
            card.set_active(&format!("{b}/SecondaryActions/LikeToggle/Background/Checkmark"),false);card.set_active(&format!("{b}/SecondaryActions/FavouriteToggle/Background/Checkmark"),self.extra.favourites.items(maps_tab).contains_key(&m.id));
            let likes = if maps_tab && !info.upvotes_known && m.upvotes == 0 {
                "\u{2014}".to_owned()
            } else {
                crate::community_mods::count(if maps_tab { info.upvotes.max(m.upvotes) } else { m.upvotes })
            };
            card.set_text(&format!("{b}/SecondaryActions/RatingTxt"), &likes);
            let loading=if maps_tab{self.extra.map_job.as_ref().is_some_and(|(c,_)|c==&m.id)}else{busy.as_deref()==Some(m.id.as_str())&&self.extra.chal_play};
            for (p,on) in [("ContinueBtn",false),("ReplayBtn",false),("PlayBtn",!loading),("LoadingIcon",loading)]{card.set_active(&format!("PlayButton/{p}"),on);}
            if let Some(n)=card.find_mut("PlayButton/LoadingIcon"){n.spin_rate=-270.0;}
            cards.push(card);
        }
        let none=cards.is_empty();
        if let Some(g)=node.find_mut(&format!("{vl}/ScrollArea/Viewport/GridLayoutGroup")){g.children=cards;g.rt.scale=Vec2::splat(CB_SCALE);}
        let loading=none&&!self.extra.cb_library&&pending&&(at<listed||self.shown_index().as_ref().is_none_or(|i|i.pager.meta.is_none()));
        node.set_active(&format!("{vl}/ScrollArea/SearchingImg"),loading);
        let maps=self.extra.cb_maps;
        let nothing=if let Some(e)=self.extra.map_error.clone().filter(|_|maps){Some(e)}
        else if loading||!none{None}else if let Some(e)=error.filter(|_|!self.extra.cb_library){
            Some(if maps{format!("The community maps couldn't be loaded ({e}). A map's code still plays it.")}
                else{format!("The community challenges couldn't be loaded ({e}). A challenge's code still opens it.")})
        }else if self.extra.cb_library{Some(if maps{"No maps downloaded yet. Pick one in Content Browser, or type its code."}else{"No challenges opened yet. Pick one in Content Browser, or type its code."}.to_owned())}
        else{Some("No data found.".to_owned())};
        node.set_active(&format!("{vl}/ScrollArea/FoundNothingTxt"),nothing.is_some());
        if let Some(t)=&nothing{node.set_text(&format!("{vl}/ScrollArea/FoundNothingTxt"),t);}
        node.set_text(&format!("{c}/Pagination/PageTxt"),&format!("Page: {} of {}",self.extra.cb_page+1,pages));
        node.set_active(&format!("{c}/Pagination/PreviousPageBtn"),self.extra.cb_page>0);
        node.set_active(&format!("{c}/Pagination/NextPageBtn"),self.extra.cb_page+1<pages);
        node.set_active(&format!("{BASE}/ContentBrowser/{MOD_PAGE}"),false);
        self.refresh_rules(node);
    }
    /// The open challenge's rules (ChallengeRulesScreen filled as event_details does a boss's),
    /// its name, a line with its mode, map, counts and code (or why it can't load / play), and Play.
    fn refresh_rules(&mut self,node:&mut Node){
        let r=format!("{BASE}/ContentBrowser/{CHAL_RULES}");
        let open=self.extra.chal_rules&&self.extra.chal_open.is_some();
        node.set_active(&r,open);
        let Some(code)=self.extra.chal_open.clone() else{return};
        if !open{return;}
        let base=format!("{r}/Content");
        let ok=matches!(self.extra.chal_body,Some(Ok(_)));
        for part in ["Towers","StartingRules","ModifiersScroll","RightPanel"]{node.set_active(&format!("{base}/{part}"),ok);}
        let listed=self.extra.chal_index.as_ref().and_then(|i|i.pager.find(&code)).map(|m|m.name.clone());
        let (title,line)=match &self.extra.chal_body{
            Some(Ok(body))=>{
                let view=rules_view(body);
                let root=self.root.clone();
                self.extra.rules_detail.get_or_insert_with(||super::event_details::Detail::new(&root,"community")).fill(node,&base,&view);
                let detail=self.extra.rules_detail.as_ref();
                let names=|key:&str,fallback:&str|detail.map(|d|d.text(key,fallback).to_owned()).unwrap_or_else(||fallback.to_owned());
                let mut line=format!("{} \u{2022} Code {code}",crate::community_index::details_line_with(body,&names));
                // (The card's own fields: the maker, plays and win rate.)
                let info=crate::card_info::info(&root,&code,false);
                if let Some(c)=&info.creator{line=format!("By {c} \u{2022} {line}");}
                if let Some(e)=&self.extra.chal_error{line=e.clone();}
                (body["name"].as_str().map(str::to_owned).or(listed).unwrap_or_else(||code.clone()),line)
            }
            Some(Err(e))=>(listed.unwrap_or_else(||code.clone()),e.clone()),
            None=>(listed.unwrap_or_else(||code.clone()),format!("Loading {code}'s rules from Ninja Kiwi...")),
        };
        node.set_text(&format!("{base}/TopInfo/Title"),&title);
        node.set_text(&format!("{base}/ChallengeInfo"),&line);
        let bad=matches!(self.extra.chal_body,Some(Err(_)))||self.extra.chal_error.is_some();
        if let Some(t)=node.find_mut(&format!("{base}/ChallengeInfo")).and_then(|n|n.txt.as_mut()){t.color=if bad{Color::from_rgba(255,110,90,255)}else{WHITE};}
        let waiting=self.extra.chal_fetch.pending()==Some(code.as_str());
        let p=format!("{base}/PlayChallenge");
        node.set_active(&format!("{p}/LoadingIcon"),waiting);
        node.set_active(&format!("{p}/PlayBtn"),!waiting);
        if let Some(n)=node.find_mut(&p){n.alpha=if ok{1.0}else{0.5};}
    }
    /// Clicks while a challenge's rules show: Play; the rest is under its click blocker.
    fn click_rules(&mut self,node:&mut Node,pointer:Vec2){
        let hit=|n:&Node,path:&str|n.rect(path).is_some_and(|r|r.contains(pointer));
        if hit(node,&format!("{BASE}/ContentBrowser/{CHAL_RULES}/Content/PlayChallenge")){
            match &self.extra.chal_body{
                Some(Ok(_))=>self.play_challenge(),
                // (After a failure, Play asks again; the fetcher keeps NK's pace.)
                Some(Err(_))=>if let Some(code)=self.extra.chal_open.clone(){self.open_challenge(&code,true);},
                None=>self.extra.chal_play=true,
            }
        }else if node.rect(&format!("{BASE}/ContentBrowser/{CHAL_RULES}/Content")).filter(|r|r.w>0.0&&r.h>0.0).is_some_and(|r|!r.contains(pointer)){
            self.extra.chal_open=None;self.extra.chal_play=false;self.extra.chal_body=None;self.extra.chal_error=None;
        }
        self.refresh_browser(node);
    }
    /// Content Browser cards shown per page (4 x 2 of its 910-unit panels).
    const CB_PAGE:usize=8;
    /// The listed mods the Content Browser shows (Library: the ones added here), in its order.
    fn browser_list(&self)->Vec<crate::community_mods::Listed>{
        use crate::community_mods as cm;
        let listing=self.extra.listing.as_ref().and_then(|r|r.as_ref().ok());
        if !self.extra.cb_library {
            return listing.map(|l|cm::view(l,&self.extra.cb_query,self.extra.listing_sort).into_iter().cloned().collect()).unwrap_or_default();
        }
        // Installed mods can be outside the currently loaded index or absent from it.
        let mut by_code=self.extra.favourites.mods.clone();
        for local in &self.extra.downloads {
            by_code.entry(local.code.clone()).or_insert_with(||cm::Listed {
                id:local.code.clone(),name:local.name.clone(),game_version:local.game_version.clone(),..Default::default()
            });
        }
        for (code,m) in &mut by_code {
            if let Some(current)=listing.and_then(|l|l.find(code)){*m=current.clone();}
        }
        let local=cm::Listing{community_version:1,mods:by_code.into_values().collect(),listed:None,known:vec![],updated:None,total:None};
        cm::view(&local,&self.extra.cb_query,self.extra.listing_sort).into_iter().cloned().collect()
    }
    fn save_heart(&mut self,node:&mut Node,result:std::io::Result<()>) {
        if let Err(e)=result {
            self.extra.favourites=favourites::Favourites::load(&self.root);
            self.notice=Some(format!("Could not save favourite ({e})"));
        }
        self.refresh_browser(node);
    }
    fn refresh_browser(&mut self,node:&mut Node){
        use crate::community_mods as cm;
        let Some(template)=self.extra.cb_card.clone() else{return};
        let c=format!("{BASE}/ContentBrowser/Container");let vl=format!("{c}/CenterGroup/VerticalLayout");
        // The tabs (Content Browser / Library) and the Mods filter, selected as the game shows them.
        for (tab,on) in [("ContentBrowserTab",!self.extra.cb_library),("LibraryTab",self.extra.cb_library)]{
            node.set_active(&format!("{c}/TopTabs/{tab}/BgSelected"),on);node.set_active(&format!("{c}/TopTabs/{tab}/Bg"),!on);
        }
        let ody=self.extra.cb_ody;let chal=self.extra.cb_chal&&!ody;let maps=self.extra.cb_maps&&chal;
        for (tab,on) in [("ChallengesTog",chal&&!maps),("OdysseysTog",ody),("MapsTog",maps),("ModsTog",!chal&&!ody)]{
            node.set_active(&format!("{vl}/FiltersBar/FiltersLayout/{tab}/BgSelected"),on);
            node.set_active(&format!("{vl}/FiltersBar/FiltersLayout/{tab}/Bg"),!on);
        }
        // Search: the game's "Code / Search..." field (a 7-letter code adds that mod, or opens
        // that challenge).
        let q=&self.extra.cb_query;
        node.set_active(&format!("{vl}/SearchBar/SearchPanel/SearchField/Text Area/SearchPlaceholder"),q.is_empty()&&!self.extra.cb_focus);
        node.set_text(&format!("{vl}/SearchBar/SearchPanel/SearchField/Text Area/SearchPlaceholder"),"Code / Search...");
        node.set_text(&format!("{vl}/SearchBar/SearchPanel/SearchField/Text Area/SearchText"),&if self.extra.cb_focus{format!("{q}|")}else{q.clone()});
        // Sort (the flavor dropdown): its label; a press moves to the next.
        let label=if chal{crate::community_index::SORTS[self.extra.chal_sort].1}else{cm::Sort::ALL.iter().find(|(s,_,_)|*s==self.extra.listing_sort).map_or("",|(_,_,l)|*l)};
        node.set_text(&format!("{c}/FlavorDropdown/Text"),label);
        if let Some(t)=node.find_mut(&format!("{c}/FlavorDropdown/Text")).and_then(|n|n.txt.as_mut()){t.size=72.0;t.max=72.0;t.min=36.0;t.auto=true;}
        // (Create opens the Creator Hub on the Mods tab; challenges aren't made here.)
        node.set_active(&format!("{c}/ButtonsGroup"),!chal&&!ody);node.set_active(&format!("{c}/ButtonsGroup/CreateBtn"),true);
        if ody{
            // (Odysseys: no list; the browser's own empty-state text says so.)
            if let Some(g)=node.find_mut(&format!("{vl}/ScrollArea/Viewport/GridLayoutGroup")){g.children.clear();}
            node.set_active(&format!("{vl}/ScrollArea/SearchingImg"),false);
            node.set_active(&format!("{vl}/ScrollArea/FoundNothingTxt"),true);
            node.set_text(&format!("{vl}/ScrollArea/FoundNothingTxt"),"RustTD6 does not support Odysseys yet.");
            node.set_active(&format!("{BASE}/ContentBrowser/{CHAL_RULES}"),false);
            node.set_text(&format!("{c}/Pagination/PageTxt"),"Page: 1 of 1");
            for b in ["PreviousPageBtn","NextPageBtn"]{node.set_active(&format!("{c}/Pagination/{b}"),false);}
            return;
        }
        if chal{self.refresh_challenges(node);return;}
        node.set_active(&format!("{BASE}/ContentBrowser/{CHAL_RULES}"),false);
        let list=self.browser_list();
        // (The whole sort pages on while the rest of its chunks are still to load.)
        let listed=match &self.extra.listing{Some(Ok(l)) if !self.extra.cb_library&&self.extra.cb_query.trim().is_empty()=>l.listed.unwrap_or(0) as usize,_=>0};
        let pages=list.len().max(listed).div_ceil(Self::CB_PAGE).max(1);
        let pages=if self.extra.listing.is_none(){pages.max(self.extra.cb_page+1)}else{pages};
        self.extra.cb_page=self.extra.cb_page.min(pages-1);
        let at=self.extra.cb_page*Self::CB_PAGE;
        let added:HashSet<_>=self.extra.downloads.iter().map(|d|d.code.as_str()).collect();
        let mut cards=Vec::new();
        for (k,m) in list.iter().enumerate().skip(at).take(Self::CB_PAGE){
            let mut card=template.clone();card.name=format!("Card{k}");card.active=true;
            let (preview,icon)=self.listed_icon(&m.id);
            let ready=icon!=MODS_BUTTON_SPRITE;
            let tried=preview.is_some() || self.extra.previews.record(&self.root,&m.id).is_some();
            let b="Background";
            card.set_text(&format!("{b}/ChalNameTxt"),&m.name);
            card.set_sprite(&format!("{b}/MapGroup/MapMask/MapImg"),Some(if ready||tried{icon.as_str()}else{"ModLoadingImage"}));
            if let Some(img)=card.find_mut(&format!("{b}/MapGroup/MapMask/MapImg")).and_then(|n|n.img.as_mut()){img.preserve=true;}
            card.set_active(&format!("{b}/MapGroup/MapMask/MapLoadingSpinner"),!ready&&!tried);
            if let Some(n)=card.find_mut(&format!("{b}/MapGroup/MapMask/MapLoadingSpinner")){n.spin_rate=-270.0;}
            // ModPanel.ShowVersionState: NoteLiveVersion, then UpdateAvailablePip for a downloaded
            // mod's newer version and InstalledIcon for the downloaded version (RelationOf 2 / 1).
            if let Some(p)=&preview{crate::mod_updates::note_live(&self.root,&self.extra.downloads,&m.id,p);}
            let relation=crate::mod_updates::relation(&self.root,&self.extra.downloads,&m.id,preview.as_ref());
            card.set_active(&format!("{b}/MapGroup/ModInfo/UpdateAvailablePip"),relation==crate::mod_updates::Relation::Newer);
            card.set_active(&format!("{b}/MapGroup/ModInfo/InstalledIcon"),added.contains(m.id.as_str()));
            // Some index rows have no public creator. Keep the share code useful offline.
            // (The game's card has no version; it shows on the mod's page.)
            let byline = if m.author.is_empty() { m.id.as_str() } else { &m.author };
            let footer = byline.to_owned();
            if let Some(line) = card.find_mut("Background/CreatorGroup/AuthorNameTxt") {
                place(line, Vec2::splat(0.5), Vec2::splat(0.5), Vec2::ZERO, vec2(802.0, 105.0));
                if let Some(t) = &mut line.txt {
                    t.text = footer;
                    t.auto = true;
                    t.min = 30.0;
                    t.max = 54.0;
                    t.wrap = false;
                }
            }
            for part in ["CreatorGroup/CustomBanner","CreatorGroup/AvatarImg","CreatorGroup/AvatarFrame"]{card.set_active(&format!("{b}/{part}"),false);}
            card.set_active(&format!("{b}/SecondaryActions/LikeToggle/Background/Checkmark"),false);card.set_active(&format!("{b}/SecondaryActions/FavouriteToggle/Background/Checkmark"),self.extra.favourites.mods.contains_key(&m.id));
            card.set_text(&format!("{b}/SecondaryActions/RatingTxt"),&cm::count(m.upvotes));
            cards.push(card);
        }
        let shown_none=cards.is_empty();
        if let Some(g)=node.find_mut(&format!("{vl}/ScrollArea/Viewport/GridLayoutGroup")){g.children=cards;g.rt.scale=Vec2::splat(CB_SCALE);}
        let loading=!self.extra.cb_library&&self.extra.listing.is_none()||(shown_none&&at<listed&&self.extra.mods_index.pager.pending(self.extra.listing_sort.key(),at+1));
        node.set_active(&format!("{vl}/ScrollArea/SearchingImg"),loading);
        let nothing=match &self.extra.listing{
            _ if self.extra.cb_library&&list.is_empty()=>Some("No mods added yet. Pick one in Content Browser, or type its code.".to_owned()),
            _ if self.extra.cb_library=>None,
            Some(Err(e))=>Some(format!("The community list couldn't be loaded ({e}). A mod's code still adds it.")),
            Some(Ok(_)) if list.is_empty()&&!loading=>Some(if self.extra.cb_library{"No mods added yet. Pick one in Content Browser, or type its code.".to_owned()}else{"No data found.".to_owned()}),
            // (A page past what loaded, whose chunk failed.)
            Some(Ok(_)) if shown_none&&!loading=>self.extra.mods_index.pager.error(self.extra.listing_sort.key()).map(|e|format!("This page couldn't be loaded ({e}). Press Refresh to try again.")),
            _=>None};
        node.set_active(&format!("{vl}/ScrollArea/FoundNothingTxt"),nothing.is_some());
        if let Some(t)=&nothing{node.set_text(&format!("{vl}/ScrollArea/FoundNothingTxt"),t);}
        node.set_text(&format!("{c}/Pagination/PageTxt"),&format!("Page: {} of {}",self.extra.cb_page+1,pages));
        node.set_active(&format!("{c}/Pagination/PreviousPageBtn"),self.extra.cb_page>0);
        node.set_active(&format!("{c}/Pagination/NextPageBtn"),self.extra.cb_page+1<pages);
        if let Some(n)=&self.notice{node.set_text(&format!("{vl}/ScrollArea/FoundNothingTxt"),n);node.set_active(&format!("{vl}/ScrollArea/FoundNothingTxt"),list.is_empty());}
        if let Some(cont)=node.find_mut(&c) {
            cont.children.retain(|x|x.name!="Notice");
            if let Some(msg)=&self.notice {
                if !list.is_empty() && self.extra.cb_page_of.is_none() {
                    let mut n=self.para("Notice",msg,40.0,1260.0);
                    place(&mut n,vec2(0.0,0.0),vec2(0.0,0.0),vec2(55.0,64.0),vec2(1260.0,110.0));
                    if let Some(t)=&mut n.txt{t.h=1;t.color=BAD;}
                    cont.children.push(n);
                }
            }
        }
        self.refresh_mod_page(node);
    }
    fn click_browser(&mut self,node:&mut Node,pointer:Vec2)->bool{
        let hit=|n:&Node,path:&str|n.rect(path).is_some_and(|r|r.contains(pointer));
        // (A mod's page or a challenge's rules take every click: their click blockers cover the browser.)
        if self.extra.cb_page_of.is_some(){self.click_mod_page(node,pointer);return true;}
        if self.extra.chal_open.is_some(){self.click_rules(node,pointer);return true;}
        let c=format!("{BASE}/ContentBrowser/Container");let vl=format!("{c}/CenterGroup/VerticalLayout");
        let was=self.extra.cb_focus;self.extra.cb_focus=false;
        if hit(node,&format!("{vl}/SearchBar/SearchPanel/SearchField")){self.extra.cb_focus=true;self.refresh_browser(node);return true;}
        for (tab,library) in [("ContentBrowserTab",false),("LibraryTab",true)]{
            if hit(node,&format!("{c}/TopTabs/{tab}")){self.extra.cb_library=library;self.extra.cb_page=0;self.refresh_browser(node);return true;}
        }
        // The filter tabs: Challenges (when its card was exported) and Mods.
        for (tab,chal,maps) in [("ChallengesTog",true,false),("MapsTog",true,true),("ModsTog",false,false)]{
            if hit(node,&format!("{vl}/FiltersBar/FiltersLayout/{tab}"))&&(!chal||self.extra.chal_card.is_some()){
                if self.extra.cb_chal!=chal||self.extra.cb_ody||self.extra.cb_maps!=maps{self.extra.cb_chal=chal;self.extra.cb_maps=maps;self.extra.map_error=None;self.extra.cb_ody=false;self.extra.cb_page=0;self.extra.cb_query.clear();}
                self.refresh_browser(node);return true;
            }
        }
        if hit(node,&format!("{vl}/FiltersBar/FiltersLayout/OdysseysTog")){
            if !self.extra.cb_ody{self.extra.cb_ody=true;self.extra.cb_chal=false;self.extra.cb_maps=false;self.extra.cb_page=0;self.extra.cb_query.clear();}
            self.refresh_browser(node);return true;
        }
        if hit(node,&format!("{c}/FlavorDropdown")){
            let all=crate::community_mods::Sort::ALL;
            let i=all.iter().position(|(s,_,_)|*s==self.extra.listing_sort).unwrap_or(0);
            if self.extra.cb_chal{self.extra.chal_sort=(self.extra.chal_sort+1)%crate::community_index::SORTS.len();}
            else{self.extra.listing_sort=all[(i+1)%all.len()].0;self.sync_listing();}
            self.extra.cb_page=0;self.refresh_browser(node);return true;
        }
        for (btn,step) in [("PreviousPageBtn",-1i64),("NextPageBtn",1)]{
            if hit(node,&format!("{c}/Pagination/{btn}")){self.extra.cb_page=(self.extra.cb_page as i64+step).max(0) as usize;self.refresh_browser(node);return true;}
        }
        if hit(node,&format!("{c}/RefreshBtn")){
            self.notice=None;
            self.extra.previews.retry_errors();
            if self.extra.cb_chal{self.chal_index().refresh();if self.extra.cb_maps{self.extra.nk_maps.reset();}}else{self.extra.mods_index.refresh();self.sync_listing();}
            self.extra.cb_page=0;self.refresh_browser(node);return true;
        }
        // (Create on the Mods tab opens the Creator Hub: ContentBrowser.OnClickCreate.)
        if hit(node,&format!("{c}/ButtonsGroup/CreateBtn")){self.show_hub(node);return true;}
        let in_grid=node.in_view(&format!("{vl}/ScrollArea/Viewport"),pointer);
        if self.extra.cb_chal{
            // (A card's Play starts it; the rest of the card opens its rules: ChallengePanel.)
            for (k,m) in self.chal_list().iter().enumerate().skip(self.extra.cb_page*Self::CB_PAGE).take(Self::CB_PAGE){
                if !in_grid{break;}
                let card=format!("{vl}/ScrollArea/Viewport/GridLayoutGroup/Card{k}");
                if hit(node,&format!("{card}/Background/SecondaryActions/FavouriteToggle")){
                    let result=self.extra.favourites.toggle_item(&self.root,self.extra.cb_maps,m);
                    self.save_heart(node,result);
                    return true;
                }
                if hit(node, &format!("{card}/Background/SecondaryActions/LikeToggle")) { return true; }
                // (A map's card, anywhere, plays it: its details are the game's own map select.)
                if self.extra.cb_maps{
                    if hit(node,&card){self.play_map(&m.id);self.refresh_browser(node);return true;}
                    continue;
                }
                if hit(node,&format!("{card}/PlayButton")){self.open_challenge(&m.id,true);self.refresh_browser(node);return true;}
                if hit(node,&card){self.open_challenge(&m.id,false);self.refresh_browser(node);return true;}
            }
            if was{self.refresh_browser(node);}
            return false;
        }
        let list=self.browser_list();
        for (k,m) in list.iter().enumerate().skip(self.extra.cb_page*Self::CB_PAGE).take(Self::CB_PAGE){
            if !in_grid{break;}
            let card=format!("{vl}/ScrollArea/Viewport/GridLayoutGroup/Card{k}");
            if hit(node,&format!("{card}/Background/SecondaryActions/FavouriteToggle")){
                let result=self.extra.favourites.toggle_mod(&self.root,m);
                self.save_heart(node,result);
                return true;
            }
            if hit(node, &format!("{card}/Background/SecondaryActions/LikeToggle")) { return true; }
            if hit(node,&card){
                // (The game's mod page over the browser: ModPanel.OnOpenClicked.)
                if self.extra.mod_page{self.extra.cb_page_of=Some(m.id.clone());self.refresh_browser(node);return true;}
                self.extra.cb=false;node.set_active(&format!("{BASE}/ContentBrowser"),false);
                self.extra.listing_pick=Some(m.id.clone());self.set_view(node,false);self.filter=ModFilter::Browse;self.reset_details=true;self.refresh_list(node);return true;
            }
        }
        if was{self.refresh_browser(node);}
        false
    }
    /// A share code opens its details. Other text searches the list.
    fn browser_text(&mut self,node:&mut Node,text:&str,erase:bool,enter:bool){
        if erase{self.extra.cb_query.pop();}
        for ch in text.chars().filter(|c|!c.is_control()){if self.extra.cb_query.chars().count()<128{self.extra.cb_query.push(ch);}}
        if enter&&self.extra.cb_chal{
            // (A challenge's code or join.btd6.com/Challenge link opens its rules; other text
            // searches the challenges loaded.)
            self.extra.cb_focus=false;
            let q=self.extra.cb_query.trim().to_owned();
            let listed=self.chal_list().iter().any(|m|m.name.eq_ignore_ascii_case(&q));
            if self.extra.cb_maps{
                if !listed{match crate::community_mods::parse_code_of(&q,"Map"){
                    Ok(code)=>{self.extra.cb_query.clear();self.notice=None;self.play_map(&code);}
                    Err(e) if q.contains("join.btd6.com/")=>{self.notice=Some(e);}
                    Err(_)=>{}
                }}
            }else if !listed{match crate::community_mods::parse_code_of(&q,"Challenge"){
                Ok(code)=>{self.extra.cb_query.clear();self.notice=None;self.open_challenge(&code,false);}
                Err(e) if q.contains("join.btd6.com/")=>{self.notice=Some(e);}
                Err(_)=>{}
            }}
        }else if enter{
            self.extra.cb_focus=false;
            let q=self.extra.cb_query.trim().to_owned();
            let listed=matches!(&self.extra.listing,Some(Ok(l)) if l.mods.iter().any(|m|m.name.eq_ignore_ascii_case(&q)));
            if !listed{
                match crate::community_mods::parse_code(&q){
                    Ok(code)=>{
                        if self.extra.mod_page {
                            self.extra.cb_page_of = Some(code);
                            self.extra.cb_query.clear();
                            self.notice = None;
                        } else {
                            let root = self.root.clone();
                            self.notice = Some(match self.extra.community.add(&root, code.clone()) {
                                Ok(()) => format!("Adding {code}..."),
                                Err(e) => e,
                            });
                        }
                    }
                    Err(e) if q.contains("join.btd6.com/")=>{self.notice=Some(e);}
                    Err(_)=>{}
                }
            }
        }
        self.extra.cb_page=0;self.refresh_browser(node);
    }
    pub fn report_error(&mut self,node:&mut Node,error:String){self.notice=Some(error);self.footer(node);}
    /// Create Mod / Edit Mod was clicked: open the Mod Editor on this (None: a new mod).
    pub fn take_editor_request(&mut self)->Option<Option<PathBuf>>{self.extra.editor.take()}
    /// A community challenge's Play: the game to start (map, mode, rules).
    pub fn take_play_request(&mut self)->Option<crate::community_index::Planned>{self.extra.play.take()}
    fn editable(&self)->bool{self.room.as_ref().is_none_or(|(host,_)|*host)}
    fn text(&self,name:&str,value:&str,height:f32,title:bool)->Node{self.protos().text(name,value,height,title)}
    /// A paragraph of the details, `width` across (DW when 0) and as tall as its text needs at
    /// `size` (shrinking a little rather than overflowing if the estimate is short).
    fn para(&self,name:&str,value:&str,size:f32,width:f32)->Node{self.protos().para(name,value,size,width)}
    fn protos(&self)->RowProtos<'_>{RowProtos{title:&self.title,body:&self.body,button:&self.button}}
    /// A list row (the Jukebox track item, rethemed): the icon, the name on top and a two-line
    /// summary under it (`summary`: its node name, text, colour), and a switch at the right end.
    /// A list row in the Mod Manager's SubscribedModItem look: the teal EditorTabBlue strip (a glow
    /// when selected), the icon in its BlueprintapBorder frame, the name on top and a two-line
    /// summary under it (`summary`: its node name, text, colour), and `toggle` (the Enable
    /// button) at the right end; `lead` leaves room at the left for the order buttons.
    fn list_row(&self,name:String,selected:bool,icon:&str,title:&str,summary:Option<(&str,String,Color)>,toggle:Option<Node>)->Node{
        self.row(name,selected,icon,title,summary,toggle,0.0)
    }
    fn row(&self,name:String,selected:bool,icon:&str,title:&str,summary:Option<(&str,String,Color)>,toggle:Option<Node>,lead:f32)->Node{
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
        if let Some(n)=row.find_mut("TrackIcon"){place(n,vec2(0.0,0.5),vec2(0.5,0.5),vec2(lead+110.0,0.0),vec2(150.0,150.0));if let Some(img)=&mut n.img{img.preserve=true;}}
        let x=lead+215.0;
        let text_w=ROW_W-x-if toggle.is_some(){toggle.as_ref().map_or(0.0,|t|t.rt.size.x)+70.0}else{40.0};
        row.set_text("TrackName",&short_preview(title,52));
        if let Some(n)=row.find_mut("TrackName"){
            if summary.is_some(){place(n,vec2(0.0,1.0),vec2(0.0,1.0),vec2(x,-28.0),vec2(text_w,80.0));}
            else{place(n,vec2(0.0,0.5),vec2(0.0,0.5),vec2(x,0.0),vec2(text_w,90.0));}
            if let Some(t)=&mut n.txt{t.style=Default::default();t.size=58.0;t.auto=true;t.min=36.0;t.max=58.0;t.wrap=false;t.h=1;t.v=512;t.color=WHITE;}
        }
        if let Some((name,text,color))=summary{
            let mut line=self.text(name,&short_preview(&text,96),96.0,false);
            place(&mut line,vec2(0.0,1.0),vec2(0.0,1.0),vec2(x,-112.0),vec2(text_w,96.0));
            if let Some(t)=&mut line.txt{t.size=36.0;t.max=36.0;t.min=26.0;t.auto=true;t.wrap=true;t.v=256;t.color=color;}
            row.children.push(line);
        }
        if let Some(mut toggle)=toggle{
            let size=toggle.rt.size;
            place(&mut toggle,vec2(1.0,0.5),vec2(1.0,0.5),vec2(-30.0,0.0),size);
            row.children.push(toggle);
        }
        row
    }
    /// The row's on / off switch (the Extras switch), faded when the mod can't be switched.
    fn enable_toggle(&self,on:bool,usable:bool)->Node{
        let mut t=native_switch(on);t.button=usable;if !usable{t.alpha=0.35;}
        t.rt.size=vec2(300.0,165.0);t
    }
    /// A round blue button with BTD6's small arrow turned up or down (ListOrderButtons).
    fn order_button(name:&str,up:bool,enabled:bool)->Node{
        let mut b=panel(name,vec2(96.0,96.0),WHITE);
        if let Some(img)=&mut b.img{img.sprite=Some("BlueButtonRound".into());img.kind=0;img.preserve=true;}
        let mut icon=panel("Icon",vec2(80.0,80.0),WHITE);
        if let Some(img)=&mut icon.img{img.sprite=Some("NextArrowSmall".into());img.kind=0;img.preserve=true;}
        icon.rt.rot=if up{90.0}else{-90.0};
        b.children.push(icon);b.button=enabled;if !enabled{b.alpha=0.35;}
        b
    }
    fn matches(&self,card:&Card)->bool{
        if card.btd6!=(self.filter==ModFilter::Manager){return false;}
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
        // (Browsing and adding by code are the local player's: not while viewing a room's mods.)
        node.set_active(&format!("{TOOLS}/Browse"),self.room.is_none()&&self.entry!=3);
        // (RustTD6's own screen holds RustTD6 mods only: no tabs.)
        for tab in ["Manager","RustTD6"]{node.set_active(&format!("{TOOLS}/{tab}"),self.entry!=3);}
        if self.entry==3{
            let from=TITLE_H+20.0+110.0+20.0;
            if let Some(n)=node.find_mut(&format!("{BASE}/AvailableTracks/Scroll")){n.rt.pos.y=-from;n.rt.size.y=PANE_H-from-25.0;}
        }
        let title=match (self.filter,&self.room){
            (ModFilter::Manager,Some((false,_)))=>"HOST'S BTD6 MODS",(ModFilter::RustTD6,Some((false,_)))=>"HOST'S \u{E000} MODS",
            (ModFilter::Manager,_)=>"YOUR BTD6 MODS",(ModFilter::Browse,_)=>"CONTENT BROWSER",(ModFilter::RustTD6,_)=>"\u{E000} MODS"};
        node.set_text(&format!("{BASE}/AvailableTracks/Title"),title);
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
        if self.extra.hub{self.close_hub(node);return true;}
        if self.extra.cb_focus{self.extra.cb_focus=false;self.refresh_browser(node);return true;}
        // (Back on a mod's page returns to the browser.)
        if self.extra.cb&&self.extra.cb_page_of.take().is_some(){self.refresh_browser(node);return true;}
        if self.extra.cb&&self.extra.chal_open.take().is_some(){self.extra.chal_play=false;self.extra.chal_error=None;self.refresh_browser(node);return true;}
        if self.cancel_edit(node){return true;}
        if self.extra.code_focus{self.extra.code_focus=false;self.refresh_community(node);return true;}
        if self.search_focus{self.search_focus=false;self.paint_toolbar(node);return true;}false
    }
    fn rebuild(&mut self,node:&mut Node){
        self.load_rows();
        self.refresh_list(node);
    }
    /// The cards again (in the saved order), the selection kept by key.
    /// Its key and mouse claims that an enabled mod above it in the list already has (`mod_input`).
    fn input_problems(&self,card:&Card)->Vec<String>{
        let (Some(id),Some(_))=(&card.id,&card.input)else{return Vec::new()};
        if !self.selected.contains(id){return Vec::new();}
        let on=self.rows.iter().filter_map(|c|Some((c.id.as_deref()?,c.name.as_str(),c.input.as_ref()?))).filter(|c|self.selected.contains(c.0));
        crate::mod_input::conflicts(on).into_iter().filter(|c|c.0==*id).map(|c|c.1).collect()
    }
    fn load_rows(&mut self){
        let key=self.focus.and_then(|i|self.rows.get(i)).map(|r|r.key.clone());
        self.extra.downloads = crate::community_mods::list(&self.root);
        self.rows=cards(&self.root,&self.catalog,&self.extra.downloads,&self.selected,&self.overrides,&self.switch_overrides);
        apply_order(&mut self.rows,&self.extra.order);
        self.focus=key.and_then(|k|self.rows.iter().position(|r|r.key==k)).or_else(||(!self.rows.is_empty()).then_some(0));
    }
    /// Moves the visible row `k` of the Mod Manager list one place up or down and saves the order.
    fn move_row(&mut self,node:&mut Node,k:usize,up:bool){
        let visible=self.visible();
        let Some(j)=(if up{k.checked_sub(1)}else{Some(k+1)}).filter(|j|*j<visible.len()) else{return};
        self.swap_rows(visible[k],visible[j]);
        self.refresh_list(node);
    }
    /// The section's rows (indices into `rows`) that the search matches, in list order.
    fn visible(&self)->Vec<usize>{self.rows.iter().enumerate().filter(|(_,card)|self.matches(card)).map(|(i,_)|i).collect()}
    /// Whether every mod of the section that can be switched on is on (the All Mods switch).
    fn all_on(&self)->bool{
        let usable:Vec<_>=self.rows.iter().filter(|c|c.btd6==(self.filter==ModFilter::Manager)&&!c.blocked()).collect();
        !usable.is_empty()&&usable.iter().all(|c|c.id.as_ref().is_some_and(|id|self.selected.contains(id)))
    }
    /// Where the import of BTD6 mods stands, when there is something to say: the text, whether
    /// it's a problem, whether it's running (a spinner).
    fn import_status(&self)->Option<(String,bool,bool)>{
        let waiting:Vec<&str>=self.rows.iter().filter(|c|c.pending).map(|c|c.name.as_str()).collect();
        let names=|v:&[&str]|{let mut s=v.iter().take(3).copied().collect::<Vec<_>>().join(", ");if v.len()>3{s.push_str(&format!(" and {} more",v.len()-3));}s};
        if crate::official_mods::running(){
            let (stage,secs)=crate::official_mods::progress();
            let mut s=format!("Importing BTD6 mods... {secs} s");
            if !stage.is_empty(){s.push_str(&format!(" \u{2022} {stage}"));}
            if !waiting.is_empty(){s.push_str(&format!("\nWaiting: {}",names(&waiting)));}
            return Some((s,false,true));
        }
        if let Some(e)=crate::official_mods::last_error(){
            return Some((format!("The last import of BTD6 mods failed: {e}\nPress Reload Mods to try again."),true,false));
        }
        if waiting.is_empty(){return None;}
        if !self.root.join("game_model/sim_guids.bytes").is_file(){
            return Some(("BTD6 mods can't be imported: this install's game data is older than BTD6 58.0. Run setup again.".into(),true,false));
        }
        Some((format!("Not imported yet: {}. Press Reload Mods to import.",names(&waiting)),false,false))
    }
    /// The import's status strip at the top of the Mod Manager list (a spinner while it runs).
    fn status_row(&self,text:&str,bad:bool,spinning:bool)->Node{
        let h=text_height(text,ROW_W-200.0,44.0).max(130.0);
        let mut row=panel("ImportStatus",vec2(ROW_W,h),if bad{Color::new(0.45,0.16,0.08,0.9)}else{MM_SUBHEADER});
        if let Some(img)=&mut row.img{img.sprite=Some("SmallSquareWhite".into());}
        row.le_pref=row.rt.size;
        if spinning{
            let mut wheel=panel("Spinner",vec2(90.0,90.0),Color::new(0.6887,0.6887,0.6887,1.0));
            if let Some(img)=&mut wheel.img{img.sprite=Some("LoadingWheel".into());img.kind=0;img.preserve=true;}
            wheel.spin_rate=-270.0;
            place(&mut wheel,vec2(0.0,0.5),vec2(0.5,0.5),vec2(80.0,0.0),vec2(90.0,90.0));row.children.push(wheel);
        }
        let mut t=self.para("Text",text,44.0,ROW_W-200.0);
        place(&mut t,vec2(0.0,0.5),vec2(0.0,0.5),vec2(if spinning{150.0}else{40.0},0.0),vec2(ROW_W-200.0,h-10.0));
        if let Some(x)=&mut t.txt{x.color=if bad{BAD}else{WHITE};x.v=512;}
        row.children.push(t);row
    }
    /// The Mod Manager's sub-header strip with its All Mods switch at the right end.
    fn list_head(&self,text:&str)->Node{
        let mut head=block();head.name="ListHead".into();head.rt.size=vec2(ROW_W,190.0);head.le_pref=head.rt.size;
        let mut strip=panel("SubHeader",vec2(ROW_W-560.0,150.0),MM_SUBHEADER);
        if let Some(img)=&mut strip.img{img.sprite=Some("SmallSquareWhite".into());}
        place(&mut strip,vec2(0.0,0.5),vec2(0.0,0.5),Vec2::ZERO,vec2(ROW_W-580.0,150.0));
        let mut t=self.para("SubHeaderTxt",text,40.0,ROW_W-620.0);
        place(&mut t,vec2(0.5,0.5),vec2(0.5,0.5),Vec2::ZERO,vec2(ROW_W-620.0,130.0));
        if let Some(x)=&mut t.txt{x.color=WHITE;x.h=2;x.v=512;x.min=26.0;}
        strip.children.push(t);head.children.push(strip);
        // AllModsToggle: StatsTabBlue with "All Mods" and the Extras switch.
        let mut all=panel("AllMods",vec2(560.0,182.0),WHITE);
        if let Some(img)=&mut all.img{img.sprite=Some("StatsTabBlue".into());}
        place(&mut all,vec2(1.0,0.5),vec2(1.0,0.5),Vec2::ZERO,vec2(560.0,182.0));
        let mut label=self.text("TxtOn","All Mods",120.0,true);
        place(&mut label,vec2(0.0,0.5),vec2(0.0,0.5),vec2(25.0,0.0),vec2(250.0,120.0));
        if let Some(x)=&mut label.txt{x.size=56.0;x.auto=true;x.min=36.0;x.max=56.0;x.wrap=false;x.h=2;}
        all.children.push(label);
        let mut toggle=native_switch(self.all_on());toggle.button=self.editable();if !self.editable(){toggle.alpha=0.4;}
        place(&mut toggle,vec2(1.0,0.5),vec2(1.0,0.5),vec2(-20.0,0.0),vec2(280.0,150.0));
        toggle.rt.scale=Vec2::splat(0.85);
        all.children.push(toggle);head.children.push(all);
        head
    }
    fn refresh_list(&mut self,node:&mut Node){
        if self.extra.cb{self.refresh_browser(node);return;}
        if self.extra.popup{self.refresh_popup(node);return;}
        self.ensure_toolbar(node);self.paint_toolbar(node);
        if self.filter==ModFilter::Browse{self.refresh_community(node);return;}
        let visible=self.visible();
        let previous=self.focus;
        if self.focus.is_none_or(|i|!visible.contains(&i)){self.focus=visible.first().copied();}
        self.reset_details|=previous!=self.focus;
        let manager=self.filter==ModFilter::Manager;
        let mut list=Vec::new();
        if manager{if let Some((text,bad,spin))=self.import_status(){list.push(self.status_row(&text,bad,spin));}}
        let any=self.rows.iter().any(|c|c.btd6==manager);
        if any{
            list.push(self.list_head(if manager{"Mods made with BTD6's Mod Editor: from the Content Browser, your BTD6 creations, or Create Mod. Switch them on to play with them."}
                else{"RustTD6's own mods: content, rules and visual mods from the Mods folder or the catalogue below."}));
        }
        // (The order buttons: the Mod Manager list's own order, not in a guest's view.)
        let ordering=manager&&self.editable()&&self.query.trim().is_empty();
        let running=crate::official_mods::running();
        let shader_settings=crate::read_settings(&self.root);
        for (k,&i) in visible.iter().enumerate(){let card=&self.rows[i];
            let on=card.id.as_ref().is_some_and(|id|self.selected.contains(id));
            let summary=if card.pending{Some(("Status",if running{"Importing...".to_owned()}else{"Waiting to be imported \u{2022} press Reload Mods".to_owned()},YELLOW))}
                else if card.key.starts_with("btd6:"){Some(("Warning","Can't be applied yet \u{2022} select it to see why".to_owned(),BAD))}
                else if card.error.is_some(){Some(("Warning","Needs attention \u{2022} select it to see why".to_owned(),BAD))}
                // (Mod shaders: a target that fell back at the last match; else a "Shaders" tag, and
                // whether they're off for this player.)
                else if !self.input_problems(card).is_empty(){Some(("Warning","Input conflict \u{2022} select it to see why".to_owned(),YELLOW))}
                else if let Some(first)=card.shader_problems().first().cloned(){
                    Some(("Warning",format!("Shader problem: {} \u{2022} select it to see why",first.split(' ').next().unwrap_or("")),BAD))
                }
                else if card.shaders.is_some(){
                    let off=!crate::shader_guard::mod_on(&shader_settings,card.id.as_deref().unwrap_or(""));
                    let by=if card.author.is_empty(){String::new()}else{format!("by {} \u{2022} ",card.author)};
                    let rest=format!("{by}{}",card.description);let rest=rest.trim_end_matches(" \u{2022} ");
                    Some(("Summary",if rest.is_empty(){(if off{"Shaders off"}else{"Shaders"}).to_owned()}else{format!("{} \u{2022} {rest}",if off{"Shaders off"}else{"Shaders"})},if off{YELLOW}else{Color::from_rgba(212,230,250,255)}))
                }
                else if !card.description.trim().is_empty()||!card.author.is_empty(){
                    let by=if card.author.is_empty(){String::new()}else{format!("by {} \u{2022} ",card.author)};
                    Some(("Summary",format!("{by}{}",card.description),Color::from_rgba(212,230,250,255)))
                }else{None};
            // (A broken mod that is on can still be switched off.)
            let usable=self.editable()&&card.id.is_some()&&(card.error.is_none()||on);
            let toggle=self.enable_toggle(on,usable);
            let icon=if card.studio.is_some(){self.icon_sprite(card.studio.as_ref())}else{card_sprite(card)};
            let mut row=self.row(format!("Mod{i}"),self.focus==Some(i),&icon,&card.name,summary,Some(toggle),if ordering{110.0}else{0.0});
            if ordering{
                for (name,up,y,allowed) in [("MoveUp",true,52.0,k>0),("MoveDown",false,-52.0,k+1<visible.len())]{
                    let mut b=Self::order_button(name,up,allowed);
                    place(&mut b,vec2(0.0,0.5),vec2(0.5,0.5),vec2(70.0,y),vec2(96.0,96.0));row.children.push(b);
                }
            }
            if card.pending&&running{
                let mut wheel=panel("Spinner",vec2(70.0,70.0),Color::new(0.6887,0.6887,0.6887,1.0));
                if let Some(img)=&mut wheel.img{img.sprite=Some("LoadingWheel".into());img.kind=0;img.preserve=true;}
                wheel.spin_rate=-270.0;
                place(&mut wheel,vec2(0.0,0.5),vec2(0.5,0.5),vec2(if ordering{220.0}else{110.0},0.0),vec2(80.0,80.0));row.children.push(wheel);
            }
            list.push(row);
        }
        if visible.is_empty(){
            let message=if !self.query.trim().is_empty()&&any{"No mods match your search."}
                else if manager{"No BTD6 mods yet.\nPress Browse Mods to add one from the community, or Create Mod to make your own. Mods you made or added in BTD6 itself show here after Reload Mods."}
                else{"No RustTD6 mods installed yet.\nInstall one from the catalogue below, or put a mod in the Mods folder and press Reload Mods."};
            list.push(self.para("Empty",message,50.0,ROW_W));
        }
        if !manager&&self.room.is_none(){self.catalog_rows(&mut list);}
        if let Some(content)=node.find_mut(LIST){replace_children(content,list);}
        if !manager&&self.extra.online_picked{self.online_details(node);}else{self.details(node);}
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
            let can_reset=self.room.is_none()&&card.error.is_none()&&(!card.settings.is_empty()||card.id.as_ref().is_some_and(|id|self.overrides.contains_key(id)));
            let mut version=if card.version.is_empty(){if card.btd6{crate::lang::ours("BTD6 mod")}else{crate::lang::ours("Local mod")}}else{format!("{} {}",crate::lang::ours("Version"),card.version)};
            if let Some(code)=&card.community{version.push_str(&format!(" \u{2022} Code {code}"));}
            if !card.author.is_empty(){version.push_str(&format!(" \u{2022} {} {}",crate::lang::ours("by"),card.author));}
            let reset=can_reset.then(||self.control_button("ResetSettings","Reset to Defaults",vec2(560.0,120.0)))
                .or_else(||(card.created.is_some()&&self.room.is_none()).then(||self.control_button("EditMod","Edit Mod",vec2(560.0,120.0))))
                .or_else(||(card.community.is_some()&&self.room.is_none()).then(||self.control_button("RemoveCommunity","Remove",vec2(560.0,120.0))));
            let icon=if card.studio.is_some(){self.icon_sprite(card.studio.as_ref())}else{card_sprite(card)};
            children.push(self.detail_header(&icon,&card.name,accent(card.accent.as_deref()),&version,reset));
            // (Pending and greyed BTD6 mods: where the import stands, in plain words.)
            if card.pending{
                let state=if crate::official_mods::running(){"Importing it now; it can be switched on when that's done."}
                    else if !self.root.join("game_model/sim_guids.bytes").is_file(){"It can't be imported: this install's game data is older than BTD6 58.0. Run setup again."}
                    else{"Not imported yet. Press Reload Mods to import it."};
                children.push(self.text("ImportTitle","IN \u{E000}",110.0,true));
                children.push(self.para("ImportState",state,50.0,0.0));
            }
            if card.error.is_some(){children.push(self.text("ImportTitle",if card.btd6{"WHY IT CAN'T BE APPLIED"}else{"NEEDS ATTENTION"},110.0,true));}
            let description=card.error.as_deref().unwrap_or(&card.description);
            if !description.is_empty(){
                let mut desc=self.para(if card.error.is_some(){"ImportState"}else{"Description"},description,52.0,0.0);
                if card.error.is_some(){if let Some(t)=&mut desc.txt{t.color=BAD;}}
                children.push(desc);
            }
            if card.error.is_some()&&!card.description.is_empty(){children.push(self.para("Description",&card.description,48.0,0.0));}
            // (Mod input: a key or button an earlier mod in the list claims; not an error, the
            // earlier one has it.)
            let input_problems=self.input_problems(card);
            if !input_problems.is_empty(){
                children.push(self.text("InputTitle","INPUT CONFLICT",110.0,true));
                let mut p=self.para("InputProblems",&input_problems.join("\n"),48.0,0.0);
                if let Some(t)=&mut p.txt{t.color=YELLOW;}children.push(p);
            }
            // (Mod shaders: each target that fell back to stock at the last match load, mod_shaders.)
            let shader_problems=card.shader_problems();
            if !shader_problems.is_empty(){
                children.push(self.text("ShaderTitle","SHADER PROBLEM",110.0,true));
                let mut p=self.para("ShaderProblems",&shader_problems.join("\n"),48.0,0.0);
                if let Some(t)=&mut p.txt{t.color=BAD;}children.push(p);
            }
            // (Mod shaders: on with the mod unless the player turns them off here, the one control;
            // also switched off after a stall or a hang. Each player's own choice, in co-op too.)
            if let (Some(about),Some(id),None)=(&card.shaders,&card.id,&card.error){
                let settings=crate::read_settings(&self.root);
                children.push(self.text("ShadersTitle","SHADERS",110.0,true));
                let mut what="This mod changes how the game world is drawn (never the menus or the HUD).".to_owned();
                if !about.is_empty(){what.push_str(&format!("\n{about}"));}
                children.push(self.para("ShaderAbout",&what,48.0,0.0));
                children.push(self.switch_row("shader_use","Use its shaders","Only for you: other players choose for themselves. Off: the game's own look.",crate::shader_guard::mod_on(&settings,id)));
            }
            if let Some(code)=card.community.as_ref().filter(|_|card.error.is_none()&&!card.pending){
                children.push(self.para("About",&format!("From BTD6's Content Browser (code {code}): downloaded once from Ninja Kiwi's public content server, kept on this PC and imported like a mod made with BTD6's Mod Editor. Remove deletes the download and its import."),42.0,0.0));
            }
            if card.error.is_none()&&!card.pending{
                let mut effects=Vec::new();
                if let Some(cash)=card.rules.starting_cash.filter(|_|card.settings.starting_cash.is_none()){effects.push(format!("Starting cash: ${}",super::account_preview::number(cash)));}
                if let Some(lives)=card.rules.starting_lives.filter(|_|card.settings.starting_lives.is_none()){effects.push(format!("Starting lives: {}",super::account_preview::number(lives)));}
                if effects.is_empty()&&card.rules==SandboxRules::default()&&card.changes==0&&card.switches.is_empty(){effects.push("No gameplay changes in this mod.".into());}
                if !effects.is_empty(){
                    children.push(self.text("EffectsTitle","WHAT IT CHANGES",110.0,true));
                    children.push(self.para("Effects",&effects.join("\n"),52.0,0.0));
                }
                // Starting cash and lives, then the mod's own settings (its content's `$setting`s).
                let controls=card.settings.controls();
                if self.room.is_none()&&(!controls.is_empty()||card.id.as_ref().is_some_and(|id|self.overrides.contains_key(id))) {
                    children.push(self.text("SettingsTitle","SETTINGS",110.0,true));
                    if let Some(error)=self.catalog.entries.iter().filter_map(|e|e.manifest.as_ref().ok())
                        .find(|m|Some(&m.id)==card.id.as_ref()).and_then(|m|m.resolved(&self.overrides).err()) {
                        let mut warning=self.para("SettingsError",&error,52.0,0.0);
                        if let Some(t)=&mut warning.txt{t.color=BAD;}children.push(warning);
                    }
                    children.extend(self.protos().setting_rows(&controls,&|k|card.rules.get(k),accent(card.accent.as_deref())));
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
    fn control_button(&self,name:&str,text:&str,size:Vec2)->Node{self.protos().button(name,text,size)}
    fn footer(&self,node:&mut Node){
        let issue=self.notice.clone().or_else(||if self.room.is_none(){self.catalog.compile_with(&self.selected,&self.overrides).err()}else{None});
        // (Left of where Create Match's Continue sits, at the strip's right end.)
        let mut status=self.text("Status",issue.as_deref().unwrap_or(""),110.0,false);
        place(&mut status,vec2(0.0,0.5),vec2(0.0,0.5),vec2(60.0,0.0),vec2(PANEL.x-100.0-60.0-700.0,110.0));
        if let Some(t)=&mut status.txt{t.size=44.0;t.max=44.0;t.min=28.0;t.auto=true;t.color=BAD;}
        let mut action=block();action.name="Action".into();action.active=false;
        // (The popup says it on its sub-header strip instead, its own line otherwise.)
        if self.extra.popup{
            let sub=format!("{BASE}/ModManager/Panel/SubHeader/SubHeaderTxt");
            node.set_text(&sub,issue.as_deref().unwrap_or("Mods at the top of the list will be applied first"));
            if let Some(t)=node.find_mut(&sub).and_then(|n|n.txt.as_mut()){t.color=if issue.is_some(){BAD}else{WHITE};}
        }
        if let Some(footer)=node.find_mut(FOOTER){footer.active=issue.is_some()&&!self.extra.popup;footer.children=vec![status,action];}
    }
    pub fn warm_icons(&mut self,sprites:&mut crate::ui::Sprites){
        for (name,path) in self.extra.art_new.drain(..){sprites.register_file(&name,&path,MODS_BUTTON_SPRITE);self.extra.art_ready.insert(name);self.extra.icons_repaint=true;}
        for (key,path) in self.extra.icons_new.drain(..){sprites.register_file(&crate::mod_icon::sprite_name(&key),&path,MODS_BUTTON_SPRITE);self.extra.icons_ready.insert(key);self.extra.icons_repaint=true;}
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
        let Some(value)=card.rules.get(key) else{return;};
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
        let Some(control)=card.settings.control(&edit.key) else{return self.cancel_edit(node);};
        let value=edit.text.parse::<f64>().ok().filter(|v|control.accepts(*v));
        let Some(value)=value else{
            self.notice=Some(format!("Enter a whole number from {} to {}, in steps of {}. Press Esc to cancel.",control.min,control.max,control.step));
            self.footer(node);return false;
        };
        let mut rules=card.rules.clone();rules.set(&edit.key,value);
        self.overrides.insert(edit.id.clone(),rules.saved(&card.settings));self.edit=None;
        self.pending_settings=Some(self.overrides.clone());self.notice=None;self.rebuild(node);true
    }
    pub fn input(&mut self,node:&mut Node){
        let (w,h)=(screen_width(),screen_height());
        self.fit(node,vec2(w,h)/crate::render3d::canvas_scale(w,h));
        self.poll_catalog(node);
        self.poll_community(node);
        if self.extra.cb&&self.extra.cb_focus{
            let ctrl=crate::text_input::command_down();
            let mut text=String::new();while let Some(c)=get_char_pressed(){if !ctrl{text.push(c);}}
            if ctrl&&is_key_pressed(KeyCode::V){text=macroquad::miniquad::window::clipboard_get().unwrap_or_default();}
            let erase=crate::text_input::backspace_repeat()||is_key_pressed(KeyCode::Delete);
            let enter=is_key_pressed(KeyCode::Enter)||is_key_pressed(KeyCode::KpEnter);
            if !text.is_empty()||erase||enter{self.browser_text(node,&text,erase,enter);}
            return;
        }
        if self.extra.code_focus{
            let ctrl=crate::text_input::command_down();
            let mut text=String::new();while let Some(c)=get_char_pressed(){if !ctrl{text.push(c);}}
            if ctrl&&is_key_pressed(KeyCode::V){text=macroquad::miniquad::window::clipboard_get().unwrap_or_default();}
            let erase=crate::text_input::backspace_repeat()||is_key_pressed(KeyCode::Delete);
            let all=ctrl&&is_key_pressed(KeyCode::A);
            if !text.is_empty()||erase||all{self.code_text(&text,erase,all);self.refresh_community(node);}
            if is_key_pressed(KeyCode::Enter)||is_key_pressed(KeyCode::KpEnter){self.submit_code(node);}
            return;
        }
        if self.search_focus{
            let ctrl=crate::text_input::command_down();
            let mut text=String::new();while let Some(c)=get_char_pressed(){if !ctrl{text.push(c);}}
            if ctrl&&is_key_pressed(KeyCode::V){text=macroquad::miniquad::window::clipboard_get().unwrap_or_default();}
            let erase=crate::text_input::backspace_repeat()||is_key_pressed(KeyCode::Delete);
            let all=ctrl&&is_key_pressed(KeyCode::A);
            if !text.is_empty()||erase||all{self.search_text(node,&text,erase,all);}
            if is_key_pressed(KeyCode::Enter)||is_key_pressed(KeyCode::KpEnter){self.search_focus=false;self.paint_toolbar(node);}return;
        }
        if self.edit.is_none(){return;}
        let ctrl=crate::text_input::command_down();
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
        self.pending=Some(ids);self.notice=None;self.rebuild(node);
    }
    pub fn click(&mut self,node:&mut Node,pointer:Vec2)->bool{
        if self.extra.hub{return self.click_hub(node,pointer);}
        if self.extra.cb{return self.click_browser(node,pointer);}
        if self.extra.popup{return self.click_popup(node,pointer);}
        if node.rect(&format!("{DETAILS}/Header/ResetSettings")).is_some_and(|r|r.contains(pointer)){self.edit=None;}
        let keys:Vec<String>=self.focus.and_then(|i|self.rows.get(i)).map(|c|c.settings.controls().into_iter().map(|(k,_,_)|k).collect()).unwrap_or_default();
        let input=keys.into_iter().find(|key|node.rect(&format!("{DETAILS}/{key}/Input")).is_some_and(|r|r.contains(pointer)));
        if let Some(edit)=&self.edit{
            if input.as_deref()==Some(edit.key.as_str()){return true;}
            if !self.commit_edit(node){return true;}
        }
        if let Some(key)=input{self.begin_edit(node,&key);return true;}
        if node.rect(&format!("{TOOLS}/Search/Clear")).is_some_and(|r|r.contains(pointer)){
            self.query.clear();self.search_focus=true;self.search_select_all=true;self.reset_list=true;self.refresh_list(node);return true;
        }
        if node.rect(&format!("{TOOLS}/Search")).is_some_and(|r|r.contains(pointer)){
            if self.extra.code_focus{self.extra.code_focus=false;if self.filter==ModFilter::Browse{self.refresh_community(node);}}
            self.search_focus=true;self.search_select_all=true;self.paint_toolbar(node);return true;
        }
        if self.search_focus{self.search_focus=false;self.paint_toolbar(node);}
        for (name,_,_,filter) in TABS{
            if node.rect(&format!("{TOOLS}/{name}")).is_some_and(|r|r.contains(pointer)){
                if filter==ModFilter::Browse&&self.room.is_some(){return true;}
                // (Mod Manager and Browse Mods are the game's own popup and Content Browser.)
                if filter==ModFilter::Manager&&self.room.is_none()&&self.extra.mm_row.is_some(){self.set_view(node,true);self.refresh_list(node);return true;}
                if filter==ModFilter::Browse&&self.extra.cb_card.is_some(){self.show_browser(node);return true;}
                self.extra.code_focus=false;
                // (The catalogue and the community list are fetched when first opened, and again
                // after a failure.)
                if filter==ModFilter::RustTD6&&self.room.is_none()&&!self.extra.fetching&&!matches!(self.extra.index,Some(Ok(_))){self.fetch_index();}
                if filter==ModFilter::Browse{self.extra.mods_index.retry();self.sync_listing();}
                if filter!=self.filter{self.extra.online_picked=false;}
                self.filter=filter;self.extra.gallery_at=0;self.reset_list=true;self.reset_details=true;self.refresh_list(node);return true;
            }
        }
        if self.filter==ModFilter::Browse&&self.click_community(node,pointer){return true;}
        if self.filter==ModFilter::RustTD6&&self.room.is_none()&&self.click_online(node,pointer){return true;}
        if self.filter!=ModFilter::Browse{
            if let Some(n)=self.focus.and_then(|i|self.rows.get(i)).map(|c|c.gallery.len()).filter(|&n|n>1){
                if self.gallery_click(node,pointer,n){return true;}
            }
        }
        let hit=|path:&str|node.rect(path).is_some_and(|r|r.contains(pointer));
        if self.editable()&&hit(&format!("{BASE}/AvailableTracks/AddAllBtn/AddAllBtn")){
            self.notice=open_folder(&modding::directory(&self.root)).err();self.footer(node);return true;
        }
        if self.room.is_none()&&hit(&format!("{BASE}/Playlist/CreateModBtn/CreateModBtn")){self.show_hub(node);return true;}
        if self.room.is_none()&&hit(&format!("{DETAILS}/Header/EditMod")){
            if let Some(path)=self.focus.and_then(|i|self.rows.get(i)).and_then(|c|c.created.clone()){self.extra.editor=Some(Some(path));}
            return true;
        }
        if self.editable()&&hit(&format!("{BASE}/Playlist/RemoveAllBtn/RemoveAllBtn")){
            // (Reload Mods also re-imports BTD6 Mod Editor mods; they list on the next reload.)
            crate::official_mods::refresh_in_background(&self.root);
            if self.filter==ModFilter::RustTD6&&self.room.is_none()&&!self.extra.fetching&&!matches!(self.extra.index,Some(Ok(_))){self.fetch_index();}
            self.catalog=Catalog::scan(&modding::directory(&self.root));self.notice=None;self.reset_details=true;self.reset_list=true;self.icons_dirty=true;
            let mut ids:Vec<_>=self.selected.iter().cloned().collect();ids.sort();self.pending=Some(ids);
            self.rebuild(node);return true;
        }
        if self.filter==ModFilter::Browse{return false;}
        if let Some(i)=(0..self.rows.len()).find(|i|hit(&format!("{LIST}/Mod{i}/Toggle"))){self.toggle(node,i);return true;}
        let visible=self.visible();
        for (name,up) in [("MoveUp",true),("MoveDown",false)]{
            if let Some(k)=visible.iter().position(|i|hit(&format!("{LIST}/Mod{i}/{name}"))){self.move_row(node,k,up);return true;}
        }
        if hit(&format!("{LIST}/ListHead/AllMods/Toggle")){
            if !self.editable(){return true;}
            // All Mods: every mod of this section that loads (as a toggle allows) on, or all off.
            let manager=self.filter==ModFilter::Manager;
            let ids:Vec<String>=self.rows.iter().filter(|c|c.btd6==manager).filter_map(|c|c.id.clone()).collect();
            if self.all_on(){for id in &ids{self.selected.remove(id);}}
            else{self.selected.extend(self.rows.iter().filter(|c|c.btd6==manager&&!c.blocked()).filter_map(|c|c.id.clone()));}
            let mut ids:Vec<_>=self.selected.iter().cloned().collect();ids.sort();
            self.pending=Some(ids);self.notice=None;self.rebuild(node);return true;
        }
        if self.room.is_none()&&hit(&format!("{DETAILS}/Header/RemoveCommunity")){
            if let Some(card)=self.focus.and_then(|i|self.rows.get(i)).cloned(){
                if let Some(code)=&card.community{self.remove_download(code,&card.name);}
            }
            self.reset_details=true;self.rebuild(node);return true;
        }
        if let Some(card)=self.focus.and_then(|i|self.rows.get(i)).cloned().filter(|c|c.error.is_none()) {
            // (Mod shaders: the mod's own switch.)
            if let (Some(_),Some(id))=(&card.shaders,&card.id){
                if hit(&format!("{DETAILS}/sw_shader_use/Toggle")){
                    let on=crate::shader_guard::mod_on(&crate::read_settings(&self.root),id);
                    crate::shader_guard::set_mod_on(&self.root,id,!on);
                    self.rebuild(node);return true;
                }
            }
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
            for (key,_,control) in card.settings.controls() {
                let Some(value)=card.rules.get(&key) else{continue;};
                for (action,direction) in [("Minus",-1.0),("Plus",1.0)] {
                    if hit(&format!("{DETAILS}/{key}/{action}")) {
                        let next=control.adjust(value,direction);
                        if next!=value {
                            let id=card.id.as_ref().unwrap();
                            // Normalize stale settings through the same resolver used by gameplay.
                            let mut rules=card.rules.clone();rules.set(&key,next);
                            self.overrides.insert(id.clone(),rules.saved(&card.settings));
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
        if let Some(i)=(0..self.rows.len()).find(|i|hit(&format!("{LIST}/Mod{i}"))){
            self.reset_details=self.focus!=Some(i)||self.extra.online_picked;if self.focus!=Some(i){self.extra.gallery_at=0;}
            self.focus=Some(i);self.extra.online_picked=false;self.rebuild(node);return true;
        }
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
        if self.filter==ModFilter::RustTD6&&self.extra.online_picked{self.online_details(node);}else{self.details(node);}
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
                crate::mod_catalog::Done::Index(r)=>{
                    if let Ok(i)=&r{crate::mod_updates::note_catalog(&self.root,i);}
                    self.extra.fetching=false;self.extra.index=Some(r);self.extra.online_focus=0;}
                crate::mod_catalog::Done::Art(sprite,Ok(path))=>self.extra.art_new.push((sprite,path)),
                crate::mod_catalog::Done::Art(_,Err(_))=>{}
                crate::mod_catalog::Done::Installed(id,r)=>{
                    self.extra.installing=None;
                    self.catalog=Catalog::scan(&modding::directory(&self.root));self.icons_dirty=true;
                    let update=self.extra.updating.take().is_some_and(|u|u==id);
                    if r.is_ok(){crate::mod_updates::took_catalog(&self.root,&id);}
                    self.notice=Some(match r{
                        Ok(_) if update=>"Successfully updated!".to_owned(),
                        Ok(v)=>format!("Installed {id} {v}. Switch it on in the list."),
                        Err(_) if update=>"Could not get this version. Try again later.".to_owned(),
                        Err(e)=>format!("Couldn't install {id}: {e}")});
                    if update{self.load_rows();self.refresh_popup(node);}
                    // (An enabled mod that changed is reloaded, as Reload Mods does.)
                    let mut ids:Vec<_>=self.selected.iter().cloned().collect();ids.sort();self.pending=Some(ids);
                }
            }
        }
        // (Art that just arrived is registered by warm_icons first: paint on the next frame.)
        if self.filter==ModFilter::RustTD6{self.refresh_list(node);}
    }
    /// The online catalogue under the installed RustTD6 mods: its title, its state, and a row per
    /// mod (`Cat{i}`).
    fn catalog_rows(&mut self,list:&mut Vec<Node>){
        let mut title=self.text("CatalogTitle","GET MORE \u{E000} MODS",110.0,true);
        title.rt.size.x=ROW_W;title.le_pref.x=ROW_W;
        if let Some(t)=&mut title.txt{t.size=60.0;t.max=60.0;t.min=40.0;t.auto=true;}
        list.push(title);
        let entries=match &self.extra.index{Some(Ok(i))=>i.mods.clone(),_=>Vec::new()};
        let message=match &self.extra.index{
            None if self.extra.fetching=>Some("Loading the mod catalogue...".to_owned()),
            None=>Some("The catalogue loads when you open this section.".to_owned()),
            Some(Err(e))=>Some(format!("The mod catalogue couldn't be loaded: {e}\nYour installed mods still work. Press {} to try again.",if self.entry==3{"Reload Mods"}else{"RustTD6 Mods"})),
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
            let picked=self.extra.online_picked&&self.extra.online_focus==i;
            list.push(self.list_row(format!("Cat{i}"),picked,&icon,&m.name,Some(("Summary",format!("{by}v{} \u{2022} {state}",m.version),color)),None));
        }
        if let Some(message)=&message{list.push(self.para("CatalogState",message,46.0,ROW_W));}
    }
    /// The picked catalogue mod's page (Install / Update).
    fn online_details(&mut self,node:&mut Node){
        let entries=match &self.extra.index{Some(Ok(i))=>i.mods.clone(),_=>Vec::new()};
        let mut children=Vec::new();
        if let Some(m)=entries.get(self.extra.online_focus).cloned(){
            if !m.gallery.is_empty(){
                let sprites:Vec<Option<String>>=m.gallery.iter().enumerate().map(|(g,a)|self.catalog_art(format!("mod-catalog/{}/g{g}",m.id),a)).collect();
                children.push(self.gallery_block(&sprites));
            }
            let icon=m.icon.as_ref().and_then(|a|self.catalog_art(format!("mod-catalog/{}/icon",m.id),a)).unwrap_or_else(||MODS_BUTTON_SPRITE.into());
            let mut v=format!("{} {}",crate::lang::ours("Version"),m.version);if !m.author.is_empty(){v.push_str(&format!(" \u{2022} {} {}",crate::lang::ours("by"),m.author));}
            let standing=crate::mod_catalog::standing(&m,&self.catalog);
            let label=if self.extra.installing.as_deref()==Some(m.id.as_str()){"Installing..."}else{match standing{
                crate::mod_catalog::Standing::Installed=>"Installed",crate::mod_catalog::Standing::Update=>"Update",_=>"Install"}};
            let mut action=self.control_button("CatalogAction",label,vec2(560.0,120.0));
            if standing==crate::mod_catalog::Standing::Installed||self.extra.installing.is_some(){action.alpha=0.5;}
            else if let Some(img)=&mut action.img{img.sprite=Some("GreenBtnLong".into());}
            children.push(self.detail_header(&icon,&m.name,GOOD,&v,Some(action)));
            if !m.description.is_empty(){children.push(self.para("Description",&m.description,52.0,0.0));}
            if !m.tags.is_empty(){children.push(self.para("Tags",&format!("Tags: {}",m.tags.join(", ")),48.0,0.0));}
            children.push(self.para("Safety","From RustTD6's mod catalogue. Downloads are checked against the catalogue's size and checksum, and installed only if the mod is valid. A mod changes the game only once you switch it on in the list above.",44.0,0.0));
        }
        if let Some(content)=node.find_mut(DETAILS){replace_children(content,children);}
    }
    fn click_online(&mut self,node:&mut Node,pointer:Vec2)->bool{
        let hit=|n:&Node,path:&str|n.rect(path).is_some_and(|r|r.contains(pointer));
        let entries=match &self.extra.index{Some(Ok(i))=>i.mods.clone(),_=>return false};
        if let Some(m)=entries.get(self.extra.online_focus).filter(|_|self.extra.online_picked){
            if self.gallery_click(node,pointer,m.gallery.len().max(1)){return true;}
            if hit(node,&format!("{DETAILS}/Header/CatalogAction")){
                if self.extra.installing.is_none()&&crate::mod_catalog::standing(m,&self.catalog)!=crate::mod_catalog::Standing::Installed{
                    self.extra.installing=Some(m.id.clone());self.notice=None;let e=m.clone();self.worker().install(e);self.refresh_list(node);
                }
                return true;
            }
        }
        if let Some(i)=(0..entries.len()).find(|i|hit(node,&format!("{LIST}/Cat{i}"))){
            if self.extra.online_focus!=i||!self.extra.online_picked{self.extra.gallery_at=0;self.reset_details=true;}
            self.extra.online_focus=i;self.extra.online_picked=true;self.refresh_list(node);return true;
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
        // The chunked lists: a finished request, then the next chunk the page shown needs
        // (community_index::Loader; one request at a time).
        if self.extra.mods_index.poll(){self.sync_listing();changed=true;}
        if self.extra.chal_index.as_mut().is_some_and(|i|i.poll()){changed=true;}
        if self.extra.maps_index.as_mut().is_some_and(|i|i.poll()){changed=true;}
        if self.extra.nk_maps.poll(){changed=true;}
        if self.extra.cb&&self.extra.cb_maps&&self.maps_fallback(){
            let sort=crate::community_index::SORTS[self.extra.chal_sort].0;
            self.extra.nk_maps.ensure(sort,(self.extra.cb_page+2)*Self::CB_PAGE);
        }
        if let Some((code,rx))=&self.extra.map_job{
            if let Ok(r)=rx.try_recv(){
                let code=code.clone();self.extra.map_job=None;changed=true;
                match r{Ok(_)=>self.extra.map_choice=Some(code),Err(e)=>self.extra.map_error=Some(e)}
            }
        }
        if self.extra.cb&&self.extra.cb_chal{
            if !self.extra.cb_library{let (sort,want)=(crate::community_index::SORTS[self.extra.chal_sort].0,(self.extra.cb_page+2)*Self::CB_PAGE);self.chal_index().ensure(sort,want);}
        }else if self.extra.cb&&!self.extra.cb_library{
            self.extra.mods_index.ensure(self.extra.listing_sort.key(),(self.extra.cb_page+2)*Self::CB_PAGE);
        }else if !self.extra.cb&&self.filter==ModFilter::Browse{
            self.extra.mods_index.ensure(self.extra.listing_sort.key(),self.extra.listing_limit.max(LISTING_PAGE)+LISTING_PAGE);
        }
        let root=self.root.clone();
        if let Some((code,r))=self.extra.chal_fetch.poll(&root){self.got_challenge(&code,r);changed=true;}
        if self.extra.cb&&self.extra.cb_chal{
            let cards: Vec<_> = if let Some(code) = &self.extra.chal_open {
                vec![crate::community_index::Item { id: code.clone(), ..Default::default() }]
            } else {
                self.chal_list().into_iter().skip(self.extra.cb_page * Self::CB_PAGE).take(Self::CB_PAGE).collect()
            };
            let blocked=self.extra.chal_fetch.pending().is_some();
            if self.extra.card_fetch.drive(&root,&cards,blocked,self.extra.cb_maps){changed=true;}
        }
        // Composed icons arrive next frame as sprites (warm_icons), then the rows repaint.
        let ready=self.extra.painter.take_ready();
        if !ready.is_empty(){self.extra.icons_new.extend(ready);}
        if std::mem::take(&mut self.extra.icons_repaint){changed=true;}
        // (The import's status and elapsed time, once a second while it runs, and once after.)
        if self.filter==ModFilter::Manager{
            let running=crate::official_mods::running();
            if (running||self.extra.status_tick.is_some())&&self.extra.status_tick.is_none_or(|t|t.elapsed()>=std::time::Duration::from_secs(1)){
                self.extra.status_tick=running.then(std::time::Instant::now);changed=true;
            }
        }
        if self.extra.cb&&!self.extra.cb_chal{
            // (The Content Browser's page of cards: their packages and icons, a few times a second.)
            let now=crate::community_mods::now();
            if self.extra.previews.poll(now){self.extra.preview_tick=None;changed=true;}
            if self.extra.preview_tick.is_none_or(|t|t.elapsed()>=std::time::Duration::from_millis(250))&&self.extra.previews.in_flight.len()<crate::community_mods::MAX_IN_FLIGHT{
                self.extra.preview_tick=Some(std::time::Instant::now());
                let mut wanted:Vec<String>=self.extra.cb_page_of.iter().cloned().collect();
                wanted.extend(self.browser_list().into_iter().skip(self.extra.cb_page*Self::CB_PAGE).take(Self::CB_PAGE).map(|m|m.id).filter(|id|self.extra.cb_page_of.as_ref()!=Some(id)));
                if !wanted.is_empty(){let root=self.root.clone();self.extra.previews.schedule(&root,&wanted,now);}
            }
        }else if self.filter==ModFilter::Browse{
            let now=crate::community_mods::now();
            if self.extra.previews.poll(now){self.extra.preview_tick=None;changed=true;}
            // (What is on screen is checked a few times a second, not every frame.)
            if self.extra.preview_tick.is_none_or(|t|t.elapsed()>=std::time::Duration::from_millis(250))&&self.extra.previews.in_flight.len()<crate::community_mods::MAX_IN_FLIGHT{
                self.extra.preview_tick=Some(std::time::Instant::now());
                let wanted=self.visible_listed(node);
                if !wanted.is_empty(){let root=self.root.clone();self.extra.previews.schedule(&root,&wanted,now);}
            }
        }
        if let Some((code,r))=self.extra.community.poll(){
            use crate::community_mods::{import_state,Import,Outcome};
            // (TakeVersionAsync: the new version is here, so the old one's copy goes; the import
            // then rewrites the mod from the new one, its on / off choice and place kept.)
            let took=self.extra.taking.take().filter(|_|r.is_ok());
            if let Some(old)=&took{
                if let Err(e)=crate::community_mods::retire(&self.root,old){self.notice=Some(e);}
                self.extra.downloads=crate::community_mods::list(&self.root);
                self.extra.updated_at=Some(std::time::Instant::now());
            }
            // (Added: its page shows where it stands; the Mod Manager lists it.)
            if r.is_ok(){self.extra.listing_pick=Some(code.clone());self.catalog=Catalog::scan(&modding::directory(&self.root));self.load_rows();}
            let should_import=matches!(r,Ok(Outcome::Downloaded))||(r.is_ok()&&import_state(&self.root,&code)==Import::Pending);
            let name=self.extra.downloads.iter().find(|m|m.code==code).map_or(&code, |m| &m.name);
            let failed_take=r.is_err()&&self.extra.cb_page_of.as_deref()==Some(code.as_str())&&crate::mod_updates::relation(&self.root,&self.extra.downloads,&code,self.extra.previews.get(&self.root,&code).as_ref())!=crate::mod_updates::Relation::None;
            self.notice=Some(match r{
                _ if took.is_some()=>"Successfully updated!".to_owned(),
                Err(_) if failed_take=>"Could not get this version. Try again later.".to_owned(),
                Ok(Outcome::Downloaded)=>{self.extra.code.clear();format!("Added {name} ({code}). Importing it; it shows in Mod Manager.")}
                Ok(Outcome::Unchanged)=>{self.extra.code.clear();format!("{name} ({code}) is up to date.")}
                Ok(Outcome::Recent(_))=>{self.extra.code.clear();format!("{name} ({code}) was checked less than 20 minutes ago; using the downloaded copy.")}
                Err(e)=>e,
            });
            // (The import skips packages it already converted, so a re-run is quick.)
            if should_import||took.is_some(){crate::official_mods::refresh_in_background(&self.root);}
            changed=true;
        }
        // (Newer versions found in the background, and "Successfully updated!" timing out.)
        let g=crate::mod_updates::generation();
        if g!=self.extra.updates_seen{
            self.extra.updates_seen=g;changed=true;
            // (Auto-update may have replaced mods meanwhile.)
            self.catalog=Catalog::scan(&modding::directory(&self.root));self.extra.downloads=crate::community_mods::list(&self.root);self.icons_dirty=true;self.load_rows();
            if self.extra.popup{self.refresh_popup(node);}
        }
        if self.extra.updated_at.is_some_and(|t|t.elapsed()>=UPDATED_FOR){self.extra.updated_at=None;changed=true;}
        let finished=crate::official_mods::finished();
        if finished!=self.extra.imports_seen{
            self.extra.imports_seen=finished;
            self.catalog=Catalog::scan(&modding::directory(&self.root));self.icons_dirty=true;
            // (Rows, the greyed BTD6 mods included, come from the new import.)
            // (A download that was waiting stays selected as the mod it became.)
            let code=self.focus.and_then(|i|self.rows.get(i)).and_then(|r|r.community.clone());
            self.load_rows();
            if let Some(i)=code.and_then(|c|self.rows.iter().position(|r|r.community.as_deref()==Some(c.as_str()))){self.focus=Some(i);}
            changed=true;
        }
        if changed{if self.extra.cb{self.refresh_browser(node);}else if self.filter==ModFilter::Browse{self.refresh_community(node);}else{self.refresh_list(node);}}
    }
    /// The listed mods whose rows are on screen (laid out inside the list's mask), then a few
    /// rows ahead, and the picked one: whose packages to preview.
    fn visible_listed(&self,node:&Node)->Vec<String>{
        let Some(Ok(l))=&self.extra.listing else{return Vec::new()};
        let shown=crate::community_mods::view(l,&self.query,self.extra.listing_sort);
        let limit=self.extra.listing_limit.max(LISTING_PAGE).min(shown.len());
        let mut out:Vec<String>=self.extra.listing_pick.iter().cloned().collect();
        let mut last=None;
        for (k,m) in shown.iter().take(limit).enumerate(){
            let on=node.find(&format!("{LIST}/Lst{k}")).is_some_and(|n|n.screen.w>0.0&&n.screen.h>0.0);
            if on{if !out.contains(&m.id){out.push(m.id.clone());}last=Some(k);}
        }
        if let Some(k)=last{
            for m in shown.iter().take(limit).skip(k+1).take(crate::community_mods::LOOKAHEAD){if !out.contains(&m.id){out.push(m.id.clone());}}
        }
        out
    }
    /// The sprite for an icon (asking the painter for it), else the Mods icon until it is ready.
    fn icon_sprite(&self,icon:Option<&crate::mod_icon::Icon>)->String{
        let Some(icon)=icon else{return MODS_BUTTON_SPRITE.to_owned()};
        let key=self.extra.painter.request(&self.root,icon);
        if self.extra.icons_ready.contains(&key){crate::mod_icon::sprite_name(&key)}else{MODS_BUTTON_SPRITE.to_owned()}
    }
    fn listed_icon(&self,code:&str)->(Option<crate::community_mods::Preview>,String){
        let p=self.extra.previews.get(&self.root,code)
            .or_else(||self.extra.downloads.iter().find(|m|m.code==code).map(|m|m.preview.clone()));
        let icon=p.as_ref().and_then(|p|p.icon.as_ref()).and_then(crate::mod_icon::Icon::parse);
        let sprite=self.icon_sprite(icon.as_ref());
        (p,sprite)
    }
    fn refresh_community(&mut self,node:&mut Node){
        use crate::community_mods::{self as cm,Import};
        self.ensure_toolbar(node);self.paint_toolbar(node);
        let all=&self.extra.downloads;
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
        self.listing_rows(&mut list);
        if let Some(content)=node.find_mut(LIST){replace_children(content,list);}
        // The picked listed mod's page (added ones: where they stand in the Mod Manager).
        let mut children=Vec::new();
        let picked=self.extra.listing_pick.as_ref().and_then(|code|match &self.extra.listing{Some(Ok(l))=>l.find(code).cloned(),_=>None});
        if let Some(m)=picked{
            let added=all.iter().any(|d|d.code==m.id);
            let busy=self.extra.community.busy.as_deref()==Some(m.id.as_str());
            let mut add=self.control_button("AddListed",if busy{"Adding..."}else if added{"Added"}else{"Add"},vec2(560.0,120.0));
            if added||self.extra.community.busy.is_some(){add.alpha=0.5;}
            let (preview,icon)=self.listed_icon(&m.id);
            let record=self.extra.previews.record(&self.root,&m.id);
            let has_icon=preview.as_ref().is_some_and(|p|p.icon.is_some());
            if has_icon{children.push(self.gallery_block(&[(icon!=MODS_BUTTON_SPRITE).then(||icon.clone())]));}
            let mut line=format!("Code {}",m.id);
            if let Some(v)=preview.as_ref().map(|p|p.version.as_str()).filter(|v|!v.is_empty()){line.push_str(&format!(" \u{2022} {} {v}",crate::lang::ours("Version")));}
            if !m.author.is_empty(){line.push_str(&format!(" \u{2022} {} {}",crate::lang::ours("by"),m.author));}
            if !m.game_version.is_empty(){line.push_str(&format!(" \u{2022} BTD6 {}",m.game_version));}
            children.push(self.detail_header(&icon,&m.name,GOOD,&line,Some(add)));
            match (&preview,&record){
                (Some(p),_)=>{
                    if !p.description.is_empty(){children.push(self.para("Description",&p.description,52.0,0.0));}
                    let changes=p.changes_line();
                    if !changes.is_empty(){children.push(self.para("Changes",&changes,48.0,0.0));}
                    if !p.tags.is_empty(){children.push(self.para("Tags",&format!("Tags: {}",p.tags.join(", ")),44.0,0.0));}
                }
                (None,Some(r)) if r.missing=>children.push(self.para("Description","Ninja Kiwi's content server no longer has this mod (deleted or replaced by its maker).",48.0,0.0)),
                _=>children.push(self.para("Description","Loading its description...",48.0,0.0)),
            }
            let mut stats=vec![cm::stats_line(&m)];
            if !m.mod_type.is_empty(){stats.push(format!("Type: {}.",m.mod_type));}
            if let Some(day)=m.created.get(..10){stats.push(format!("Published {day}."));}
            if let Some(day)=m.updated.get(..10).filter(|d|Some(*d)!=m.created.get(..10)){stats.push(format!("Updated {day}."));}
            children.push(self.para("ListedStats",&stats.join(" "),46.0,0.0));
            if added{
                children.push(self.text("ImportTitle","IN \u{E000}",110.0,true));
                let (status,bad)=match cm::import_state(&self.root,&m.id){
                    Import::Imported(_)=>("Added and imported: switch it on in Mod Manager.".to_owned(),false),
                    Import::Skipped(why)=>(format!("Added, but RustTD6 can't apply it yet, so Mod Manager shows it greyed out:\n{}",
                        plain_reasons(&why)),true),
                    Import::Pending if crate::official_mods::running()=>("Added; importing it now. It shows in Mod Manager.".to_owned(),false),
                    Import::Pending if !self.root.join("game_model/sim_guids.bytes").is_file()=>("Added, but it can't be imported: this install's game data is older than BTD6 58.0. Run setup again.".to_owned(),true),
                    Import::Pending=>("Added, not imported yet. Press Reload Mods.".to_owned(),false),
                };
                let mut p=self.para("ImportState",&status,48.0,0.0);
                if bad{if let Some(t)=&mut p.txt{t.color=BAD;}}
                children.push(p);
            }
            children.push(self.para("About","From BTD6's Content Browser (Mods). Add downloads it once from Ninja Kiwi's public content server (no account), keeps it on this PC and imports it like a mod made with BTD6's Mod Editor; it then shows in Mod Manager, where Remove deletes it.",42.0,0.0));
        }else{
            let added=all.len();
            let mine=if added==0{String::new()}else{format!("\n\nYou've added {added} community mod{}: they're in Mod Manager.",if added==1{""}else{"s"})};
            children.push(self.para("About",&format!("Browse BTD6's community mods, or add one someone shared by its 7-letter code. RustTD6 downloads it once from Ninja Kiwi's public content server (no account, no login), keeps it on this PC and imports it like a mod made with BTD6's Mod Editor; it then shows in Mod Manager.\n\nThe search box above searches the list too.{mine}"),48.0,0.0));
        }
        if let Some(content)=node.find_mut(DETAILS){replace_children(content,children);}
        self.footer(node);
    }
    /// The community list under the added mods: how many of BTD6's mods it holds, the sort
    /// buttons, a page of rows (`Lst{k}`, k in the sorted, searched order) and Show More.
    fn listing_rows(&self,list:&mut Vec<Node>){
        use crate::community_mods as cm;
        let mut title=self.text("BrowseTitle","BTD6 COMMUNITY MODS",110.0,true);
        title.rt.size.x=ROW_W;title.le_pref.x=ROW_W;
        if let Some(t)=&mut title.txt{t.size=60.0;t.max=60.0;t.min=40.0;t.auto=true;}
        list.push(title);
        let l=match &self.extra.listing{
            Some(Ok(l))=>l,
            Some(Err(e))=>{list.push(self.para("BrowseState",&format!("The community list couldn't be loaded: {e}\nAdding by code still works. Press Browse Mods to try again."),46.0,ROW_W));return;}
            None=>{list.push(self.para("BrowseState","Loading the community list...",46.0,ROW_W));return;}
        };
        list.push(self.para("BrowseState",&cm::indexed_line(l),44.0,ROW_W));
        let mut sorts=block();sorts.name="Sorts".into();sorts.rt.size=vec2(ROW_W,150.0);sorts.le_pref=sorts.rt.size;
        let n=cm::Sort::ALL.len() as f32;let w=(ROW_W-20.0*(n-1.0))/n;
        for (i,(sort,name,label)) in cm::Sort::ALL.iter().enumerate(){
            let mut b=self.control_button(name,label,vec2(w,130.0));
            place(&mut b,vec2(0.0,0.5),vec2(0.0,0.5),vec2(i as f32*(w+20.0),0.0),vec2(w,130.0));
            if let Some(t)=b.find_mut("Text").and_then(|n|n.txt.as_mut()){t.size=44.0;t.max=44.0;t.min=26.0;}
            if *sort==self.extra.listing_sort{if let Some(img)=&mut b.img{img.sprite=Some("GreenBtnLong".into());}}
            sorts.children.push(b);
        }
        list.push(sorts);
        let shown=cm::view(l,&self.query,self.extra.listing_sort);
        let limit=self.extra.listing_limit.max(LISTING_PAGE);
        for (k,m) in shown.iter().take(limit).enumerate(){
            let picked=self.extra.listing_pick.as_deref()==Some(m.id.as_str());
            let (preview,icon)=self.listed_icon(&m.id);
            let mut line=cm::summary(m);
            if let Some(d)=preview.as_ref().map(|p|p.description.lines().find(|l|!l.trim().is_empty()).unwrap_or_default().trim()).filter(|d|!d.is_empty()){line.push_str(&format!("\n{d}"));}
            list.push(self.list_row(format!("Lst{k}"),picked,&icon,&m.name,Some(("Summary",line,Color::from_rgba(212,230,250,255))),None));
        }
        if shown.is_empty(){list.push(self.para("BrowseEmpty",if l.mods.is_empty(){"The community list is empty for now."}else{"No listed mods match your search."},46.0,ROW_W));}
        // (The sort's rows not loaded yet count too: Show More loads the next chunk.)
        let total=if self.query.trim().is_empty(){l.listed.map_or(shown.len(),|n|n as usize).max(shown.len())}else{shown.len()};
        if total>limit{
            let mut more=self.control_button("ShowMore",&format!("Show more ({} left)",cm::count((total-limit) as u64)),vec2(ROW_W*0.6,130.0));
            more.le_pref=vec2(ROW_W,150.0);list.push(more);
        }else if let Some(e)=self.extra.mods_index.pager.error(self.extra.listing_sort.key()).filter(|_|shown.len()<total){
            list.push(self.para("BrowseMore",&format!("The rest of the list couldn't be loaded: {e}"),44.0,ROW_W));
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
                self.extra.listing_sort=sort;self.extra.listing_limit=LISTING_PAGE;self.sync_listing();self.reset_list=true;self.refresh_community(node);return true;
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
                let added=cm::installed(&self.root,&code);
                if added && !self.extra.downloads.iter().any(|d|d.code==code) {
                    self.load_rows();
                    self.refresh_community(node);
                }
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
        if was{self.refresh_community(node);}
        false
    }
    /// Remove (Mod Manager, a community download): the download, its import, and its place in the
    /// enabled list.
    /// A row's newer version (ModItemViewModel.HasNewerVersion): only downloads (a code) and
    /// catalogue installs have one; mods made by hand never do.
    fn newer_of(&self,card:&Card)->Option<NewerOf>{
        if let Some(code)=&card.community{return crate::mod_updates::nk_newer(&self.root,code).map(NewerOf::Nk);}
        if card.btd6||card.error.is_some(){return None;}
        card.id.as_ref().and_then(|id|crate::mod_updates::catalog_newer(&self.root,id)).map(NewerOf::Catalog)
    }
    /// A row's Update: an NK download opens its newer version's page, whose Add reads Update
    /// (ModItemViewModel.OpenNewerVersion -> CreationHubService.ShowNewerVersionAsync); a
    /// catalogue mod installs its new zip (checked against the index's size and SHA-256).
    fn update_row(&mut self,node:&mut Node,i:usize){
        let Some(card)=self.rows.get(i) else{return};
        match self.newer_of(card){
            Some(NewerOf::Nk(n))=>{self.show_browser(node);self.extra.cb_page_of=Some(n.code);self.notice=None;self.refresh_browser(node);}
            Some(NewerOf::Catalog(m))=>{
                if self.extra.installing.is_some(){return;}
                self.extra.installing=Some(m.id.clone());self.extra.updating=Some(m.id.clone());
                self.notice=Some("Updating...".into());self.worker().install(m);self.refresh_popup(node);
            }
            None=>{}
        }
    }
    fn remove_download(&mut self,code:&str,name:&str){
        match crate::community_mods::remove(&self.root,code){
            Ok(ids)=>{
                let before=self.selected.len();
                for id in &ids{self.selected.remove(id);}
                if self.selected.len()!=before{let mut v:Vec<_>=self.selected.iter().cloned().collect();v.sort();self.pending=Some(v);}
                self.catalog=Catalog::scan(&modding::directory(&self.root));self.icons_dirty=true;
                self.notice=Some(format!("Removed {name} ({code})."));
            }
            Err(e)=>self.notice=Some(e),
        }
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
    fn creator_hub_ages_step_as_creator_hub_text_does(){
        let h=3600;let d=24*h;
        assert_eq!(hub_ago(59*60,0),"Just now");
        assert_eq!(hub_ago(2*h+1800,1),"Last edited 2h ago");
        assert_eq!(hub_ago(d+h,2),"CONTINUE - LAST EDITED yesterday");
        assert_eq!(hub_ago(5*d,0),"5 days ago");
        assert_eq!(hub_ago(10*d,1),"Last edited last week");
        assert_eq!(hub_ago(20*d,0),"2 weeks ago");
        assert_eq!(hub_ago(40*d,2),"CONTINUE - LAST EDITED last month");
        assert_eq!(hub_ago(95*d,0),"3 months ago");
        assert_eq!((hub_drafts_text(0),hub_drafts_text(1),hub_drafts_text(4)),("None".to_owned(),"1 draft".to_owned(),"4 drafts".to_owned()));
        assert_eq!((hub_assets_text(1),hub_assets_text(0)),("1 asset".to_owned(),"0 assets".to_owned()));
    }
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
    fn search_and_toggling_in_a_section_keep_the_other_sections_mods(){
        let (mut browser,mut node)=fixture(vec![entry("alpha"),entry("beta"),entry("gamma")],HashSet::from(["alpha".into(),"gamma".into()]));
        browser.search_text(&mut node,"alpha",false,true);
        assert!(node.find(&format!("{LIST}/Mod1")).is_none());
        click(&mut browser,&mut node,&format!("{LIST}/Mod0/Toggle"));
        assert_eq!(browser.pending.take().unwrap(),vec!["gamma"]);
        browser.search_text(&mut node,"",true,true);
        for i in 0..3{assert!(node.find(&format!("{LIST}/Mod{i}")).is_some());}
        // All Mods: every RustTD6 mod on, then all off.
        click(&mut browser,&mut node,&format!("{LIST}/ListHead/AllMods/Toggle"));
        assert_eq!(browser.pending.take().unwrap(),vec!["alpha","beta","gamma"]);
        click(&mut browser,&mut node,&format!("{LIST}/ListHead/AllMods/Toggle"));
        assert!(browser.pending.take().unwrap().is_empty());
        // (No BTD6-format mods: the Mod Manager section says how to get some.)
        click(&mut browser,&mut node,&format!("{TOOLS}/Manager"));
        assert!(node.find(&format!("{LIST}/Mod0")).is_none());assert!(node.find(&format!("{LIST}/Empty")).is_some());
    }
    #[test]
    fn the_mod_manager_popup_is_the_games_prefab_with_its_toggles_order_and_ok(){
        let base=std::env::temp_dir().join(format!("rusttd6-mm-popup-{}",std::process::id()));
        let _=std::fs::remove_dir_all(&base);
        let root=base.join("local_extracted");std::fs::create_dir_all(root.join("ui/prefabs")).unwrap();
        fn n(name:&str,children:Vec<serde_json::Value>)->serde_json::Value{json!({"name":name,"active":true,"children":children})}
        let row=n("SubscribedModItem",vec![n("Button",vec![n("EditMod",vec![n("EditButton",vec![])]),
            n("ListOrderButtons",vec![n("MoveUpButton",vec![]),n("MoveDownButton",vec![])]),
            n("Content",vec![n("ImageGroup",vec![n("Mask",vec![n("Img",vec![]),n("LoadingSpinner",vec![])])]),n("ModNameTxt",vec![])]),
            n("ActionButtons",vec![n("ModEnabledToggle",vec![n("InsertImage",vec![n("Tick",vec![])])])])])]);
        let mm=n("ModManagerUI",vec![n("Close",vec![]),n("Panel",vec![n("BG",vec![]),n("SubHeader",vec![n("SubHeaderTxt",vec![])]),
            n("List",vec![n("Mask",vec![n("Sorter",vec![row])])]),n("Buttons",vec![n("OkButton",vec![n("ConfirmText",vec![])])]),
            n("AllModsToggle",vec![n("Anim",vec![n("BtnOn",vec![]),n("Bg",vec![])])])])]);
        std::fs::write(root.join("ui/prefabs/ModManagerUI.json"),mm.to_string()).unwrap();
        let mods=modding::directory(&root);
        for id in ["btd6-a","btd6-b"]{
            let d=mods.join(id);std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(".btd6_official.json"),json!({"source":base.join("x").join(format!("{id}.json")).to_string_lossy()}).to_string()).unwrap();
        }
        let (mut browser,mut node)=fixture(vec![entry("btd6-a"),entry("btd6-b"),entry("plain")],HashSet::new());
        browser.root=root.clone();
        assert!(browser.graft_manager(&mut node));browser.set_view(&mut node,true);browser.rebuild(&mut node);
        assert!(node.find(&format!("{BASE}/ModManager")).unwrap().active);
        // Only the BTD6-format mods, as SubscribedModItem rows named by card.
        let a=browser.rows.iter().position(|c|c.key=="btd6-a").unwrap();
        let b=browser.rows.iter().position(|c|c.key=="btd6-b").unwrap();
        assert_eq!(node.find(&format!("{LIST}/Mod{a}/Button/Content/ModNameTxt")).unwrap().name,"ModNameTxt");
        // RustTD6's own mods are in the same list, after a group line for each kind.
        let plain=browser.rows.iter().position(|c|c.key=="plain").unwrap();
        assert!(node.find(&format!("{LIST}/Mod{plain}")).is_some());assert!(node.find(&format!("{LIST}/Group")).is_some());
        click(&mut browser,&mut node,&format!("{LIST}/Mod{a}/Button/ActionButtons/ModEnabledToggle"));
        assert_eq!(browser.pending.take().unwrap(),vec!["btd6-a"]);
        assert!(node.find(&format!("{LIST}/Mod{a}/Button/ActionButtons/ModEnabledToggle/InsertImage/Tick")).unwrap().active);
        click(&mut browser,&mut node,&format!("{BASE}/ModManager/Panel/AllModsToggle"));
        let all=browser.pending.take().unwrap();assert!(all.contains(&"btd6-a".to_owned())&&all.contains(&"btd6-b".to_owned()));
        // Move Down on the top row: saved, and the game data applies in that order.
        click(&mut browser,&mut node,&format!("{LIST}/Mod{a}/Button/ListOrderButtons/MoveDownButton"));
        assert_eq!(read_order(&root)[..2],["btd6-b".to_owned(),"btd6-a".to_owned()]);
        let _=b;
        // Scrolled-off ModManager rows outside Panel/List/Mask do not intercept clicks.
        let b_now=browser.rows.iter().position(|c|c.key=="btd6-b").unwrap();
        let mask_path=format!("{BASE}/ModManager/Panel/List/Mask");
        let b_toggle=format!("{LIST}/Mod{b_now}/Button/ActionButtons/ModEnabledToggle");
        node.find_mut(&mask_path).unwrap().screen=Rect::new(0.0,200.0,600.0,300.0);
        node.find_mut(&b_toggle).unwrap().screen=Rect::new(20.0,20.0,50.0,50.0);
        assert!(!browser.click(&mut node,vec2(30.0,30.0)));
        assert!(browser.selected.contains("btd6-b"));
        node.find_mut(&b_toggle).unwrap().screen=Rect::new(20.0,220.0,50.0,50.0);
        assert!(browser.click(&mut node,vec2(30.0,230.0)));
        assert!(!browser.selected.contains("btd6-b"));
        click(&mut browser,&mut node,&format!("{BASE}/ModManager/Panel/Buttons/OkButton"));
        assert!(browser.take_close());
        let _=std::fs::remove_dir_all(&base);
    }
    #[test]
    fn the_content_browser_pages_cards_from_the_listing_and_adds_by_code(){
        let base=std::env::temp_dir().join(format!("rusttd6-cb-{}",std::process::id()));
        let _=std::fs::remove_dir_all(&base);
        let root=base.join("local_extracted");std::fs::create_dir_all(root.join("ui/prefabs")).unwrap();
        fn n(name:&str,children:Vec<serde_json::Value>)->serde_json::Value{json!({"name":name,"active":true,"children":children})}
        fn t(name:&str)->serde_json::Value{json!({"name":name,"active":true,"comps":[{"type":"TextMeshProUGUI","enabled":true,"m_text":"","m_fontSize":55}]})}
        let vl=n("VerticalLayout",vec![n("SearchBar",vec![n("SearchPanel",vec![n("SearchField",vec![n("Text Area",vec![n("SearchPlaceholder",vec![]),n("SearchText",vec![])])])])]),
            n("FiltersBar",vec![n("FiltersLayout",vec![n("ModsTog",vec![n("Bg",vec![]),n("BgSelected",vec![])])])]),
            n("ScrollArea",vec![n("FoundNothingTxt",vec![]),n("SearchingImg",vec![]),n("Viewport",vec![n("GridLayoutGroup",vec![])])])]);
        let scene=n("ContentBrowserUI",vec![n("Canvas",vec![n("ContentBrowser",vec![n("Container",vec![
            n("TopTabs",vec![n("ContentBrowserTab",vec![n("Bg",vec![]),n("BgSelected",vec![])]),n("LibraryTab",vec![n("Bg",vec![]),n("BgSelected",vec![])])]),
            n("CenterGroup",vec![vl]),n("FlavorDropdown",vec![t("Text")]),n("RefreshBtn",vec![]),
            n("Pagination",vec![n("PreviousPageBtn",vec![]),t("PageTxt"),n("NextPageBtn",vec![])]),n("ButtonsGroup",vec![n("CreateBtn",vec![])])])])])]);
        let card=n("ModTemplate",vec![n("Background",vec![t("ChalNameTxt"),n("CreatorGroup",vec![t("AuthorNameTxt")]),n("MapGroup",vec![n("MapMask",vec![n("MapImg",vec![]),n("MapLoadingSpinner",vec![])]),
            n("ModInfo",vec![n("InstalledIcon",vec![])])]),n("SecondaryActions",vec![t("RatingTxt"),n("FavouriteToggle",vec![n("Background",vec![n("Checkmark",vec![])])])])])]);
        std::fs::write(root.join("ui/prefabs/ContentBrowserUI.json"),scene.to_string()).unwrap();
        std::fs::write(root.join("ui/prefabs/ContentBrowserModPanel.json"),card.to_string()).unwrap();
        let (mut browser,mut node)=fixture(Vec::new(),HashSet::new());
        browser.root=root.clone();
        assert!(browser.graft_browser(&mut node));
        let mods:Vec<_>=(0..20u64).map(|i|json!({"id":format!("MODA{}XY",(b'A'+i as u8) as char),"name":format!("Mod {i}"),"created":"2026-11-01T00:00:00Z","plays":i,"upvotes":100-i})).collect();
        browser.extra.listing_file=true;
        browser.extra.listing=Some(crate::community_mods::parse_listing(json!({"community_version":1,"updated":"2026-12-02T00:00:00Z","total":20,"mods":mods}).to_string().as_bytes()));
        browser.show_browser(&mut node);
        let cb=format!("{BASE}/ContentBrowser/Container");let grid=format!("{cb}/CenterGroup/VerticalLayout/ScrollArea/Viewport/GridLayoutGroup");
        assert!(node.find(&format!("{BASE}/ContentBrowser")).unwrap().active);
        // Social's Play opens the page on this browser (entry 1), the Mod Manager button on the popup (0).
        browser.set_view(&mut node,true);assert!(!browser.extra.cb);
        browser.set_entry(&mut node,1,true);assert!(browser.extra.cb);
        assert!(node.find(&format!("{BASE}/ContentBrowser")).unwrap().active);
        browser.set_entry(&mut node,0,false);browser.reopen(&mut node);assert!(!browser.extra.cb);
        browser.set_entry(&mut node,1,false);browser.reopen(&mut node);assert!(browser.extra.cb);
        let name=|node:&Node,k:usize|node.find(&format!("{grid}/Card{k}/Background/ChalNameTxt")).and_then(|n|n.txt.as_ref().map(|t|t.text.clone()));
        assert_eq!(name(&node,0).as_deref(),Some("Mod 0"));assert!(name(&node,8).is_none());
        assert_eq!(node.find(&format!("{grid}/Card0/Background/CreatorGroup/AuthorNameTxt")).unwrap().txt.as_ref().unwrap().text,"MODAAXY");
        assert_eq!(node.find(&format!("{cb}/Pagination/PageTxt")).unwrap().txt.as_ref().unwrap().text,"Page: 1 of 3");
        // A heart is its own action and favourites survive offline paging.
        let heart=format!("{grid}/Card0/Background/SecondaryActions/FavouriteToggle");
        click(&mut browser,&mut node,&heart);
        assert!(browser.extra.cb_page_of.is_none());
        assert!(node.find(&format!("{heart}/Background/Checkmark")).unwrap().active);
        let online=browser.extra.listing.take();
        click(&mut browser,&mut node,&format!("{cb}/TopTabs/LibraryTab"));
        assert_eq!(name(&node,0).as_deref(),Some("Mod 0"));
        assert!(name(&node,1).is_none());
        click(&mut browser,&mut node,&heart);
        assert!(name(&node,0).is_none());
        browser.extra.listing=online;
        click(&mut browser,&mut node,&format!("{cb}/TopTabs/ContentBrowserTab"));
        click(&mut browser,&mut node,&format!("{cb}/Pagination/NextPageBtn"));
        assert_eq!(name(&node,8).as_deref(),Some("Mod 8"));
        // The sort dropdown steps to the next order; search narrows the list.
        click(&mut browser,&mut node,&format!("{cb}/FlavorDropdown"));
        assert_eq!(name(&node,0).as_deref(),Some("Mod 19"));
        click(&mut browser,&mut node,&format!("{cb}/CenterGroup/VerticalLayout/SearchBar/SearchPanel/SearchField"));
        assert!(browser.extra.cb_focus);
        browser.browser_text(&mut node,"Mod 17",false,false);
        assert_eq!(name(&node,0).as_deref(),Some("Mod 17"));assert!(name(&node,1).is_none());
        // A bad code is refused before any request.
        browser.extra.cb_query.clear();browser.browser_text(&mut node,"ABC",false,true);
        assert!(browser.extra.community.busy.is_none());
        // Create opens the Mod Editor; a card opens the mod's page on RustTD6's screen.
        click(&mut browser,&mut node,&format!("{cb}/ButtonsGroup/CreateBtn"));
        assert_eq!(browser.take_editor_request(),Some(None));
        browser.extra.cb_query.clear();browser.refresh_browser(&mut node);
        click(&mut browser,&mut node,&format!("{grid}/Card0"));
        assert!(!browser.extra.cb);assert!(browser.extra.listing_pick.is_some());assert!(browser.filter==ModFilter::Browse);
        // Entering an unlisted share code opens the preview without installing anything.
        let view = node.find_mut(&format!("{BASE}/ContentBrowser")).unwrap();
        view.children.push(Node::from_json(&n(MOD_PAGE, vec![])));
        browser.extra.mod_page = true;
        browser.show_browser(&mut node);
        browser.extra.cb_query.clear();
        browser.browser_text(&mut node, "https://join.btd6.com/Mod/ZOOOZZZ", false, true);
        assert_eq!(browser.extra.cb_page_of.as_deref(), Some("ZOOOZZZ"));
        assert!(browser.extra.community.busy.is_none());
        assert!(node.find(&format!("{BASE}/ContentBrowser/{MOD_PAGE}")).unwrap().active);

        let _=std::fs::remove_dir_all(&base);
    }
    #[test]
    fn the_challenges_tab_pages_chunks_opens_by_code_and_plays(){
        use crate::community_index as ci;
        let base=std::env::temp_dir().join(format!("rusttd6-cb-chal-{}",std::process::id()));
        let _=std::fs::remove_dir_all(&base);
        let root=base.join("local_extracted");std::fs::create_dir_all(root.join("ui/prefabs")).unwrap();
        fn n(name:&str,children:Vec<serde_json::Value>)->serde_json::Value{json!({"name":name,"active":true,"children":children})}
        fn t(name:&str)->serde_json::Value{json!({"name":name,"active":true,"comps":[{"type":"TextMeshProUGUI","enabled":true,"m_text":"","m_fontSize":55}]})}
        let tog=|name:&str|n(name,vec![n("Bg",vec![]),n("BgSelected",vec![])]);
        let vl=n("VerticalLayout",vec![n("SearchBar",vec![n("SearchPanel",vec![n("SearchField",vec![n("Text Area",vec![n("SearchPlaceholder",vec![]),n("SearchText",vec![])])])])]),
            n("FiltersBar",vec![n("FiltersLayout",vec![tog("ChallengesTog"),tog("ModsTog")])]),
            n("ScrollArea",vec![n("FoundNothingTxt",vec![]),n("SearchingImg",vec![]),n("Viewport",vec![n("GridLayoutGroup",vec![])])])]);
        let scene=n("ContentBrowserUI",vec![n("Canvas",vec![n("ContentBrowser",vec![n("Container",vec![
            n("TopTabs",vec![tog("ContentBrowserTab"),tog("LibraryTab")]),
            n("CenterGroup",vec![vl]),n("FlavorDropdown",vec![t("Text")]),n("RefreshBtn",vec![]),
            n("Pagination",vec![n("PreviousPageBtn",vec![]),t("PageTxt"),n("NextPageBtn",vec![])]),n("ButtonsGroup",vec![n("CreateBtn",vec![])])])])])]);
        let mod_card=n("ModTemplate",vec![n("Background",vec![t("ChalNameTxt")])]);
        let chal_card=n("ChallengeTemplate",vec![n("Background",vec![t("ChalNameTxt"),n("MapGroup",vec![n("MapMask",vec![json!({"name":"MapImg","active":true,"comps":[{"type":"Image","enabled":true}]})])]),
            n("CreatorGroup",vec![t("AuthorNameTxt")]),n("SecondaryActions",vec![t("RatingTxt")])]),
            n("PlayButton",vec![n("LoadingIcon",vec![]),n("ContinueBtn",vec![]),n("PlayBtn",vec![])])]);
        std::fs::write(root.join("ui/prefabs/ContentBrowserUI.json"),scene.to_string()).unwrap();
        std::fs::write(root.join("ui/prefabs/ContentBrowserModPanel.json"),mod_card.to_string()).unwrap();
        std::fs::write(root.join("ui/prefabs/ContentBrowserChallengePanel.json"),chal_card.to_string()).unwrap();
        std::fs::write(root.join("ui/mapset.json"),r#"[{"id":"Tutorial","difficulty":0,"sprite":"MapSelectMonkeyMeadowButton"}]"#).unwrap();
        let (mut browser,mut node)=fixture(Vec::new(),HashSet::new());
        browser.root=root.clone();
        assert!(browser.graft_browser(&mut node));
        browser.extra.listing_file=true;browser.extra.listing=Some(Ok(crate::community_mods::parse_listing(br#"{"community_version":1,"mods":[]}"#).unwrap()));
        // Ten challenges in chunks of 8: the first chunk loaded, the second not yet.
        let index=browser.chal_index();
        index.pager.meta=Some(ci::parse_meta(ci::Kind::Challenges,br#"{"index":"challenges","chunk_size":8,"sorts":{"newest":{"count":10,"chunks":2}}}"#));
        let items:Vec<String>=(0..8).map(|i|format!(r#"{{"id":"CHAL{}AB","name":"Challenge {i}","map":"Tutorial","plays":1,"upvotes":{}}}"#,(b'A'+i as u8) as char,100+i)).collect();
        let chunk=format!(r#"{{"index":"challenges","sort":"newest","n":0,"items":[{}]}}"#,items.join(","));
        index.pager.insert("newest",0,ci::parse_chunk(ci::Kind::Challenges,"newest",0,8,chunk.as_bytes()));
        browser.extra.chal_sort=0;
        browser.show_browser(&mut node);
        let cb=format!("{BASE}/ContentBrowser/Container");let vl=format!("{cb}/CenterGroup/VerticalLayout");let grid=format!("{vl}/ScrollArea/Viewport/GridLayoutGroup");
        click(&mut browser,&mut node,&format!("{vl}/FiltersBar/FiltersLayout/ChallengesTog"));
        assert!(browser.extra.cb_chal);
        let txt=|node:&Node,path:&str|node.find(path).and_then(|n|n.txt.as_ref().map(|t|t.text.clone()));
        assert_eq!(txt(&node,&format!("{grid}/Card0/Background/ChalNameTxt")).as_deref(),Some("Challenge 0"));
        // The creator line stays empty until the profile arrives.
        assert_eq!(txt(&node,&format!("{grid}/Card0/Background/CreatorGroup/AuthorNameTxt")).as_deref(),Some(""));
        assert_eq!(txt(&node,&format!("{grid}/Card0/Background/SecondaryActions/RatingTxt")).as_deref(),Some("100"));
        assert_eq!(node.find(&format!("{grid}/Card0/Background/MapGroup/MapMask/MapImg")).and_then(|n|n.img.as_ref()).and_then(|i|i.sprite.clone()).as_deref(),Some("MapSelectMonkeyMeadowButton"));
        assert!(!node.find(&format!("{cb}/ButtonsGroup")).unwrap().active);
        // The whole sort pages (10 = 2 pages); page 2 waits for its chunk (spinner, no cards).
        assert_eq!(txt(&node,&format!("{cb}/Pagination/PageTxt")).as_deref(),Some("Page: 1 of 2"));
        click(&mut browser,&mut node,&format!("{cb}/Pagination/NextPageBtn"));
        assert!(node.find(&format!("{grid}/Card8")).is_none());
        assert!(node.find(&format!("{vl}/ScrollArea/SearchingImg")).unwrap().active);
        let want=(browser.extra.cb_page+2)*8;assert_eq!(browser.chal_index().pager.next_chunk("newest",want),Some(1));
        click(&mut browser,&mut node,&format!("{cb}/Pagination/PreviousPageBtn"));
        // A kept copy answers at once (unit tests never go online); the card's Play starts it.
        let body=json!({"name":"Challenge 0","id":"CHALAAB","map":"Tutorial","mode":"Standard","difficulty":"Medium","startingCash":5000,"maxTowers":2,
            "_bloonModifiers":{},"_towers":[{"tower":"DartMonkey","max":-1}]});
        let dir=ci::challenge_folder(&root);
        ci::fetch_challenge_with(&dir,"CHALAAB",crate::community_mods::now(),|_|Ok(rrbtd6_coop::codes::Fetched{status:200,etag:None,body:json!({"success":true,"body":body}).to_string().into_bytes()})).unwrap();
        click(&mut browser,&mut node,&format!("{grid}/Card0/PlayButton"));
        let p=browser.take_play_request().expect("Play starts the challenge");
        assert_eq!((p.map.as_str(),p.mode.as_str(),p.challenge.cash,p.challenge.max_towers),("tutorial","Medium",5000,2));
        // A code typed in the search opens that challenge; Back closes it; Library lists it.
        browser.extra.chal_open=None;
        browser.extra.cb_focus=true;browser.browser_text(&mut node,"https://join.btd6.com/Challenge/CHALAAB",false,true);
        assert_eq!(browser.extra.chal_open.as_deref(),Some("CHALAAB"));
        assert!(matches!(browser.extra.chal_body,Some(Ok(_))));
        assert!(browser.dismiss(&mut node));assert!(browser.extra.chal_open.is_none());
        click(&mut browser,&mut node,&format!("{cb}/TopTabs/LibraryTab"));
        assert_eq!(browser.chal_list().iter().map(|m|m.id.as_str()).collect::<Vec<_>>(),["CHALAAB"]);
        // Back to Mods.
        click(&mut browser,&mut node,&format!("{vl}/FiltersBar/FiltersLayout/ModsTog"));
        assert!(!browser.extra.cb_chal);
        let _=std::fs::remove_dir_all(&base);
    }
    #[test]
    fn mod_manager_lists_btd6_mods_apart_with_order_buttons_and_plain_reasons(){
        let base=std::env::temp_dir().join(format!("rusttd6-mod-manager-{}",std::process::id()));
        let _=std::fs::remove_dir_all(&base);
        let root=base.join("local_extracted");std::fs::create_dir_all(&root).unwrap();
        let mods=modding::directory(&root);
        for (id,code) in [("btd6-a","AAAAAAA"),("btd6-b","BBBBBBB")]{
            let d=mods.join(id);std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(".btd6_official.json"),json!({"source":base.join(crate::community_mods::FOLDER).join(format!("{code}.json")).to_string_lossy()}).to_string()).unwrap();
        }
        std::fs::write(mods.join(".btd6_official_import.json"),json!({"imported":[],"skipped":[
            {"source":base.join("x/PlayerCreations_1/c.json").to_string_lossy(),"name":"Broken","why":["modifier rules (x) aren't supported yet"]}]}).to_string()).unwrap();
        let (mut browser,mut node)=fixture(vec![entry("btd6-a"),entry("btd6-b"),entry("plain")],HashSet::new());
        browser.root=root.clone();browser.filter=ModFilter::Manager;browser.rebuild(&mut node);
        // The two imports and the greyed one; the RustTD6 mod only in its own section.
        let names:Vec<String>=browser.visible().iter().map(|&i|browser.rows[i].name.clone()).collect();
        assert_eq!(names,vec!["btd6-a","btd6-b","Broken"]);
        assert_eq!(browser.rows.iter().find(|c|c.key=="btd6-a").unwrap().community.as_deref(),Some("AAAAAAA"));
        let broken=browser.rows.iter().position(|c|c.name=="Broken").unwrap();
        assert!(!node.find(&format!("{LIST}/Mod{broken}/Toggle")).unwrap().button);
        click(&mut browser,&mut node,&format!("{LIST}/Mod{broken}"));
        let why=node.find(&format!("{DETAILS}/ImportState")).unwrap().txt.as_ref().unwrap().text.clone();
        assert!(why.contains("can't reproduce exactly yet"),"{why}");
        // Order: Move Down on the first row swaps it with the second and is saved.
        let first=browser.visible()[0];
        click(&mut browser,&mut node,&format!("{LIST}/Mod{first}/MoveDown"));
        let names:Vec<String>=browser.visible().iter().map(|&i|browser.rows[i].name.clone()).collect();
        assert_eq!(names,vec!["btd6-b","btd6-a","Broken"]);
        assert_eq!(read_order(&root)[..2],["btd6-b".to_owned(),"btd6-a".to_owned()]);
        browser.rebuild(&mut node);
        assert_eq!(browser.rows[browser.visible()[0]].name,"btd6-b");
        // A community import's page has Remove.
        let a=browser.rows.iter().position(|c|c.key=="btd6-a").unwrap();
        click(&mut browser,&mut node,&format!("{LIST}/Mod{a}"));
        assert!(node.find(&format!("{DETAILS}/Header/RemoveCommunity")).is_some());
        click(&mut browser,&mut node,&format!("{TOOLS}/RustTD6"));
        let names:Vec<String>=browser.visible().iter().map(|&i|browser.rows[i].name.clone()).collect();
        assert_eq!(names,vec!["plain"]);
        assert_eq!(plain_reason("bad CRC - expected 0"),"Its package file is damaged. Remove it and add it again.");
        assert!(plain_reason("modifier rules on a TowerFamilyModel (editor) aren't supported yet").contains("new tower"));
        assert!(plain_reason("seed 'x' isn't ported yet (its builder)").contains("can't reproduce exactly yet"));
        let same:Vec<String>=vec!["no such field".into();5];
        assert_eq!(plain_reasons(&same).lines().count(),1);
        let many:Vec<String>=(0..12).map(|i|format!("operation {i}: reason {i}")).collect();
        let list=plain_reasons(&many);
        assert_eq!(list.lines().count(),MAX_REASONS+1,"{list}");assert!(list.ends_with("...and 4 more."),"{list}");
        let _=std::fs::remove_dir_all(&base);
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
            query:String::new(),search_focus:false,search_select_all:false,filter:ModFilter::RustTD6,reset_list:false,edit:None,icons_dirty:true,template,button,body:body.clone(),title:body,notice:None,reset_details:false,pending:None,pending_settings:None,switch_overrides:Default::default(),pending_switches:None,room:None,extra:Extra::default(),entry:0,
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
        browser.root=root.clone();browser.rebuild(&mut node);
        // The download's import is in the Mod Manager section.
        click(&mut browser,&mut node,&format!("{TOOLS}/Manager"));
        assert_eq!(browser.rows[0].community.as_deref(),Some("ABCDEFG"));
        assert!(node.find(&format!("{LIST}/Mod0/TrackName")).is_some());
        click(&mut browser,&mut node,&format!("{TOOLS}/Browse"));
        assert!(browser.filter==ModFilter::Browse);
        assert!(node.find(&format!("{LIST}/CodeEntry/AddCode")).is_some());
        assert!(node.find(&format!("{DETAILS}/About")).unwrap().txt.as_ref().unwrap().text.contains("1 community mod"));
        // The field takes typing; a bad code or a map link is refused before any request.
        click(&mut browser,&mut node,&format!("{LIST}/CodeEntry/Code"));
        assert!(browser.extra.code_focus);
        browser.code_text("ABC",false,false);
        click(&mut browser,&mut node,&format!("{LIST}/CodeEntry/AddCode"));
        assert!(browser.notice.as_deref().unwrap().contains("7 letters"));assert!(browser.extra.community.busy.is_none());
        browser.code_text("https://join.btd6.com/Map/ZFVDWEO",false,true);browser.submit_code(&mut node);
        assert!(browser.notice.as_deref().unwrap().contains("map"));assert!(browser.extra.community.busy.is_none());
        // Remove (the Mod Manager's page): the download, the imported mod, and its place in the
        // enabled list.
        click(&mut browser,&mut node,&format!("{TOOLS}/Manager"));
        click(&mut browser,&mut node,&format!("{LIST}/Mod0"));
        click(&mut browser,&mut node,&format!("{DETAILS}/Header/RemoveCommunity"));
        assert!(!dir.join("ABCDEFG.json").exists());assert!(!made.exists());
        assert_eq!(browser.pending.take().unwrap(),Vec::<String>::new());
        // (Its catalogue entry stays until Reload: the test's catalogue is fixed.)
        assert!(browser.rows.iter().all(|c|c.community.is_none()));
        // (Adding by code is the local player's: hidden while viewing a room's mods.)
        browser.room=Some((true,Vec::new()));browser.paint_toolbar(&mut node);
        assert!(!node.find(&format!("{TOOLS}/Browse")).unwrap().active);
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
        click(&mut browser,&mut node,&format!("{TOOLS}/Browse"));
        assert!(text(&node,"BrowseState").contains("Loading"));
        // 120 synthetic mods: upvotes fall with i, plays rise with i, newest last.
        let mods:Vec<_>=(0..120u64).map(|i|json!({"id":format!("MOD{}{}{}{}",(b'A'+(i/26%26) as u8) as char,(b'A'+(i%26) as u8) as char,'X','Y'),"name":format!("Mod {i}"),
            "author":if i==7{"Seven"}else{""},"created":format!("2026-11-{:02}T00:00:00Z",1+i%28),"plays":i*10,"upvotes":1000-i})).collect();
        let listing=crate::community_mods::parse_listing(json!({"community_version":1,"updated":"2026-12-02T00:00:00Z","total":4321,"mods":mods}).to_string().as_bytes()).unwrap();
        browser.extra.listing_file=true;browser.extra.listing=Some(Ok(listing));browser.refresh_community(&mut node);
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
    fn a_mods_own_settings_get_controls_that_save_and_reset(){
        let manifest=Manifest::parse(include_bytes!("../../mods/ultimate-crosspathing/mod.json")).unwrap();
        let (mut browser,mut node)=fixture(vec![Entry{folder:"ultimate-crosspathing".into(),manifest:Ok(manifest.clone())}],HashSet::new());
        let text=|node:&Node,path:&str|node.find(path).unwrap().txt.as_ref().unwrap().text.clone();
        assert!(text(&node,&format!("{DETAILS}/max_tiers/Value")).contains("Max Tiers"));
        assert_eq!(text(&node,&format!("{DETAILS}/max_tiers/Input/Text")),"15");
        click(&mut browser,&mut node,&format!("{DETAILS}/max_tiers/Plus"));
        assert!(browser.pending_settings.is_none(),"15 is the highest");
        click(&mut browser,&mut node,&format!("{DETAILS}/max_tiers/Minus"));
        let saved=browser.pending_settings.take().unwrap();
        assert_eq!(saved["ultimate-crosspathing"],json!({"max_tiers":14.0,"scrap_mode":0.0}));
        click(&mut browser,&mut node,&format!("{DETAILS}/scrap_mode/Plus"));
        let saved=browser.pending_settings.take().unwrap();
        assert_eq!(saved["ultimate-crosspathing"]["scrap_mode"],json!(1.0));
        assert_eq!(manifest.resolved(&saved).unwrap().values["max_tiers"],14.0);
        // Typed: checked against the setting's range.
        browser.begin_edit(&mut node,"max_tiers");browser.edit_text(&mut node,"3",false,false);
        assert!(!browser.commit_edit(&mut node));assert!(browser.notice.as_ref().unwrap().contains("from 7 to 15"));
        browser.edit_text(&mut node,"9",false,true);assert!(browser.commit_edit(&mut node));
        assert_eq!(browser.pending_settings.take().unwrap()["ultimate-crosspathing"]["max_tiers"],json!(9.0));
        click(&mut browser,&mut node,&format!("{DETAILS}/Header/ResetSettings"));
        assert!(browser.pending_settings.take().unwrap().is_empty());
        assert_eq!(browser.rows[0].rules.values["max_tiers"],15.0);
        assert_eq!(browser.rows[0].rules.values["scrap_mode"],0.0);
        assert!(browser.selected.is_empty(),"changing settings doesn't enable the mod");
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
        // (58.x opens on the Mod Manager popup; these are RustTD6's full screen's parts.)
        browser.set_view(&mut node,false);browser.refresh_list(&mut node);
        browser.fit(&mut node,vec2(4622.0,2600.0));
        browser.rebuild(&mut node);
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
        apart(&[("list",list),("details",details),("footer",footer),("open",open),("reload",reload),("title",title)]);
        // Inside the panes: the title, toolbar / bulk buttons and scroll view.
        let tools=within(base.find("AvailableTracks/BrowserTools").unwrap(),list);
        let parts=|pane:&str,r:Rect,extra:&[&str]|{
            let mut v:Vec<(String,Rect)>=["Title","Scroll"].iter().chain(extra).map(|p|(p.to_string(),within(base.find(&format!("{pane}/{p}")).unwrap(),r))).collect();
            if pane=="AvailableTracks"{v.push(("tools".into(),tools));}v};
        for (pane,r,extra) in [("AvailableTracks",list,&[][..]),("Playlist",details,&[][..])]{
            let v=parts(pane,r,extra);
            for (p,pr) in &v{assert!(inside(*pr,r),"{pane}/{p} {pr:?} in {r:?}");}
            let named:Vec<(&str,Rect)>=v.iter().map(|(p,r)|(p.as_str(),*r)).collect();apart(&named);
        }
        // The toolbar's search box and filters don't overlap.
        let t=Rect::new(0.0,0.0,tools.w,tools.h);
        let named:Vec<(&str,Rect)>=["Search","Manager","Browse","RustTD6"].into_iter().map(|p|(p,within(base.find(&format!("AvailableTracks/BrowserTools/{p}")).unwrap(),t))).collect();
        for (p,pr) in &named{assert!(inside(*pr,t),"{p}");}
        apart(&named);
        // Scaled: the panel is centred under the back button's strip.
        let bg=base.find("JukeboxBg").unwrap();let k=fit_scale(vec2(4622.0,2600.0));
        assert_eq!(bg.rt.scale,Vec2::splat(k));assert!(bg.rt.pos.y+PANEL.y*k*0.5<=1300.0-TOP_RESERVE+0.5);
    }


    /// Map codes the Maps tab plays: letters and digits only.
    #[test]
    fn map_codes_are_checked(){
        assert!(crate::community_index::Kind::Maps.valid_id("ZMYWROV")&&!crate::community_index::Kind::Maps.valid_id("a/b"));
    }
    #[test]
    fn creator_hub_more_pages_and_wraps_and_mod_page_backdrop_dismisses(){
        let base=std::env::temp_dir().join(format!("rusttd6-hub-page-{}",std::process::id()));
        let _=std::fs::remove_dir_all(&base);
        let root=base.join("local_extracted");
        std::fs::create_dir_all(root.join("ui/prefabs")).unwrap();
        for i in 0..8usize{
            let mut d=crate::mod_package::Draft::new(&format!("Draft {i:02}"));
            d.id=format!("{i:032}");
            d.save(&root).unwrap();
        }
        fn n(name:&str,children:Vec<serde_json::Value>)->serde_json::Value{json!({"name":name,"active":true,"children":children})}
        fn t(name:&str)->serde_json::Value{json!({"name":name,"active":true,"comps":[{"type":"TextMeshProUGUI","enabled":true,"m_text":"","m_fontSize":48}]})}
        let rail=n("Rail",(0..4).map(|i|n(&format!("R{i}"),vec![n("BgSelected",vec![]),n("Content",vec![n("TextCol",vec![n("Row",vec![n("CountPill",vec![t("Text")])]),t("LastEdited")])])])).collect());
        let cont=n("ContinueCard",vec![n("TextCol",vec![t("Header"),t("Name"),n("MetaRow",vec![t("Meta")])])]);
        let cell=n("CreatorHubDraftCell",vec![n("Row",vec![t("Name"),t("When")])]);
        let grid=n("DraftGrid",vec![n("NewCellBtn",vec![]),cell,n("MoreCell",vec![t("Count")])]);
        let hub=n("CreatorHubUI",vec![n("Canvas",vec![n("CreatorHub",vec![n("Content",vec![n("Panel",vec![n("HubRoot",vec![rail,n("Detail",vec![n("Content",vec![cont,grid])])])])])])])]);
        std::fs::write(root.join("ui/prefabs/CreatorHubUI.json"),hub.to_string()).unwrap();

        let vl=n("VerticalLayout",vec![n("SearchBar",vec![n("SearchPanel",vec![n("SearchField",vec![n("Text Area",vec![n("SearchPlaceholder",vec![]),n("SearchText",vec![])])])])]),
            n("FiltersBar",vec![n("FiltersLayout",vec![n("ModsTog",vec![n("Bg",vec![]),n("BgSelected",vec![])])])]),
            n("ScrollArea",vec![n("FoundNothingTxt",vec![]),n("SearchingImg",vec![]),n("Viewport",vec![n("GridLayoutGroup",vec![])])])]);
        let mp=n(MOD_PAGE,vec![n("Panel",vec![n("Background",vec![n("TopInfo",vec![n("ModNameInput",vec![n("Text Area",vec![t("Text")])])])]),
            n("Content",vec![n("ModImage",vec![n("Thumbnail",vec![n("Icon",vec![])])]),n("DescriptionColumn",vec![n("ModDescription",vec![n("DescriptionInput",vec![n("Text Area",vec![t("Text")])])])]),
                n("PlayModeStuff",vec![n("PlayerContentInfo",vec![n("AuthorGroup",vec![n("NameStarGroup",vec![t("AuthorNameTxt")])]),t("VersionTxt"),n("LikeGroup",vec![t("RatingTxt")]),n("CodeAndCopy",vec![n("Code",vec![t("Text")]),n("SocialShareBtn",vec![])])])]),
                n("ModContent",vec![n("ModContentPreview",vec![n("ContentLayout",vec![n("Template",vec![])])])]),
                n("ButtonGroup",vec![n("AddBtn",vec![n("UpdateSpinner",vec![])]),n("RemoveBtn",vec![])])])])]);
        let scene=n("ContentBrowserUI",vec![n("Canvas",vec![n("ContentBrowser",vec![n("Container",vec![
            n("TopTabs",vec![n("ContentBrowserTab",vec![n("Bg",vec![]),n("BgSelected",vec![])]),n("LibraryTab",vec![n("Bg",vec![]),n("BgSelected",vec![])])]),
            n("CenterGroup",vec![vl]),n("FlavorDropdown",vec![t("Text")]),n("RefreshBtn",vec![]),
            n("Pagination",vec![n("PreviousPageBtn",vec![]),t("PageTxt"),n("NextPageBtn",vec![])]),n("ButtonsGroup",vec![n("CreateBtn",vec![])])])])])]);
        let card=n("ModTemplate",vec![n("Background",vec![t("ChalNameTxt")])]);
        std::fs::write(root.join("ui/prefabs/ContentBrowserUI.json"),scene.to_string()).unwrap();
        std::fs::write(root.join("ui/prefabs/ContentBrowserModPanel.json"),card.to_string()).unwrap();

        let (mut browser,mut node)=fixture(Vec::new(),HashSet::new());
        browser.root=root.clone();
        browser.graft_hub(&mut node);
        assert!(browser.graft_browser(&mut node));
        browser.show_hub(&mut node);
        let grid_path=format!("{BASE}/{HUB}/Content/Panel/HubRoot/Detail/Content/DraftGrid");
        assert!(node.find(&format!("{grid_path}/MoreCell")).unwrap().active);
        assert_eq!(node.find(&format!("{grid_path}/MoreCell/Count")).unwrap().txt.as_ref().unwrap().text,"+2 more");
        click(&mut browser,&mut node,&format!("{grid_path}/MoreCell"));
        assert_eq!(browser.extra.hub_at,6);
        assert!(node.find(&format!("{grid_path}/MoreCell")).unwrap().active);
        assert_eq!(node.find(&format!("{grid_path}/MoreCell/Count")).unwrap().txt.as_ref().unwrap().text,"First page");
        click(&mut browser,&mut node,&format!("{grid_path}/MoreCell"));
        assert_eq!(browser.extra.hub_at,0);
        assert!(browser.dismiss(&mut node));

        // ModPage: bad share link surfaces notice; Container/Notice shows when cards are present; backdrop click closes ModPage.
        node.find_mut(&format!("{BASE}/ContentBrowser")).unwrap().children.push(Node::from_json(&mp));
        browser.extra.mod_page=true;
        browser.extra.listing_file=true;
        browser.extra.listing=Some(Ok(crate::community_mods::parse_listing(br#"{"community_version":1,"mods":[{"id":"ABCDEFG","name":"Alpha"}]}"#).unwrap()));
        browser.show_browser(&mut node);
        browser.browser_text(&mut node,"https://join.btd6.com/Map/ZMYWROV",false,true);
        assert!(node.find(&format!("{BASE}/ContentBrowser/Container/CenterGroup/VerticalLayout/ScrollArea/FoundNothingTxt")).unwrap().active);
        browser.extra.cb_query.clear();
        browser.refresh_browser(&mut node);
        assert!(node.find(&format!("{BASE}/ContentBrowser/Container/Notice")).is_some());
        browser.extra.cb_page_of=Some("ABCDEFG".into());
        browser.refresh_browser(&mut node);
        assert!(node.find(&format!("{BASE}/ContentBrowser/{MOD_PAGE}/Panel/Notice")).is_some());
        node.find_mut(&format!("{BASE}/ContentBrowser/{MOD_PAGE}/Panel/Background")).unwrap().screen=Rect::new(100.0,100.0,400.0,400.0);
        assert!(browser.click(&mut node,vec2(10.0,10.0)));
        assert!(browser.extra.cb_page_of.is_none());

        // ContentBrowser grid cards clip clicks to ScrollArea/Viewport.
        let vp_path=format!("{BASE}/ContentBrowser/Container/CenterGroup/VerticalLayout/ScrollArea/Viewport");
        let card_path=format!("{vp_path}/GridLayoutGroup/Card0");
        browser.refresh_browser(&mut node);
        node.find_mut(&vp_path).unwrap().screen=Rect::new(0.0,200.0,800.0,400.0);
        node.find_mut(&card_path).unwrap().screen=Rect::new(20.0,20.0,100.0,100.0);
        assert!(!browser.click(&mut node,vec2(40.0,40.0)));
        assert!(browser.extra.cb_page_of.is_none());
        node.find_mut(&card_path).unwrap().screen=Rect::new(20.0,220.0,100.0,100.0);
        assert!(browser.click(&mut node,vec2(40.0,240.0)));
        assert_eq!(browser.extra.cb_page_of.as_deref(),Some("ABCDEFG"));
        let _=std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_damaged_mod_order_file_falls_back_to_the_default_order_and_is_kept_aside() {
        for damage in crate::save_file::tests::DAMAGE {
            let base = crate::save_file::tests::folder("mod-order");
            let root = base.join("data");
            let file = modding::directory(&root).join(ORDER_FILE);
            crate::save_file::write_json(&file, &["b", "a"]).unwrap();
            assert_eq!(read_order(&root), vec!["b".to_owned(), "a".to_owned()]);
            std::fs::write(&file, damage).unwrap();
            assert!(read_order(&root).is_empty());
            assert_eq!(std::fs::read(crate::save_file::damaged_copy(&file)).unwrap(), damage);
            std::fs::remove_dir_all(base).unwrap();
        }
    }
}
