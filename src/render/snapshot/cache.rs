//! [`SnapshotCache`]: the snapshot kept from one frame to the next. The
//! world only changes in a tick, ten times a second, or by what the player
//! just did; the frames between differ by where moving grids are drawn.

use bevy_ecs::entity::Entity;

use super::build::{build_unposed, pose_grids};
use super::ground::GroundCache;
use super::RenderSnapshot;
use crate::game::{GameEngine, GridId};

/// The last snapshot built, before anything a frame adds to it.
#[derive(Debug, Default)]
pub struct SnapshotCache {
    kept: Option<(View, RenderSnapshot)>,
    ground: GroundCache,
}

/// When, from where and as whom a snapshot was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct View {
    tick: u64,
    grid: GridId,
    z: i16,
    player: Option<Entity>,
}

impl View {
    fn of(engine: &GameEngine) -> Self {
        View {
            tick: engine.tick_count(),
            grid: engine.view_grid().id,
            z: engine.view_z(),
            player: engine.player(),
        }
    }
}

impl SnapshotCache {
    /// [`super::build_snapshot_blended`], from the kept snapshot when no
    /// tick ran since it was made and the view is the same. Whoever changes
    /// the world between ticks (an order planned, a debug key) must
    /// [`Self::forget`] it.
    pub fn snapshot(&mut self, engine: &GameEngine, blend: u32) -> RenderSnapshot {
        let view = View::of(engine);
        if self.kept.as_ref().is_none_or(|(of, _)| *of != view) {
            let mut fresh = build_unposed(engine, &mut self.ground);
            if let Some((_, old)) = &self.kept {
                share_grids(&mut fresh, old);
            }
            self.kept = Some((view, fresh));
        }
        let (_, kept) = self.kept.as_ref().expect("just made");
        let mut snapshot = kept.clone();
        pose_grids(&mut snapshot, engine, blend);
        snapshot
    }

    /// Build the next snapshot afresh: the world may have changed since.
    pub fn forget(&mut self) {
        if let Some((of, _)) = &mut self.kept {
            // Kept only to share what did not change.
            of.tick = u64::MAX;
        }
        self.ground = GroundCache::default();
    }
}

/// Have `new` share every list that is as it was in `old`, so what the
/// renderer made of them is good for another tick: most ticks change few
/// tiles, or none. (Not the air's pressure and
/// temperature, which only the air overlay draws and most ticks change.)
fn share_grids(new: &mut RenderSnapshot, old: &RenderSnapshot) {
    let view = new.grids.id;
    let was = |id: GridId| match old.grids.id == id {
        true => Some(old),
        false => {
            let mut others = old.grids.others.iter();
            others.find(|l| l.id == id).map(|l| &*l.snapshot)
        }
    };
    if let Some(old) = was(view) {
        share_levels(new, old);
    }
    for layer in &mut new.grids.others {
        if let Some(old) = was(layer.id) {
            share_levels(&mut layer.snapshot, old);
        }
    }
}

/// [`share_grids`] for one grid: its top level and those seen below.
fn share_levels(new: &mut RenderSnapshot, old: &RenderSnapshot) {
    share_lists(new, old);
    for below in &mut new.below {
        if let Some(old) = old.below.iter().find(|o| o.depth == below.depth) {
            share_lists(below, old);
        }
    }
}

/// Whether two lists of arrays are equal. Array by array, comparing them
/// takes many times as long.
fn flat<T: PartialEq, const N: usize>(a: &[[T; N]], b: &[[T; N]]) -> bool {
    a.as_flattened() == b.as_flattened()
}

