//! How fusing and fused towers look (presentation only: nothing here changes the match).
//!
//! The absorb: both towers rise, circle each other as the absorbed one shrinks in, a white flash,
//! and the base slams down with a shockwave. Afterwards the tower is a little bigger, glows in the
//! colours of what it absorbed, tints its shots with them, and what each absorbed tower throws
//! circles it, kicked outward by every attack. One that absorbed a plane is drawn riding it.
use crate::game::{fusion::Merging, Game, Tower, FPS};
use crate::render3d::to_screen;
use macroquad::prelude::*;

pub fn active(g: &Game) -> bool {
    !g.fusion.merging.is_empty() || g.fusion.rules.is_some() && g.towers.iter().any(|t| t.fusion.is_some())
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// Where between `a` and `b` the clock `p` is, eased.
fn span(p: f32, a: f32, b: f32) -> f32 {
    smooth((p - a) / (b - a))
}

/// The flash, as a share of the merge; the absorbed tower is gone from sight here.
const FLASH: f32 = 0.84;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub pos: [f32; 3],
    pub yaw: f32,
    pub scale: f32,
}

/// A merging tower at `p` (0 to 1) of the merge, standing at `me`, the other one at `other`.
fn merging(p: f32, base: bool, me: [f32; 2], other: [f32; 2], yaw: f32) -> Pose {
    let lift = 38.0 * span(p, 0.0, 0.32) * (1.0 - ((p - 0.88) / 0.12).clamp(0.0, 1.0).powi(3));
    // Turns made by now: slow at first, a blur by the flash.
    let turn = 22.0 * p.min(FLASH).powi(3);
    let inward = span(p, 0.12, FLASH);
    let (at, scale) = if base {
        // Pulled a little towards the other, opposite it on the circle.
        let r = 7.0 * span(p, 0.2, 0.45) * (1.0 - inward);
        let away = (me[1] - other[1]).atan2(me[0] - other[0]) + turn;
        let hit = ((p - 0.9) / 0.1).clamp(0.0, 1.0);
        ([me[0] + r * away.cos(), me[1] + r * away.sin()], 1.0 + 0.12 * inward + 0.25 * (hit * std::f32::consts::PI).sin())
    } else {
        let (dx, dy) = (me[0] - other[0], me[1] - other[1]);
        let dist = dx.hypot(dy);
        let near = dist.min(26.0);
        let r = (dist + (near - dist) * span(p, 0.08, 0.4)) * (1.0 - inward);
        let a = dy.atan2(dx) + turn;
        ([other[0] + r * a.cos(), other[1] + r * a.sin()], if p >= FLASH { 0.0 } else { 1.0 - 0.6 * inward })
    };
    Pose { pos: [at[0], lift, at[1]], yaw: yaw + turn * 1.6, scale }
}

/// Where and how big tower `t` is drawn, from where it would be; `tilt`: how far back along the
/// camera a unit of height shows.
pub fn pose(g: &Game, t: &Tower, pos: [f32; 3], yaw: f32, tilt: f32) -> Pose {
    if let Some((p, base, other)) = g.fusion_pose(t.id) {
        let mut q = merging(p, base, t.pos, other, yaw);
        q.pos[1] += pos[1];
        q.scale *= grown(t);
        return q;
    }
    let Some(f) = &t.fusion else { return Pose { pos, yaw, scale: 1.0 } };
    if let Some(a) = t.air.as_ref().filter(|_| f.rides()) {
        // On the plane's back, facing what it shoots at.
        let h = a.height + 5.0;
        return Pose { pos: [a.pos[0], h, a.pos[1] - a.height * tilt], yaw: std::f32::consts::FRAC_PI_2 - t.aim, scale: 0.85 * grown(t) };
    }
    Pose { pos, yaw, scale: grown(t) }
}
fn grown(t: &Tower) -> f32 {
    1.0 + t.fusion.as_ref().map_or(0.0, |f| 0.05 * f.parts.len().min(8) as f32)
}

