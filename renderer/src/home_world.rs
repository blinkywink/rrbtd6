//! Continuous original home-world clips, staged off the render thread.
use crate::{anim::{AnimModel, Shaders, Staged}, render3d::Model};
use macroquad::prelude::*;
use std::{path::{Path, PathBuf}, thread::JoinHandle};

#[derive(serde::Deserialize)]
struct Entry { directory: String, path: String, #[serde(default)] events: Option<Vec<u8>> }
#[derive(serde::Deserialize)]
struct ButtonData {path:String,action:String,center:[f32;3],size:[f32;3],world:[f32;16]}
#[derive(serde::Deserialize)]
struct EffectData {path:String,name:String,delay:f32,position:[f32;3]}
/// A Map Decorations particle effect of the Seasonal group (export_home_event_fx.py).
#[derive(serde::Deserialize)]
struct EventFx {effect:String,pos:[f32;3],events:Vec<u8>}
/// particles tag of the playing EventFx.
const EVENT_FX_TAG:u64=u64::MAX-7;
#[derive(serde::Deserialize)]
struct TriggerData {directory:String,path:String,collider_path:String,center:[f32;3],size:[f32;3],world:[f32;16],duration:f32,no_interrupt:bool,
    /// The Seasonal group's: the Map Decorations settings that show it (export_home_interactions.py).
    #[serde(default)] events:Option<Vec<u8>>,
    /// The Seasonal group's: the click's PlayInteractableEffects (tools/assets/home_click_effects.py;
    /// the Interactive group's are effects.json's).
    #[serde(default)] effects:Vec<ClickEffect>,
    /// Whether its Animator has a controller (export_home_interactions.py). Without one only the
    /// click clip poses the rig: PlayInteractableClip.Start (VERIFIED-DECOMP @0x180be22a0) binds
    /// the clip's AnimationClipPlayable to the Animator's output without playing the graph;
    /// OnInteract (@0x180be2040) restarts the clip at 0 and plays the graph, which nothing stops,
    /// so after the clip it holds its last frame (no click clip loops).
    /// HYPOTHESIS P-POPUPFRAME0: until the first click it shows the bound clip at time 0, not the
    /// scene pose. The scene leaves the Christmas Ninja standing above the clock hut (head at
    /// y -682.8, as the Halloween one whose controller idle hides it), and the owner sees it out
    /// of sight in the game until clicked; the clip's first frame has it down. RRBTD6_NO_POPUPFRAME0:
    /// the scene pose (f97b48c86).
    #[serde(default="has_controller")] controller:bool,
    /// Another trigger has the same scene path (the Fireworks' three FirecrakerBlue / Red
    /// FireworksFirecrackers each): its one exported model can't stand for each copy at rest, so
    /// those keep the world model's scene pose.
    #[serde(skip)] shared:bool}
fn has_controller()->bool{true}
fn popup_frame0()->bool{
    static ON:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    *ON.get_or_init(||std::env::var_os("RRBTD6_NO_POPUPFRAME0").is_none())
}
impl TriggerData {
    /// Shows the world model's scene pose until its first click (no controller, see `controller`,
    /// under RRBTD6_NO_POPUPFRAME0), unless the owner keeps it out of sight at rest.
    fn rests_in_scene(&self)->bool{!self.controller && !self.hidden_at_rest() && (!popup_frame0() || self.shared)}
    /// Holds the clip's last frame after a click (no controller), unless kept out of sight at rest.
    fn holds_end(&self)->bool{!self.controller && !self.hidden_at_rest()}
    /// Owner's call (DEVIATIONS.md "Map Decorations"): the Christmas Boomerang is the snowy
    /// tree's secret; it's out of sight until the tree is clicked, then pops out and goes.
    fn hidden_at_rest(&self)->bool{HIDDEN_AT_REST.iter().any(|h|self.path.contains(h))}
}
#[derive(serde::Deserialize)]
struct ClickEffect {name:String,delay:f32,position:[f32;3]}
/// `fired`: per ClickEffect, the click (`began`) it was last spawned for.
struct Trigger {data:TriggerData,dir:PathBuf,model:Option<AnimModel>,pending:Option<JoinHandle<Option<Staged>>>,began:Option<f64>,fired:Vec<Option<f64>>}
fn ray_box(origin:Vec3,direction:Vec3,inverse:Mat4,center:Vec3,size:Vec3)->Option<f32> {
    let origin=inverse.transform_point3(origin)-center;
    let direction=inverse.transform_vector3(direction);
    let mut lo=0.0_f32;let mut hi=f32::INFINITY;
    for axis in 0..3 {
        let half=size[axis].abs()*0.5;
        if direction[axis].abs()<1e-8 {if origin[axis].abs()>half{return None;}continue;}
        let a=(-half-origin[axis])/direction[axis];let b=(half-origin[axis])/direction[axis];
        lo=lo.max(a.min(b));hi=hi.min(a.max(b));
        if lo>hi{return None;}
    }
    Some(lo)
}
/// MainMenuWorld's camera's vertical field of view at `aspect` (width / height): RatioFovSetter
/// .UpdateCamFOV (VERIFIED-DECOMP @0x1808c6990) sets ratio16_9 (21.7) for ScreenRatio.ToRatioType
/// (@0x18083d840) 1 or 3 (aspect - 14/9 > -0.01), else ratio4_3 (28.0); the scene's 26.99 only
/// for a ratio <= 0 (type 4, left alone).
pub(crate) fn home_fov_degrees(aspect:f32)->f32 {
    if aspect<=0.0 {26.991_467} else if aspect-1.555_555_6> -0.01 {21.7} else {28.0}
}
/// A Town Hall clock hand (ClockTimeAnimator, see tools/assets/export_home_clock.py).
#[derive(serde::Deserialize)]
struct ClockHandData { role: String, divisor: f32, position: [f32;3], scale: [f32;3], parent: [f32;16], rest: [f32;16], path: String }
struct ClockHand { data: ClockHandData, parent: Mat4, inverse_rest: Mat4, parts: Vec<(usize, Vec<Vec3>)> }

/// The computer's local wall-clock time (DateTime.Now): hour, minute, second.
fn local_hms() -> (u32, u32, u32) {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct SystemTime { year: u16, month: u16, dow: u16, day: u16, hour: u16, minute: u16, second: u16, ms: u16 }
        unsafe extern "system" { fn GetLocalTime(t: *mut SystemTime); }
        let mut t = SystemTime { year: 0, month: 0, dow: 0, day: 0, hour: 0, minute: 0, second: 0, ms: 0 };
        unsafe { GetLocalTime(&mut t) };
        (t.hour as u32, t.minute as u32, t.second as u32)
    }
    #[cfg(unix)]
    {
        #[repr(C)]
        struct Tm { sec: i32, min: i32, hour: i32, mday: i32, mon: i32, year: i32, wday: i32, yday: i32, isdst: i32, gmtoff: i64, zone: *const i8 }
        unsafe extern "C" { fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm; }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        let mut tm = Tm { sec: 0, min: 0, hour: 0, mday: 0, mon: 0, year: 0, wday: 0, yday: 0, isdst: 0, gmtoff: 0, zone: std::ptr::null() };
        unsafe { localtime_r(&now, &mut tm) };
        (tm.hour as u32, tm.min as u32, tm.sec as u32)
    }
    #[cfg(not(any(windows, unix)))]
    {
        let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        ((s / 3600 % 24) as u32, (s / 60 % 60) as u32, (s % 60) as u32)
    }
}

#[derive(serde::Deserialize)]
struct RotationData {
    path: String, speed: f32, axis: [f32;3], position: [f32;3], scale: [f32;3],
    parent: [f32;16], rest: [f32;16],
    /// CustomRotationSimple's min / maxStartingOffset (degrees; Start picks the starting angle).
    #[serde(default)] offset: [f32;2],
}
struct Rotation {
    data: RotationData, parent: Mat4, inverse_rest: Mat4, start: f32,
    parts: Vec<(usize, Vec<Vec3>)>,
}
#[derive(serde::Deserialize)]
pub(crate) struct Channels { pub(crate) attribute: u32, pub(crate) curves: Vec<Vec<[f32;5]>>,
    /// Map motion's material curves (attribute 7): the property and its component (0-3 r g b a, -1 a float).
    #[serde(default)] pub(crate) prop: Option<String>, #[serde(default)] pub(crate) comp: i32 }
#[derive(serde::Deserialize)]
pub(crate) struct RigidNodeData {
    pub(crate) path:String, pub(crate) parent:Option<usize>, pub(crate) position:[f32;3], pub(crate) rotation:[f32;4], pub(crate) scale:[f32;3],
    pub(crate) rest:[f32;16], pub(crate) channels:Vec<Channels>,
}
#[derive(serde::Deserialize)]
pub(crate) struct RigidData {pub(crate) nodes:Vec<RigidNodeData>,pub(crate) parent:[f32;16],pub(crate) start:f32,pub(crate) stop:f32,pub(crate) looped:bool,pub(crate) speed:f32}
struct RigidClip {
    data:RigidData, parent:Mat4, worlds:Vec<Mat4>, inverse_rest:Vec<Mat4>,
    parts:Vec<Vec<(usize,Vec<Vec3>)>>,
}
#[derive(serde::Deserialize)]
pub(crate) struct SkinPartData {pub(crate) path:String,pub(crate) vertices:Vec<[f32;3]>,pub(crate) weights:Vec<Vec<f32>>,pub(crate) indices:Vec<Vec<usize>>,pub(crate) bones:Vec<usize>,pub(crate) binds:Vec<[f32;16]>,
    /// Map motion: which model part at `path` (export_map_motion.py), as several renderers can share a path.
    #[serde(default)] pub(crate) slot:Option<usize>}
#[derive(serde::Deserialize)]
pub(crate) struct SkinData {pub(crate) rig:RigidData,pub(crate) parts:Vec<SkinPartData>,pub(crate) random_start:bool,pub(crate) speed_range:Option<[f32;2]>,
    /// Map motion: the enclosing rig and node whose world this nested rig's root hangs from.
    #[serde(default)] pub(crate) within:Option<[usize;2]>}
pub(crate) struct SkinVertex {pub(crate) position:Vec3,pub(crate) weights:[f32;4],pub(crate) indices:[usize;4]}
struct SkinPart {mesh:usize,vertices:Vec<SkinVertex>,bones:Vec<usize>,binds:Vec<Mat4>,matrices:Vec<Mat4>}
struct SkinClip {rig:RigidData,parent:Mat4,worlds:Vec<Mat4>,parts:Vec<SkinPart>,speed:f32,phase:f32}
pub(crate) fn local_pose(node:&RigidNodeData,time:f32)->Mat4 {
    let mut position=node.position;let mut scale=node.scale;let mut rotation=node.rotation;
    for channels in &node.channels {
        match channels.attribute {
            1=>for (v,c) in position.iter_mut().zip(&channels.curves){if let Some(x)=sample(c,time){*v=x;}},
            2=>for (v,c) in rotation.iter_mut().zip(&channels.curves){if let Some(x)=sample(c,time){*v=x;}},
            3=>for (v,c) in scale.iter_mut().zip(&channels.curves){if let Some(x)=sample(c,time){*v=x;}},
            4=>{
                let mut e=[0.0;3];
                for (v,c) in e.iter_mut().zip(&channels.curves){*v=sample(c,time).unwrap_or(0.0).to_radians();}
                // Unity's euler order: z, then x, then y about the parent axes (qy * qx * qz, as
                // export_animated.py's euler_quat); glam's ZXY is qz * qx * qy.
                rotation=Quat::from_euler(EulerRot::YXZ,e[1],e[0],e[2]).to_array();
            }
            _=>{}
        }
    }
    Mat4::from_scale_rotation_translation(Vec3::from_array(scale),Quat::from_array(rotation).normalize(),Vec3::from_array(position))
}
pub(crate) fn skin_position(vertex:&SkinVertex,matrices:&[Mat4])->Vec3 {
    let mut position=Vec3::ZERO;
    for k in 0..4 {
        if vertex.weights[k]!=0.0 {position+=matrices[vertex.indices[k]].transform_point3(vertex.position)*vertex.weights[k];}
    }
    position
}
pub(crate) fn sample(keys:&[[f32;5]], time:f32) -> Option<f32> {
    let key=keys.iter().rev().find(|k|k[0]<=time).or_else(||keys.first())?;
    let dt=(time-key[0]).max(0.0);
    Some(((key[1]*dt+key[2])*dt+key[3])*dt+key[4])
}
/// Home island objects removed by user request (DEVIATIONS.md): daily chest, Patch's quests,
/// the tower gift box and the events / co-op event monkeys. Hidden, with no model, click box or page.
// (Seasonal: no buttons or base-manifest clips from there; its click animations and idle loops come
// with "events" from interactions.json / event_manifest.json. Its static parts stay in the world model:
// its HolidaySkin objects carry meta.json "events" and show with Settings > Map Decorations
// (render3d::sync_decorations); the Race, Contested Territory, Odyssey and boss props are for
// events no setting picks, so tools/assets/export_model.py leaves them out.)
const SEASONAL:&str="MainMenuWorld/Seasonal";
/// Seasonal click animations drawn only while playing (not at rest).
const HIDDEN_AT_REST:[&str;1]=["Christmas/PineTreeVariationSnow (3)/BoomerangPopUpChristmas"];
const REMOVED:[&str;5]=["MainMenuWorld/Interactive/DailyChest ","MainMenuWorld/Interactive/PatchQuestMonkeyGroup",
    "MainMenuWorld/Interactive/GiftBox","MainMenuWorld/Interactive/QuestMonkey",SEASONAL];
fn removed(path:&str)->bool{REMOVED.iter().any(|r|path.starts_with(r))}

#[derive(Default)]
pub(super) struct HomeMotion {
    started: bool,
    pending: Vec<(String, JoinHandle<Option<Staged>>)>,
    models: Vec<(String,AnimModel)>,
    triggers:Vec<Trigger>,
    buttons:Vec<ButtonData>,
    action:Option<String>,
    effects:Vec<EffectData>,
    effect_times:Vec<Option<f64>>,
    particles:Option<crate::particles::Particles>,
    debug_clicked:bool,
    debug_frames:u32,
    shaders: Option<Shaders>,
    rotations: Vec<Rotation>,
    clock: Vec<ClockHand>,
    rigid: Vec<RigidClip>,
    vegetation_pending:Option<JoinHandle<Vec<SkinData>>>,
    vegetation:Vec<SkinClip>,
    /// Animated models' and click animations' scene paths that Map Decorations swaps out (a
    /// SwapEventObject destroys the scene object: render3d::Model::decoration_off_under), and the
    /// event they were worked out for.
    event_off:std::collections::HashSet<String>,
    event_seen:Option<u8>,
    event_fx:Vec<EventFx>,
    /// The Seasonal group's animated models and click animations: the settings that show each.
    event_only:std::collections::HashMap<String,Vec<u8>>,
}
impl HomeMotion {
    pub(super) fn preparing(&self)->bool{
        !self.started || !self.pending.is_empty() || self.vegetation_pending.is_some()
            || self.triggers.iter().any(|t|t.pending.is_some())
    }
    pub(super) fn update(&mut self, root: &Path, world: &mut Model) {
        if !self.started {
            self.started = true;
            for path in REMOVED.into_iter().filter(|p|*p!=SEASONAL) {world.hide_subtree(path);}
            world.hide_subtree("MainMenuWorld/Interactive/DigitalContent");
            let base = root.join("models/mainmenu_anim");
            self.buttons=std::fs::read_to_string(base.join("buttons.json")).ok()
                .and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default();
            for button in &self.buttons {
                if button.action=="gift"{world.hide_subtree(&button.path);}
            }
            self.buttons.retain(|b|b.action!="tv" && b.action!="gift");
            self.effects=std::fs::read_to_string(base.join("effects.json")).ok()
                .and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default();
            self.effect_times=vec![None;self.effects.len()];
            self.event_fx=std::fs::read_to_string(base.join("event_fx.json")).ok()
                .and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default();
            self.particles=Some(crate::particles::Particles::new(root));
            let mut triggers:Vec<TriggerData>=std::fs::read_to_string(base.join("interactions.json")).ok()
                .and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default();
            let paths:Vec<String>=triggers.iter().map(|t|t.path.clone()).collect();
            for t in &mut triggers {t.shared=paths.iter().filter(|p|**p==t.path).count()>1;}
            self.triggers=triggers.into_iter().map(|data| {
                if !data.rests_in_scene() {world.hide_subtree(&data.path);}
                let dir=base.join(&data.directory);let stage_dir=dir.clone();
                Trigger {dir,fired:vec![None;data.effects.len()],data,model:None,pending:Some(std::thread::spawn(move||AnimModel::stage(&stage_dir))),began:None}
            }).collect();
            let vegetation_file=base.join("vegetation.json");
            self.vegetation_pending=Some(std::thread::spawn(move || std::fs::read_to_string(vegetation_file).ok()
                .and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default()));
            let entries: Vec<Entry> = std::fs::read_to_string(base.join("manifest.json")).ok()
                .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
            self.buttons.retain(|b|!removed(&b.path));
            // (The Seasonal group's idle loops: event_manifest.json, removed objects left out.)
            let event_entries: Vec<Entry> = std::fs::read_to_string(base.join("event_manifest.json")).ok()
                .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
            for trigger in &self.triggers {
                if let Some(events)=&trigger.data.events {self.event_only.insert(trigger.data.path.clone(),events.clone());}
            }
            for entry in entries.into_iter().filter(|e|!removed(&e.path)).chain(event_entries) {
                if let Some(events)=&entry.events {self.event_only.insert(entry.path.clone(),events.clone());}
                world.hide_subtree(&entry.path);
                let dir: PathBuf = base.join(entry.directory);
                self.pending.push((entry.path, std::thread::spawn(move || AnimModel::stage(&dir))));
            }
            let rotations: Vec<RotationData> = std::fs::read_to_string(base.join("rotations.json")).ok()
                .and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default();
            for data in rotations {
                let parts = world.subtree_parts(&data.path).into_iter().map(|i|
                    (i,world.parts[i].vertices.iter().map(|v|v.position).collect())).collect();
                let start=if data.offset[1]>data.offset[0] {macroquad::rand::gen_range(data.offset[0],data.offset[1])} else {data.offset[0]};
                self.rotations.push(Rotation {parent:Mat4::from_cols_array(&data.parent),start,
                    inverse_rest:Mat4::from_cols_array(&data.rest).inverse(),data,parts});
            }
            let hands: Vec<ClockHandData> = std::fs::read_to_string(base.join("clock.json")).ok()
                .and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default();
            for data in hands {
                let parts = world.subtree_parts(&data.path).into_iter().map(|i|
                    (i,world.parts[i].vertices.iter().map(|v|v.position).collect())).collect();
                self.clock.push(ClockHand {parent:Mat4::from_cols_array(&data.parent),
                    inverse_rest:Mat4::from_cols_array(&data.rest).inverse(),data,parts});
            }
            let clips: Vec<RigidData> = std::fs::read_to_string(base.join("rigid_clips.json")).ok()
                .and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default();
            for data in clips {
                let inverse_rest=data.nodes.iter().map(|n|Mat4::from_cols_array(&n.rest).inverse()).collect();
                let parts=data.nodes.iter().map(|n|world.parts_at_path(&n.path).into_iter().map(|i|
                    (i,world.parts[i].vertices.iter().map(|v|v.position).collect())).collect()).collect();
                self.rigid.push(RigidClip {worlds:vec![Mat4::IDENTITY;data.nodes.len()],
                    parent:Mat4::from_cols_array(&data.parent),inverse_rest,parts,data});
            }
        }
        if self.vegetation_pending.as_ref().is_some_and(|h|h.is_finished()) {
            let entries=self.vegetation_pending.take().unwrap().join().unwrap_or_default();
            for data in entries {
                let mut slots=std::collections::HashMap::<String,usize>::new();
                let mut per_path=std::collections::HashMap::<String,usize>::new();
                for part in &data.parts {*per_path.entry(part.path.clone()).or_default()+=1;}
                let mut parts=Vec::new();
                for part in data.parts {
                    let candidates=world.parts_at_path(&part.path);
                    let slot=slots.entry(part.path.clone()).or_default();
                    let at=*slot;*slot+=1;
                    let n=per_path[&part.path];
                    if part.bones.len()!=part.binds.len() || part.bones.iter().any(|&b|b>=data.rig.nodes.len()) {continue;}
                    if part.vertices.len()!=part.weights.len() || part.vertices.len()!=part.indices.len() {continue;}
                    if part.weights.iter().zip(&part.indices).any(|(w,i)|w.len()>4 || w.len()!=i.len() || i.iter().any(|&i|i>=part.bones.len())) {continue;}
                    // Every Map Decorations copy of the mesh too: SwapEventTexture's materials are
                    // more world parts at the same path after the first set (export_model.py's
                    // variants), and the renderer sways whichever shows (the Halloween and
                    // Fireworks palms stood still).
                    let meshes:Vec<usize>=candidates.iter().copied().skip(at).step_by(n)
                        .filter(|i|world.parts[*i].vertices.len()==part.vertices.len()).collect();
                    if meshes.is_empty() {continue;}
                    let vertices:Vec<SkinVertex>=part.vertices.into_iter().zip(part.weights).zip(part.indices).map(|((position,w),i)| {
                        let mut weights=[0.0;4];let mut indices=[0;4];
                        weights[..w.len()].copy_from_slice(&w);indices[..i.len()].copy_from_slice(&i);
                        SkinVertex {position:Vec3::from_array(position),weights,indices}
                    }).collect();
                    let binds:Vec<Mat4>=part.binds.iter().map(Mat4::from_cols_array).collect();
                    for mesh in meshes {
                        let vertices=vertices.iter().map(|v|SkinVertex {position:v.position,weights:v.weights,indices:v.indices}).collect();
                        parts.push(SkinPart {mesh,vertices,bones:part.bones.clone(),binds:binds.clone(),matrices:vec![Mat4::IDENTITY;part.bones.len()]});
                    }
                }
                let speed=data.speed_range.map_or(data.rig.speed,|[lo,hi]|macroquad::rand::gen_range(lo,hi));
                let phase=if data.random_start {macroquad::rand::gen_range(0.0,(data.rig.stop-data.rig.start).max(0.0001))} else {0.0};
                self.vegetation.push(SkinClip {parent:Mat4::from_cols_array(&data.rig.parent),worlds:vec![Mat4::IDENTITY;data.rig.nodes.len()],rig:data.rig,parts,speed,phase});
            }
            if std::env::var_os("RRBTD6_TIMING").is_some() {
                eprintln!("home: {} vegetation clips, {} mesh parts, {} skinned vertices",self.vegetation.len(),
                    self.vegetation.iter().map(|c|c.parts.len()).sum::<usize>(),
                    self.vegetation.iter().flat_map(|c|&c.parts).map(|p|p.vertices.len()).sum::<usize>());
            }
        }
        let reflection = Mat4::from_scale(vec3(1.0,1.0,-1.0));
        for clip in &mut self.rigid {
            let duration=(clip.data.stop-clip.data.start).max(0.0001);
            let elapsed=get_time() as f32*clip.data.speed;
            let time=clip.data.start+if clip.data.looped {elapsed.rem_euclid(duration)} else {elapsed.min(duration)};
            for (i,node) in clip.data.nodes.iter().enumerate() {
                let local=local_pose(node,time);
                clip.worlds[i]=node.parent.and_then(|p|clip.worlds.get(p).copied()).unwrap_or(clip.parent)*local;
                let matrix=reflection*clip.worlds[i]*clip.inverse_rest[i]*reflection;
                for (part,original) in &clip.parts[i] {
                    for (vertex,position) in world.parts[*part].vertices.iter_mut().zip(original) {
                        vertex.position=matrix.transform_point3(*position);
                    }
                }
            }
        }
        for clip in &mut self.vegetation {
            let duration=(clip.rig.stop-clip.rig.start).max(0.0001);
            let elapsed=get_time() as f32*clip.speed+clip.phase;
            let time=clip.rig.start+if clip.rig.looped {elapsed.rem_euclid(duration)}else{elapsed.min(duration)};
            for (i,node) in clip.rig.nodes.iter().enumerate() {
                clip.worlds[i]=node.parent.and_then(|p|clip.worlds.get(p).copied()).unwrap_or(clip.parent)*local_pose(node,time);
            }
            for part in &mut clip.parts {
                for (i,matrix) in part.matrices.iter_mut().enumerate(){*matrix=reflection*clip.worlds[part.bones[i]]*part.binds[i];}
                for (vertex,source) in world.parts[part.mesh].vertices.iter_mut().zip(&part.vertices){vertex.position=skin_position(source,&part.matrices);}
            }
        }
        for rotation in &self.rotations {
            let data = &rotation.data;
            let angle = (get_time() as f32 * data.speed).fract() * std::f32::consts::TAU + rotation.start.to_radians();
            let local = Mat4::from_scale_rotation_translation(Vec3::from_array(data.scale),
                Quat::from_axis_angle(Vec3::from_array(data.axis).normalize(),angle),Vec3::from_array(data.position));
            let matrix = reflection * rotation.parent * local * rotation.inverse_rest * reflection;
            for (i,original) in &rotation.parts {
                for (vertex,position) in world.parts[*i].vertices.iter_mut().zip(original) {
                    vertex.position=matrix.transform_point3(*position);
                }
            }
        }
        // ClockTimeAnimator.Update (VERIFIED-DECOMP @0x1804e0dc0): each hand's localRotation =
        // Euler(0, 0, -(part / whole x 360)) from DateTime.Now: hour % 12 of 12 (whole hours
        // only), minute of 60, second of 60.
        if !self.clock.is_empty() {
            let (h, m, sec) = local_hms();
            for hand in &self.clock {
                let data = &hand.data;
                let part = match data.role.as_str() { "hourHand" => (h % 12) as f32, "minuteHand" => m as f32, _ => sec as f32 };
                let z = -(part / data.divisor * 360.0);
                let local = Mat4::from_scale_rotation_translation(Vec3::from_array(data.scale),
                    Quat::from_axis_angle(Vec3::Z, z.to_radians()), Vec3::from_array(data.position));
                let matrix = reflection * hand.parent * local * hand.inverse_rest * reflection;
                for (i,original) in &hand.parts {
                    for (vertex,position) in world.parts[*i].vertices.iter_mut().zip(original) {
                        vertex.position=matrix.transform_point3(*position);
                    }
                }
            }
        }
        if self.event_seen!=Some(world.decoration_event()) {
            self.event_seen=Some(world.decoration_event());
            self.event_off=self.models.iter().map(|(p,_)|p).chain(self.pending.iter().map(|(p,_)|p))
                .chain(self.triggers.iter().map(|t|&t.data.path))
                .filter(|p|world.decoration_off_under(p)
                    || self.event_only.get(*p).is_some_and(|e|!e.contains(&world.decoration_event()))).cloned().collect();
            if std::env::var_os("RRBTD6_TIMING").is_some() {
                eprintln!("home: event {} hides {:?}",world.decoration_event(),self.event_off);
            }
            if let Some(particles)=&mut self.particles {
                particles.kill(EVENT_FX_TAG);
                for fx in self.event_fx.iter().filter(|f|f.events.contains(&world.decoration_event())) {
                    particles.spawn_scene_tagged(&fx.effect,fx.pos,EVENT_FX_TAG);
                }
            }
        }
        let mut uploaded_trigger=false;
        if let Some(particles)=&mut self.particles {
            particles.update(get_frame_time().min(0.1));
            for (effect,last) in self.effects.iter().zip(&mut self.effect_times) {
                if let Some(began)=self.triggers.iter().find(|t|t.data.path==effect.path).and_then(|t|t.began) {
                    if *last!=Some(began) && get_time()-began>=effect.delay as f64 {
                        particles.spawn(&effect.name,effect.position,1.0);*last=Some(began);
                    }
                }
            }
            // PlayInteractableEffect.Update (VERIFIED-DECOMP @0x180be26c0): `delay` seconds into the click.
            for trigger in &mut self.triggers {
                let Some(began)=trigger.began else {continue};
                for (effect,last) in trigger.data.effects.iter().zip(&mut trigger.fired) {
                    if *last!=Some(began) && get_time()-began>=effect.delay as f64 {
                        particles.spawn(&effect.name,effect.position,1.0);*last=Some(began);
                    }
                }
            }
        }
        for trigger in &mut self.triggers {
            if !trigger.data.holds_end() && trigger.began.is_some_and(|began|get_time()-began>=trigger.data.duration as f64) {
                trigger.began=None;
                world.hide_subtree(&trigger.data.path);
            }
            if !uploaded_trigger && trigger.pending.as_ref().is_some_and(|h|h.is_finished()) {
                if let Some(staged)=trigger.pending.take().unwrap().join().ok().flatten() {
                    trigger.model=Some(AnimModel::from_staged(staged));
                    if !trigger.data.rests_in_scene() || trigger.began.is_some() {world.hide_subtree(&trigger.data.path);}
                    self.shaders.get_or_insert_with(Shaders::new);
                    uploaded_trigger=true;
                }
            }
            if trigger.began.is_some(){world.hide_subtree(&trigger.data.path);}
        }
        // Never block on unfinished I/O / PNG decode; upload at most one ready model per frame.
        if let Some(index) = self.pending.iter().position(|(_, h)| h.is_finished()).filter(|_|!uploaded_trigger) {
            let (path, handle) = self.pending.swap_remove(index);
            if let Some(staged) = handle.join().ok().flatten() {
                if world.hide_subtree(&path) {
                    self.models.push((path,AnimModel::from_staged(staged)));
                    self.shaders.get_or_insert_with(Shaders::new);
                }
            }
        }
    }
    pub(super) fn draw(&mut self, forward: Vec3) {
        self.draw_where(forward, get_time() as f32, &|_| true, true);
    }
    /// At idle-clip time `time`, only the animated models whose scene path `shown` accepts.
    pub(super) fn draw_where(&mut self, forward: Vec3, time: f32, shown: &dyn Fn(&str) -> bool, particles: bool) {
        let Some(shaders) = &mut self.shaders else { return };
        shaders.forward = forward;
        for (path,model) in &mut self.models {
            if !shown(path) || self.event_off.contains(path) {continue;}
            if self.triggers.iter().any(|t|t.began.is_some() && &t.data.path==path){continue;}
            let clip = model.idle_clip();
            model.draw(shaders, clip, time, [0.0;3], 0.0, 0.7, false, None);
        }
        for trigger in &mut self.triggers {
            if !shown(&trigger.data.path) || self.event_off.contains(&trigger.data.path) {continue;}
            if trigger.began.is_none() && self.models.iter().any(|(p,_)|p==&trigger.data.path){continue;}
            // (No controller: the click clip at time 0 until the first click, P-POPUPFRAME0.)
            if trigger.began.is_none() && (trigger.data.rests_in_scene() || trigger.data.hidden_at_rest()) {continue;}
            if let Some(model)=&mut trigger.model {
                let time=trigger.began.map_or(0.0,|began|(get_time()-began) as f32);
                let clip=model.idle_clip();model.draw(shaders,clip,time,[0.0;3],0.0,0.7,false,None);
            }
        }
        if let Some(particles)=self.particles.as_mut().filter(|_|particles) {
            let right=forward.cross(Vec3::Y).normalize_or_zero();
            let up=right.cross(forward).normalize_or_zero();
            let fov=home_fov_degrees(screen_width()/screen_height().max(1.0)).to_radians();
            particles.draw(right,up,screen_height()/(2.0*(fov*0.5).tan()*800.0),screen_height());
        }
    }
    fn collider_world(&self,trigger:&Trigger)->Mat4 {
        for clip in &self.vegetation {
            if let Some(index)=clip.rig.nodes.iter().position(|n|n.path==trigger.data.collider_path){return clip.worlds[index];}
        }
        Mat4::from_cols_array(&trigger.data.world)
    }
    pub(super) fn interact(&mut self,pointer:Vec2,vp:Mat4,world:&mut Model) {
        let inverse=vp.inverse();let ndc=vec2(pointer.x/screen_width()*2.0-1.0,1.0-pointer.y/screen_height()*2.0);
        let reflect=vec3(1.0,1.0,-1.0);
        let origin=inverse.project_point3(vec3(ndc.x,ndc.y,-1.0))*reflect;
        let far=inverse.project_point3(vec3(ndc.x,ndc.y,1.0))*reflect;
        let direction=(far-origin).normalize();
        let hit=self.triggers.iter().enumerate().filter(|(_,t)|!self.event_off.contains(&t.data.path)).filter_map(|(i,t)|ray_box(origin,direction,self.collider_world(t).inverse(),Vec3::from_array(t.data.center),Vec3::from_array(t.data.size)).map(|d|(i,d)))
            .min_by(|a,b|a.1.total_cmp(&b.1));
        let button=self.buttons.iter().filter_map(|b|ray_box(origin,direction,Mat4::from_cols_array(&b.world).inverse(),Vec3::from_array(b.center),Vec3::from_array(b.size)).map(|d|(b,d)))
            .min_by(|a,b|a.1.total_cmp(&b.1));
        if let Some((button,_))=button.filter(|(_,d)|hit.is_none_or(|(_,t)|*d<=t)) {
            self.action=Some(button.action.clone());return;
        }
        let hit=hit.map(|(i,_)|i);
        if let Some(index)=hit {
            let trigger=&mut self.triggers[index];
            if trigger.data.no_interrupt && trigger.began.is_some_and(|began|get_time()-began<trigger.data.duration as f64){return;}
            if trigger.pending.is_some(){trigger.began=Some(get_time());return;}
            if trigger.model.is_some(){trigger.began=Some(get_time());world.hide_subtree(&trigger.data.path);}
            else{let dir=trigger.dir.clone();trigger.pending=Some(std::thread::spawn(move||AnimModel::stage(&dir)));}
            if std::env::var_os("RRBTD6_TIMING").is_some(){eprintln!("home: activate {}",trigger.data.collider_path);}
        }
    }
    pub(super) fn take_action(&mut self)->Option<String>{self.action.take()}
    pub(super) fn debug_interact(&mut self,vp:Mat4,world:&mut Model) {
        if self.debug_clicked{return;}
        let Ok(name)=std::env::var("RRBTD6_HOME_INTERACT") else{return};
        // (Screenshots: RRBTD6_HOME_INTERACT_FRAME=<n> under RRBTD6_AUTOTEST clicks at the n-th
        // main-menu frame instead of the first, once the click models are loaded.)
        if std::env::var_os("RRBTD6_AUTOTEST").is_some()
            && let Some(frame)=std::env::var("RRBTD6_HOME_INTERACT_FRAME").ok().and_then(|v|v.parse::<u32>().ok()) {
            self.debug_frames+=1;
            if self.debug_frames<frame {return;}
        }
        if let Some(button)=self.buttons.iter().find(|b|b.path.contains(&name)) {
            let point=Mat4::from_cols_array(&button.world).transform_point3(Vec3::from_array(button.center))*vec3(1.0,1.0,-1.0);
            let ndc=vp.project_point3(point);
            self.debug_clicked=true;
            self.interact(vec2((ndc.x+1.0)*0.5*screen_width(),(1.0-ndc.y)*0.5*screen_height()),vp,world);return;
        }
        let Some(trigger)=self.triggers.iter().find(|t|t.data.collider_path.contains(&name))else{return};
        let point=self.collider_world(trigger).transform_point3(Vec3::from_array(trigger.data.center))*vec3(1.0,1.0,-1.0);
        let ndc=vp.project_point3(point);let pointer=vec2((ndc.x+1.0)*0.5*screen_width(),(1.0-ndc.y)*0.5*screen_height());
        self.debug_clicked=true;self.interact(pointer,vp,world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn home_fov_follows_ratio_fov_setter() {
        assert_eq!(home_fov_degrees(16.0/9.0),21.7);
        assert_eq!(home_fov_degrees(16.0/10.0),21.7);
        assert_eq!(home_fov_degrees(14.0/9.0),21.7);
        assert_eq!(home_fov_degrees(21.0/9.0),21.7);
        assert_eq!(home_fov_degrees(3.0/2.0),28.0);
        assert_eq!(home_fov_degrees(4.0/3.0),28.0);
        assert_eq!(home_fov_degrees(0.0),26.991_467);
    }
    #[test]
    fn native_box_hit_handles_rotated_scaled_colliders_and_parallel_misses() {
        let world=Mat4::from_scale_rotation_translation(vec3(2.0,1.0,3.0),Quat::from_rotation_y(0.6),vec3(10.0,0.0,20.0));
        let origin=world.transform_point3(vec3(0.0,0.0,-5.0));
        let direction=world.transform_vector3(Vec3::Z);
        assert!((ray_box(origin,direction,world.inverse(),Vec3::ZERO,Vec3::splat(2.0)).unwrap()-4.0).abs()<0.0001);
        assert!(ray_box(vec3(3.0,0.0,-5.0),Vec3::Z,Mat4::IDENTITY,Vec3::ZERO,Vec3::splat(2.0)).is_none());
        assert!(ray_box(vec3(0.0,0.0,5.0),Vec3::Z,Mat4::IDENTITY,Vec3::ZERO,Vec3::splat(2.0)).is_none());
    }
    #[test]
    fn bind_pose_and_weighted_bones_preserve_the_original_coordinate_system() {
        let rest=Mat4::from_scale_rotation_translation(vec3(2.0,3.0,0.5),Quat::from_rotation_y(0.7),vec3(12.0,4.0,8.0));
        let reflection=Mat4::from_scale(vec3(1.0,1.0,-1.0));
        let vertex=SkinVertex {position:vec3(1.0,2.0,3.0),weights:[0.25,0.75,0.0,0.0],indices:[0,1,0,0]};
        let rest_skin=reflection*rest*rest.inverse();
        let translated=reflection*Mat4::from_translation(vec3(8.0,0.0,0.0))*rest*rest.inverse();
        assert!(skin_position(&vertex,&[rest_skin,rest_skin]).abs_diff_eq(vec3(1.0,2.0,-3.0),0.0001));
        assert!(skin_position(&vertex,&[rest_skin,translated]).abs_diff_eq(vec3(7.0,2.0,-3.0),0.0001));
    }
}
