//! Making and breaking dock links: finding the best port pair for a ship
//! ([`find_dock`]), docking, undocking, and dropping links whose ports
//! are gone.

use super::overlap::overlaps;
use super::*;

/// How a dock candidate ranks: distance squared, then parent grid, parent
/// port and ship port, so the choice is deterministic.
pub(super) type DockRank = (i128, GridId, i16, (u16, u16), i16, (u16, u16));

/// Every port on every level of `grid`, lowest level first.
pub(super) fn grid_ports(grid: &Grid) -> Vec<PortRef> {
    grid.levels
        .iter()
        .flat_map(|(z, level)| {
            ports(&level.tile_map)
                .into_iter()
                .map(move |(tile, normal)| PortRef {
                    grid: grid.id,
                    tile,
                    z,
                    normal,
                })
        })
        .collect()
}

/// Centre of tile `(x, y)` of a grid in world units (1/65536 tiles).
fn world_centre(t: &GridTransform, x: i32, y: i32) -> (i64, i64) {
    let half = TRANSFORM_UNITS_PER_TILE / 2;
    t.to_parent(
        i64::from(x) * TRANSFORM_UNITS_PER_TILE + half,
        i64::from(y) * TRANSFORM_UNITS_PER_TILE + half,
    )
}

/// Find the dock for `ship`: its free port nearest to the spot outside a
/// free port of another grid, within [`DOCK_RANGE_TILES`] and
/// [`DOCK_MAX_ANGLE`] of square, on the same world level. The other grid
/// becomes the parent.
///
/// Errors say why Dock is not available, for the player to read.
pub fn find_dock(grids: &Grids, ship: GridId) -> Result<DockLink, &'static str> {
    let Some(ship_grid) = grids.get(ship) else {
        return Err("No such grid");
    };
    if ship_grid.anchored {
        return Err("Only a ship can dock: board one first");
    }
    if grids.docks.parent_link(ship).is_some() {
        return Err("Already docked");
    }
    let ship_tree: BTreeSet<GridId> = grids.docks.tree(ship).into_iter().collect();
    let in_use = |pos: Position| grids.docks.link_at(pos).is_some();
    let range = DOCK_RANGE_TILES * TRANSFORM_UNITS_PER_TILE;
    let range2 = i128::from(range) * i128::from(range);

    let mut candidates: Vec<(DockRank, DockLink)> = Vec::new();
    let ship_ports = grid_ports(ship_grid);
    for other in grids.in_sector(ship_grid.sector) {
        if ship_tree.contains(&other.id) {
            continue;
        }
        for port in grid_ports(other) {
            if in_use(port.position()) {
                continue;
            }
            let (pz, ptile) = (port.z, port.tile);
            let port_level = i32::from(other.transform.level) + i32::from(pz);
            let target = (
                i32::from(ptile.0) + i32::from(port.normal.0),
                i32::from(ptile.1) + i32::from(port.normal.1),
            );
            let target_world = world_centre(&other.transform, target.0, target.1);
            for &ship_port in &ship_ports {
                if in_use(ship_port.position()) {
                    continue;
                }
                let (sz, stile) = (ship_port.z, ship_port.tile);
                // Ports dock only on one world level.
                if i32::from(ship_grid.transform.level) + i32::from(sz) != port_level {
                    continue;
                }
                let link = DockLink::new(port, ship_port);
                let wanted = other
                    .transform
                    .angle
                    .wrapping_add(u16::from(link.turn) * QUARTER_TURN);
                if angle_delta(ship_grid.transform.angle, wanted).unsigned_abs() > DOCK_MAX_ANGLE {
                    continue;
                }
                let here =
                    world_centre(&ship_grid.transform, i32::from(stile.0), i32::from(stile.1));
                let (dx, dy) = (
                    i128::from(here.0 - target_world.0),
                    i128::from(here.1 - target_world.1),
                );
                let d2 = dx * dx + dy * dy;
                if d2 > range2 {
                    continue;
                }
                let rank: DockRank = (d2, other.id, pz, ptile, sz, stile);
                candidates.push((rank, link));
            }
        }
    }
    // The closest pair that can dock, at any quarter turn. A nearer pair
    // that can't (an overlap) does not hide it; when none can, the closest
    // pair's reason is given.
    candidates.sort_by_key(|(rank, _)| *rank);
    first_that_docks(&candidates, |link| {
        overlaps(grids, &ship_tree, link).then_some("Docking there would overlap")
    })
}

