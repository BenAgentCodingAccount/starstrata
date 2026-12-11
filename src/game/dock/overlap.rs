//! Whether docking would overlap: a non-Space tile of the ship's tree on a
//! non-Space tile of the parent's tree, on the same level.
//!
//! Every grid of a dock tree sits in its root's tile space at an exact
//! quarter turn and whole-tile offset ([`Placement`]), which inverts
//! exactly. So instead of collecting the parent tree's tiles, each pair of
//! levels (one per tree, on the same root level) is checked only where
//! their bounding boxes meet: each ship tile there is mapped into the
//! parent-tree grid and its tile read directly. Disjoint pairs cost
//! nothing beyond the box test.

use super::*;

/// Where a grid's tiles land in another frame: tile `p` goes to
/// `rot(turn, p) + offset`, where `rot` turns a vector `turn` quarter turns
/// clockwise (y down). Tile `p` stands for its top-left corner, so a tile
/// turned about the origin corner (as [`turn_tile`] does) differs by the
/// corner's own move: that is folded into `offset`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Placement {
    turn: u8,
    offset: (i32, i32),
}

/// Turn vector `(x, y)` `turn` quarter turns clockwise (y down).
fn rot(turn: u8, (x, y): (i32, i32)) -> (i32, i32) {
    match turn % 4 {
        0 => (x, y),
        1 => (-y, x),
        2 => (-x, -y),
        _ => (y, -x),
    }
}

impl Placement {
    const IDENTITY: Placement = Placement {
        turn: 0,
        offset: (0, 0),
    };

    /// The placement of a link's child in its parent.
    fn of_link(link: &DockLink) -> Placement {
        // turn_tile(t, p) = rot(t, p) + turn_tile(t, 0, 0).
        let corner = turn_tile(link.turn, 0, 0);
        Placement {
            turn: link.turn % 4,
            offset: (corner.0 + link.offset.0, corner.1 + link.offset.1),
        }
    }

    fn apply(&self, p: (i32, i32)) -> (i32, i32) {
        let (x, y) = rot(self.turn, p);
        (x + self.offset.0, y + self.offset.1)
    }

    /// `self` then `outer`.
    fn then(&self, outer: &Placement) -> Placement {
        Placement {
            turn: (self.turn + outer.turn) % 4,
            offset: outer.apply(self.offset),
        }
    }

    fn inverse(&self) -> Placement {
        let back = (4 - self.turn) % 4;
        let (x, y) = rot(back, self.offset);
        Placement {
            turn: back,
            offset: (-x, -y),
        }
    }

    /// The tiles a `w` x `h` map covers in the frame, as inclusive
    /// `(min x, min y, max x, max y)`.
    fn bounds(&self, w: u16, h: u16) -> (i32, i32, i32, i32) {
        let (w, h) = (i32::from(w) - 1, i32::from(h) - 1);
        let corners = [(0, 0), (w, 0), (0, h), (w, h)].map(|p| self.apply(p));
        let xs = corners.map(|c| c.0);
        let ys = corners.map(|c| c.1);
        (
            *xs.iter().min().unwrap(),
            *ys.iter().min().unwrap(),
            *xs.iter().max().unwrap(),
            *ys.iter().max().unwrap(),
        )
    }
}

/// One level of a grid in a frame: its map, its placement there, and its
/// level there.
struct Placed<'a> {
    map: &'a TileMap,
    place: Placement,
    z: i32,
}

/// Grid `id` in its tree root's frame: its placement, and how many levels
/// up its level 0 is there.
fn to_root(grids: &Grids, id: GridId) -> (Placement, i32) {
    let (mut place, mut level, mut g) = (Placement::IDENTITY, 0i32, id);
    while let Some(link) = grids.docks.parent_link(g) {
        place = place.then(&Placement::of_link(link));
        level += i32::from(link.level);
        g = link.parent.grid;
    }
    (place, level)
}

/// Every level of every grid of `tree` (all under one root) in a frame:
/// `to_frame` places the tree's root there and shifts its levels.
fn place_tree<'a>(
    grids: &'a Grids,
    tree: &[GridId],
    to_frame: (Placement, i32),
) -> Vec<Placed<'a>> {
    let mut out = Vec::new();
    for &id in tree {
        let Some(grid) = grids.get(id) else { continue };
        let (place, level) = to_root(grids, id);
        let place = place.then(&to_frame.0);
        for (z, l) in grid.levels.iter() {
            out.push(Placed {
                map: &l.tile_map,
                place,
                z: i32::from(z) + level + to_frame.1,
            });
        }
    }
    out
}

/// Whether snapping the ship's tree (`ship_tree`, rooted at the link's
/// child) into place by `link` would overlap the parent's tree.
pub(super) fn overlaps(grids: &Grids, ship_tree: &BTreeSet<GridId>, link: &DockLink) -> bool {
    // Everything goes in the parent tree's root frame and levels; the ship
    // root goes in through the link, then up the parent's links.
    let parent_tree = grids.docks.tree(link.parent.grid);
    let parent = place_tree(grids, &parent_tree, (Placement::IDENTITY, 0));
    let (parent_place, parent_level) = to_root(grids, link.parent.grid);
    let to_parent_root = (
        Placement::of_link(link).then(&parent_place),
        i32::from(link.level) + parent_level,
    );
    let ship_tree: Vec<GridId> = ship_tree.iter().copied().collect();
    let ship = place_tree(grids, &ship_tree, to_parent_root);
    ship.iter().any(|s| parent.iter().any(|p| meet(s, p)))
}