fn blend(colors: &[[f32; 3]], keep: f32) -> [u8; 3] {
    let n = colors.len().max(1) as f32;
    std::array::from_fn(|k| {
        let c = colors.iter().map(|c| c[k]).sum::<f32>() / n;
        ((keep + (1.0 - keep) * c).clamp(0.0, 1.0) * 255.0) as u8
    })
}

/// The colour at `at` when each of `colors` has its turn of 1 and fades into the next. (All of
/// them averaged is brown for every big merge.)
fn turn_of(colors: &[[f32; 3]], at: f32) -> [f32; 3] {
    let n = colors.len();
    if n == 0 {
        return [1.0; 3];
    }
    let k = at.max(0.0) as usize;
    let (a, b, x) = (colors[k % n], colors[(k + 1) % n], smooth(at.max(0.0).fract() * 2.0 - 1.0));
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * x)
}
fn hue_clock(g: &Game, t: &Tower) -> f32 {
    g.sim_elapsed as f32 / FPS * 0.8 + (t.id % 7) as f32
}

/// The colour a fused tower's body is washed in: mostly its own, going through those of what it
/// absorbed and breathing slowly.
pub fn tint(g: &Game, t: &Tower) -> Option<[u8; 3]> {
    let f = t.fusion.as_ref()?;
    let breathe = 0.5 + 0.5 * (g.sim_elapsed as f32 / FPS * 1.7 + t.id as f32).sin();
    Some(blend(&[turn_of(&f.colors, hue_clock(g, t))], 0.66 + 0.12 * breathe))
}

/// The colours of the fused towers' shots, by the tower's id: each shot has one of them
/// (`shot_color`), so a volley shows everything the tower absorbed.
pub fn shot_colors(g: &Game) -> Vec<(u64, &[[f32; 3]])> {
    if g.fusion.rules.is_none() {
        return Vec::new();
    }
    g.towers.iter().filter_map(|t| Some((t.id, t.fusion.as_ref()?.colors.as_slice()))).collect()
}
pub fn shot_color(colors: &[[f32; 3]], uid: u64) -> [u8; 3] {
    blend(&[turn_of(colors, (uid % colors.len().max(1) as u64) as f32)], 0.3)
}

/// One thing circling a fused tower.
#[derive(Clone, Copy, Debug)]
pub struct Item<'a> {
    pub display: Option<&'a String>,
    pub color: [f32; 3],
    pub pos: [f32; 3],
    pub spin: f32,
}

/// What circles the fused towers now. `tilt`: as for `pose`.
pub fn ring<'a>(g: &'a Game, tilt: f32) -> Vec<Item<'a>> {
    let mut out = Vec::new();
    if g.fusion.rules.is_none() {
        return out;
    }
    let clock = g.sim_elapsed as f32 / FPS;
    for t in &g.towers {
        let Some(f) = &t.fusion else { continue };
        if g.fusion_pose(t.id).is_some() {
            continue;
        }
        let at = pose(g, t, [t.pos[0], t.deck.map_or(0.0, |d| d.1), t.pos[1]], 0.0, tilt);
        let n = f.ring.len().min(12);
        // (An attack kicks them out; they drift back in half a second.)
        let kick = if t.attack_t < 5.0 { 7.0 * (-5.0 * t.attack_t).exp() } else { 0.0 };
        let r = 10.0 * at.scale + 2.0 + kick;
        for (k, (display, color)) in f.ring.iter().take(n).enumerate() {
            let a = clock * 1.4 + k as f32 * std::f32::consts::TAU / n as f32 + t.id as f32;
            let bob = 1.5 * (clock * 2.3 + k as f32).sin();
            let h = at.pos[1] + 12.0 + bob;
            out.push(Item { display: display.as_ref(), color: *color, pos: [at.pos[0] + r * a.cos(), h, at.pos[2] + r * a.sin() - 12.0 * tilt], spin: a + std::f32::consts::FRAC_PI_2 });
        }
    }
    out
}