fn share_lists(new: &mut RenderSnapshot, old: &RenderSnapshot) {
    new.tiles.share(&old.tiles);
    new.tile_states.share(&old.tile_states);
    new.headings.share(&old.headings);
    new.shapes.share(&old.shapes);
    new.light.share(&old.light);
    if !new.light_hue.same(&old.light_hue) && flat(&new.light_hue, &old.light_hue) {
        new.light_hue = old.light_hue.clone();
    }
    new.see_depth.share(&old.see_depth);
    new.roofs.share(&old.roofs);
    new.coats.share(&old.coats);
    new.paint.share(&old.paint);
    new.laid.all.share(&old.laid.all);
    new.laid.bare.share(&old.laid.bare);
    let (air, was) = (&mut new.atmos, &old.atmos);
    if flat(&air.flow, &was.flow) {
        air.flow = was.flow.clone();
    }
    air.thin.share(&was.thin);
    air.heat.share(&was.heat);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::snapshot::build_snapshot_blended;

    #[test]
    fn frames_from_the_cache_are_as_built_afresh() {
        let mut engine = GameEngine::new_demo_scene();
        let mut cache = SnapshotCache::default();
        for tick in 0..12 {
            if tick == 8 {
                engine.release_player();
            }
            for blend in [0, 20_000, 65_536] {
                let kept = cache.snapshot(&engine, blend);
                assert!(kept == build_snapshot_blended(&engine, blend), "{tick}");
            }
            engine.tick();
        }
        assert!(engine.look_at_next_level(true) || engine.look_at_next_level(false));
        assert!(cache.snapshot(&engine, 0) == build_snapshot_blended(&engine, 0));
    }

    #[test]
    fn what_a_tick_changes_shows_without_forgetting() {
        use crate::game::world::{Heading, SubfloorKind, TileKind, TileMap, TileState};
        type Change = fn(&mut TileMap);
        let changes: [Change; 9] = [
            |map| map.set_tile(3, 3, TileKind::Wall).unwrap(),
            |map| map.set_damage(3, 3, 90).unwrap(),
            |map| map.set_damage(3, 3, 0).unwrap(),
            |map| map.set_tile(3, 3, TileKind::Machine).unwrap(),
            |map| map.set_heading(3, 3, Heading::E).unwrap(),
            |map| {
                map.set_state(3, 3, TileState::Machine { on: false })
                    .unwrap()
            },
            |map| map.set_tile(3, 3, TileKind::Subfloor).unwrap(),
            |map| map.lay(3, 3, SubfloorKind::Cable).unwrap(),
            |map| map.set_tile(3, 3, TileKind::Space).unwrap(),
        ];
        let mut engine = GameEngine::new_with_test_room();
        let mut cache = SnapshotCache::default();
        cache.snapshot(&engine, 0);
        for (i, change) in changes.into_iter().enumerate() {
            change(engine.tile_map_mut());
            // The last one opens the room to space: watch its air go.
            for _ in 0..if i == 8 { 20 } else { 1 } {
                engine.tick();
                let kept = cache.snapshot(&engine, 0);
                assert!(kept == build_snapshot_blended(&engine, 0), "change {i}");
            }
        }
    }

    #[test]
    fn a_tick_that_changes_no_tile_shares_the_lists() {
        let mut engine = GameEngine::new_demo_scene();
        let mut cache = SnapshotCache::default();
        engine.tick();
        let before = cache.snapshot(&engine, 0);
        engine.tick();
        let after = cache.snapshot(&engine, 0);
        assert!(after.tiles.same(&before.tiles) && after.coats.same(&before.coats));
        let (a, b) = (&after.grids.others[0], &before.grids.others[0]);
        assert!(a.snapshot.tiles.same(&b.snapshot.tiles));
    }

    #[test]
    fn what_a_frame_adds_is_not_kept_and_a_change_shows_once_forgotten() {
        let mut engine = GameEngine::new_with_test_room();
        let mut cache = SnapshotCache::default();
        let mut first = cache.snapshot(&engine, 0);
        first.marks.clear();
        first.tiles[0] = crate::game::world::TileKind::Window;
        assert!(cache.snapshot(&engine, 0) == build_snapshot_blended(&engine, 0));
        let wall = crate::game::world::TileKind::Wall;
        engine.tile_map_mut().set_tile(3, 3, wall).unwrap();
        cache.forget();
        assert!(cache.snapshot(&engine, 0) == build_snapshot_blended(&engine, 0));
    }
}
