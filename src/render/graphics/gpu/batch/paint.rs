//! Floor paint ([`TilePaint`]) as quads, for both renderers: over the
//! tiles, and what stands on a painted plate again over that, cut out of
//! its own picture ([`crate::render::graphics::tilemap_renderer`]'s `cut`).

use super::glow::{glow_quad, tile_glow};
use super::tiles::{slot_quad, tile_light};
use super::{tinted, visible_tiles, ImageKey, Pose, Quad, QuadLight, Space, TilesAt};
use crate::game::world::Heading;
use crate::render::graphics::camera::Camera;
use crate::render::graphics::frame::RenderAssets;
use crate::render::graphics::tilemap_renderer::{
    is_drawn, unpowered_machines, SpriteSlot, TileSource, TileVisual, MACHINE_OFF_DIM,
};
use crate::render::snapshot::{ArtLook, Cell, RenderSnapshot};

/// How strongly emblems and words cover the plate: it shows through a bit,
/// so they lie in it, not on it.
const ART_ALPHA: u8 = 222;

fn tint_of(art: &ArtLook) -> [u8; 3] {
    let (r, g, b) = art.color;
    [r, g, b]
}

/// The pictures of `art` on the plate `(x, y)` of a grid at `pose`, in its
/// colour and turned as it was painted.
pub(super) fn art_quads(art: &ArtLook, (x, y): (f32, f32), pose: Pose) -> [Option<Quad>; 2] {
    let pose = pose.upright_about(pose.quarter_turned(art.turns), x + 0.5, y + 0.5);
    let [r, g, b] = tint_of(art);
    let quad = |cell: Cell, left: f32, wide: f32| Quad {
        mul: [r, g, b, 255],
        pose,
        ..Quad::image(
            Space::World,
            [x + left, y, x + left + wide, y + 1.0],
            cell.into(),
        )
    };
    let [one, two] = art.cells;
    match art.whole {
        true => [one.map(|cell| quad(cell, 0.0, 1.0)), None],
        false => [
            one.map(|cell| quad(cell, 0.0, 0.5)),
            two.map(|cell| quad(cell, 0.5, 0.5)),
        ],
    }
}

