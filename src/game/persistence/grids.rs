//! Save records of grids and their levels: [`grid_record`] writes one,
//! [`grid_from_record`] reads it back. Power and light are derived, so they
//! are neither saved nor restored here.

use crate::game::atmosphere::{Atmosphere, GAS_COUNT};
use crate::game::defs::Defs;
use crate::game::grid::{Grid, GridId, GridTransform, GridVelocity};
use crate::game::level::{Level, Levels};
use crate::game::power::battery;
use crate::game::sector::SectorMap;
use crate::game::state::{GridRecord, LevelRecord, TileStateRecord};
use crate::game::world::{
    discriminant_to_tile, tile_to_discriminant, SubfloorSet, TileKind, TileMap, TileState, Underlay,
};

use super::validate::{bad, LoadError};

/// The save record of one grid.
pub(super) fn grid_record(grid: &Grid) -> GridRecord {
    let t = grid.transform;
    GridRecord {
        id: grid.id.0,
        transform: (t.x, t.y, t.angle, t.level),
        sector: grid.sector,
        anchored: grid.anchored,
        velocity: (grid.velocity.x, grid.velocity.y, grid.velocity.angle),
        lowest: grid.levels.lowest(),
        levels: grid.levels.iter().map(|(_, l)| level_record(l)).collect(),
        owner: grid.owner,
        mining_on: grid.mining_on,
        auto_mine: grid.auto_mine,
        mined: grid.mined.clone(),
        unfinished: grid.unfinished,
        pipes: grid.pipes.nets.clone(),
        name: grid.name.clone(),
        machine_log: grid.machine_log.clone(),
    }
}

/// The save record of one level.
fn level_record(level: &Level) -> LevelRecord {
    let map = &level.tile_map;
    let (w, h) = (map.width(), map.height());
    let mut tiles = Vec::with_capacity(w as usize * h as usize);
    let mut subfloor = Vec::with_capacity(w as usize * h as usize);
    let laid = map.laid_cells().iter().map(|set| set.bits()).collect();
    let mut tile_states = Vec::new();
    for y in 0..h {
        for x in 0..w {
            // The same table the loader reads with (`discriminant_to_tile`).
            tiles.push(tile_to_discriminant(
                map.tile(x, y).expect("tile in bounds"),
            ));
            subfloor.push(map.has_subfloor(x, y));
            if let Some(state) = map.state(x, y) {
                tile_states.push(TileStateRecord { x, y, state });
            }
        }
    }
    LevelRecord {
        tile_overrides: level.tile_overrides().clone(),
        tile_headings: map.headings().clone(),
        stockpiles: level.stockpiles.clone(),
        batteries: level.batteries.clone(),
        mining: level.mining.clone(),
        turrets: level.turrets.clone(),
        refining: level.refining.clone(),
        melters: level.melters.clone(),
        trays: level.trays.clone(),
        fabricators: level.fabricators.clone(),
        installed_parts: level.installed_parts.clone(),
        radars: level.radars.clone(),
        fittings: level.fittings.clone(),
        wired: level.wired.clone(),
        tile_damage: map.damaged().clone(),
        tile_materials: map.materials().clone(),
        tile_made: map.all_made().clone(),
        tile_paint: map.painted().clone(),
        tile_shapes: map.shapes().clone(),
        veins: map.veins().clone(),
        tile_wrecks: map.wrecks().clone(),
        fixtures: map.fixtures().clone(),
        map_width: w,
        map_height: h,
        tiles,
        underlay: map.underlay() as u8,
        subfloor,
        laid,
        atmos_amounts: level.atmos.amounts.to_vec(),
        atmos_temperatures: level.atmos.temperatures.clone(),
        atmos_energy: level.atmos.energy().to_vec(),
        atmos_pending: level.atmos.pending(map),
        tile_states,
    }
}

