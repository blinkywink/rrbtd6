//! The local profile panel (DEVIATIONS.md): the player's name, profile Backup / Restore and Reset,
//! on the game's own popup pieces (SetNamePopup's panel, banner, input field and long buttons;
//! CommonPopup to confirm).
use crate::{hud::Hud,uitree::{Node,Rt,Ctx,R,draw_tree,block_input}};
use macroquad::prelude::*;
use std::path::{Path,PathBuf};

const PANEL:&str="AnimatedObject";
const CONFIRM:&str="AnimatedObject/Layout";
/// Popup.TransitionAnim.Scale: seconds a popup takes to scale in.
const OPEN_SECS:f64=0.25;
/// Backups shown per page of the Restore list.
const ROWS:usize=5;
const SIZE:Vec2=Vec2::new(2400.0,1560.0);

#[derive(Default,PartialEq,Clone,Copy)] enum Focus{ Name,#[default]None }
#[derive(Default,PartialEq,Clone,Copy)] enum View{#[default]Main,Restore}
/// What the confirm popup asks.
#[derive(PartialEq,Clone,Copy)] enum Ask{Reset,Restore(usize)}

#[derive(Default)]
pub(crate) struct AccountUi {
    root:PathBuf,
    /// The Main and Restore panels, and the confirm popup.
    main:Option<Node>,restore:Option<Node>,confirm:Option<Node>,
    view:View,ask:Option<(Ask,f64)>,opened:f64,
    status:String,local_name:String,focus:Focus,
    backups:Vec<crate::profile_backup::Backup>,page:usize,
    pub backdrop:Option<crate::menus::Backdrop>,pub generation:u64,
}

/// `n` at (x, y) from the top centre of its parent, w × h.
fn placed(mut n:Node,name:&str,x:f32,y:f32,w:f32,h:f32)->Node{
    n.name=name.into();n.active=true;
    n.rt=Rt{amin:vec2(0.5,1.0),amax:vec2(0.5,1.0),pos:vec2(x,y),size:vec2(w,h),..Default::default()};n
}
/// A text from `template`: fixed size, centred (or left / right aligned), wrapping.
fn text(template:&Node,name:&str,value:&str,x:f32,y:f32,w:f32,h:f32,size:f32,align:i64)->Node{
    let mut n=placed(template.clone(),name,x,y,w,h);n.children.clear();n.img=None;
    n.set_text("",value);
    if let Some(t)=n.txt.as_mut(){t.size=size;t.auto=false;t.h=align;t.v=512;t.wrap=true;t.case=0;t.color=WHITE;t.margin=[0.0;4];}
    n
}
/// One of the prefab's long buttons with another sprite and label.
fn button(template:&Node,name:&str,sprite:&str,label:&str,x:f32,y:f32,w:f32,h:f32,size:f32)->Node{
    let mut n=placed(template.clone(),name,x,y,w,h);
    n.set_sprite("",Some(sprite));n.set_text("Text",&crate::lang::ours(label));
    if let Some(t)=n.find_mut("Text").and_then(|t|t.txt.as_mut()){t.size=size;t.auto=false;}
    n
}

