// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Screen effects worked out for a frame: what the post pass
//! (`gpu::post`) does to the drawn world. Pure, so tested without a GPU.
//!
//! The reactor's distortion: space ripples round every working power
//! producer on a drawn level, more strongly the more of its network's
//! supply is drawn ([`crate::game::view::GeneratorView`]).

use super::DrawLayer;
use crate::render::graphics::camera::Camera;

/// The most distortions a frame draws; the post shader holds this many.
pub const MAX_DISTORTIONS: usize = 16;

/// How far the ripple reaches from a producer's middle, in tiles past its
/// half-size.
const REACH_TILES: f32 = 2.5;
/// The weakest an idle producer ripples (a working one adds the rest).
const IDLE_STRENGTH: f32 = 0.25;

/// One ripple, in screen pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Distortion {
    /// Its centre.
    pub centre: (f32, f32),
    /// How far it reaches.
    pub radius: f32,
    /// How strong it is, 0 to 1.
    pub strength: f32,
}

/// What the post pass does to a frame. Empty: no post pass at all.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Effects {
    /// Ripples round working producers, nearest the view's centre first,
    /// at most [`MAX_DISTORTIONS`].
    pub distortions: Vec<Distortion>,
    /// Whether any glow mask is drawn, to bloom.
    pub glow: bool,
    /// What the player's body does to their sight.
    pub vision: crate::render::vision::Vision,
}

impl Effects {
    /// Whether there is nothing to do (the frame needs no post pass).
    pub fn is_empty(&self) -> bool {
        self.distortions.is_empty() && !self.glow && self.vision.is_clear()
    }

    /// The effects of the drawn `layers` seen through `camera`. Only the
    /// viewer's own level ripples (`depth` 0): a reactor seen through a
    /// hole is left still.
    pub fn of(layers: &[DrawLayer], camera: &Camera) -> Effects {
        // In the target's own pixels, as the post pass is.
        let scale = camera.scale();
        let zoom = camera.zoom() * scale;
        let (w, h) = camera.viewport();
        let (w, h) = (w as f32 * scale, h as f32 * scale);
        let middle = (w / 2.0, h / 2.0);
        let mut distortions: Vec<Distortion> = layers
            .iter()
            .filter(|l| l.layer.depth == 0)
            .flat_map(|l| {
                l.layer.power.generators.iter().map(move |g| {
                    let (gw, gh) = (f32::from(g.size.0), f32::from(g.size.1));
                    // The footprint runs right and up from its tile.
                    let mid = (f32::from(g.x) + gw / 2.0, f32::from(g.y) + 1.0 - gh / 2.0);
                    let (fx, fy) = l.pose.apply(mid.0, mid.1);
                    let (sx, sy) = camera.world_to_screen(fx, fy);
                    let load = f32::from(g.load_permille) / 1000.0;
                    Distortion {
                        centre: (sx * scale, sy * scale),
                        radius: (gw.max(gh) / 2.0 + REACH_TILES) * zoom,
                        strength: IDLE_STRENGTH + (1.0 - IDLE_STRENGTH) * load,
                    }
                })
            })
            .filter(|d| on_screen(d, (w, h)))
            .collect();
        let off_middle = |d: &Distortion| {
            let (dx, dy) = (d.centre.0 - middle.0, d.centre.1 - middle.1);
            dx * dx + dy * dy
        };
        distortions.sort_by(|a, b| off_middle(a).total_cmp(&off_middle(b)));
        distortions.truncate(MAX_DISTORTIONS);
        Effects {
            distortions,
            ..Effects::default()
        }
    }
}

/// Whether any of the ripple reaches into a `size` screen.
fn on_screen(d: &Distortion, size: (f32, f32)) -> bool {
    let (x, y) = d.centre;
    x + d.radius > 0.0 && y + d.radius > 0.0 && x - d.radius < size.0 && y - d.radius < size.1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::grid::GridId;
    use crate::game::GameEngine;
    use crate::render::graphics::gpu::batch::{layers_back_to_front, stack_views, Uprights};
    use crate::render::snapshot::build_snapshot;

    fn camera_on(x: f32, y: f32) -> Camera {
        let mut camera = Camera::new(640, 480);
        camera.set_zoom(20.0);
        camera.set_position(x, y);
        camera
    }

    #[test]
    fn a_working_reactor_ripples_at_its_middle() {
        let mut engine = GameEngine::new_demo_scene();
        engine.tick();
        let reactor = engine.generators(GridId::PRIMARY, 0)[0];
        let snapshot = build_snapshot(&engine);
        let own = stack_views(&snapshot, &snapshot);
        let layers = layers_back_to_front(&[], &own, Uprights::own(&snapshot.grids));
        // The camera on the reactor's middle (a 2 x 2 footprint, running
        // up from its tile).
        let mid = (f32::from(reactor.x) + 1.0, f32::from(reactor.y));
        let effects = Effects::of(&layers, &camera_on(mid.0, mid.1));
        let d = effects.distortions[0];
        assert_eq!(d.centre, (320.0, 240.0), "at the screen's middle");
        assert_eq!(d.radius, (1.0 + REACH_TILES) * 20.0);
        let load = f32::from(reactor.load_permille) / 1000.0;
        assert!(d.strength > IDLE_STRENGTH && (d.strength - (0.25 + 0.75 * load)).abs() < 1e-6);
    }

    #[test]
    fn hurt_sight_alone_needs_the_post_pass() {
        let mut effects = Effects::default();
        assert!(effects.is_empty());
        effects.vision.blurred = true;
        assert!(!effects.is_empty());
    }

    #[test]
    fn a_reactor_off_screen_or_below_does_not_ripple() {
        let mut engine = GameEngine::new_demo_scene();
        engine.tick();
        let snapshot = build_snapshot(&engine);
        let own = stack_views(&snapshot, &snapshot);
        let layers = layers_back_to_front(&[], &own, Uprights::own(&snapshot.grids));
        assert!(Effects::of(&layers, &camera_on(-500.0, -500.0)).is_empty());
        // The same level seen as a layer below the viewer's.
        let mut below = snapshot.clone();
        below.depth = 1;
        let r = engine.generators(GridId::PRIMARY, 0)[0];
        let stack = [std::borrow::Cow::Borrowed(&below)];
        let layers = layers_back_to_front(&[], &stack, Uprights::own(&snapshot.grids));
        let at = camera_on(f32::from(r.x), f32::from(r.y));
        assert!(Effects::of(&layers, &at).is_empty());
    }
}