/// Whether two placed levels have non-Space tiles on one frame tile.
fn meet(a: &Placed, b: &Placed) -> bool {
    if a.z != b.z {
        return false;
    }
    let (ax0, ay0, ax1, ay1) = a.place.bounds(a.map.width(), a.map.height());
    let (bx0, by0, bx1, by1) = b.place.bounds(b.map.width(), b.map.height());
    let (x0, y0, x1, y1) = (ax0.max(bx0), ay0.max(by0), ax1.min(bx1), ay1.min(by1));
    if x0 > x1 || y0 > y1 {
        return false;
    }
    let (a_back, b_back) = (a.place.inverse(), b.place.inverse());
    let solid = |map: &TileMap, (x, y): (i32, i32)| {
        let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else {
            return false;
        };
        map.tile(x, y).is_some_and(|k| k != TileKind::Space)
    };
    for y in y0..=y1 {
        for x in x0..=x1 {
            if solid(a.map, a_back.apply((x, y))) && solid(b.map, b_back.apply((x, y))) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::super::find::grid_ports;
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn placements_match_turn_tile_and_invert() {
        for turn in 0..4u8 {
            let mut link = DockLink::new(
                PortRef {
                    grid: GridId(0),
                    tile: (0, 0),
                    normal: (1, 0),
                    z: 0,
                },
                PortRef {
                    grid: GridId(1),
                    tile: (0, 0),
                    normal: (-1, 0),
                    z: 0,
                },
            );
            (link.turn, link.offset) = (turn, (5, -3));
            let place = Placement::of_link(&link);
            for (x, y) in [(0, 0), (3, 1), (-2, 7)] {
                assert_eq!(place.apply((x, y)), link.child_to_parent(x, y));
                assert_eq!(place.inverse().apply(place.apply((x, y))), (x, y));
                let twice = place.then(&place).apply((x, y));
                assert_eq!(twice, place.apply(place.apply((x, y))));
            }
        }
    }

    /// The plain check's first half: every non-Space tile of the parent
    /// tree, in its root's frame and levels.
    fn solid_root_tiles(grids: &Grids, parent: GridId) -> HashSet<(i32, i32, i32)> {
        let mut occupied = HashSet::new();
        for id in grids.docks.tree(parent) {
            for (z, level) in grids.get(id).unwrap().levels.iter() {
                let map = &level.tile_map;
                for y in 0..map.height() {
                    for x in 0..map.width() {
                        if map.tile(x, y) != Some(TileKind::Space) {
                            let p = grids.docks.to_root_tile(id, i32::from(x), i32::from(y));
                            occupied.insert((p.0, p.1, grids.docks.to_root_level(id, z)));
                        }
                    }
                }
            }
        }
        occupied
    }

    /// The plain check's second half: every tile of an undocked ship
    /// looked up in the set.
    fn overlaps_by_set(
        grids: &Grids,
        occupied: &HashSet<(i32, i32, i32)>,
        ship: GridId,
        link: &DockLink,
    ) -> bool {
        for (z, level) in grids.get(ship).unwrap().levels.iter() {
            let map = &level.tile_map;
            let parent_z = i16::try_from(i32::from(z) + i32::from(link.level)).unwrap();
            let pz = grids.docks.to_root_level(link.parent.grid, parent_z);
            for y in 0..map.height() {
                for x in 0..map.width() {
                    if map.tile(x, y) == Some(TileKind::Space) {
                        continue;
                    }
                    let p = link.child_to_parent(i32::from(x), i32::from(y));
                    let r = grids.docks.to_root_tile(link.parent.grid, p.0, p.1);
                    if occupied.contains(&(r.0, r.1, pz)) {
                        return true;
                    }
                }
            }
        }
        false
    }

    #[test]
    fn agrees_with_the_plain_check_across_the_demo_station() {
        let mut engine = crate::game::GameEngine::new_demo_scene();
        let ship = GridId(1);
        undock(engine.grids_mut(), ship, |_| false).unwrap();
        let grids = engine.grids();
        let tree: BTreeSet<GridId> = [ship].into();
        let occupied = solid_root_tiles(grids, GridId::PRIMARY);
        let docked = DockLink::new(
            grid_ports(grids.get(GridId::PRIMARY).unwrap())[0],
            grid_ports(grids.get(ship).unwrap())[0],
        );
        let (mut overlapping, mut clear) = (0, 0);
        // Every turn; offsets from outside the station's edge to well
        // inside it; the levels below, at and above.
        for turn in 0..4 {
            for dx in (-40..=8).step_by(4) {
                for dy in (-24..=24).step_by(4) {
                    for level_shift in [-1i16, 0, 1] {
                        let mut link = docked;
                        link.turn = turn;
                        link.offset = (docked.offset.0 + dx, docked.offset.1 + dy);
                        link.level += level_shift;
                        let fast = overlaps(grids, &tree, &link);
                        let plain = overlaps_by_set(grids, &occupied, ship, &link);
                        assert_eq!(fast, plain, "{link:?}");
                        if fast {
                            overlapping += 1;
                        } else {
                            clear += 1;
                        }
                    }
                }
            }
        }
        assert!(
            overlapping > 100 && clear > 100,
            "{overlapping} overlapping, {clear} clear"
        );
    }
}
