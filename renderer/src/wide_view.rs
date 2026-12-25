//! The view of a larger world (`game/world.rs`, a mod's `world` edit): the whole of it at first, as
//! any map is, and the mouse wheel over the map to go in towards the pointer, down to an ordinary
//! map's size and a little closer. The middle mouse button drags it. Drawing only: nothing here is
//! part of the match. An ordinary map keeps the stock view.
use crate::game::world;
use macroquad::prelude::*;

/// How much closer one wheel notch goes.
const NOTCH: f32 = 1.25;

pub struct WideView {
    /// 1: the whole world; higher is closer.
    zoom: f32,
    /// The ground point the camera looks at.
    at: [f32; 2],
    /// The ground point the middle button holds.
    held: Option<[f32; 2]>,
}

impl WideView {
    pub const fn new() -> Self {
        WideView { zoom: 1.0, at: [0.0; 2], held: None }
    }

    /// Back to the whole world (a new match).
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Closer (`notches` above 0) or further, the ground under the pointer staying there.
    fn wheel(&mut self, notches: f32, under: [f32; 2], big: f32) {
        let was = self.zoom;
        self.zoom = (was * NOTCH.powf(notches.clamp(-4.0, 4.0))).clamp(1.0, big * 1.6);
        let k = was / self.zoom;
        self.at = std::array::from_fn(|i| under[i] + (self.at[i] - under[i]) * k);
        self.keep_inside();
    }

    /// The view never leaves what the whole-world view shows.
    fn keep_inside(&mut self) {
        let out = 1.0 - 1.0 / self.zoom;
        // (Half the world, as far as the map goes.)
        let (x, z) = (world::x() * out, world::z() * out);
        self.at = [self.at[0].clamp(-x, x), self.at[1].clamp(-z, z)];
    }

    /// This frame's wheel and drag, with the pointer's ground point when it is over the map.
    pub fn update(&mut self, over: Option<[f32; 2]>, notches: f32) {
        let big = world::scale();
        if big == 1.0 {
            if self.zoom != 1.0 { self.reset(); }
            return;
        }
        if let Some(p) = over && notches != 0.0 {
            self.wheel(notches, p, big);
        }
        match (is_mouse_button_down(MouseButton::Middle), over, self.held) {
            (true, Some(p), None) => self.held = Some(p),
            // (`p` was picked through the camera as it is now: move by what the ground is off by.)
            (true, Some(p), Some(h)) => {
                self.at = [self.at[0] + h[0] - p[0], self.at[1] + h[1] - p[1]];
                self.keep_inside();
            }
            (false, ..) => self.held = None,
            _ => {}
        }
    }

    /// The stock camera at this view.
    pub fn camera(&self, vw: f32, vh: f32) -> Camera3D {
        let mut c = crate::render3d::camera(self.at, vw, vh);
        c.fovy *= world::scale() / self.zoom;
        c
    }
}

/// `cam` over a world `by` times smaller: what the map's own model (made at its game size) is drawn
/// through, so it lands `by` times larger at the same depths. With `by` 1 the camera itself.
pub fn shrunk(cam: &Camera3D, by: f32, target: Option<RenderTarget>, viewport: Option<(i32, i32, i32, i32)>) -> Camera3D {
    let ortho = matches!(cam.projection, Projection::Orthographics);
    Camera3D {
        position: cam.position / by,
        target: cam.target / by,
        up: cam.up,
        fovy: if ortho { cam.fovy / by } else { cam.fovy },
        aspect: cam.aspect,
        projection: cam.projection,
        z_near: cam.z_near / by,
        z_far: cam.z_far / by,
        render_target: target,
        viewport,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheel_keeps_the_ground_under_the_pointer() {
        let mut v = WideView::new();
        let under = [120.0, -80.0];
        v.wheel(3.0, under, 4.0);
        assert!((v.zoom - NOTCH.powi(3)).abs() < 1e-3);
        // (The same place on the screen: its distance from the centre in views.)
        let k = v.zoom;
        for i in 0..2 { assert!(((under[i] - v.at[i]) * k - under[i]).abs() < 0.01, "{:?}", v.at); }
        v.wheel(-9.0, under, 4.0);
        v.wheel(-9.0, under, 4.0);
        assert_eq!((v.zoom, v.at), (1.0, [0.0; 2]));
    }

    #[test]
    fn a_shrunk_camera_draws_the_map_larger_at_the_same_depth() {
        let cam = crate::render3d::camera([40.0, 10.0], 1920.0, 1080.0);
        let small = shrunk(&cam, 4.0, None, None);
        for p in [[0.0, 0.0, 0.0], [90.0, 12.0, -60.0]] {
            let big = cam.matrix().project_point3(Vec3::from(p) * 4.0);
            let own = small.matrix().project_point3(Vec3::from(p));
            assert!((big - own).length() < 1e-4, "{big:?} {own:?}");
        }
    }
}
