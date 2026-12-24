//! What one frame can use again of the last ([`BatchCache`]): the light
//! atlas and each layer's tile quads, most of a frame's work, which only
//! change when a tick, a flash of light or the camera changes them.
//!
//! Nothing has to say that something changed: a layer's lists are shared
//! between frames until they do ([`Cells::same`]).

use std::sync::Arc;

use super::{light_layers, push_ground, visible_tiles, DrawLayer, FrameBatch, Pose, Quad};
use crate::game::view::LightLoad;
use crate::game::world::{Heading, SubfloorSet, TileKind, TileState};
use crate::render::atmos_colors::AtmosOverlayMode;
use crate::render::graphics::camera::Camera;
use crate::render::graphics::frame::RenderAssets;
use crate::render::graphics::gpu::light_field::{LightAtlas, LightRegion};
use crate::render::snapshot::{Cells, LadderLook, RenderSnapshot, TileCoat};
use crate::render::ui::UiElement;

/// The last frame's light and tile quads. Only good for one set of
/// [`RenderAssets`]: start afresh when they change.
#[derive(Debug, Default)]
pub struct BatchCache {
    /// One for each layer drawn, back to front.
    layers: Vec<KeptLayer>,
    light: Option<(Arc<LightAtlas>, Vec<Option<LightRegion>>)>,
    ui: Option<KeptUi>,
    /// The list the last frame's quads were in, for the next's.
    spare: Vec<Quad>,
}

/// The UI and text last drawn, and what they were drawn from.
#[derive(Debug)]
struct KeptUi {
    elements: Vec<UiElement>,
    debug_text: String,
    /// Dots and outlines on the world move with it.
    camera: Camera,
    quads: Vec<Quad>,
}

#[derive(Debug)]
struct KeptLayer {
    cells: LayerCells,
    /// Its tiles and what is laid over them, and how they were seen.
    ground: Option<(Seen, Vec<Quad>)>,
}

/// All that a layer's light, tiles and coats are drawn from.
#[derive(Debug)]
struct LayerCells {
    size: (u32, u32),
    depth: u8,
    lighting: bool,
    overlay: AtmosOverlayMode,
    show_all: bool,
    tiles: Cells<TileKind>,
    states: Cells<Option<TileState>>,
    headings: Cells<Heading>,
    light: Cells<u8>,
    hue: Cells<[u8; 3]>,
    see_depth: Cells<u8>,
    roofs: Cells<bool>,
    laid: Cells<SubfloorSet>,
    bare: Cells<SubfloorSet>,
    coats: Cells<TileCoat>,
    pressure: Cells<u32>,
    temperature: Cells<u32>,
    flow: Cells<[i8; 2]>,
    thin: Cells<u8>,
    heat: Cells<i8>,
    ladders: std::collections::BTreeMap<(u32, u32), LadderLook>,
    unpowered: Vec<(u16, u16)>,
    dark_lights: Vec<(u16, u16)>,
    light_loads: Vec<LightLoad>,
}

impl LayerCells {
    fn of(s: &RenderSnapshot) -> Self {
        LayerCells {
            size: (s.width, s.height),
            depth: s.depth,
            lighting: s.lighting_enabled,
            overlay: s.atmos_overlay,
            show_all: s.laid.show_all,
            tiles: s.tiles.clone(),
            states: s.tile_states.clone(),
            headings: s.headings.clone(),
            light: s.light.clone(),
            hue: s.light_hue.clone(),
            see_depth: s.see_depth.clone(),
            roofs: s.roofs.clone(),
            laid: s.laid.all.clone(),
            bare: s.laid.bare.clone(),
            coats: s.coats.clone(),
            pressure: s.atmos.pressure_pa.clone(),
            temperature: s.atmos.temperature_ck.clone(),
            flow: s.atmos.flow.clone(),
            thin: s.atmos.thin.clone(),
            heat: s.atmos.heat.clone(),
            ladders: s.ladders.clone(),
            unpowered: s.power.unpowered_machines.clone(),
            dark_lights: s.power.dark_lights.clone(),
            light_loads: s.power.light_loads.clone(),
        }
    }