/// The projectile displays the rings need loaded.
pub fn displays(g: &Game) -> impl Iterator<Item = &String> {
    g.towers.iter().filter_map(|t| t.fusion.as_ref()).flat_map(|f| f.ring.iter().filter_map(|r| r.0.as_ref()))
}

/// Seconds the shockwave takes.
const WAVE: f32 = 0.7;

/// Glows, the light between two merging towers, the flash and the shockwave, on the screen.
/// `drawn`: the ring items whose own picture was drawn (the others get an orb).
pub fn draw_overlay(g: &Game, cam: &Camera3D, vw: f32, vh: f32, drawn: impl Fn(&Item) -> bool) {
    if !active(g) {
        return;
    }
    let tilt = 1.0 / 60f32.to_radians().tan();
    let screen = |p: [f32; 3]| {
        let at = to_screen(cam, p, vw, vh);
        (at, (to_screen(cam, [p[0] + 10.0, p[1], p[2]], vw, vh).x - at.x).abs() / 10.0)
    };
    let color = |c: [f32; 3], a: f32| Color::new(c[0], c[1], c[2], a);
    let clock = g.sim_elapsed as f32 / FPS;
    for t in &g.towers {
        let Some(f) = &t.fusion else { continue };
        let at = pose(g, t, [t.pos[0], 0.0, t.pos[1]], 0.0, tilt);
        let (c, u) = screen([at.pos[0], at.pos[1], at.pos[2]]);
        let hue = hue_clock(g, t);
        let mix = turn_of(&f.colors, hue);
        // More merged, more glow; its rings are a colour apart.
        let strong = 0.07 + 0.013 * f.parts.len().min(10) as f32;
        for k in 0..3 {
            draw_circle(c.x, c.y, (9.0 + 3.5 * k as f32) * at.scale * u, color(turn_of(&f.colors, hue + k as f32), strong));
        }
        let age = g.sim_elapsed.saturating_sub(f.merged_at) as f32 / FPS;
        if f.merged_at > 0 && age < WAVE {
            let x = age / WAVE;
            let r = 8.0 + 70.0 * smooth(x).sqrt();
            for (k, w) in [(1.0, 5.0), (0.8, 2.5)] {
                draw_circle_lines(c.x, c.y, r * k * u, (w * (1.0 - x) * u).max(1.0), Color::new(1.0, 1.0, 1.0, 0.85 * (1.0 - x)));
            }
            draw_circle_lines(c.x, c.y, r * 0.9 * u, (4.0 * (1.0 - x) * u).max(1.0), color(mix, 0.8 * (1.0 - x)));
            draw_circle(c.x, c.y, 12.0 * (1.0 - x) * u, Color::new(1.0, 1.0, 1.0, 0.7 * (1.0 - x) * (1.0 - x)));
        }
    }
    for i in ring(g, tilt) {
        let (c, u) = screen(i.pos);
        draw_circle(c.x, c.y, 3.4 * u, color(i.color, 0.22));
        if !drawn(&i) {
            draw_circle(c.x, c.y, 1.8 * u, color(i.color, 0.95));
            draw_circle(c.x - 0.5 * u, c.y - 0.5 * u, 0.7 * u, Color::new(1.0, 1.0, 1.0, 0.9));
        }
    }
    for m in &g.fusion.merging {
        draw_merge(g, m, &screen, clock);
    }
}