impl AccountUi {
    pub fn is_open(&self)->bool{self.main.is_some()}
    pub fn open(&mut self,root:&Path){self.root=root.to_owned();self.open_account();}
    pub fn poll(&mut self){
        if !self.root.as_os_str().is_empty(){crate::frontend::account_preview::ensure(&self.root);}
    }
    /// SetNamePopup's pieces at the panel's size: the blue panel, the title banner (Title
    /// `title`), a short intro, and `body`.
    fn panel(&self,source:&Node,title:&str,intro:&str,body:Vec<Node>)->Option<Node>{
        let mut root=source.clone();
        let panel=root.find_mut(PANEL)?;
        panel.rt.pos=Vec2::ZERO;panel.rt.size=SIZE;
        let take=|name:&str|panel.find(name).cloned();
        let (screen,mut banner,description)=(take("Screen")?,take("Banner")?,take("Description")?);
        banner.rt.size.x=SIZE.x+100.0;
        banner.set_text("Title",&crate::lang::ours(title));
        let mut children=vec![screen,banner,text(&description,"Intro",&crate::lang::ours(intro),0.0,-275.0,SIZE.x-260.0,150.0,58.0,2)];
        children.extend(body);
        panel.children=children;
        Some(root)
    }
    fn open_account(&mut self){
        let prefabs=self.root.join("ui/prefabs");
        let Some(source)=Node::load(&prefabs.join("SetNamePopup.json")) else{return};
        let find=|p:&str|source.find(&format!("{PANEL}/{p}")).cloned();
        let (Some(description),Some(title),Some(input),Some(ok))=(find("Description"),find("Banner/Title"),find("InputField"),find("Confirm")) else{return};
        let heading=|name:&str,value:&str,y:f32|text(&title,name,&crate::lang::ours(value),0.0,y,SIZE.x-300.0,110.0,76.0,2);
        let main=vec![
            heading("NameHeading","Player name",-440.0),
            {let mut field=placed(input.clone(),"NameBox",-300.0,-590.0,1300.0,180.0);
             // The name in the game's Luckiest Guy, as the welcome card's name field.
             if let Some(t)=field.find_mut("Text Area/Text").and_then(|n|n.txt.as_mut()){t.case=0;t.auto=false;t.size=82.0;}
             field},
            button(&ok,"SaveName","GreenBtnLong","Save",680.0,-590.0,520.0,190.0,76.0),
            heading("DataHeading","Profile data",-800.0),
            button(&ok,"Backup","BlueBtnLong","Backup",-720.0,-950.0,640.0,210.0,76.0),
            button(&ok,"Restore","BlueBtnLong","Restore",0.0,-950.0,640.0,210.0,76.0),
            button(&ok,"Reset","RedBtnLong","Reset",720.0,-950.0,640.0,210.0,76.0),
            text(&description,"Status","",0.0,-1180.0,SIZE.x-300.0,200.0,52.0,2),
            {let mut done=button(&ok,"Done","GreenBtnLong","Done",0.0,0.0,650.0,228.0,80.0);
             done.rt.amin=vec2(0.5,0.0);done.rt.amax=done.rt.amin;done.rt.pos=vec2(0.0,-66.0);done},
        ];
        let mut rows:Vec<Node>=(0..ROWS).map(|i|{
            let mut row=placed(input.clone(),&format!("Row{i}"),0.0,-440.0-i as f32*178.0,SIZE.x-360.0,158.0);
            row.children=vec![
                {let mut t=text(&description,"When","",-430.0,0.0,1100.0,140.0,62.0,1);t.rt.amin=vec2(0.5,0.5);t.rt.amax=t.rt.amin;t},
                {let mut t=text(&description,"Who","",430.0,0.0,1100.0,140.0,56.0,4);t.rt.amin=vec2(0.5,0.5);t.rt.amax=t.rt.amin;t},
            ];
            row
        }).collect();
        rows.extend([
            text(&description,"Empty",&crate::lang::ours("No backups yet. Press Backup to make one."),0.0,-620.0,SIZE.x-300.0,150.0,62.0,2),
            button(&ok,"Prev","BlueBtnLong","Newer",-640.0,-1340.0,460.0,170.0,66.0),
            text(&description,"Page","",0.0,-1340.0,500.0,120.0,58.0,2),
            button(&ok,"Next","BlueBtnLong","Older",640.0,-1340.0,460.0,170.0,66.0),
            {let mut back=button(&ok,"Back","YellowBtnLong","Back",0.0,0.0,650.0,228.0,80.0);
             back.rt.amin=vec2(0.5,0.0);back.rt.amax=back.rt.amin;back.rt.pos=vec2(0.0,-66.0);back},
        ]);
        self.main=self.panel(&source,"Profile","Your name, level, medals and Monkey Money are saved on this computer. No Ninja Kiwi account is used.",main);
        self.restore=self.panel(&source,"Restore Backup","Choose a backup to load. Your current profile is backed up first, so nothing is lost.",rows);
        self.confirm=Node::load(&prefabs.join("CommonPopup.json")).map(|mut n|{
            for p in ["Buttons/ConfirmButton/CashInfo","CashInfo","UserId","GameVersion","Cross","Tick","Spinner"]{n.set_active(&format!("{CONFIRM}/{p}"),false);}
            n.hide_named(&["Jewel"]);n
        });
        self.local_name=crate::local_profile::get(&self.root).name;
        self.status=default_status();self.focus=Focus::None;self.backdrop=None;self.view=View::Main;self.ask=None;self.page=0;
        self.opened=get_time();
        if std::env::var_os("RRBTD6_AUTOTEST").is_some(){
            // Screenshot hooks: RRBTD6_ACCOUNT_VIEW=restore | reset | restore_confirm.
            match std::env::var("RRBTD6_ACCOUNT_VIEW").as_deref(){
                Ok("restore")=>self.show_restore(),
                Ok("restore_confirm")=>{self.show_restore();if !self.backups.is_empty(){self.ask(Ask::Restore(0));}}
                Ok("reset")=>self.ask(Ask::Reset),
                _=>{}
            }
            self.opened-=1.0;
        }
    }
    fn show_restore(&mut self){
        self.backups=crate::profile_backup::folder().map(|f|crate::profile_backup::list(&f)).unwrap_or_default();
        self.page=0;self.view=View::Restore;self.opened=get_time();self.focus=Focus::None;
    }
    fn ask(&mut self,ask:Ask){
        let Some(n)=self.confirm.as_mut() else{return};
        let (title,body,yes,sprite)=match ask{
            Ask::Reset=>("Reset Profile","Reset your level, stats, Monkey Money, knowledge and medals? Your name, settings and mods are kept.\nMake a backup first if you might want them back.","Reset","RedBtnLong"),
            Ask::Restore(i)=>{
                let Some(b)=self.backups.get(i) else{return};
                n.set_text(&format!("{CONFIRM}/Body"),&format!("Load the backup from {}?\n{}, level {}. Your current profile is backed up first.",when(&b.label),b.name,b.rank));
                ("Restore Backup","","Restore","GreenBtnLong")
            }
        };
        n.set_sprite(&format!("{CONFIRM}/Buttons/ConfirmButton"),Some(sprite));
        n.set_text(&format!("{CONFIRM}/Banner/Title"),&crate::lang::ours(title));
        if !body.is_empty(){n.set_text(&format!("{CONFIRM}/Body"),&crate::lang::ours(body));}
        n.set_text(&format!("{CONFIRM}/Buttons/ConfirmButton/ConfirmText"),&crate::lang::ours(yes));
        n.set_text(&format!("{CONFIRM}/Buttons/CancelButton/CancelText"),"Cancel");
        self.ask=Some((ask,get_time()));
    }
    fn changed(&mut self){crate::frontend::account_preview::refresh_local(&self.root);self.generation+=1;}
    fn confirmed(&mut self,ask:Ask){
        match ask{
            Ask::Reset=>match crate::local_profile::reset(&self.root){
                Ok(())=>{self.changed();self.status=crate::lang::ours("Profile reset. Your name, settings and mods are kept.");}
                Err(error)=>self.status=error,
            },
            Ask::Restore(i)=>{
                let Some(b)=self.backups.get(i).cloned() else{return};
                match crate::profile_backup::restore(&self.root,&b.dir){
                    Ok(saved)=>{
                        self.changed();
                        self.local_name=crate::local_profile::get(&self.root).name;
                        self.status=format!("Restored the backup from {}. Your previous profile was saved in {}. Restart RustTD6 to apply its settings.",when(&b.label),saved.display());
                    }
                    Err(error)=>self.status=error,
                }
                self.view=View::Main;self.opened=get_time();
            }
        }
    }
    pub fn draw_account(&mut self,hud:&mut Hud,_player:Option<&str>){
        if self.main.is_none(){return;}
        let asking=self.ask.is_some();
        if self.view==View::Main && !asking {
            if is_key_pressed(KeyCode::Tab){self.focus=Focus::Name;}
            if self.focus==Focus::Name {
                let cmd=crate::text_input::command_down();
                while let Some(c)=get_char_pressed(){if !cmd && !c.is_control() && self.local_name.chars().count()<24{self.local_name.push(c);}}
                if crate::text_input::backspace_repeat(){self.local_name.pop();}
                if cmd&&is_key_pressed(KeyCode::V)
                    && let Some(value)=macroquad::miniquad::window::clipboard_get(){self.local_name=value.trim().chars().filter(|c|!c.is_control()).take(24).collect();}
            }
        }
        // The dimmed screen, then the panel scaling in with a little overshoot.
        draw_rectangle(0.0,0.0,screen_width(),screen_height(),Color::new(0.0,0.0,0.0,0.55));
        let scale=Hud::canvas_scale();let canvas=vec2(screen_width()/scale,screen_height()/scale);
        let full=R{min:Vec2::ZERO,size:canvas};
        let ease=|opened:f64|{let k=((get_time()-opened)/OPEN_SECS).clamp(0.0,1.0) as f32;let b=1.70158;(k,1.0+(b+1.0)*(k-1.0).powi(3)+b*(k-1.0).powi(2))};
        let (k,e)=ease(self.opened);
        let cursor=if self.focus==Focus::Name && get_time()%1.0<0.5{"|"}else{""};
        let name=format!("{}{}",self.local_name,cursor);
        let pages=self.backups.len().div_ceil(ROWS).max(1);
        let node=match self.view{View::Main=>self.main.as_mut(),View::Restore=>self.restore.as_mut()}.unwrap();
        if let Some(a)=node.find_mut(PANEL){a.rt.scale=vec2(e,e);}
        match self.view{
            View::Main=>{
                node.set_text(&format!("{PANEL}/NameBox/Text Area/Text"),&name);
                node.set_text(&format!("{PANEL}/Status"),&self.status);
            }
            View::Restore=>{
                for i in 0..ROWS{
                    let b=self.backups.get(self.page*ROWS+i);
                    let row=format!("{PANEL}/Row{i}");
                    node.set_active(&row,b.is_some());
                    if let Some(b)=b{
                        node.set_text(&format!("{row}/When"),&when(&b.label));
                        node.set_text(&format!("{row}/Who"),&format!("{}  ·  Level {}",b.name,b.rank));
                    }
                }
                node.set_active(&format!("{PANEL}/Empty"),self.backups.is_empty());
                for (path,on) in [("Prev",self.page>0),("Next",self.page+1<pages),("Page",pages>1)]{node.set_active(&format!("{PANEL}/{path}"),on);}
                node.set_text(&format!("{PANEL}/Page"),&format!("{} / {pages}",self.page+1));
            }
        }
        block_input(asking);
        crate::controller::curtain();
        {let mut ctx=Ctx{sprites:&mut hud.sprites,fonts:&hud.fonts,scale,canvas_h:canvas.y,clip:None};draw_tree(node,full,&mut ctx);}
        block_input(false);
        if let Some((ask,opened))=self.ask {
            let (k,e)=ease(opened);
            let Some(n)=self.confirm.as_mut() else{self.ask=None;return};
            draw_rectangle(0.0,0.0,screen_width(),screen_height(),Color::new(0.0,0.0,0.0,0.4*k));
            crate::controller::curtain();
            if let Some(a)=n.find_mut("AnimatedObject"){a.rt.scale=vec2(e,e);}
            {let mut ctx=Ctx{sprites:&mut hud.sprites,fonts:&hud.fonts,scale,canvas_h:canvas.y,clip:None};draw_tree(n,full,&mut ctx);}
            if k<1.0{return;}
            let yes=n.clicked(&format!("{CONFIRM}/Buttons/ConfirmButton"))||is_key_pressed(KeyCode::Enter);
            let no=n.clicked(&format!("{CONFIRM}/Buttons/CancelButton"))||is_key_pressed(KeyCode::Escape);
            if yes{self.ask=None;self.confirmed(ask);}else if no{self.ask=None;}
            return;
        }
        if k<1.0{return;}
        let clicked=|p:&str|node.clicked(&format!("{PANEL}/{p}"));
        let hit=match self.view{
            View::Main=>["NameBox","SaveName","Backup","Restore","Reset","Done"].into_iter().find(|p|clicked(p)),
            View::Restore=>["Row0","Row1","Row2","Row3","Row4","Prev","Next","Back"].into_iter().find(|p|clicked(p)),
        };
        if self.view==View::Main && is_mouse_button_pressed(MouseButton::Left){self.focus=if hit==Some("NameBox"){Focus::Name}else{Focus::None};}
        let enter=is_key_pressed(KeyCode::Enter)||is_key_pressed(KeyCode::KpEnter);
        let escape=is_key_pressed(KeyCode::Escape);
        if self.view==View::Main && (hit==Some("SaveName")||(self.focus==Focus::Name&&enter)){
            match crate::local_profile::rename(&self.root,&self.local_name){
                Ok(())=>{self.changed();self.status=crate::lang::ours("Name saved.");}
                Err(error)=>self.status=error,
            }
            self.focus=Focus::None;
            return;
        }
        match (self.view,hit){
            (View::Main,Some("Backup"))=>{
                self.status=match crate::profile_backup::backup(&self.root){
                    Ok(dir)=>format!("Backed up to {}",dir.display()),
                    Err(error)=>error,
                };
            }
            (View::Main,Some("Restore"))=>self.show_restore(),
            (View::Main,Some("Reset"))=>self.ask(Ask::Reset),
            (View::Main,Some("Done"))=>{self.main=None;self.backdrop=None;}
            (View::Main,None) if escape=>{self.main=None;self.backdrop=None;}
            (View::Restore,Some(row)) if row.starts_with("Row")=>{
                let i=self.page*ROWS+row[3..].parse::<usize>().unwrap_or(0);
                if i<self.backups.len(){self.ask(Ask::Restore(i));}
            }
            (View::Restore,Some("Prev"))=>self.page=self.page.saturating_sub(1),
            (View::Restore,Some("Next"))=>self.page=(self.page+1).min(pages-1),
            (View::Restore,Some("Back"))=>{self.view=View::Main;self.opened=get_time();}
            (View::Restore,None) if escape=>{self.view=View::Main;self.opened=get_time();}
            _=>{}
        }
    }
}