    /// Whether `s` still has all of these.
    fn same(&self, s: &RenderSnapshot) -> bool {
        self.size == (s.width, s.height)
            && self.depth == s.depth
            && self.lighting == s.lighting_enabled
            && self.overlay == s.atmos_overlay
            && self.show_all == s.laid.show_all
            && self.tiles.same(&s.tiles)
            && self.states.same(&s.tile_states)
            && self.headings.same(&s.headings)
            && self.light.same(&s.light)
            && self.hue.same(&s.light_hue)
            && self.see_depth.same(&s.see_depth)
            && self.roofs.same(&s.roofs)
            && self.laid.same(&s.laid.all)
            && self.bare.same(&s.laid.bare)
            && self.coats.same(&s.coats)
            // Only the overlay colours tiles by these.
            && (s.atmos_overlay == AtmosOverlayMode::Off
                || (self.pressure.same(&s.atmos.pressure_pa)
                    && self.temperature.same(&s.atmos.temperature_ck)))
            && self.flow.same(&s.atmos.flow)
            && self.thin.same(&s.atmos.thin)
            && self.heat.same(&s.atmos.heat)
            && self.ladders == s.ladders
            && self.unpowered == s.power.unpowered_machines
            && self.dark_lights == s.power.dark_lights
            && self.light_loads == s.power.light_loads
    }
}

/// How a layer's tiles are seen: with the same, their quads are the same.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Seen {
    pose: Pose,
    up: Pose,
    light: Option<LightRegion>,
    /// The tiles on screen.
    tiles: (i32, i32, i32, i32),
    zoom: f32,
}

impl BatchCache {
    /// Done with the last frame's `quads`: the next frame uses their room,
    /// a megabyte when zoomed out.
    pub fn reuse(&mut self, mut quads: Vec<Quad>) {
        quads.clear();
        self.spare = quads;
    }

    /// An empty list for a frame's quads.
    pub(super) fn quads(&mut self) -> Vec<Quad> {
        std::mem::take(&mut self.spare)
    }

    /// Get ready for a frame of `layers`: forget those that changed, give
    /// each its region of the light atlas and return that. Without
    /// `smooth` light there is none.
    pub(super) fn begin(
        &mut self,
        assets: &RenderAssets,
        layers: &mut [DrawLayer],
        smooth: bool,
    ) -> Arc<LightAtlas> {
        let mut changed = self.layers.len() != layers.len();
        self.layers.truncate(layers.len());
        for (i, l) in layers.iter().enumerate() {
            let fresh = || KeptLayer {
                cells: LayerCells::of(l.layer),
                ground: None,
            };
            match self.layers.get_mut(i) {
                Some(kept) if kept.cells.same(l.layer) => continue,
                Some(kept) => *kept = fresh(),
                None => self.layers.push(fresh()),
            }
            changed = true;
        }
        if !smooth {
            self.light = None;
            return Arc::default();
        }
        if changed {
            self.light = None;
        }
        let (atlas, regions) = self.light.get_or_insert_with(|| {
            let (atlas, regions) = light_layers(assets, layers);
            (Arc::new(atlas), regions)
        });
        for (l, region) in layers.iter_mut().zip(regions) {
            l.light = *region;
        }
        Arc::clone(atlas)
    }

    /// [`push_ground`] of layer `i` of the frame begun.
    pub(super) fn push_ground(
        &mut self,
        assets: &RenderAssets,
        i: usize,
        l: &DrawLayer,
        camera: &Camera,
        quads: &mut Vec<Quad>,
    ) {
        if l.up.fade.is_some() {
            // Swinging to a new up: another picture every frame.
            push_ground(assets, l, camera, quads);
            return;
        }
        let seen = Seen {
            pose: l.pose,
            up: l.up.tiles,
            light: l.light,
            tiles: visible_tiles(camera, l.pose),
            zoom: camera.zoom(),
        };
        let kept = &mut self.layers[i].ground;
        match kept {
            Some((of, ground)) if *of == seen => quads.extend_from_slice(ground),
            _ => {
                let first = quads.len();
                push_ground(assets, l, camera, quads);
                *kept = Some((seen, quads[first..].to_vec()));
            }
        }
    }

