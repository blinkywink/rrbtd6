//! Ninja Kiwi community custom maps (Map Editor documents): the document's paths and areas
//! turned into the map data the simulation plays, as BTD6 58.2 builds them. Every rule here is
//! from the 58.2 decompile; docs/dev/research/custom-maps.md has the addresses and the reasoning.
//!
//! Frames: the game evaluates the splines in Unity ground space, a node (x, y) at (x, 0, -y)
//! (PathNode.get_Position @0x1814c6fc0); Vector3.ToSimulationSpace then gives sim (x, -z). Our
//! map data stores (x, -sim.y) (tools/assets/export_map.py), which is the Unity (x, z) itself.
use serde::Deserialize;
use serde_json::{json, Value};

/// `"x,y,z"` (ContentBrowser vectors are written as comma strings), parsed as C# float.Parse does:
/// each component rounded once to f32.
fn vec3(s: &str) -> [f32; 3] {
    let mut v = [0f32; 3];
    for (i, p) in s.split(',').take(3).enumerate() {
        v[i] = p.trim().parse().unwrap_or(0.0);
    }
    v
}
fn de_vec3<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[f32; 3], D::Error> {
    let v = Value::deserialize(d)?;
    Ok(match &v {
        Value::String(s) => vec3(s),
        Value::Object(o) => ["x", "y", "z"].map(|k| o.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32),
        _ => [0.0; 3],
    })
}
fn one() -> f32 { 1.0 }