/// Where Backup puts its copies (shown until something else is said).
fn default_status()->String{
    crate::profile_backup::folder().map(|f|format!("Backups are saved in {}",f.display())).unwrap_or_default()
}

/// A backup folder's name ("2026-11-30 22.41.05", maybe " (2)") as a date and time to read.
fn when(label:&str)->String{
    let cut=if label.is_char_boundary(19){19}else{label.len()};
    let (stamp,extra)=label.split_at(cut.min(label.len()));
    let parts:Vec<u32>=stamp.split(['-',' ','.']).filter_map(|p|p.parse().ok()).collect();
    const MONTHS:[&str;12]=["Jan","Feb","Mar","Apr","May","Jun","Jul","Aug","Sep","Oct","Nov","Dec"];
    match parts[..]{
        [y,m,d,h,min,s] if (1..=12).contains(&m)=>format!("{d} {} {y}, {h:02}:{min:02}:{s:02}{extra}",MONTHS[m as usize-1]),
        _=>label.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn backup_folders_read_as_dates(){
        assert_eq!(super::when("2026-11-30 22.41.05"),"30 Nov 2026, 22:41:05");
        assert_eq!(super::when("2026-01-02 03.04.05 (2)"),"2 Jan 2026, 03:04:05 (2)");
        assert_eq!(super::when("My copy"),"My copy");
    }
}