/// Rebuild a grid from its save record. Power and light are derived and
/// left empty: the engine recomputes them after loading.
///
/// Fails when the record has no levels, levels of different sizes, more
/// levels than fit above `lowest`, or a level that fails
/// [`level_from_record`]: no save the game writes is like that.
pub(super) fn grid_from_record(
    record: &GridRecord,
    defs: &Defs,
    map: &SectorMap,
) -> Result<Grid, LoadError> {
    let levels = record
        .levels
        .iter()
        .map(|level| level_from_record(level, defs))
        .collect::<Result<_, _>>()
        .map_err(|e| bad(format!("grid {}: {}", record.id, e.0)))?;
    let levels = Levels::from_levels(record.lowest, levels).ok_or_else(|| {
        bad(format!(
            "grid {} has no levels, levels of different sizes, or too many",
            record.id
        ))
    })?;
    let (x, y, angle, level) = record.transform;
    let mut grid = Grid::new(
        GridId(record.id),
        levels,
        GridTransform { x, y, angle, level },
        record.anchored,
    );
    if !map.has(record.sector) {
        return Err(bad(format!(
            "grid {} is in sector {}, which there is not",
            record.id, record.sector.0
        )));
    }
    grid.sector = record.sector;
    grid.owner = record.owner;
    grid.mining_on = record.mining_on;
    grid.auto_mine = record.auto_mine;
    grid.mined.clone_from(&record.mined);
    grid.unfinished = record.unfinished;
    if !crate::game::pipes::are_valid(&record.pipes) {
        return Err(bad(format!("grid {}'s pipes are out of order", record.id)));
    }
    grid.pipes.nets.clone_from(&record.pipes);
    grid.name.clone_from(&record.name);
    if record.machine_log.0.len() > crate::game::machine_log::KEPT {
        return Err(bad(format!("grid {}'s machine log is too long", record.id)));
    }
    grid.machine_log.clone_from(&record.machine_log);
    let (vx, vy, vangle) = record.velocity;
    grid.velocity = GridVelocity {
        x: vx,
        y: vy,
        angle: vangle,
    };
    Ok(grid)
}