    /// Push the quads of the UI and text of `snapshot`, if they are those
    /// kept. Whether they were.
    pub(super) fn push_ui(
        &self,
        snapshot: &RenderSnapshot,
        camera: &Camera,
        quads: &mut Vec<Quad>,
    ) -> bool {
        let same = |k: &&KeptUi| {
            k.camera == *camera && k.debug_text == snapshot.debug_text && k.elements == snapshot.ui
        };
        let kept = self.ui.as_ref().filter(same);
        if let Some(ui) = kept {
            quads.extend_from_slice(&ui.quads);
        }
        kept.is_some()
    }

    /// Keep the UI just drawn into `batch`. Not when the atlas lacks some
    /// of its glyphs: they are offered to it until it has them.
    pub(super) fn keep_ui(&mut self, s: &RenderSnapshot, camera: &Camera, batch: &FrameBatch) {
        self.ui = batch.new_glyphs.is_empty().then(|| KeptUi {
            elements: s.ui.clone(),
            debug_text: s.debug_text.clone(),
            camera: camera.clone(),
            quads: batch.quads[batch.world_quads..].to_vec(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::{build_frame, build_frame_with};
    use super::*;
    use crate::game::GameEngine;
    use crate::render::snapshot::{build_snapshot, SnapshotCache};

    /// Draw `s` with `cache`; it must be as drawn with none.
    fn check(cache: &mut BatchCache, s: &RenderSnapshot, camera: &Camera, what: &str) {
        let mut assets = RenderAssets::new();
        let kept = build_frame_with(&mut assets, cache, s, camera, &|_| true).unwrap();
        let fresh = build_frame(&mut assets, s, camera, &|_| true).unwrap();
        assert!(kept.quads == fresh.quads, "{what}: quads");
        assert!(kept.light == fresh.light, "{what}: light");
        assert!(kept.effects == fresh.effects, "{what}: effects");
    }

    #[test]
    fn a_kept_frame_is_drawn_as_a_fresh_one_whatever_changes() {
        let mut engine = GameEngine::new_demo_scene();
        engine.tick();
        let mut camera = Camera::new(900, 700);
        let at = engine.player_position().unwrap();
        camera.set_position(f32::from(at.x), f32::from(at.y));
        camera.set_zoom(24.0);
        let (mut cache, mut world) = (BatchCache::default(), SnapshotCache::default());
        let shown = |world: &mut SnapshotCache, engine: &GameEngine| world.snapshot(engine, 0);
        for what in ["first", "again"] {
            check(&mut cache, &shown(&mut world, &engine), &camera, what);
        }
        camera.set_position(f32::from(at.x) + 0.3, f32::from(at.y));
        check(&mut cache, &shown(&mut world, &engine), &camera, "moved");
        camera.set_zoom(12.0);
        check(&mut cache, &shown(&mut world, &engine), &camera, "zoomed");
        type Change = fn(&mut RenderSnapshot);
        let toggles: [(&str, Change); 5] = [
            ("dark", |s| s.lighting_enabled = false),
            ("overlay", |s| s.atmos_overlay = AtmosOverlayMode::Pressure),
            ("subfloor", |s| s.laid.show_all = true),
            ("a flash", |s| s.light.fill(15)),
            ("no power", |s| s.power.dark_lights.clear()),
        ];
        for (what, change) in toggles {
            let mut s = shown(&mut world, &engine);
            change(&mut s);
            check(&mut cache, &s, &camera, what);
            check(&mut cache, &shown(&mut world, &engine), &camera, what);
        }
        let mut s = shown(&mut world, &engine);
        s.grids.others[0].pose.x += 700;
        check(&mut cache, &s, &camera, "a ship moved");
        s.grids.others.pop();
        check(&mut cache, &s, &camera, "a ship left");
        engine.tick();
        check(&mut cache, &build_snapshot(&engine), &camera, "a tick");
    }

    #[test]
    fn an_unchanged_layer_is_not_laid_out_again() {
        let engine = GameEngine::new_demo_scene();
        let mut world = SnapshotCache::default();
        let mut assets = RenderAssets::new();
        let camera = Camera::new(900, 700);
        let mut cache = BatchCache::default();
        let mut lights = Vec::new();
        for _ in 0..2 {
            let s = world.snapshot(&engine, 0);
            let batch = build_frame_with(&mut assets, &mut cache, &s, &camera, &|_| true);
            lights.push(batch.unwrap().light);
        }
        assert!(Arc::ptr_eq(&lights[0], &lights[1]));
    }
}