/// The painted tiles of `snapshot` in view, lit and stood up as
/// [`super::push_tiles`] does with the same `at`, right after it. Where
/// the plate shows what is laid under it no paint is drawn.
pub fn push_paint(
    assets: &RenderAssets,
    snapshot: &RenderSnapshot,
    camera: &Camera,
    at: TilesAt,
    quads: &mut Vec<Quad>,
) {
    if snapshot.paint.is_empty() {
        return;
    }
    let (x0, y0, x1, y1) = visible_tiles(camera, at.pose);
    let turns = at.pose.turns_to(at.up);
    let unpowered = unpowered_machines(snapshot);
    let mode = snapshot.atmos_overlay;
    let tilemap = &assets.tilemap;
    let plate = tilemap.tile_images(TileVisual::Floor).map(|images| {
        let heading = images.pick(Heading::S).image;
        SpriteSlot::Tile(TileVisual::Floor, heading)
    });
    for paint in &snapshot.paint {
        let (tx, ty) = (u32::from(paint.x), u32::from(paint.y));
        let seen = (x0..x1).contains(&(tx as i32)) && (y0..y1).contains(&(ty as i32));
        let idx = ty as usize * snapshot.width as usize + tx as usize;
        if !seen || snapshot.roof_at(idx) {
            continue;
        }
        let mut look = tilemap.tile_look_turned(snapshot, tx, ty, &unpowered, turns);
        let TileSource::Sprite(SpriteSlot::Tile(visual, heading)) = look.source else {
            continue;
        };
        if snapshot.laid.show_all || !look.laid.is_empty() || !is_drawn(snapshot, tx, ty, &look) {
            continue;
        }
        let bare = visual == TileVisual::Floor;
        if !bare && tilemap.cut_images(visual).is_none() {
            continue;
        }
        let light = tile_light(at.light, &mut look, turns);
        let (x, y) = (tx as f32, ty as f32);
        let rect = [x, y, x + 1.0, y + 1.0];
        let first = quads.len();
        // Any slot does for a picture: only its image is replaced.
        let own = SpriteSlot::Tile(visual, heading);
        let picture = |id, heading: Heading, (r, g, b): (u8, u8, u8)| {
            let (images, _) = assets.sprites.images(id)?;
            let mut quad = slot_quad(own, &look, mode, rect, false);
            quad.image = ImageKey::Entity(id, images.pick(heading).image);
            quad.mul = tinted(quad.mul, [r, g, b]);
            Some(quad)
        };
        // A plate goes under what stands on it, to hide the picture drawn
        // with its tile.
        let floor = match paint.floor {
            Some((id, color)) => picture(id, Heading::S, color),
            None => plate
                .filter(|_| !bare)
                .map(|slot| slot_quad(slot, &look, mode, rect, false)),
        };
        quads.extend(floor);
        let marking = paint.marking;
        quads.extend(marking.and_then(|(id, turn, color)| picture(id, turn.turned(turns), color)));
        let art_from = quads.len();
        if let Some(art) = paint.art {
            quads.extend(art_quads(&art, (x, y), at.pose).into_iter().flatten());
            let turns = (4 - art.turns) % 4;
            for quad in &mut quads[art_from..] {
                quad.mul = tinted(slot_quad(own, &look, mode, rect, false).mul, tint_of(&art));
                quad.mul[3] = ART_ALPHA;
                quad.light = light.map(|light| QuadLight { turns, ..light });
            }
        }
        let art = art_from..quads.len();
        if !bare {
            let mut quad = slot_quad(own, &look, mode, rect, look.flip_x);
            quad.image = ImageKey::TileCut(visual.index() as u8, heading);
            quads.push(quad);
            if look.dim {
                quads.push(Quad::solid(Space::World, rect, MACHINE_OFF_DIM));
            } else if at.glow && look.band.is_none() {
                let dark = &snapshot.power.dark_lights;
                let shining = dark.binary_search(&(paint.x, paint.y)).is_err();
                let key = tile_glow(assets, own).filter(|_| shining);
                quads.extend(key.map(|key| glow_quad(&quad, key)));
            }
        }
        let pose = match turns {
            0 => at.pose,
            _ => at.pose.upright_about(at.up, x + 0.5, y + 0.5),
        };
        // An emblem lies as it was painted, however the view turns.
        for (i, quad) in quads.iter_mut().enumerate().skip(first) {
            if !art.contains(&i) {
                quad.pose = pose;
                quad.light = light;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::defs::Defs;
    use crate::game::world::{Marking, Paint, TileKind, TileMap};
    use crate::game::GameEngine;
    use crate::render::snapshot::build_snapshot;

    /// The quads of tile `(4, 4)` of a room, a `kind` on a plate with a
    /// blue corner in its north-east, painted red below or not, after
    /// `change`.
    fn quads(
        kind: TileKind,
        red: bool,
        up: Pose,
        change: impl FnOnce(&mut TileMap),
    ) -> Vec<ImageKey> {
        let mut engine = GameEngine::new_with_test_room();
        let defs = Defs::builtin();
        let paint = Paint {
            floor: red.then(|| defs.paint.colors[4].id),
            marking: Some(Marking {
                pattern: defs.paint.patterns[1].id,
                turn: Heading::E,
                color: defs.paint.colors[11].id,
            }),
            art: None,
        };
        let map = engine.tile_map_mut();
        map.set_tile(4, 4, kind).unwrap();
        map.set_paint(4, 4, paint).unwrap();
        change(map);
        let mut snapshot = build_snapshot(&engine);
        snapshot.power.dark_lights.clear();
        snapshot.power.unpowered_machines.clear();
        let mut assets = RenderAssets::new();
        assets.load_from(std::path::Path::new("assets"), defs);
        let at = TilesAt {
            pose: Pose::IDENTITY,
            up,
            light: None,
            glow: true,
        };
        let mut camera = Camera::new(640, 640);
        camera.set_position(4.5, 4.5);
        let mut out = Vec::new();
        push_paint(&assets, &snapshot, &camera, at, &mut out);
        out.iter().map(|q| q.image).collect()
    }

    fn corner(heading: Heading) -> ImageKey {
        let defs = Defs::builtin();
        let sprites = crate::render::sprite_registry::SpriteRegistry::new(defs);
        let id = sprites.paint_pattern(defs.paint.patterns[1].id).unwrap();
        ImageKey::Entity(id, heading)
    }

    #[test]
    fn bare_floor_gets_only_its_paint() {
        let marked = quads(TileKind::Floor, false, Pose::IDENTITY, |_| ());
        assert_eq!(marked, [corner(Heading::E)]);
        let red = quads(TileKind::Floor, true, Pose::IDENTITY, |_| ());
        assert_eq!(red.len(), 2, "the plate, then the corner");
        assert_eq!(red[1], corner(Heading::E));
    }

    #[test]
    fn what_stands_on_paint_is_drawn_over_it_and_glows() {
        let lamp = TileVisual::Lamp.index() as u8;
        assert_eq!(
            quads(TileKind::Lamp, false, Pose::IDENTITY, |_| ()),
            [
                ImageKey::Tile(TileVisual::Floor.index() as u8, Heading::S),
                corner(Heading::E),
                ImageKey::TileCut(lamp, Heading::S),
                ImageKey::TileGlow(lamp, Heading::S),
            ]
        );
    }

    #[test]
    fn a_marking_stays_on_its_side_of_the_plate_however_the_view_turns() {
        let up = Pose::turn(0x8000);
        let turned = quads(TileKind::Floor, false, up, |_| ());
        assert_eq!(turned, [corner(Heading::W)]);
    }

    #[test]
    fn paint_under_a_wall_is_not_drawn() {
        let wall = quads(TileKind::Wall, true, Pose::IDENTITY, |_| ());
        assert!(wall.is_empty());
    }
}