fn draw_merge(g: &Game, m: &Merging, screen: &dyn Fn([f32; 3]) -> (Vec2, f32), clock: f32) {
    let find = |id: u64| g.towers.iter().find(|t| t.id == id);
    let (Some(b), Some(a)) = (find(m.base), find(m.absorb)) else { return };
    let p = 1.0 - m.left as f32 / m.total.max(1) as f32;
    let (pb, pa) = (merging(p, true, b.pos, a.pos, 0.0), merging(p, false, a.pos, b.pos, 0.0));
    let ((cb, u), (ca, _)) = (screen(pb.pos), screen(pa.pos));
    let color = g.fusion.rules.as_ref().map_or([1.0; 3], |r| crate::fusion::rules::color_of(r, &g.tower_defs[a.def].0));
    let c = |w: f32, x: f32| Color::new(color[0] + (1.0 - color[0]) * w, color[1] + (1.0 - color[1]) * w, color[2] + (1.0 - color[2]) * w, x);
    if p < FLASH {
        // Light pulled out of the absorbed one.
        let pull = span(p, 0.1, 0.6);
        draw_line(ca.x, ca.y, cb.x, cb.y, 3.0 * u * pull, c(0.5, 0.45 * pull));
        for k in 0..6 {
            let x = (clock * 1.8 + k as f32 / 6.0).fract();
            let q = ca.lerp(cb, x);
            draw_circle(q.x, q.y, 1.6 * u * (1.0 - 0.5 * x), c(0.6, 0.8 * pull));
        }
        // Its ground, where it left.
        let (g0, _) = screen([a.pos[0], 0.0, a.pos[1]]);
        draw_circle_lines(g0.x, g0.y, 9.0 * u * (1.0 - pull), (0.8 * u).max(1.0), c(0.2, 0.6));
    }
    // The flash, over both; it fades as the base comes down.
    let f = if p < FLASH { span(p, 0.62, FLASH) } else { 1.0 - span(p, FLASH, 1.0) };
    for k in 0..4 {
        draw_circle(cb.x, cb.y, (8.0 + 7.0 * k as f32) * f * u, c(0.8, 0.45 * f));
    }
    draw_circle(cb.x, cb.y, 11.0 * f * u, Color::new(1.0, 1.0, 1.0, 0.95 * f * f));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_absorb_starts_in_place_meets_and_lands() {
        let (b, a) = ([0.0, 0.0], [60.0, 30.0]);
        let (sb, sa) = (merging(0.0, true, b, a, 0.0), merging(0.0, false, a, b, 0.0));
        assert!((sb.pos[0].abs() + sb.pos[2].abs() + sb.pos[1]) < 1e-3 && (sa.pos[0] - 60.0).abs() < 1e-3 && (sa.pos[2] - 30.0).abs() < 1e-3);
        assert_eq!((sb.scale, sa.scale), (1.0, 1.0));
        let mid = merging(0.6, false, a, b, 0.0);
        assert!(mid.pos[1] > 30.0, "in the air");
        assert!(merging(FLASH, false, a, b, 0.0).scale == 0.0, "gone in the flash");
        let end = merging(1.0, true, b, a, 0.0);
        assert!(end.pos[1].abs() < 1e-3 && end.pos[0].abs() < 1e-3 && end.scale < 1.2, "{end:?}");
        // No jumps: the next frame is never far from the last.
        for who in [true, false] {
            let at = |k: i32| if who { merging(k as f32 / 96.0, true, b, a, 0.0) } else { merging(k as f32 / 96.0, false, a, b, 0.0) };
            for k in 0..79 {
                let (x, y) = (at(k), at(k + 1));
                let d = (0..3).map(|i| (x.pos[i] - y.pos[i]).powi(2)).sum::<f32>().sqrt();
                assert!(d < 9.0, "{who} jumps {d} at {k}");
            }
        }
    }

    #[test]
    fn a_fused_tower_glows_and_carries_its_ring() {
        let mut g = crate::fusion::test_data::game();
        let mut put = |name: &str, x: f32| {
            let d = g.tower_defs.iter().position(|(n, _)| n == name).unwrap();
            assert!(g.place_at(d, [x, 20.0], false));
            g.towers.last().unwrap().id
        };
        let (a, b) = (put("DartMonkey", -50.0), put("IceMonkey", 10.0));
        assert!(!active(&g));
        assert!(g.fuse_towers(a, b, None) && active(&g));
        for _ in 0..100 {
            g.step();
        }
        let t = &g.towers[0];
        assert!(tint(&g, t).is_some());
        assert_eq!(ring(&g, 0.5).len(), 1);
        assert_eq!(shot_colors(&g).len(), 1);
        assert!(pose(&g, t, [0.0; 3], 0.0, 0.5).scale > 1.0);
    }
}
