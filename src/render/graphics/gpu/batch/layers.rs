//! The layers of every grid, back to front, and how each grid's images
//! stand: [`Uprights`], with the fading tiles of a grid that is swinging to
//! a new up (`render::reorient`).

use std::borrow::Cow;

use super::{
    push_coats, push_dabs, push_entities, push_ghosts, push_paint, push_shapes, push_sites,
    push_tiles, Pose, Quad, Shine, TilesAt,
};
use crate::render::graphics::camera::Camera;
use crate::render::graphics::frame::RenderAssets;
use crate::render::graphics::gpu::light_field::LightRegion;
use crate::render::snapshot::{GridLayer, GridLayers, RenderSnapshot, TileFade};

/// Which way a grid's images stand up in the frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Uprights {
    /// Its sprites' up ([`GridLayer::sprite_up`]; eased while it swings).
    pub sprites: Pose,
    /// Its tiles' and sites' up ([`GridLayer::tile_up`]).
    pub tiles: Pose,
    /// While it swings: the up its tiles stood along before, and how
    /// strongly that picture still shows over the new one (255 = fully).
    pub fade: Option<(Pose, u8)>,
}

impl Uprights {
    /// Everything standing along `up`, nothing fading.
    pub fn all(up: Pose) -> Self {
        Uprights {
            sprites: up,
            tiles: up,
            fade: None,
        }
    }

    fn of(sprite_up: u16, tile_up: u16, fade: Option<TileFade>) -> Self {
        Uprights {
            sprites: Pose::turn(sprite_up),
            tiles: Pose::turn(tile_up),
            fade: fade.map(|f| (Pose::turn(f.from_up), f.alpha)),
        }
    }

    /// The snapshot grid's.
    pub fn own(grids: &GridLayers) -> Self {
        Self::of(grids.sprite_up, grids.tile_up, grids.tile_fade)
    }

    /// Another grid's.
    pub fn layer(layer: &GridLayer) -> Self {
        Self::of(layer.sprite_up, layer.tile_up, layer.tile_fade)
    }

    /// Whether nothing is turned or fading (the CPU renderer's fast path).
    pub fn is_unturned(&self) -> bool {
        self.sprites.is_unturned() && self.tiles.is_unturned() && self.fade.is_none()
    }
}

/// A layer's snapshot with the frame's presentation toggles (overlay mode,
/// lighting and the subfloor view), which the main loop sets on the top
/// snapshot only.
fn with_toggles<'a>(top: &RenderSnapshot, s: &'a RenderSnapshot) -> Cow<'a, RenderSnapshot> {
    if s.atmos_overlay == top.atmos_overlay
        && s.lighting_enabled == top.lighting_enabled
        && s.laid.show_all == top.laid.show_all
    {
        Cow::Borrowed(s)
    } else {
        let mut s = s.clone();
        s.atmos_overlay = top.atmos_overlay;
        s.lighting_enabled = top.lighting_enabled;
        s.laid.show_all = top.laid.show_all;
        Cow::Owned(s)
    }
}

/// The layers a grid is drawn as, back to front: the levels seen below it
/// ([`RenderSnapshot::below`]), deepest first, then the grid's own level,
/// each with the frame's presentation toggles from `top`.
pub fn stack_views<'a>(
    top: &RenderSnapshot,
    grid: &'a RenderSnapshot,
) -> Vec<Cow<'a, RenderSnapshot>> {
    grid.below
        .iter()
        .rev()
        .chain(std::iter::once(grid))
        .map(|s| with_toggles(top, s))
        .collect()
}

/// One layer of one grid to draw, and where.
pub struct DrawLayer<'a> {
    /// Where the grid sits in the snapshot grid's frame.
    pub pose: Pose,
    /// The layer.
    pub layer: &'a RenderSnapshot,
    /// Which way its images stand up in the frame: along the root of its
    /// grid's dock tree ([`GridLayer::sprite_up`]).
    pub up: Uprights,
    /// Whether it is the snapshot grid's own (drawn unturned).
    pub own: bool,
    /// Where its light is in the frame's light atlas, when its tiles are
    /// lit per pixel (the GPU's smooth lighting); `None` lights each tile
    /// quad by its tile's level.
    pub light: Option<LightRegion>,
}

/// Another grid, ready to draw: where it sits, which way its sprites stand
/// up, and its layers ([`stack_views`]).
pub struct OtherStack<'a> {
    /// Where the grid sits in the snapshot grid's frame.
    pub pose: Pose,
    /// Which way its images stand up in the frame.
    pub up: Uprights,
    /// Whether it is beneath every grid: something flung into space.
    pub beneath: bool,
    /// Its layers, back to front.
    pub stack: Vec<Cow<'a, RenderSnapshot>>,
}

impl OtherStack<'_> {
    fn layers(&self) -> impl Iterator<Item = DrawLayer<'_>> {
        self.stack.iter().map(|layer| DrawLayer {
            pose: self.pose,
            up: self.up,
            layer,
            own: false,
            light: None,
        })
    }
}