/// Rebuild a level from its save record, power and light left empty.
///
/// Fails unless the map is at least 1x1 and the record holds exactly one
/// known tile, one subfloor flag and one known set of laid things per
/// cell. That also bounds the map's
/// size by the save's: a small save can't ask for a huge map. Fails too
/// when a tile state, heading, damage, wall fixture, override or stockpile
/// tile is off the map, a battery's charge is on no battery or over what it
/// holds, a mining module's work is on no module or already enough, a turret's wait
/// is on no turret or too long, a refinery's ore is in no refinery or not what one holds, a fabricator holds what it could not, or a door's or an airlock's state sits on another kind of tile, or a tile is of a
/// material `defs` has none of for its kind, or paint is on no floor plate or
/// not in `defs`.
fn level_from_record(record: &LevelRecord, defs: &Defs) -> Result<Level, LoadError> {
    let (w, h) = (record.map_width, record.map_height);
    let cells = w as usize * h as usize;
    if cells == 0
        || record.tiles.len() != cells
        || record.subfloor.len() != cells
        || record.laid.len() != cells
    {
        return Err(bad(format!(
            "a {w}x{h} level holds {} tiles, {} subfloor flags and {} laid sets",
            record.tiles.len(),
            record.subfloor.len(),
            record.laid.len()
        )));
    }
    let mut tile_map = TileMap::filled(w, h, TileKind::Floor);
    for (idx, &tile_byte) in record.tiles.iter().enumerate() {
        let x = (idx % w as usize) as u16;
        let y = (idx / w as usize) as u16;
        let kind = discriminant_to_tile(tile_byte)
            .map_err(|_| bad(format!("unknown tile {tile_byte} at ({x}, {y})")))?;
        tile_map.set_tile(x, y, kind).map_err(set_failed)?;
    }
    // Level-wide underlay (0 = Ground, 1 = Space, 2 = Open).
    tile_map.set_underlay(match record.underlay {
        0 => Underlay::Ground,
        1 => Underlay::Space,
        2 => Underlay::Open,
        other => return Err(bad(format!("unknown underlay {other}"))),
    });
    let on_map = |x: u16, y: u16, what: &str| {
        if x < w && y < h {
            Ok(())
        } else {
            Err(bad(format!(
                "{what} at ({x}, {y}) is off the {w}x{h} level"
            )))
        }
    };
    for (idx, &flag) in record.subfloor.iter().enumerate() {
        let x = (idx % w as usize) as u16;
        let y = (idx / w as usize) as u16;
        tile_map.set_subfloor(x, y, flag).map_err(set_failed)?;
    }
    for (idx, &bits) in record.laid.iter().enumerate() {
        let x = (idx % w as usize) as u16;
        let y = (idx / w as usize) as u16;
        let set = SubfloorSet::from_bits(bits)
            .ok_or_else(|| bad(format!("unknown things laid ({bits:#06x}) at ({x}, {y})")))?;
        tile_map.set_laid(x, y, set).map_err(set_failed)?;
    }
    for ts in &record.tile_states {
        on_map(ts.x, ts.y, "a tile state")?;
        let tile = tile_map.tile(ts.x, ts.y);
        // A door's or an airlock's state belongs on a door or an airlock;
        // a machine's on whatever tile can be switched (defs decide).
        use crate::game::remains::holder::Kind;
        let fits = match ts.state {
            TileState::Door { .. } => tile == Some(TileKind::Door),
            TileState::Airlock { .. } => tile == Some(TileKind::Airlock),
            TileState::Machine { .. } => true,
            TileState::Working { .. } => tile.is_some_and(|k| Kind::of(k).is_some()),
        };
        if !fits {
            return Err(bad(format!(
                "a {:?} state on a {tile:?} at ({}, {})",
                ts.state, ts.x, ts.y
            )));
        }
        tile_map
            .set_state(ts.x, ts.y, ts.state)
            .map_err(set_failed)?;
    }
    for (&(x, y), &heading) in &record.tile_headings {
        on_map(x, y, "a tile heading")?;
        tile_map.set_heading(x, y, heading).map_err(set_failed)?;
    }
    for (&(x, y), &lost) in &record.tile_damage {
        on_map(x, y, "tile damage")?;
        tile_map.set_damage(x, y, lost).map_err(set_failed)?;
    }
    for (&(x, y), &wreck) in &record.tile_wrecks {
        on_map(x, y, "a wreck")?;
        let leaves = defs.tile(wreck.was).wreck;
        if leaves.is_none() || leaves != tile_map.tile(x, y) {
            return Err(bad(format!(
                "the tile at ({x}, {y}) is no wreck of a {:?}",
                wreck.was
            )));
        }
        tile_map.set_wreck(x, y, wreck).map_err(set_failed)?;
    }
    for (&(x, y), &shape) in &record.tile_shapes {
        on_map(x, y, "a tile shape")?;
        let set = tile_map.set_shape(x, y, Some(shape));
        set.map_err(|_| bad(format!("the tile at ({x}, {y}) takes no shape")))?;
    }
    for (&(x, y), &material) in &record.tile_materials {
        on_map(x, y, "a tile material")?;
        let of = defs.material(material).map(|m| m.of);
        // A wreck keeps the material of what it was.
        let kind = match tile_map.wreck(x, y) {
            Some(wreck) => Some(wreck.was),
            None => tile_map.tile(x, y),
        };
        if of.is_none() || of != kind {
            return Err(bad(format!(
                "material {} does not fit the tile at ({x}, {y})",
                material.0
            )));
        }
        tile_map
            .set_material(x, y, Some(material))
            .map_err(set_failed)?;
    }
    for (&at, made) in &record.tile_made {
        on_map(at.0, at.1, "what something is made of")?;
        tile_map.set_made(at, made.clone()).map_err(set_failed)?;
    }
    let known = |v: &crate::game::world::Vein| defs.item(v.ore).is_some();
    if !record.veins.tiles.values().all(known) {
        return Err(bad("a vein is of no ore there is".to_string()));
    }
    tile_map.restore_veins(&record.veins).map_err(set_failed)?;
    for (&(x, y), &paint) in &record.tile_paint {
        on_map(x, y, "paint")?;
        if paint.is_plain() || !defs.paint.knows(paint) || !tile_map.takes_paint(x, y) {
            return Err(bad(format!(
                "the tile at ({x}, {y}) can't be painted {paint:?}"
            )));
        }
        tile_map.set_paint(x, y, paint).map_err(set_failed)?;
    }
    for (&at, &fixture) in &record.fixtures {
        on_map(at.0, at.1, "a wall fixture")?;
        if !defs.has_fixture(fixture.kind) || !defs.displays.knows(fixture.shows) {
            return Err(bad(format!("what hangs at {at:?} is not known")));
        }
        tile_map
            .set_fixture(at, Some(fixture))
            .map_err(set_failed)?;
    }
    let mut level = Level::new(tile_map);
    for (&(x, y), tile_override) in &record.tile_overrides {
        on_map(x, y, "a tile override")?;
        level.set_tile_override(x, y, tile_override.clone());
    }
    for &(x, y) in record.stockpiles.keys() {
        on_map(x, y, "a stockpile tile")?;
    }
    level.stockpiles.clone_from(&record.stockpiles);
    for &(x, y) in record.installed_parts.keys() {
        on_map(x, y, "a machine's part")?;
    }
    level.installed_parts.clone_from(&record.installed_parts);
    for (&(x, y), &charge) in &record.batteries {
        on_map(x, y, "a battery's charge")?;
        let most = battery::of_tile(&level, defs.battery(), (x, y)).capacity;
        if level.tile_map.tile(x, y) != Some(TileKind::Battery) || charge > most {
            return Err(bad(format!(
                "the tile at ({x}, {y}) is no battery holding {charge}"
            )));
        }
    }
    level.batteries.clone_from(&record.batteries);
    let cycle = defs.mining().mine_ticks * 100;
    for (&(x, y), &done) in &record.mining {
        on_map(x, y, "a mining module's work")?;
        if level.tile_map.tile(x, y) != Some(TileKind::MiningModule) || done >= cycle {
            return Err(bad(format!(
                "the tile at ({x}, {y}) is no mining module with {done} work done"
            )));
        }
    }
    level.mining.clone_from(&record.mining);
    let longest = defs.turret().fire_cooldown_ticks;
    for (&(x, y), &wait) in &record.turrets {
        on_map(x, y, "a turret's wait")?;
        if level.tile_map.tile(x, y) != Some(TileKind::LaserTurret) || wait > longest {
            return Err(bad(format!(
                "the tile at ({x}, {y}) is no turret waiting {wait} ticks"
            )));
        }
    }
    level.turrets.clone_from(&record.turrets);
    for (&(x, y), load) in &record.refining {
        on_map(x, y, "a refinery's ore")?;
        let recipe = defs.refining.recipe(load.ore);
        let fits = level.tile_map.tile(x, y) == Some(TileKind::Refinery)
            && recipe.is_some_and(|r| {
                load.count > 0
                    && defs.refining.takes(r, load.count) == load.count
                    && load.done < load.work(r)
            });
        if !fits {
            return Err(bad(format!(
                "the tile at ({x}, {y}) is no refinery holding {load:?}"
            )));
        }
    }
    level.refining.clone_from(&record.refining);
    for (&(x, y), &ml) in &record.melters {
        on_map(x, y, "a melter's ice")?;
        let there = level.tile_map.tile(x, y) == Some(TileKind::WaterMelter);
        if !there || ml > defs.pipes.water.melter_ml {
            return Err(bad(format!(
                "the tile at ({x}, {y}) is no ice melter holding {ml} ml"
            )));
        }
    }
    level.melters.clone_from(&record.melters);
    for (&(x, y), tray) in &record.trays {
        on_map(x, y, "a tray's crop")?;
        let known = |c: u16| defs.crops.crop(c).is_some();
        let grows = tray.plant.as_ref().map(|p| p.crop);
        let health = tray.plant.as_ref().map_or(0, |p| p.health);
        if !tray.sow.into_iter().chain(grows).all(known)
            || health > crate::game::farming::FULL_HEALTH
        {
            return Err(bad(format!("the tray at ({x}, {y}) can't be at {tray:?}")));
        }
    }
    level.trays.clone_from(&record.trays);
    for (&(x, y), its) in &record.fabricators {
        on_map(x, y, "a fabricator's queue")?;
        // Its tile may have been broken this tick: it is emptied the next.
        if !its.is_valid(defs) {
            return Err(bad(format!(
                "the fabricator at ({x}, {y}) can't be at {its:?}"
            )));
        }
    }
    level.fabricators.clone_from(&record.fabricators);
    for &(x, y) in record.radars.keys() {
        on_map(x, y, "a radar's wait")?;
    }
    if !crate::game::sensors::are_valid(&record.radars, defs) {
        return Err(bad("a radar waits longer than one can".to_string()));
    }
    level.radars.clone_from(&record.radars);
    for (&(x, y), its) in &record.fittings {
        on_map(x, y, "a pump's setting")?;
        if !its.is_valid(&defs.pipes) {
            return Err(bad(format!("the pump at ({x}, {y}) can't be set {its:?}")));
        }
    }
    level.fittings.clone_from(&record.fittings);
    if !record.wired.values().all(|w| w.is_valid(&defs.signals)) {
        return Err(bad("something on a signal wire is set wrong".to_string()));
    }
    level.wired.clone_from(&record.wired);
    // The air: one value per tile in every array (a level always has air).
    if record.atmos_amounts.len() != GAS_COUNT
        || record.atmos_amounts.iter().any(|a| a.len() != cells)
        || record.atmos_temperatures.len() != cells
        || record.atmos_energy.len() != cells
    {
        return Err(bad(format!("a {w}x{h} level's air arrays don't fit it")));
    }
    level.atmos = Atmosphere::from_parts(
        w,
        h,
        record.atmos_amounts.clone(),
        record.atmos_temperatures.clone(),
        record.atmos_energy.clone(),
    );
    let (moving, mixing) = record.atmos_pending;
    level.atmos.resume(&level.tile_map, moving, mixing);
    Ok(level)
}

/// A [`LoadError`] for a `TileMap` setter that refused a value. The checks
/// before each call keep every value on the map, so a save never gets here
/// unless those checks miss a case.
fn set_failed(why: &'static str) -> LoadError {
    bad(format!("level map: {why}"))
}