/// The first of `candidates` (closest first) that `refusal` lets dock.
/// When none does, the closest one's refusal; with no candidates, "No free
/// port in range".
pub(super) fn first_that_docks(
    candidates: &[(DockRank, DockLink)],
    refusal: impl Fn(&DockLink) -> Option<&'static str>,
) -> Result<DockLink, &'static str> {
    let mut first_refusal = None;
    for (_, link) in candidates {
        match refusal(link) {
            None => return Ok(*link),
            Some(why) => {
                first_refusal.get_or_insert(why);
            }
        }
    }
    Err(first_refusal.unwrap_or("No free port in range"))
}

/// Whether a craft can clamp on over `side`: there is something there, with
/// open space outside it.
pub(crate) fn can_clamp(grids: &Grids, side: &PortRef) -> bool {
    let Some(level) = grids.get(side.grid).and_then(|g| g.level(side.z)) else {
        return false;
    };
    let map = &level.tile_map;
    let out = |v: u16, n: i8| v.checked_add_signed(i16::from(n));
    let outside = match (
        out(side.tile.0, side.normal.0),
        out(side.tile.1, side.normal.1),
    ) {
        (Some(x), Some(y)) => map.tile(x, y),
        _ => None,
    };
    let here = map.tile(side.tile.0, side.tile.1);
    here.is_some_and(|kind| kind != TileKind::Space)
        && outside.is_none_or(|kind| kind == TileKind::Space)
}

/// Drop every link whose port on either side is no longer that port: an
/// airlock with the same one outside side (deconstructed, say, or built
/// round), or, [clamped](DockLink::clamped) on, with nothing left to hold on
/// to. A link never outlives its ports, so nobody walks, and no air or
/// power passes, through a port that is gone. Returns the dropped links;
/// their grids keep their transforms, as on undock.
pub fn drop_broken_links(grids: &mut Grids) -> Vec<DockLink> {
    let still_port = |grids: &Grids, side: &PortRef| {
        grids
            .get(side.grid)
            .and_then(|g| g.level(side.z))
            .and_then(|l| port_normal(&l.tile_map, side.tile.0, side.tile.1))
            == Some(side.normal)
    };
    let broken: Vec<DockLink> = grids
        .docks
        .links()
        .iter()
        .filter(|l| {
            let parent = match l.clamped {
                true => can_clamp(grids, &l.parent),
                false => still_port(grids, &l.parent),
            };
            !parent || !still_port(grids, &l.child)
        })
        .copied()
        .collect();
    for link in &broken {
        grids.docks.remove(link.child.grid);
        for side in [link.parent, link.child] {
            if let Some(level) = grids.get_mut(side.grid).and_then(|g| g.level_mut(side.z)) {
                level.atmos.notify_tile_change();
            }
        }
    }
    broken
}

/// Dock `ship` (see [`find_dock`]): add the link and snap the ship's tree
/// into place. Both grids' air is told the tiles changed, since the ports'
/// outside sides are now covered.
pub fn dock(grids: &mut Grids, ship: GridId) -> Result<DockLink, &'static str> {
    let link = find_dock(grids, ship)?;
    join(grids, link)?;
    Ok(link)
}

/// Dock by `link`: add it and snap the ship's tree into place. The caller
/// has made sure both ports are there and nothing overlaps.
pub(crate) fn join(grids: &mut Grids, link: DockLink) -> Result<(), &'static str> {
    grids.docks.add(link)?;
    update_transforms(grids);
    for side in [link.parent, link.child] {
        if let Some(level) = grids.get_mut(side.grid).and_then(|g| g.level_mut(side.z)) {
            level.atmos.notify_tile_change();
        }
    }
    Ok(())
}

/// Undock `ship` from its parent. Refused while `occupied` reports either
/// port tile (the dock system reports a person there). Seals both port
/// airlocks and removes the link in one step; the ship keeps its current
/// transform.
pub fn undock(
    grids: &mut Grids,
    ship: GridId,
    occupied: impl Fn(Position) -> bool,
) -> Result<DockLink, &'static str> {
    let Some(link) = grids.docks.parent_link(ship).copied() else {
        return Err("Not docked");
    };
    if occupied(link.parent.position()) || occupied(link.child.position()) {
        return Err("The port is not clear");
    }
    for side in [link.parent, link.child] {
        if let Some(level) = grids.get_mut(side.grid).and_then(|g| g.level_mut(side.z)) {
            if level.tile_map.tile(side.tile.0, side.tile.1) == Some(TileKind::Airlock) {
                let _ = level.tile_map.set_state(
                    side.tile.0,
                    side.tile.1,
                    TileState::Airlock { sealed: true },
                );
            }
            level.atmos.notify_tile_change();
        }
    }
    grids.docks.remove(ship);
    if let Some(ship) = grids.get_mut(ship) {
        ship.mined = Default::default();
    }
    Ok(link)
}
