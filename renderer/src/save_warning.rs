//! Read-only imported save warning; never deletes or overwrites an official save.
use crate::uitree::{Node,Ctx,R,draw_tree,block_input};
use macroquad::prelude::*;
use std::path::Path;
const BASE:&str="AnimatedObject/Layout";
#[derive(Default)]
pub(super) struct Warning {node:Option<Node>,pending:Option<(String,String)>,began:f64,backdrop:Option<crate::menus::Backdrop>,
    /// A saved game's mod choice (saved_games::mod_choice): Some(whether the save's mods can be used).
    mods_choice:Option<bool>,
    /// A saved game that can't be read: Confirm starts fresh in its slot.
    fresh:bool}
/// What a popup's buttons ask for.
pub(super) enum Outcome{Play(String,String),
    /// Continue `map`'s save with its own mods (true) or the current ones.
    ContinueMods(String,bool),
    /// Start fresh in the slot of a save that can't be read (saved_games::set_aside keeps the file).
    StartFresh(String)}
impl Warning {
    pub fn is_open(&self)->bool{self.pending.is_some()}
    pub fn open(&mut self,root:&Path,map:String,mode:String,saved:&serde_json::Value)->bool{
        if self.node.is_none(){self.node=Node::load(&root.join("ui/prefabs/CommonPopup.json"));}
        let Some(node)=self.node.as_mut()else{return false;};
        node.hide_named(&["Jewel","UserId","GameVersion","Cross","Tick","Spinner","CashInfo"]);
        node.set_active(&format!("{BASE}/Buttons/CancelButton"),true);
        node.set_text(&format!("{BASE}/Banner/Title"),"Saved Game");
        node.set_text(&format!("{BASE}/Body"),&format!("This map has an imported {} {} save at round {}.\n\nResuming official saves is not supported yet. Start a new local game? Your imported save will be kept.",
            saved["mapDifficulty"].as_str().unwrap_or(""),saved["modeName"].as_str().unwrap_or(""),saved["round"].as_u64().unwrap_or(0)));
        node.set_text(&format!("{BASE}/Buttons/ConfirmButton/ConfirmText"),"Start New");
        node.set_text(&format!("{BASE}/Buttons/CancelButton/CancelText"),"Cancel");
        self.pending=Some((map,mode));self.mods_choice=None;self.fresh=false;self.began=get_time();self.backdrop=None;true
    }
    /// The "Overwrite save?" popup (ModeButton.ButtonClicked's PopupScreen.ShowPopup): confirm
    /// starts the new game.
    pub fn open_overwrite(&mut self,root:&Path,map:String,mode:String,title:&str,body:&str,ok:&str,cancel:&str)->bool{
        if self.node.is_none(){self.node=Node::load(&root.join("ui/prefabs/CommonPopup.json"));}
        let Some(node)=self.node.as_mut()else{return false;};
        node.hide_named(&["Jewel","UserId","GameVersion","Cross","Tick","Spinner","CashInfo"]);
        node.set_active(&format!("{BASE}/Buttons/CancelButton"),true);
        node.set_text(&format!("{BASE}/Banner/Title"),title);
        node.set_text(&format!("{BASE}/Body"),body);
        node.set_text(&format!("{BASE}/Buttons/ConfirmButton/ConfirmText"),ok);
        node.set_text(&format!("{BASE}/Buttons/CancelButton/CancelText"),cancel);
        self.pending=Some((map,mode));self.mods_choice=None;self.fresh=false;self.began=get_time();self.backdrop=None;true
    }
    /// A save that can't be read (saved_games::UNREADABLE): Start Fresh moves it aside so the slot
    /// takes a new game; Cancel leaves it where it is.
    pub fn open_unreadable(&mut self,root:&Path,key:String,body:&str){
        if self.node.is_none(){self.node=Node::load(&root.join("ui/prefabs/CommonPopup.json"));}
        let Some(node)=self.node.as_mut()else{return;};
        node.hide_named(&["Jewel","UserId","GameVersion","Cross","Tick","Spinner","CashInfo"]);
        node.set_active(&format!("{BASE}/Buttons/CancelButton"),true);
        node.set_text(&format!("{BASE}/Banner/Title"),"Saved Game");
        node.set_text(&format!("{BASE}/Body"),body);
        node.set_text(&format!("{BASE}/Buttons/ConfirmButton/ConfirmText"),"Start Fresh");
        node.set_text(&format!("{BASE}/Buttons/CancelButton/CancelText"),"Cancel");
        self.pending=Some((key,String::new()));self.mods_choice=None;self.fresh=true;self.began=get_time();self.backdrop=None;
    }
    /// A note with one button (a save that can't be continued).
    pub fn open_note(&mut self,root:&Path,title:&str,body:&str){
        if self.node.is_none(){self.node=Node::load(&root.join("ui/prefabs/CommonPopup.json"));}
        let Some(node)=self.node.as_mut()else{return;};
        node.hide_named(&["Jewel","UserId","GameVersion","Cross","Tick","Spinner","CashInfo","CancelButton"]);
        node.set_text(&format!("{BASE}/Banner/Title"),title);
        node.set_text(&format!("{BASE}/Body"),body);
        node.set_text(&format!("{BASE}/Buttons/ConfirmButton/ConfirmText"),"Ok");
        self.pending=Some((String::new(),String::new()));self.mods_choice=None;self.fresh=false;self.began=get_time();self.backdrop=None;
    }
    /// Continue with a save made with another mod setup: the save's mods (Confirm; greyed when
    /// they can't be had) or the current ones (Cancel); the cross closes.
    pub fn open_mod_choice(&mut self,root:&Path,map:String,body:&str,saved_available:bool){
        if self.node.is_none(){self.node=Node::load(&root.join("ui/prefabs/CommonPopup.json"));}
        let Some(node)=self.node.as_mut()else{return;};
        node.hide_named(&["Jewel","UserId","GameVersion","Tick","Spinner","CashInfo"]);
        node.set_active(&format!("{BASE}/Buttons/CancelButton"),true);node.set_active(&format!("{BASE}/Cross"),true);
        node.set_text(&format!("{BASE}/Banner/Title"),"Saved Game");
        node.set_text(&format!("{BASE}/Body"),body);
        node.set_text(&format!("{BASE}/Buttons/ConfirmButton/ConfirmText"),&if saved_available{crate::lang::ours("Save's Mods")}else{"Unavailable".to_owned()});
        node.set_text(&format!("{BASE}/Buttons/CancelButton/CancelText"),&crate::lang::ours("My Mods"));
        if let Some(b)=node.find_mut(&format!("{BASE}/Buttons/ConfirmButton")){b.alpha=if saved_available{1.0}else{0.45};}
        self.pending=Some((map,String::new()));self.mods_choice=Some(saved_available);self.fresh=false;self.began=get_time();self.backdrop=None;
    }
    pub fn draw(&mut self,full:R,ctx:&mut Ctx)->Option<Outcome>{
        if !self.is_open(){return None;}
        if self.backdrop.is_none(){self.backdrop=Some(crate::menus::Backdrop::capture_sharp());}
        if let Some(bg)=&self.backdrop{bg.draw();}
        draw_rectangle(0.0,0.0,screen_width(),screen_height(),Color::new(0.0,0.0,0.0,0.35));
        block_input(false);
        crate::controller::curtain();
        let Some(node)=self.node.as_mut()else{return None;};
        let t=((get_time()-self.began)/0.25).clamp(0.0,1.0) as f32;
        if let Some(animated)=node.find_mut("AnimatedObject"){animated.rt.scale=Vec2::splat(1.0-(1.0-t).powi(3));}
        draw_tree(node,full,ctx);
        let confirm=node.clicked(&format!("{BASE}/Buttons/ConfirmButton"));
        let cancel=node.clicked(&format!("{BASE}/Buttons/CancelButton"))||is_key_pressed(KeyCode::Escape);
        if let Some(available)=self.mods_choice{
            let close=node.clicked(&format!("{BASE}/Cross"))||is_key_pressed(KeyCode::Escape);
            let confirm=confirm&&available;
            let mine=node.clicked(&format!("{BASE}/Buttons/CancelButton"));
            if confirm||mine||close{
                self.backdrop=None;self.mods_choice=None;let pending=self.pending.take();
                return if close{None}else{pending.map(|(map,_)|Outcome::ContinueMods(map,confirm))};
            }
            return None;
        }
        if self.fresh&&(confirm||cancel){
            self.backdrop=None;self.fresh=false;let pending=self.pending.take();
            return if confirm{pending.map(|(key,_)|Outcome::StartFresh(key))}else{None};
        }
        if confirm||cancel{self.backdrop=None;let pending=self.pending.take().filter(|p|!p.0.is_empty());return if confirm{pending.map(|(m,d)|Outcome::Play(m,d))}else{None};}
        None
    }
}