/// ContentBrowser.PathNode (also the areas' nodes).
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PathNode {
    #[serde(deserialize_with = "de_vec3")]
    pub position: [f32; 3],
    #[serde(deserialize_with = "de_vec3", default)]
    pub left_tangent: [f32; 3],
    #[serde(deserialize_with = "de_vec3", default)]
    pub right_tangent: [f32; 3],
    #[serde(default)]
    pub is_exit_node: bool,
    #[serde(default)]
    pub invul_moabs: bool,
    #[serde(default)]
    pub invul_bloons: bool,
    #[serde(default = "one")]
    pub scale_moabs_state: f32,
    #[serde(default = "one")]
    pub scale_bloons_state: f32,
    #[serde(default = "one")]
    pub speed_scale_state: f32,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PathData {
    /// MapEditorPathData.OnDeserializedMethod @0x1814a7e30: missing -> 1.
    #[serde(default = "one_i32")]
    pub path_width: i32,
    #[serde(default)]
    pub nodes: Vec<PathNode>,
    #[serde(default)]
    pub texture_id: i32,
    #[serde(default)]
    pub layer: i32,
    #[serde(default)]
    pub order_in_layer: i32,
    /// MapEditorPathData.pathEnabledSequence: per round slot, whether this path spawns.
    #[serde(rename = "pathEnabledSequence", default)]
    pub enabled_sequence: Option<Vec<bool>>,
}
fn one_i32() -> i32 { 1 }

/// MapEditorSettingsData.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct EditorSettings {
    #[serde(default)]
    pub total_path_pattern_sequences: i32,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct AreaKind {
    #[serde(default)]
    pub area_type: i32,
    #[serde(default)]
    pub is_tower_placement_blocking_only: bool,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AreaData {
    #[serde(default)]
    pub area: AreaKind,
    #[serde(default)]
    pub nodes: Vec<PathNode>,
    #[serde(default)]
    pub texture_id: i32,
    #[serde(default)]
    pub layer: i32,
    #[serde(default)]
    pub order_in_layer: i32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Positional {
    #[serde(deserialize_with = "de_vec3")]
    pub position: [f32; 3],
    #[serde(deserialize_with = "de_vec3", default)]
    pub rotation: [f32; 3],
    #[serde(default = "one")]
    pub scale: f32,
    #[serde(default, rename = "heightOffset")]
    pub height_offset: f32,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PropData {
    pub id: i32,
    pub positional_data: Positional,
    #[serde(default)]
    pub disable_placement_on_load: bool,
    #[serde(default)]
    pub is_animator_enabled: bool,
    #[serde(default)]
    pub is_sight_and_placement_blocking_disabled: bool,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StampData {
    pub id: i32,
    pub positional_data: Positional,
    #[serde(default)]
    pub stamp_layer: i32,
    #[serde(default)]
    pub layer: i32,
    #[serde(default)]
    pub order_in_layer: i32,
}

/// ContentBrowser.CustomMapModel.
#[derive(Deserialize, Clone, Debug)]
pub struct CustomMap {
    #[serde(rename = "baseMapTextureId", default = "minus_one")]
    pub base_texture: i32,
    #[serde(rename = "PathData", default)]
    pub paths: Vec<PathData>,
    #[serde(rename = "AreaData", default)]
    pub areas: Vec<AreaData>,
    #[serde(rename = "PropData", default)]
    pub props: Vec<PropData>,
    #[serde(rename = "StampData", default)]
    pub stamps: Vec<StampData>,
    #[serde(rename = "TowerData", default)]
    pub towers: Vec<Value>,
    #[serde(rename = "PowerData", default)]
    pub powers: Vec<Value>,
    #[serde(rename = "musicTrack", default)]
    pub music: Option<Value>,
    #[serde(rename = "MapEditorSettingsData", default)]
    pub settings: Option<EditorSettings>,
}
fn minus_one() -> i32 { -1 }

// ---------------------------------------------------------------------------------------------
// SplineUtils (Models.MapEditorBehaviors), in Unity space, f32 with the game's operation order.

type V3 = [f32; 3];

/// Vector3.Distance / Magnitude: (float)Math.Sqrt((double)((dy*dy + dx*dx) + dz*dz)) (the
/// machine code's order, @0x181459b8c and Vector3.Magnitude @0x1805148ac).
fn dist(a: V3, b: V3) -> f32 {
    let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    (((dy * dy + dx * dx) + dz * dz) as f64).sqrt() as f32
}
/// UnityEngine.Vector3.get_normalized @0x180abd610: v / mag when mag > 1e-5 (else zero).
fn normalized(v: V3) -> V3 {
    let m = dist(v, [0.0; 3]);
    if m > 1e-5 { [v[0] / m, v[1] / m, v[2] / m] } else { [0.0; 3] }
}
fn clamp01(t: f32) -> f32 {
    if t < 0.0 { 0.0 } else if t > 1.0 { 1.0 } else { t }
}
/// Vector3.Lerp: (b - a) * clamp01(t) + a per component.
fn lerp(a: V3, b: V3, t: f32) -> V3 {
    let c = clamp01(t);
    [(b[0] - a[0]) * c + a[0], (b[1] - a[1]) * c + a[1], (b[2] - a[2]) * c + a[2]]
}
/// SplineUtils.EvaluateQuadratic @0x181459770.
fn quad(p0: V3, p1: V3, p2: V3, t: f32) -> V3 {
    lerp(lerp(p0, p1, t), lerp(p1, p2, t), t)
}

/// PathNode.get_Position / get_LeftTangentPosition / get_RightTangentPosition (@0x1814c6fc0,
/// @0x1814c6f80, @0x1814c6ff0): (x, 0, -y); a tangent at (t.x + p.x, 0, (-t.y) + (-p.y)).
fn node_pos(n: &PathNode) -> V3 { [n.position[0], 0.0, -n.position[1]] }
fn left_pos(n: &PathNode) -> V3 { [n.left_tangent[0] + n.position[0], 0.0, (-n.left_tangent[1]) + (-n.position[1])] }
fn right_pos(n: &PathNode) -> V3 { [n.right_tangent[0] + n.position[0], 0.0, (-n.right_tangent[1]) + (-n.position[1])] }

/// SplineUtils.GatherPointsAlongSpline @0x181459a40: evenly spaced points along one cubic
/// segment; `dst` starts at 0 for every segment, `prev` carries over.
fn gather(out: &mut Vec<(i32, V3)>, seg: [V3; 4], index: i32, resolution: f32, spacing: f32, prev: &mut V3) {
    let [p0, p1, p2, p3] = seg;
    let net = dist(p2, p3) + (dist(p1, p2) + dist(p0, p1));
    let est = dist(p0, p3) + net * 0.5;
    let divs = ((est * resolution * 10.0) as f64).ceil() as i32;
    let step = 1.0f32 / divs as f32;
    let mut dst = 0f32;
    let mut t = 0f32;
    loop {
        t += step;
        let q1 = quad(p1, p2, p3, t);
        let q0 = quad(p0, p1, p2, t);
        let pt = lerp(q0, q1, t);
        dst += dist(*prev, pt);
        while dst >= spacing {
            dst -= spacing;
            let n = normalized([prev[0] - pt[0], prev[1] - pt[1], prev[2] - pt[2]]);
            let np = [n[0] * dst + pt[0], n[1] * dst + pt[1], n[2] * dst + pt[2]];
            out.push((index, np));
            *prev = np;
        }
        *prev = pt;
        if 1.0 < t {
            return;
        }
    }
}

/// SplineUtils.CalculateEvenlySpacedPoints @0x181458da0 (nodes, isOpen, resolution, spacing):
/// an open spline (paths) has no closing segment; an area's closes back to its first node with
/// segment index = node count.
fn evenly_spaced(nodes: &[PathNode], open: bool, resolution: f32, spacing: f32) -> Vec<(i32, V3)> {
    let n = nodes.len();
    if n == 0 {
        return Vec::new();
    }
    let mut out = vec![(0, node_pos(&nodes[0]))];
    let mut prev = node_pos(&nodes[0]);
    for i in 0..n - 1 {
        let seg = [node_pos(&nodes[i]), right_pos(&nodes[i]), left_pos(&nodes[i + 1]), node_pos(&nodes[i + 1])];
        gather(&mut out, seg, i as i32, resolution, spacing, &mut prev);
    }
    if !open {
        let seg = [node_pos(&nodes[n - 1]), right_pos(&nodes[n - 1]), left_pos(&nodes[0]), node_pos(&nodes[0])];
        gather(&mut out, seg, n as i32, resolution, spacing, &mut prev);
    }
    out.push((n as i32 - 1, node_pos(&nodes[n - 1])));
    out
}

/// One PointInfo of a custom path (SplineUtils.GetPointInfo @0x18145a570 /
/// GetInterpolatedPointInfo @0x18145a2b0).
#[derive(Clone, Debug, PartialEq)]
pub struct PointInfo {
    /// Our map frame (x, -sim.y) = Unity (x, z).
    pub point: [f32; 2],
    pub bloon_scale: f32,
    pub moab_scale: f32,
    pub bloons_invulnerable: bool,
    pub moabs_invulnerable: bool,
    pub speed: f32,
}

fn point_infos(points: &[(i32, V3)], nodes: &[PathNode]) -> Vec<PointInfo> {
    let counts: Vec<i32> = (0..nodes.len() as i32).map(|i| points.iter().filter(|p| p.0 == i).count() as i32).collect();
    points.iter().map(|&(seg, pos)| {
        // Vector3.ToSimulationSpace(pos, true, 60): sim.y = (-z) - y / tan60 with y = 0; our frame
        // stores -sim.y.
        let point = [pos[0], -((-pos[2]) - 0.0)];
        let mut info = PointInfo { point, bloon_scale: 1.0, moab_scale: 1.0, bloons_invulnerable: false, moabs_invulnerable: false, speed: 1.0 };
        let Some(node) = nodes.get(seg as usize) else { return info };
        info.moabs_invulnerable = node.invul_moabs;
        info.bloons_invulnerable = node.invul_bloons;
        info.moab_scale = node.scale_moabs_state;
        info.bloon_scale = node.scale_bloons_state;
        info.speed = node.speed_scale_state;
        // FindIndex(p == this point), then how many points before it share its segment.
        let first = points.iter().position(|p| p.0 == seg && p.1[0] == pos[0] && p.1[1] == pos[1] && p.1[2] == pos[2]).unwrap_or(0);
        let k = points[..first].iter().filter(|p| p.0 == seg).count() as f32;
        let n = counts.get(seg as usize).copied().unwrap_or(1) as f32;
        if let Some(next) = nodes.get(seg as usize + 1) {
            info.moab_scale = ((next.scale_moabs_state - node.scale_moabs_state) / n) * k + info.moab_scale;
            info.bloon_scale = ((next.scale_bloons_state - node.scale_bloons_state) / n) * k + info.bloon_scale;
            info.speed = ((next.speed_scale_state - node.speed_scale_state) / n) * k + info.speed;
        }
        info
    }).collect()
}

/// MapEditorPathDataModel.GetPathModel @0x18144c870: the path's PointInfos (resolution 0.5,
/// spacing 0.5; node 0 takes node 1's invulnerability, scale and speed states first).
pub fn path_points(path: &PathData) -> Vec<PointInfo> {
    let mut nodes = path.nodes.clone();
    if nodes.len() < 2 {
        return Vec::new();
    }
    let n1 = nodes[1].clone();
    let n0 = &mut nodes[0];
    n0.invul_moabs = n1.invul_moabs;
    n0.invul_bloons = n1.invul_bloons;
    n0.scale_bloons_state = n1.scale_bloons_state;
    n0.scale_moabs_state = n1.scale_moabs_state;
    n0.speed_scale_state = n1.speed_scale_state;
    let points = evenly_spaced(&nodes, true, 0.5, 0.5);
    point_infos(&points, &nodes)
}
/// PathModel.customPathWidth: pathWidth * 2, or 2 when 0.
pub fn path_width(path: &PathData) -> f32 {
    let w = path.path_width as f32;
    if w == 0.0 { 2.0 } else { w + w }
}

/// MapEditorAreaDataModel.GetAreaModel @0x18144baf0's polygon: a closed spline, resolution 0.5,
/// spacing 2, its points without node data.
pub fn area_polygon(area: &AreaData) -> Vec<[f32; 2]> {
    evenly_spaced(&area.nodes, false, 0.5, 2.0).iter().map(|&(_, p)| [p[0], -((-p[2]) - 0.0)]).collect()
}

/// The map data (data::MapData's JSON) of a custom map's paths: each "EditorPath<i>" (i from 1,
/// MapLoader.GatherMapCustomPaths @0x18180f980), active, with the per-point speeds and
/// invulnerability when any differs from the defaults.
pub fn paths_json(map: &CustomMap) -> Vec<Value> {
    map.paths.iter().enumerate().map(|(i, p)| {
        let infos = path_points(p);
        let mut v = json!({"name": format!("EditorPath{}", i + 1), "id": i as i64 + 1, "active": true,
                           "points": infos.iter().map(|q| q.point).collect::<Vec<_>>(),
                           // (No spawn / leak: Vector3.invalid matches no point in CalcPointInfo,
                           // and Path.InitEntryExits then takes the first / last on-map cache step,
                           // as Game::path_ends does for paths without dumped ends.)
                           "custom_width": path_width(p)});
        if infos.iter().any(|q| q.speed != 1.0 || q.bloons_invulnerable || q.moabs_invulnerable) {
            // The per-point tables need the points' distances (Track::with_info): accumulated as
            // the clone's Track::new does. HYPOTHESIS P-CMDISTS: Path.Init's own sum (op order) not
            // checked; RRBTD6_NO_CMDISTS drops the per-point tables.
            if std::env::var_os("RRBTD6_NO_CMDISTS").is_some() {
                return v;
            }
            let mut d = vec![0f32];
            for w in infos.windows(2) {
                let (a, b) = (w[0].point, w[1].point);
                d.push(d.last().unwrap() + ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt());
            }
            v["dists"] = json!(d);
            v["speeds"] = json!(infos.iter().map(|q| q.speed).collect::<Vec<_>>());
            v["invuln"] = json!(infos.iter().map(|q| q.bloons_invulnerable).collect::<Vec<_>>());
            v["moab_invuln"] = json!(infos.iter().map(|q| q.moabs_invulnerable).collect::<Vec<_>>());
        }
        v
    }).collect()
}

// ---------------------------------------------------------------------------------------------
// Polygon (Assets.Scripts.Simulation.SMath.Polygon) in simulation space (x, sim y).

type V2 = [f32; 2];

/// Vector2.SqrMagnitude(a - b).
fn sq_dist(a: V2, b: V2) -> f32 {
    let (dx, dy) = (a[0] - b[0], a[1] - b[1]);
    dx * dx + dy * dy
}

/// Math.GetClosestPointOnLineSegment: t = dot(p - a, b - a) / |b - a|^2, the end when t is
/// outside 0..1.
fn closest_on_segment(p: V2, a: V2, b: V2) -> V2 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let ap = [p[0] - a[0], p[1] - a[1]];
    let t = (ap[0] * ab[0] + ap[1] * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]);
    if t < 0.0 {
        a
    } else if t > 1.0 {
        b
    } else {
        [a[0] + ab[0] * t, a[1] + ab[1] * t]
    }
}

/// Vector2.RotateAroundPoint @0x1812857c0: rotates by -angle (the angle's sign bit flipped), as
/// ((d.x * cos - d.y * sin) + o.x, (d.y * cos + d.x * sin) + o.y).
fn rotate_around(p: V2, o: V2, angle: f32) -> V2 {
    let a = -angle;
    let (s, c) = ((a as f64).sin() as f32, (a as f64).cos() as f32);
    let (dx, dy) = (p[0] - o[0], p[1] - o[1]);
    [(dx * c - dy * s) + o[0], (dy * c + dx * s) + o[1]]
}

#[derive(Clone, Debug)]
struct Poly {
    pts: Vec<V2>,
    min: V2,
    max: V2,
}

impl Poly {
    fn new(pts: Vec<V2>) -> Self {
        let mut p = Poly { pts, min: [0.0; 2], max: [0.0; 2] };
        p.bounds();
        p
    }
    /// Polygon.CalculateBounds: min from (MaxValue, MaxValue), max from (-MaxValue, -MaxValue);
    /// an empty polygon has zero bounds.
    fn bounds(&mut self) {
        if self.pts.is_empty() {
            self.min = [0.0; 2];
            self.max = [0.0; 2];
            return;
        }
        self.min = [f32::MAX; 2];
        self.max = [-f32::MAX; 2];
        for p in &self.pts {
            if p[0] < self.min[0] { self.min[0] = p[0]; }
            if p[1] < self.min[1] { self.min[1] = p[1]; }
            if self.max[0] < p[0] { self.max[0] = p[0]; }
            if self.max[1] < p[1] { self.max[1] = p[1]; }
        }
    }
    /// Polygon.Move @0x181262750: every point += d.
    fn translate(&mut self, d: V2) {
        for p in &mut self.pts {
            *p = [p[0] + d[0], p[1] + d[1]];
        }
        self.bounds();
    }
    /// Polygon.Scale @0x1812629c0: p = pivot + ((v / |v|) * |v|) * s with v = p - pivot.
    fn scale(&mut self, pivot: V2, s: f32) {
        for p in &mut self.pts {
            let v = [p[0] - pivot[0], p[1] - pivot[1]];
            let m = ((v[0] * v[0] + v[1] * v[1]) as f64).sqrt() as f32;
            let dir = [v[0] / m, v[1] / m];
            let w = [dir[0] * m * s, dir[1] * m * s];
            *p = [pivot[0] + w[0], pivot[1] + w[1]];
        }
        self.bounds();
    }
    /// Polygon.Rotate @0x181262880: every point by Vector2.RotateAroundPoint.
    fn rotate(&mut self, pivot: V2, angle: f32) {
        for p in &mut self.pts {
            *p = rotate_around(*p, pivot, angle);
        }
        self.bounds();
    }
    /// Polygon.IsPointInside @0x1812626f0: inside the bounds (inclusive), then
    /// Math.PointInPolygonUsingWindingNumber @0x18125f650 != 0.
    fn inside(&self, p: V2) -> bool {
        if !(self.min[0] <= p[0] && p[0] <= self.max[0] && self.min[1] <= p[1] && p[1] <= self.max[1]) {
            return false;
        }
        let n = self.pts.len();
        let mut wn = 0;
        for i in 0..n {
            let a = self.pts[i];
            let b = self.pts[(i + 1) % n];
            let left = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
            if a[1] <= p[1] {
                if p[1] < b[1] && left > 0.0 {
                    wn += 1;
                }
            } else if b[1] <= p[1] && left < 0.0 {
                wn -= 1;
            }
        }
        wn != 0
    }
    /// Polygon.FindClosestPointOnEdge @0x1812610a0: from (MaxValue, MaxValue), each edge i ->
    /// (i + 1) % n not degenerate (|dx| or |dy| >= 1.4e-45) offers its closest point, taken when
    /// strictly nearer.
    fn closest_on_edge(&self, p: V2) -> V2 {
        let n = self.pts.len();
        let mut best = [f32::MAX, f32::MAX];
        for i in 0..n {
            let a = self.pts[i];
            let b = self.pts[(i + 1) % n];
            let eps = f32::from_bits(1);
            if (a[0] - b[0]).abs() >= eps || (a[1] - b[1]).abs() >= eps {
                let c = closest_on_segment(p, a, b);
                if sq_dist(c, p) < sq_dist(best, p) {
                    best = c;
                }
            }
        }
        best
    }
    /// Polygon.FillPolygon @0x181260690: blocker circles (x, y, r) covering the polygon. Grid
    /// candidates (y outer, x inner, from min + step to max - step) inside it and more than
    /// `step` from its edge, radius descending (.NET List.Sort; equal radii keep the introsort's
    /// order), then greedily kept: the first, or r >= last kept r * 0.5, and for every kept a,
    /// r^2 * 0.2 + a.r^2 <= |a - c|^2.
    fn fill(&self, step: f32) -> Vec<[f32; 3]> {
        let (min, max) = (self.min, self.max);
        let mut cand: Vec<[f32; 3]> = Vec::new();
        if !(step + step <= max[0] - min[0] && step + step <= max[1] - min[1]) {
            return Vec::new();
        }
        let mut y = min[1];
        loop {
            y = step + y;
            if !(y <= max[1] - step) {
                break;
            }
            let mut x = step + min[0];
            while x <= max[0] - step {
                let p = [x, y];
                if self.inside(p) {
                    let d2 = sq_dist(self.closest_on_edge(p), p);
                    if d2 > step * step {
                        cand.push([x, y, d2.sqrt()]);
                    }
                }
                x = x + step;
            }
        }
        // <FillPolygon>b__23_0 @0x18126e650: b.radius.CompareTo(a.radius).
        crate::game::dotnet_sort(&mut cand, &|a: &[f32; 3], b: &[f32; 3]| {
            if b[2] < a[2] { -1 } else if b[2] > a[2] { 1 } else { 0 }
        });
        let mut kept: Vec<[f32; 3]> = Vec::new();
        for c in cand {
            let first_ok = kept.last().map_or(true, |l| l[2] * 0.5 <= c[2]);
            if !first_ok {
                continue;
            }
            if kept.iter().all(|a| c[2] * c[2] * 0.2 + a[2] * a[2] <= sq_dist([a[0], a[1]], [c[0], c[1]])) {
                kept.push(c);
            }
        }
        kept
    }
}

// ---------------------------------------------------------------------------------------------
// The Map Editor tables (local_extracted/map_editor/map_editor.json, export_map_editor.py).

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct EditorArea {
    #[serde(default)]
    pub polygon: Vec<V2>,
    #[serde(default)]
    pub holes: Vec<Vec<V2>>,
    #[serde(default)]
    pub height: f32,
    #[serde(rename = "type", default)]
    pub kind: i32,
    #[serde(default)]
    pub is_blocker: bool,
    #[serde(default)]
    pub is_disabled: bool,
    /// (x, y, radius), simulation space.
    #[serde(default)]
    pub blocker_circles: Vec<[f32; 3]>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct EditorProp {
    pub id: i32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub prefab: Option<String>,
    /// MapEditorProp.bakedAreas (BakedPropArea.ToModel @0x181626700 copies them as they are).
    #[serde(default)]
    pub areas: Vec<EditorArea>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct EditorTerrain {
    pub id: i32,
    #[serde(rename = "baseAreaType", default)]
    pub base_area_type: Option<i32>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct MapEditorData {
    #[serde(default)]
    pub props: Vec<EditorProp>,
    #[serde(default)]
    pub terrains: Vec<EditorTerrain>,
}

/// One area on the custom map, simulation space, before it is written in our frame.
#[derive(Clone, Debug)]
struct SimArea {
    id: i64,
    kind: i32,
    poly: Poly,
    holes: Vec<Poly>,
    height: f32,
    render_offset: f32,
    is_blocker: bool,
    is_disabled: bool,
    circles: Vec<[f32; 3]>,
    /// Area.oo, the CreateMap sort's tie-break (prop areas keep 0).
    oo: i32,
    /// A prop area's outline before Area.RotateAroundPivot (None: a document area).
    unrotated: Option<Vec<V2>>,
}

/// MapLoader.GatherMapBaseArea @0x18180ee00: the base map texture's baseAreaType (None: land).
pub fn base_type(map: &CustomMap, editor: &MapEditorData) -> Option<i32> {
    editor.terrains.iter().find(|t| t.id == map.base_texture).and_then(|t| t.base_area_type)
}

/// The custom map's areas in `Map.areas` order without the base area (the clone puts that one
/// first and searches it last), as data::Area JSON:
/// 1. Map.Initialise (the CreateMap sequence inlined, @0x181294200 / CreateMap @0x1812933d0):
///    each document area's GetAreaModel with id = nextFreeAreaID++ (the base area holds 0) and,
///    for a blocker, FillPolygon(polygon, 2) circles; Area entities appended in reverse model
///    order with oo = Count - i, then sorted by `<CreateMap>b__37_1` @0x1812a2ba0 (height
///    descending, then oo ascending: all keys distinct, so the sort order is fixed). The base
///    area (model 0) gets the largest oo and height 0, so it sorts after every area here.
/// 2. Props: they need Sim.map, so PropManager.CreateProps (@0x18127efe0, from OnInitialised)
///    runs after the map exists and each prop's OnPlace @0x18127b910 -> OnAddAreas
///    @0x18127ab40 puts its areas in with Map.InsertArea @0x18129b340 (before the first area
///    not above it), in document order.
pub fn areas_json(map: &CustomMap, editor: &MapEditorData) -> Vec<Value> {
    let mut next_id: i64 = 1;
    let n = map.areas.len() as i32;
    let mut models: Vec<SimArea> = Vec::new();
    for (k, a) in map.areas.iter().enumerate() {
        // MapEditorAreaData.Def @0x1814a75c0: layerInWorldIndex is the area's own `layer`
        // (+0x10); the Select index + 1 is categoryLayerId (MapEditorAreaDataModel.ctor
        // @0x18144bf80 +0x68 / +0x6c). Recorded: CustomMap_ZMYWROV's layer 6 area is
        // CustomArea_Layer-6, height 0.06.
        let list_index = k as i32 + 1;
        let is_blocker = a.area.area_type == 3 && !a.area.is_tower_placement_blocking_only;
        let pts = evenly_spaced(&a.nodes, false, 0.5, 2.0).iter().map(|&(_, p)| [p[0], -p[2]]).collect();
        let poly = Poly::new(pts);
        let circles = if is_blocker { poly.fill(2.0) } else { Vec::new() };
        models.push(SimArea {
            id: next_id,
            kind: a.area.area_type,
            poly,
            holes: Vec::new(),
            height: if is_blocker { 100.0 } else { a.layer as f32 / 100.0 },
            render_offset: 0.0,
            is_blocker,
            is_disabled: false,
            circles,
            // Model list [base, area 1 .. area n]: area k (list index k) gets Count - k.
            oo: (n + 1) - list_index,
            unrotated: None,
        });
        next_id += 1;
    }
    models.sort_by(|a, b| {
        if a.height > b.height {
            std::cmp::Ordering::Less
        } else if a.height == b.height {
            a.oo.cmp(&b.oo)
        } else {
            std::cmp::Ordering::Greater
        }
    });
    let mut areas = models;
    for pd in &map.props {
        // PropManager.CreateProps skips disablePlacementOnLoad; OnAddAreas skips props whose
        // AreAreaBlockersDisabled (PropBase.Initialise: propModel.isSightAndPlacementBlockingDisabled).
        if pd.disable_placement_on_load || pd.is_sight_and_placement_blocking_disabled {
            continue;
        }
        let Some(ep) = editor.props.iter().find(|p| p.id == pd.id) else { continue };
        let pos_d = &pd.positional_data;
        // CreatePropFromCustomModelData @0x18127eeb0: sim (pos.x, -pos.z).
        let pos = [pos_d.position[0], -pos_d.position[2]];
        // rotation3D.z * Deg2Rad * -1 (rotation3D = positionalData.rotation, SetTransform
        // @0x18127c930 -> SetRotation).
        let angle = pos_d.rotation[2] * 0.017453292 * -1.0;
        for ea in &ep.areas {
            let mut poly = Poly::new(ea.polygon.clone());
            poly.translate(pos);
            let holes: Vec<Poly> = ea.holes.iter().map(|h| {
                let mut h = Poly::new(h.clone());
                h.translate(pos);
                h
            }).collect();
            let mut circles: Vec<[f32; 3]> = ea.blocker_circles.iter().map(|c| [c[0] + pos[0], c[1] + pos[1], c[2]]).collect();
            let mut height = ea.height;
            if pos_d.scale != 1.0 {
                poly.scale(pos, pos_d.scale);
                if ea.kind != 3 {
                    height = height * pos_d.scale;
                }
                circles = poly.fill(2.0);
            }
            for c in &mut circles {
                let r = rotate_around([c[0], c[1]], pos, angle);
                c[0] = r[0];
                c[1] = r[1];
            }
            // The outline as Map.CreatePropArea inserts it, before Area.RotateAroundPivot.
            let unrotated = Some(poly.pts.clone());
            let area = SimArea {
                id: next_id,
                unrotated,
                kind: ea.kind,
                poly: {
                    // Area.RotateAroundPivot @0x181289350 rotates the polygon only (not the holes).
                    poly.rotate(pos, angle);
                    poly
                },
                holes,
                height,
                render_offset: pos_d.height_offset,
                is_blocker: ea.is_blocker,
                is_disabled: ea.is_disabled,
                circles,
                oo: 0,
            };
            next_id += 1;
            let at = areas.iter().position(|a| a.height <= area.height).unwrap_or(areas.len());
            areas.insert(at, area);
        }
    }
    let ours = |p: &V2| [p[0], -p[1]];
    areas.iter().map(|a| json!({
        "id": a.id,
        "type": a.kind,
        "points": a.poly.pts.iter().map(ours).collect::<Vec<_>>(),
        "holes": a.holes.iter().map(|h| h.pts.iter().map(ours).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "height": a.height,
        "renderHeightOffset": a.render_offset,
        // A blocker's circles become BlockerModels (Map.CreateBlockerModel); others have none.
        "blockers": if a.is_blocker { a.circles.iter().map(|c| [c[0], -c[1], c[2]]).collect::<Vec<_>>() } else { Vec::new() },
        "isDisabled": a.is_disabled,
        "isBlocker": a.is_blocker,
        // (Not a data::Area field: `prop_areas_unrotated` reads it for the recording harness.)
        "unrotated": a.unrotated.as_ref().map(|u| u.iter().map(ours).collect::<Vec<_>>()),
    })).collect()
}

/// The custom map's spawner splitter when its paths have a round pattern:
/// `MapLoader.GatherMapBloonPathSpawners @0x18180f340` uses an AlternateRoundMultiPathSplitterModel
/// (paths = the sequence, groupPaths = the lengths) when `CustomMapModel.GeneratePathPatternModel
/// @0x1814a8930` has a pattern (any path's pathEnabledSequence holds a false, lambda
/// @0x1814b4010) and `GetIsPathSequenceValid @0x1816293c0` holds (no round slot empty, the
/// sequence not empty); else the default spawner. Slot r of 0..totalPathPatternSequences lists
/// "EditorPath{i+1}" for each path i (document order) with r < len && seq[r].
pub fn spawner_json(map: &CustomMap) -> Option<Value> {
    let has_pattern = map.paths.iter().any(|p| p.enabled_sequence.as_ref().is_some_and(|s| s.contains(&false)));
    if !has_pattern {
        return None;
    }
    let total = map.settings.as_ref().map_or(0, |s| s.total_path_pattern_sequences);
    let (mut paths, mut groups) = (Vec::new(), Vec::new());
    for r in 0..total.max(0) as usize {
        let before = paths.len();
        for (i, p) in map.paths.iter().enumerate() {
            if p.enabled_sequence.as_ref().is_some_and(|s| r < s.len() && s[r]) {
                paths.push(i as i64 + 1);
            }
        }
        groups.push(paths.len() - before);
    }
    if paths.is_empty() || groups.contains(&0) {
        return None;
    }
    Some(json!({"kind": "AlternateRoundMultiPathSplitter", "paths": paths, "groups": groups}))
}

/// data::MapData JSON for a custom map: its paths (the first is `path`), areas and base type.
pub fn map_json(map: &CustomMap, editor: &MapEditorData) -> Value {
    let paths = paths_json(map);
    let first = paths.first().map(|p| p["points"].clone()).unwrap_or(json!([]));
    json!({
        "path": first,
        "paths": paths,
        "areas": areas_json(map, editor),
        "base_type": base_type(map, editor),
        "spawner": spawner_json(map),
    })
}

// ---------------------------------------------------------------------------------------------
// Loading by code.

/// Downloaded map documents: `<install>/maps_btd6_community/<CODE>.json`, beside the data folder
/// (like community_mods' folder).
pub const FOLDER: &str = "maps_btd6_community";
/// The map key prefix: map "custommap-abcdefg" plays the community map ABCDEFG.
pub const KEY_PREFIX: &str = "custommap-";

pub fn folder(root: &std::path::Path) -> std::path::PathBuf {
    root.parent().unwrap_or(root).join(FOLDER)
}

/// The NK code of a custom map key, upper case (None: not a custom map key).
pub fn code_of(map_key: &str) -> Option<String> {
    let c = map_key.strip_prefix(KEY_PREFIX)?;
    (!c.is_empty() && c.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| c.to_ascii_uppercase())
}

/// A map document as NK serves it (Base64 of zlib JSON) or already unpacked JSON.
pub fn parse_document(body: &[u8]) -> Result<Value, String> {
    let trimmed: Vec<u8> = body.iter().copied().filter(|b| !b.is_ascii_whitespace()).collect();
    let json = if trimmed.first() == Some(&b'{') {
        trimmed
    } else {
        use base64::Engine;
        use std::io::Read;
        let packed = base64::engine::general_purpose::STANDARD.decode(&trimmed).map_err(|_| "not a BTD6 map file (not Base64)".to_owned())?;
        let mut out = Vec::new();
        flate2::read::ZlibDecoder::new(&packed[..]).take(64 << 20).read_to_end(&mut out).map_err(|_| "not a BTD6 map file (not zlib data)".to_owned())?;
        out
    };
    let json = json.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&json);
    let v: Value = serde_json::from_slice(json).map_err(|e| format!("not valid JSON ({e})"))?;
    if !v["customMapModel"].is_object() {
        return Err("not a custom map (no customMapModel)".into());
    }
    Ok(v)
}

/// NK's public content CDN for map documents (no account): Base64 of zlib JSON.
pub const CDN_MAPS: &str = "https://static-api.nkstatic.com/appdocs/11/es/maps/";

/// Downloads map `code` (one request) into the maps folder unless it is there already; returns
/// the document. The body is checked before it is saved.
pub fn download(root: &std::path::Path, code: &str) -> Result<Value, String> {
    if code.is_empty() || !code.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("a map code is letters and digits".into());
    }
    let code = code.to_ascii_uppercase();
    let p = folder(root).join(format!("{code}.json"));
    if let Ok(b) = std::fs::read(&p) {
        if let Ok(v) = parse_document(&b) {
            return Ok(v);
        }
    }
    let f = rrbtd6_coop::codes::https_fetch(&format!("{CDN_MAPS}{code}"), 16 << 20, None, std::time::Duration::from_secs(20))?;
    match f.status {
        200 => {}
        404 | 403 => return Err(format!("no map with the code {code}")),
        s => return Err(format!("the map server answered {s}")),
    }
    let v = parse_document(&f.body)?;
    std::fs::create_dir_all(folder(root)).map_err(|e| e.to_string())?;
    std::fs::write(&p, &f.body).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(v)
}

/// NK's CDN copy of a challenge (the DailyChallengeModel document: Base64 of zlib JSON).
pub const CDN_CHALLENGES: &str = "https://static-api.nkstatic.com/appdocs/11/es/challenges/";
/// The Open Data `map` of a challenge on a community custom map.
pub const EDITOR_MAP: &str = "BaseEditorMap";

/// What a challenge document references (`references: [{type, id, groupId}]`, type = the
/// ContentType's ES index, ContentTypeExtensions.GetEsIndex: 2 map, 3 mod): (maps, mods).
pub fn challenge_references(doc: &Value) -> (Vec<String>, Vec<String>) {
    let (mut maps, mut mods) = (Vec::new(), Vec::new());
    for r in doc["references"].as_array().into_iter().flatten() {
        let Some(id) = r["id"].as_str().filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric())) else { continue };
        match r["type"].as_i64() {
            Some(2) => maps.push(id.to_string()),
            Some(3) => mods.push(id.to_string()),
            _ => {}
        }
    }
    (maps, mods)
}

/// For a challenge on BaseEditorMap (Open Data `body`): its CDN document's references, and its
/// custom map downloaded into `maps_folder`. Sets `body["_custom_map"]` (the map code) and
/// `body["_mods"]` (referenced mod codes). Two requests at most, one after the other, a second
/// apart. Challenge -> map link: the challenge document names its map only by reference
/// (checked on ZFVOHRP: map "BaseEditorMap", references [{type 2, ZFVOHRM}, {type 3, ...}]).
pub fn resolve_challenge(body: &mut Value, maps_folder: &std::path::Path, code: &str) -> Result<(), String> {
    if body["map"].as_str() != Some(EDITOR_MAP) || body["_custom_map"].is_string() {
        return Ok(());
    }
    let fetch = |url: &str| rrbtd6_coop::codes::https_fetch(url, 16 << 20, None, std::time::Duration::from_secs(20));
    let f = fetch(&format!("{CDN_CHALLENGES}{code}"))?;
    if f.status != 200 {
        return Err(format!("the challenge document answered {}", f.status));
    }
    let doc = decode_any(&f.body)?;
    let (maps, mods) = challenge_references(&doc);
    let Some(map) = maps.first() else { return Err("the challenge names no custom map".into()) };
    let p = maps_folder.join(format!("{}.json", map.to_ascii_uppercase()));
    if std::fs::read(&p).ok().and_then(|b| parse_document(&b).ok()).is_none() {
        std::thread::sleep(std::time::Duration::from_secs(1));
        let f = fetch(&format!("{CDN_MAPS}{map}"))?;
        if f.status != 200 {
            return Err(format!("the challenge's map {map} answered {}", f.status));
        }
        parse_document(&f.body)?;
        std::fs::create_dir_all(maps_folder).map_err(|e| e.to_string())?;
        std::fs::write(&p, &f.body).map_err(|e| e.to_string())?;
    }
    body["_custom_map"] = json!(map.to_ascii_uppercase());
    body["_mods"] = json!(mods);
    Ok(())
}

/// Base64-of-zlib JSON (or plain JSON), any document.
fn decode_any(body: &[u8]) -> Result<Value, String> {
    let trimmed: Vec<u8> = body.iter().copied().filter(|b| !b.is_ascii_whitespace()).collect();
    if trimmed.first() == Some(&b'{') {
        return serde_json::from_slice(&trimmed).map_err(|e| e.to_string());
    }
    use base64::Engine;
    use std::io::Read;
    let packed = base64::engine::general_purpose::STANDARD.decode(&trimmed).map_err(|_| "not Base64".to_owned())?;
    let mut out = Vec::new();
    flate2::read::ZlibDecoder::new(&packed[..]).take(64 << 20).read_to_end(&mut out).map_err(|_| "not zlib data".to_owned())?;
    serde_json::from_slice(out.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&out)).map_err(|e| e.to_string())
}

/// The map editor tables extracted by setup (local_extracted/map_editor/map_editor.json).
pub fn editor_data(root: &std::path::Path) -> Result<MapEditorData, String> {
    let p = root.join("map_editor").join("map_editor.json");
    let s = std::fs::read(&p).map_err(|e| format!("{}: {e} (run setup again to extract the map editor data)", p.display()))?;
    serde_json::from_slice(&s).map_err(|e| format!("{}: {e}", p.display()))
}

/// The downloaded map `code` as the simulation's map data.
pub fn load_map(root: &std::path::Path, code: &str) -> Result<crate::data::MapData, String> {
    let p = folder(root).join(format!("{code}.json"));
    let body = std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    let doc = parse_document(&body)?;
    let map: CustomMap = serde_json::from_value(doc["customMapModel"].clone()).map_err(|e| format!("map {code}: {e}"))?;
    let editor = editor_data(root)?;
    serde_json::from_value(map_json(&map, &editor)).map_err(|e| format!("map {code}: {e}"))
}

/// The prop areas of map `code` in creation order (area id ascending): id and outline in our
/// frame before Area.RotateAroundPivot, as Map.CreatePropArea inserts it.
pub fn prop_areas_unrotated(root: &std::path::Path, code: &str) -> Result<Vec<(i64, Vec<[f32; 2]>)>, String> {
    let p = folder(root).join(format!("{code}.json"));
    let body = std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    let doc = parse_document(&body)?;
    let map: CustomMap = serde_json::from_value(doc["customMapModel"].clone()).map_err(|e| format!("map {code}: {e}"))?;
    let editor = editor_data(root)?;
    let mut out: Vec<(i64, Vec<[f32; 2]>)> = areas_json(&map, &editor)
        .iter()
        .filter_map(|a| Some((a["id"].as_i64()?, serde_json::from_value(a["unrotated"].clone()).ok()?)))
        .collect();
    out.sort_by_key(|a| a.0);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn node(x: f32, y: f32, lt: [f32; 2], rt: [f32; 2]) -> PathNode {
        PathNode { position: [x, y, 0.0], left_tangent: [lt[0], lt[1], 0.0], right_tangent: [rt[0], rt[1], 0.0], is_exit_node: false,
                   invul_moabs: false, invul_bloons: false, scale_moabs_state: 1.0, scale_bloons_state: 1.0, speed_scale_state: 1.0 }
    }
    /// A straight path 0 -> 10 with tangents along it: points every 0.5 (ends included), y = 0.
    #[test]
    fn straight_path_is_evenly_spaced() {
        let p = PathData { path_width: 1, nodes: vec![node(0., 0., [-1., 0.], [1., 0.]), node(10., 0., [-1., 0.], [1., 0.])], texture_id: 0, layer: 0, order_in_layer: 0, enabled_sequence: None };
        let pts = path_points(&p);
        assert_eq!(pts.first().unwrap().point, [0.0, 0.0]);
        assert_eq!(pts.last().unwrap().point, [10.0, 0.0]);
        for w in pts.windows(2).take(pts.len() - 2) {
            assert!(((w[1].point[0] - w[0].point[0]) - 0.5).abs() < 1e-4, "{:?}", w);
        }
        assert_eq!(path_width(&p), 2.0);
    }
    /// Sim y is the node's y: our frame stores -y.
    #[test]
    fn frame_flips_y() {
        let p = PathData { path_width: 0, nodes: vec![node(0., 5., [-1., 0.], [1., 0.]), node(4., 5., [-1., 0.], [1., 0.])], texture_id: 0, layer: 0, order_in_layer: 0, enabled_sequence: None };
        assert!(path_points(&p).iter().all(|q| q.point[1] == -5.0));
        assert_eq!(path_width(&p), 2.0);
    }
    #[test]
    fn parses_document_vectors() {
        let n: PathNode = serde_json::from_str(r#"{"position":"-240,57.50001,0","leftTangent":"-19.85443,2.408646,0","rightTangent":"19.85443,-2.408649,0","isExitNode":false}"#).unwrap();
        assert_eq!(n.position, [-240.0, 57.50001, 0.0]);
        assert_eq!(n.speed_scale_state, 1.0);
    }
    fn square(c: V2, h: f32) -> Poly {
        Poly::new(vec![[c[0] - h, c[1] - h], [c[0] + h, c[1] - h], [c[0] + h, c[1] + h], [c[0] - h, c[1] + h]])
    }
    /// A 20 x 20 square: the centre circle (r 10 would need d^2 > 4, the grid point at the centre
    /// is 10 from every edge) comes first and the greedy pass keeps only circles that don't
    /// overlap it too much.
    #[test]
    fn fill_polygon_covers_a_square() {
        let c = square([0.0, 0.0], 10.0).fill(2.0);
        assert_eq!(c[0], [0.0, 0.0, 10.0]);
        for (i, a) in c.iter().enumerate() {
            for b in &c[..i] {
                assert!(a[2] * a[2] * 0.2 + b[2] * b[2] <= sq_dist([a[0], a[1]], [b[0], b[1]]));
            }
        }
        assert!(square([0.0, 0.0], 1.0).fill(2.0).is_empty());
    }
    #[test]
    fn winding_number_inside() {
        let s = square([5.0, 5.0], 2.0);
        assert!(s.inside([5.0, 5.0]));
        assert!(!s.inside([8.0, 5.0]));
        assert_eq!(s.closest_on_edge([5.0, 4.0]), [5.0, 3.0]);
    }
    #[test]
    fn rotate_around_point_is_clockwise_for_positive_angle() {
        // RotateAroundPoint turns by -angle: +90 degrees takes (1, 0) to (0, -1).
        let r = rotate_around([1.0, 0.0], [0.0, 0.0], std::f32::consts::FRAC_PI_2);
        assert!((r[0]).abs() < 1e-6 && (r[1] + 1.0).abs() < 1e-6, "{r:?}");
    }
    /// Areas: higher first; equal heights by Area.oo (the later document area first); a prop's
    /// areas go in before the first area not above them.
    #[test]
    fn area_order() {
        let ring = |x: f32| vec![node(x, 0., [0., 1.], [0., -1.]), node(x + 10., 0., [0., -1.], [0., 1.]), node(x + 10., -10., [0., 1.], [0., -1.])];
        let area = |t: i32, only: bool, x: f32, layer: i32| AreaData { area: AreaKind { area_type: t, is_tower_placement_blocking_only: only }, nodes: ring(x), texture_id: 0, layer, order_in_layer: 0 };
        let map = CustomMap { base_texture: 50000, paths: vec![], areas: vec![area(1, false, 0., 1), area(3, false, 20., 2), area(2, false, 40., 3)],
            props: vec![PropData { id: 7, positional_data: Positional { position: [100., 0., 0.], rotation: [0.; 3], scale: 1.0, height_offset: 0.5 },
                disable_placement_on_load: false, is_animator_enabled: false, is_sight_and_placement_blocking_disabled: false }],
            stamps: vec![], towers: vec![], powers: vec![], music: None, settings: None };
        let editor = MapEditorData {
            props: vec![EditorProp { id: 7, areas: vec![EditorArea { polygon: vec![[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]], height: 0.02, kind: 3, ..Default::default() }], ..Default::default() }],
            terrains: vec![EditorTerrain { id: 50000, base_area_type: Some(1) }],
        };
        let a = areas_json(&map, &editor);
        let ids: Vec<i64> = a.iter().map(|v| v["id"].as_i64().unwrap()).collect();
        // Blocker (id 2, height 100), land (id 3, 0.03), the prop's area (id 4, 0.02: before the
        // first area not above it), water (id 1, 0.01).
        assert_eq!(ids, vec![2, 3, 4, 1]);
        assert_eq!(a[0]["isBlocker"], json!(true));
        assert_eq!(a[2]["points"][0], json!([99.0, 1.0]));
        assert_eq!(a[2]["renderHeightOffset"], json!(0.5));
        assert_eq!(base_type(&map, &editor), Some(1));
    }
    #[test]
    fn path_pattern_spawner() {
        let path = |seq: Option<Vec<bool>>| PathData { path_width: 1, nodes: vec![], texture_id: 0, layer: 0, order_in_layer: 0, enabled_sequence: seq };
        let mut map: CustomMap = serde_json::from_value(json!({})).unwrap();
        map.paths = vec![path(Some(vec![true, false, true])), path(Some(vec![true, true]))];
        map.settings = Some(EditorSettings { total_path_pattern_sequences: 3 });
        assert_eq!(spawner_json(&map), Some(json!({"kind": "AlternateRoundMultiPathSplitter", "paths": [1, 2, 2, 1], "groups": [2, 1, 1]})));
        // An empty round slot: not valid, the default spawner.
        map.paths[1].enabled_sequence = Some(vec![true, true, false]);
        map.paths[0].enabled_sequence = Some(vec![true, true, false]);
        assert_eq!(spawner_json(&map), None);
        // No false anywhere: no pattern.
        map.paths = vec![path(Some(vec![true])), path(None)];
        assert_eq!(spawner_json(&map), None);
    }
    #[test]
    fn challenge_references_by_type() {
        let d = json!({"references": [{"type": 2, "id": "ZFVOHRM"}, {"type": 3, "id": "ZFVOFXK"}, {"type": 2, "id": "../x"}]});
        assert_eq!(challenge_references(&d), (vec!["ZFVOHRM".to_string()], vec!["ZFVOFXK".to_string()]));
    }
    #[test]
    fn custom_map_keys() {
        assert_eq!(code_of("custommap-zmywrov").as_deref(), Some("ZMYWROV"));
        assert_eq!(code_of("logs"), None);
    }
    /// The real document ZMYWROV when RRBTD6_CUSTOM_MAP_DOC names it (and the extracted tables
    /// exist): every path and area builds.
    #[test]
    fn real_document_builds() {
        let Some(doc) = std::env::var_os("RRBTD6_CUSTOM_MAP_DOC") else { return };
        let root = std::env::var_os("RRBTD6_CUSTOM_MAP_ROOT").map(std::path::PathBuf::from)
            .unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../local_extracted").into());
        let editor = editor_data(&root).unwrap();
        let v = parse_document(&std::fs::read(doc).unwrap()).unwrap();
        let map: CustomMap = serde_json::from_value(v["customMapModel"].clone()).unwrap();
        let j = map_json(&map, &editor);
        if let Some(out) = std::env::var_os("RRBTD6_CUSTOM_MAP_OUT") {
            std::fs::write(out, serde_json::to_string(&j).unwrap()).unwrap();
        }
        let m: crate::data::MapData = serde_json::from_value(j.clone()).unwrap();
        eprintln!("paths {} points {} areas {} blockers {}", m.paths.len(), m.path.len(), m.areas.len(), m.areas.iter().map(|a| a.blockers.len()).sum::<usize>());
        assert!(!m.path.is_empty());
    }

    /// The built map against SimRecorder's dump of the game's own (UserData/SimRecorder/
    /// CustomMap_<CODE>.map) when RRBTD6_CUSTOM_MAP_DUMP names it (with RRBTD6_CUSTOM_MAP_DOC):
    /// every path point (game frame: y flipped), then the areas in Map.areas order (base area
    /// excluded) by type, height and outline. Prints the first difference of each.
    #[test]
    fn real_document_matches_dump() {
        let (Some(doc), Some(dump)) = (std::env::var_os("RRBTD6_CUSTOM_MAP_DOC"), std::env::var_os("RRBTD6_CUSTOM_MAP_DUMP")) else { return };
        let root = std::env::var_os("RRBTD6_CUSTOM_MAP_ROOT").map(std::path::PathBuf::from)
            .unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../local_extracted").into());
        let editor = editor_data(&root).unwrap();
        let v = parse_document(&std::fs::read(doc).unwrap()).unwrap();
        let map: CustomMap = serde_json::from_value(v["customMapModel"].clone()).unwrap();
        let built = map_json(&map, &editor);
        if let Some(out) = std::env::var_os("RRBTD6_CUSTOM_MAP_OUT") {
            std::fs::write(out, serde_json::to_string(&built).unwrap()).unwrap();
        }
        let m: crate::data::MapData = serde_json::from_value(built).unwrap();
        let text = std::fs::read_to_string(dump).unwrap();
        let (mut paths, mut areas): (Vec<Vec<[f32; 2]>>, Vec<(i32, f32, String, Vec<[f32; 2]>)>) = (Vec::new(), Vec::new());
        let num = |t: &str| t.parse::<f32>().unwrap();
        for line in text.lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            match f.first().copied() {
                Some("path") => paths.push(Vec::new()),
                Some("p") => paths.last_mut().unwrap().push([num(f[1]), -num(f[2])]),
                Some("area") => areas.push((f[4].parse().unwrap(), num(f[3]), f[7..].join(" "), Vec::new())),
                Some("poly") => areas.last_mut().unwrap().3 = f[1..].iter().map(|t| { let (x, y) = t.split_once(',').unwrap(); [num(x), -num(y)] }).collect(),
                _ => {}
            }
        }
        let mut bad = 0;
        for (i, (game, ours)) in paths.iter().zip(&m.paths).enumerate() {
            let first = game.iter().zip(&ours.points).position(|(a, b)| a != b);
            let worst = game.iter().zip(&ours.points).map(|(a, b)| (a[0] - b[0]).abs().max((a[1] - b[1]).abs())).fold(0f32, f32::max);
            eprintln!("path {i}: game {} points, ours {}; first difference {first:?}, worst {worst}", game.len(), ours.points.len());
            bad += (game.len() != ours.points.len() || first.is_some()) as usize;
        }
        // SimRecorder writes the dump either before the props are placed (the document's areas,
        // ids 1..=n) or after (every area): compare with whichever list the dump holds.
        let game_areas: Vec<_> = areas.iter().filter(|a| a.2 != "AreaModel_BaseArea").collect();
        let ours: Vec<_> = if game_areas.len() == m.areas.len() { m.areas.iter().collect() }
            else { m.areas.iter().filter(|a| a.id >= 1 && a.id <= map.areas.len() as i64).collect() };
        eprintln!("areas: game {} (without the base), ours {}", game_areas.len(), ours.len());
        for (i, (g, o)) in game_areas.iter().zip(&ours).enumerate() {
            let same_poly = g.3.len() == o.points.len() && g.3.iter().zip(&o.points).all(|(a, b)| a == b);
            if g.0 != o.kind || g.1 != o.height || !same_poly {
                eprintln!("area {i} {}: game type {} height {} {} points; ours type {} height {} {} points{}", g.2, g.0, g.1, g.3.len(), o.kind, o.height, o.points.len(), if same_poly { "" } else { " (outline differs)" });
                bad += 1;
            }
        }
        bad += (game_areas.len() != ours.len()) as usize;
        assert_eq!(bad, 0, "the built map differs from the game's dump");
    }
}
