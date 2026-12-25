//! Native UI trees authored by mods; geometry rebuilds only when script UI changes.
use crate::{game::Game,hud::{Hud,Action},uitree::{Node,Ctx,R,draw_tree,block_input}};
use macroquad::prelude::*;
use std::path::Path;
pub struct ModUi {
    revision:Option<(u64,u64,u8)>,
    widgets:Vec<(String,Node,std::collections::BTreeMap<String,String>,bool,Vec<String>)>,
    popup:Option<Node>,open:bool,
    tray:bool, tray_open:bool,
}
impl ModUi {
    pub fn load(root:&Path)->Self{
        let popup=Node::load(&root.join("ui/prefabs/CommonPopup.json")).map(|mut n|{
            n.hide_named(&["Jewel","CashInfo","UserId","GameVersion","Cross","Tick","Spinner"]);
            n.set_active("AnimatedObject/Layout/Buttons/CancelButton",false);
            n.set_text("AnimatedObject/Layout/Buttons/ConfirmButton/ConfirmText","OK");n
        });
        Self{revision:None,widgets:Vec::new(),popup,open:false,tray:false,tray_open:false}
    }
    /// `slot`: the local co-op slot (0 in single player): widgets, the popup and picks with a
    /// `player` show only to theirs (presentation; the widget list is the same everywhere).
    pub fn sync(&mut self,g:&Game,selected:Option<usize>,slot:u8,art:&crate::mod_names::Art){
        if self.revision!=Some((g.mod_runtime.session,g.mod_runtime.revision,slot)){
            self.revision=Some((g.mod_runtime.session,g.mod_runtime.revision,slot));
            self.widgets=g.mod_runtime.widgets.iter().map(|w|(w.owner.clone(),Node::from_json(crate::mod_names::filled(g,&w.widget.tree,art).as_ref().unwrap_or(&w.widget.tree)),w.widget.actions.clone(),w.widget.modal,w.widget.tower_types.clone())).collect();
            let popup=g.mod_runtime.popup_for(slot);
            self.open=popup.is_some();
            if let (Some(n),Some((title,body)))=(&mut self.popup,popup){
                n.set_text("AnimatedObject/Layout/Banner/Title",title);
                n.set_text("AnimatedObject/Layout/Body",body);
            }
        }
        let sel_def=selected.and_then(|t|g.towers.get(t)).map(|tw|g.tower_defs[tw.def].0.as_str());
        self.tray=false;
        for ((_,node,_,_,tower_types),entry) in self.widgets.iter_mut().zip(&g.mod_runtime.widgets){
            let w=&entry.widget;
            let visible=w.active_default() && w.shown_to(slot);
            if w.bloon_tray && g.coop_wallets.is_some() && !g.sandbox {
                self.tray|=visible;
                node.active=visible && self.tray_open;
            } else {
                node.active=visible && (tower_types.is_empty() || sel_def.is_some_and(|d|tower_types.iter().any(|k|k==d)));
            }
        }
    }
    pub fn uses_tray(&self)->bool{self.tray}
    pub fn set_tray_open(&mut self,open:bool){self.tray_open=open;}
    pub fn hidden_readouts(&self,g:&Game)->(bool,bool){
        self.widgets.iter().zip(&g.mod_runtime.widgets)
            .filter(|((_,node,_,_,_),_)|node.active)
            .fold((false,false),|(l,r),(_,w)|(l||w.widget.hide_lives,r||w.widget.hide_round))
    }
    pub fn modal(&self)->bool{self.open||crate::shader_guard::dialog_open()||self.widgets.iter().any(|(_,n,_,m,_)|*m&&n.active)}
    pub fn blocks(&self,p:Vec2)->bool{self.modal()||self.widgets.iter().any(|(_,n,_,_,_)|n.active&&n.screen.contains(p))}
}
impl Hud {
    pub(crate) fn draw_mod_ui(&mut self,g:&Game,selected:Option<usize>,full:R,canvas_h:f32,s:f32,out:&mut Vec<Action>){
        self.sync_mod_ui(g,selected);
        block_input(false);
        let sel_id=selected.and_then(|t|g.towers.get(t)).map(|tw|tw.id);
        let mut ctx=Ctx{sprites:&mut self.sprites,fonts:&self.fonts,scale:s,canvas_h,clip:None};
        let top_modal=self.mod_ui.widgets.iter().rposition(|(_,n,_,m,_)|*m&&n.active);
        for (i,(owner,node,bindings,_,tower_types)) in self.mod_ui.widgets.iter_mut().enumerate(){
            if !node.active{continue;}
            block_input(self.mod_ui.open||top_modal.is_some_and(|top|i!=top));
            let tray=self.mod_ui.tray && g.mod_runtime.widgets[i].widget.bloon_tray;
            let parent=if tray {
                let Some(area)=self.powers.tray_area else{continue};
                if !self.powers.open || self.powers.changed.is_some() {block_input(true);}
                area
            }else{full};
            // (A dialog: the controller's hand goes to its buttons, not to what's under it.)
            if top_modal==Some(i){crate::controller::curtain();}
            draw_tree(node,parent,&mut ctx);
            for (path,event) in bindings.iter(){if node.clicked(path){
                if !tower_types.is_empty(){if let Some(id)=sel_id{out.push(Action::ModTowerEvent(owner.clone(),event.clone(),id));}}
                else{out.push(Action::ModEvent(owner.clone(),event.clone()));}
            }}
        }
        if self.mod_ui.open {
            draw_rectangle(0.0,0.0,screen_width(),screen_height(),Color::new(0.0,0.0,0.0,0.45));
            block_input(false);
            crate::controller::curtain();
            if let Some(node)=self.mod_ui.popup.as_mut(){
                if let Some(a)=node.find_mut("AnimatedObject"){a.rt.scale=Vec2::ONE;}
                draw_tree(node,full,&mut ctx);
                if node.clicked("AnimatedObject/Layout/Buttons/ConfirmButton")||is_key_pressed(KeyCode::Escape){out.push(Action::ModDismiss);}
            }else{out.push(Action::ModDismiss);}
        }
        block_input(false);
    }
}