/// Every layer of every grid, back to front: what was flung into space
/// first, then by depth below the viewer's
/// level, deepest first, and at each depth the other grids in id order,
/// then the snapshot grid. Drawing all grids' layers together by depth
/// keeps a deck from covering a ship flying above it, and a ship below
/// from covering the decks above it.
pub fn layers_back_to_front<'a>(
    others: &'a [OtherStack<'a>],
    own: &'a [Cow<'a, RenderSnapshot>],
    own_up: Uprights,
) -> Vec<DrawLayer<'a>> {
    let mut out: Vec<DrawLayer<'a>> = others
        .iter()
        .filter(|o| !o.beneath)
        .flat_map(OtherStack::layers)
        .chain(own.iter().map(|layer| DrawLayer {
            pose: Pose::IDENTITY,
            up: own_up,
            layer,
            own: true,
            light: None,
        }))
        .collect();
    // Stable: equal depths keep grid order.
    out.sort_by_key(|l| std::cmp::Reverse(l.layer.depth));
    let beneath = others
        .iter()
        .filter(|o| o.beneath)
        .flat_map(OtherStack::layers);
    out.splice(0..0, beneath);
    out
}

/// Every other grid's pose, sprite "up" and [`stack_views`], in id order,
/// then those adrift, then what was flung.
pub fn other_stacks(top: &RenderSnapshot) -> Vec<OtherStack<'_>> {
    top.grids
        .others
        .iter()
        .chain(&top.grids.adrift)
        .map(|l: &GridLayer| OtherStack {
            pose: Pose::from_transform(&l.pose),
            up: Uprights::layer(l),
            beneath: false,
            stack: stack_views(top, &l.snapshot),
        })
        .chain(top.grids.flung.iter().map(|f| {
            // Smaller by a pose that shrinks as it turns.
            let pose = Pose::from_transform(&f.layer.pose).shrunk(f.size as f32 / 1000.0);
            let up = Pose {
                dx: 0.0,
                dy: 0.0,
                ..pose
            };
            OtherStack {
                pose,
                up: Uprights::all(up),
                beneath: true,
                stack: stack_views(top, &f.layer.snapshot),
            }
        }))
        .collect()
}

/// One drawn layer's solid tiles, the marks on them, construction sites and entities.
pub fn push_grid(assets: &RenderAssets, l: &DrawLayer, camera: &Camera, quads: &mut Vec<Quad>) {
    push_ground(assets, l, camera, quads);
    push_above(assets, l, camera, quads);
}

/// A drawn layer's solid tiles and what is laid over them.
pub fn push_ground(assets: &RenderAssets, l: &DrawLayer, camera: &Camera, quads: &mut Vec<Quad>) {
    push_layer_tiles(assets, l, camera, quads);
    push_coats(assets, l, camera, quads);
}

/// All of a drawn layer that goes over its [`push_ground`].
pub fn push_above(assets: &RenderAssets, l: &DrawLayer, camera: &Camera, quads: &mut Vec<Quad>) {
    push_dabs(&l.layer.marks, l.pose, quads);
    let first = quads.len();
    push_ghosts(assets, l.layer, l.pose, l.up.tiles, quads);
    push_sites(assets, l.layer, camera, l.pose, l.up.tiles, quads);
    if let Some((from, alpha)) = l.up.fade {
        // Sites are drawn once, in whichever picture shows more.
        if alpha > 127 {
            quads.truncate(first);
            push_ghosts(assets, l.layer, l.pose, from, quads);
            push_sites(assets, l.layer, camera, l.pose, from, quads);
        }
    }
    let shine = Shine {
        coloured: l.light.is_some() && l.layer.lighting_enabled,
        glow: glows(assets, l),
    };
    push_entities(assets, l.layer, camera, l.pose, l.up.sprites, shine, quads);
}

/// Whether layer `l` draws glow: the viewer's own level does, levels seen
/// below it do not, and nothing does with effects off.
fn glows(assets: &RenderAssets, l: &DrawLayer) -> bool {
    l.layer.depth == 0 && !assets.no_effects
}

/// A drawn layer's tiles, standing along its tiles' up; while
/// its grid swings to a new up, the tiles as they stood before go over
/// them, fading out.
pub fn push_layer_tiles(
    assets: &RenderAssets,
    l: &DrawLayer,
    camera: &Camera,
    quads: &mut Vec<Quad>,
) {
    let at = TilesAt {
        pose: l.pose,
        up: l.up.tiles,
        light: l.light,
        glow: glows(assets, l),
    };
    push_tiles(assets, l.layer, camera, at, quads);
    push_paint(assets, l.layer, camera, at, quads);
    push_shapes(assets, l.layer, camera, at, quads);
    if let Some((from, alpha)) = l.up.fade {
        let first = quads.len();
        let at = TilesAt { up: from, ..at };
        push_tiles(assets, l.layer, camera, at, quads);
        push_paint(assets, l.layer, camera, at, quads);
        push_shapes(assets, l.layer, camera, at, quads);
        fade(&mut quads[first..], alpha);
    }
}

/// Scale the quads' opacity by `alpha` (255 = unchanged).
pub fn fade(quads: &mut [Quad], alpha: u8) {
    for quad in quads {
        quad.mul[3] = (u16::from(quad.mul[3]) * u16::from(alpha) / 255) as u8;
    }
}
