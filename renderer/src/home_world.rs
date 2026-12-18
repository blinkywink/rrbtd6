//! Continuous original home-world clips, staged off the render thread.
use crate::{anim::{AnimModel, Shaders, Staged}, render3d::Model};
use macroquad::prelude::*;
use std::{path::{Path, PathBuf}, thread::JoinHandle};

#[derive(serde::Deserialize)]
struct Entry { directory: String, path: String }
#[derive(serde::Deserialize)]
struct ButtonData {path:String,action:String,center:[f32;3],size:[f32;3],world:[f32;16]}
#[derive(serde::Deserialize)]
struct EffectData {path:String,name:String,delay:f32,position:[f32;3]}
#[derive(serde::Deserialize)]
struct TriggerData {directory:String,path:String,collider_path:String,center:[f32;3],size:[f32;3],world:[f32;16],duration:f32,no_interrupt:bool}
struct Trigger {data:TriggerData,dir:PathBuf,model:Option<AnimModel>,pending:Option<JoinHandle<Option<Staged>>>,began:Option<f64>}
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
}
struct Rotation {
    data: RotationData, parent: Mat4, inverse_rest: Mat4,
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
// (Seasonal: no animations or click boxes from there. Its static parts stay in the world model:
// its HolidaySkin objects carry meta.json "events" and show with Settings > Map Decorations
// (render3d::sync_decorations); the Race, Contested Territory, Odyssey and boss props are for
// events no setting picks, so tools/assets/export_model.py leaves them out.)
const SEASONAL:&str="MainMenuWorld/Seasonal";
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
    shaders: Option<Shaders>,
    rotations: Vec<Rotation>,
    clock: Vec<ClockHand>,
    rigid: Vec<RigidClip>,
    vegetation_pending:Option<JoinHandle<Vec<SkinData>>>,
    vegetation:Vec<SkinClip>,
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
            self.particles=Some(crate::particles::Particles::new(root));
            let triggers:Vec<TriggerData>=std::fs::read_to_string(base.join("interactions.json")).ok()
                .and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default();
            self.triggers=triggers.into_iter().map(|data| {
                world.hide_subtree(&data.path);
                let dir=base.join(&data.directory);let stage_dir=dir.clone();
                Trigger {dir,data,model:None,pending:Some(std::thread::spawn(move||AnimModel::stage(&stage_dir))),began:None}
            }).collect();
            let vegetation_file=base.join("vegetation.json");
            self.vegetation_pending=Some(std::thread::spawn(move || std::fs::read_to_string(vegetation_file).ok()
                .and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default()));
            let entries: Vec<Entry> = std::fs::read_to_string(base.join("manifest.json")).ok()
                .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
            self.buttons.retain(|b|!removed(&b.path));
            for entry in entries.into_iter().filter(|e|!removed(&e.path)) {
                world.hide_subtree(&entry.path);
                let dir: PathBuf = base.join(entry.directory);
                self.pending.push((entry.path, std::thread::spawn(move || AnimModel::stage(&dir))));
            }
            let rotations: Vec<RotationData> = std::fs::read_to_string(base.join("rotations.json")).ok()
                .and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default();
            for data in rotations {
                let parts = world.subtree_parts(&data.path).into_iter().map(|i|
                    (i,world.parts[i].vertices.iter().map(|v|v.position).collect())).collect();
                self.rotations.push(Rotation {parent:Mat4::from_cols_array(&data.parent),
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
                let mut parts=Vec::new();
                for part in data.parts {
                    let candidates=world.parts_at_path(&part.path);
                    let slot=slots.entry(part.path.clone()).or_default();
                    let mesh=candidates.get(*slot).copied();*slot+=1;
                    let Some(mesh)=mesh.filter(|i|world.parts[*i].vertices.len()==part.vertices.len()) else {continue};
                    if part.bones.len()!=part.binds.len() || part.bones.iter().any(|&b|b>=data.rig.nodes.len()) {continue;}
                    if part.vertices.len()!=part.weights.len() || part.vertices.len()!=part.indices.len() {continue;}
                    if part.weights.iter().zip(&part.indices).any(|(w,i)|w.len()>4 || w.len()!=i.len() || i.iter().any(|&i|i>=part.bones.len())) {continue;}
                    let vertices=part.vertices.into_iter().zip(part.weights).zip(part.indices).map(|((position,w),i)| {
                        let mut weights=[0.0;4];let mut indices=[0;4];
                        weights[..w.len()].copy_from_slice(&w);indices[..i.len()].copy_from_slice(&i);
                        SkinVertex {position:Vec3::from_array(position),weights,indices}
                    }).collect();
                    let matrices=vec![Mat4::IDENTITY;part.bones.len()];
                    parts.push(SkinPart {mesh,vertices,bones:part.bones,binds:part.binds.iter().map(Mat4::from_cols_array).collect(),matrices});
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
            let angle = (get_time() as f32 * data.speed).fract() * std::f32::consts::TAU;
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
        }
        for trigger in &mut self.triggers {
            if trigger.began.is_some_and(|began|get_time()-began>=trigger.data.duration as f64) {
                trigger.began=None;
                world.hide_subtree(&trigger.data.path);
            }
            if !uploaded_trigger && trigger.pending.as_ref().is_some_and(|h|h.is_finished()) {
                if let Some(staged)=trigger.pending.take().unwrap().join().ok().flatten() {
                    trigger.model=Some(AnimModel::from_staged(staged));
                    world.hide_subtree(&trigger.data.path);self.shaders.get_or_insert_with(Shaders::new);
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
            if !shown(path) {continue;}
            if self.triggers.iter().any(|t|t.began.is_some() && &t.data.path==path){continue;}
            let clip = model.idle_clip();
            model.draw(shaders, clip, time, [0.0;3], 0.0, 0.7, false, None);
        }
        for trigger in &mut self.triggers {
            if !shown(&trigger.data.path) {continue;}
            if trigger.began.is_none() && self.models.iter().any(|(p,_)|p==&trigger.data.path){continue;}
            if let Some(model)=&mut trigger.model {
                let time=trigger.began.map_or(0.0,|began|(get_time()-began) as f32);
                let clip=model.idle_clip();model.draw(shaders,clip,time,[0.0;3],0.0,0.7,false,None);
            }
        }
        if let Some(particles)=self.particles.as_mut().filter(|_|particles) {
            let right=forward.cross(Vec3::Y).normalize_or_zero();
            let up=right.cross(forward).normalize_or_zero();
            particles.draw(right,up,screen_height()/(2.0*(26.991467_f32.to_radians()*0.5).tan()*800.0),screen_height());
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
        let hit=self.triggers.iter().enumerate().filter_map(|(i,t)|ray_box(origin,direction,self.collider_world(t).inverse(),Vec3::from_array(t.data.center),Vec3::from_array(t.data.size)).map(|d|(i,d)))
            .min_by(|a,b|a.1.total_cmp(&b.1));
        let button=self.buttons.iter().filter_map(|b|ray_box(origin,direction,Mat4::from_cols_array(&b.world).inverse(),Vec3::from_array(b.center),Vec3::from_array(b.size)).map(|d|(b,d)))
            .min_by(|a,b|a.1.total_cmp(&b.1));
        if let Some((button,_))=button.filter(|(_,d)|hit.is_none_or(|(_,t)|*d<=t)) {
            self.action=Some(button.action.clone());return;
        }
        let hit=hit.map(|(i,_)|i);
        if let Some(index)=hit {
            let trigger=&mut self.triggers[index];
            if trigger.data.no_interrupt && trigger.began.is_some(){return;}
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
