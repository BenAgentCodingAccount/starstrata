//! [`SightCache`]: what the possessed person saw in the last frame, used
//! again until something they see by changes.

use super::{look_around, SightField};
use crate::game::sector::SectorId;
use crate::game::world::{TileKind, TileState};
use crate::game::{GameEngine, GridId, GridTransform};
use crate::render::snapshot::{Cells, RenderSnapshot, TileCoat};

/// Where sight was from: the sector, the level in view and the tile; and
/// with what eyes.
type From = (SectorId, GridId, i16, (i32, i32), (u16, u16));

/// The sight of the last frame, and what it was worked out from.
#[derive(Debug, Default)]
pub struct SightCache {
    kept: Option<(From, Vec<DeckSeen>, SightField)>,
}

/// One grid's level as sight read it. Lists still shared with the snapshot
/// come from one and the same look at the world, so nothing on the level
/// changed.
#[derive(Debug)]
struct DeckSeen {
    pose: Option<GridTransform>,
    tiles: Cells<TileKind>,
    states: Cells<Option<TileState>>,
    coats: Cells<TileCoat>,
    light: Cells<u8>,
}

impl DeckSeen {
    fn of((pose, s): (Option<GridTransform>, &RenderSnapshot)) -> Self {
        DeckSeen {
            pose,
            tiles: s.tiles.clone(),
            states: s.tile_states.clone(),
            coats: s.coats.clone(),
            light: s.light.clone(),
        }
    }

    fn same(&self, (pose, s): (Option<GridTransform>, &RenderSnapshot)) -> bool {
        self.pose == pose
            && self.tiles.same(&s.tiles)
            && self.states.same(&s.tile_states)
            && self.coats.same(&s.coats)
            && self.light.same(&s.light)
    }
}

/// The layers of `snapshot` sight reads, the viewer's own first.
fn seen(
    snapshot: &RenderSnapshot,
) -> impl Iterator<Item = (Option<GridTransform>, &RenderSnapshot)> {
    let others = &snapshot.grids.others;
    (0..=others.len()).map(move |i| match i.checked_sub(1) {
        None => (None, snapshot),
        Some(i) => (Some(others[i].pose), &*others[i].snapshot),
    })
}

impl SightCache {
    /// [`look_around`], worked out again only when it may differ.
    pub fn look_around(
        &mut self,
        engine: &GameEngine,
        snapshot: &RenderSnapshot,
    ) -> Option<SightField> {
        let tile = engine.player_tile_in_view()?;
        let grid = engine.view_grid();
        let sector = engine.player_adrift().map_or(grid.sector, |b| b.sector);
        let at = (sector, grid.id, engine.view_z(), tile, engine.eyes());
        if engine.piloting().is_some() || !snapshot.lighting_enabled {
            return None;
        }
        let same = |(from, decks, _): &&(From, Vec<DeckSeen>, SightField)| {
            *from == at
                && decks.len() == seen(snapshot).count()
                && decks.iter().zip(seen(snapshot)).all(|(d, s)| d.same(s))
        };
        if let Some((.., field)) = self.kept.as_ref().filter(same) {
            return Some(field.clone());
        }
        let field = look_around(engine, snapshot)?;
        let decks = seen(snapshot).map(DeckSeen::of).collect();
        self.kept = Some((at, decks, field.clone()));
        Some(field)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::snapshot::SnapshotCache;

    #[test]
    fn kept_sight_is_as_worked_out_afresh() {
        let mut engine = GameEngine::new_demo_scene();
        let (mut world, mut sight) = (SnapshotCache::default(), SightCache::default());
        for tick in 0..6 {
            for frame in 0..4 {
                let mut s = world.snapshot(&engine, 0);
                if frame == 2 {
                    s.light.fill(1);
                }
                if frame == 3 {
                    s.grids.others[0].pose.x += 3000;
                }
                let fresh = look_around(&engine, &s);
                assert!(fresh.is_some());
                assert!(sight.look_around(&engine, &s) == fresh, "{tick} {frame}");
            }
            engine.tick();
        }
        let mut s = world.snapshot(&engine, 0);
        s.lighting_enabled = false;
        assert!(sight.look_around(&engine, &s).is_none());
        engine.release_player();
        assert!(sight.look_around(&engine, &s).is_none());
    }
}
