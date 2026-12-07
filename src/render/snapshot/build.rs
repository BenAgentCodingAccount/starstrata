//! Building a [`RenderSnapshot`] from the engine: the view level, every
//! other grid's level at the same world level posed around it, and the
//! player's HUD data.

use std::collections::HashSet;

use super::site_menu::{site_label, site_menu_at};
use super::*;
use crate::game::atmosphere::holds_air;
use crate::game::construction::SiteAction;
use crate::game::level::Level;
use crate::game::vertical::ladder_ends;
use crate::game::world::Heading;
use crate::game::world::Position;
use crate::game::world::TileMap;
use crate::game::{GameEngine, GridId};

/// Build a [`RenderSnapshot`] from a `GameEngine` using only engine getters.
///
/// This is the canonical constructor for [`RenderSnapshot`]. The snapshot
/// describes the level the player is on ([`GameEngine::view_grid`] at
/// [`GameEngine::view_z`]) in that grid's own tile coordinates; every other
/// grid with a level at the same world level comes in
/// [`RenderSnapshot::grids`] with its pose in those coordinates.
pub fn build_snapshot(engine: &mut GameEngine) -> RenderSnapshot {
    build_snapshot_blended(engine, 65536)
}

/// How far through a tick a frame is drawn, `elapsed` of `tick` nanoseconds
/// in, as a blend fraction for [`build_snapshot_blended`]: 0 at the start,
/// 65536 at or past the end. Integer maths only.
pub fn tick_blend(elapsed: u128, tick: u128) -> u32 {
    (elapsed.saturating_mul(65536) / tick.max(1)).min(65536) as u32
}

/// [`build_snapshot`] a fraction `t` of the way through the current tick
/// (0 to 65536): every grid is posed where it is drawn between its place
/// before the last tick and its place now ([`Grid::drawn_transform`]), so
/// moving grids glide between ticks. Only poses are blended; tiles and
/// entities are as of the last tick.
///
/// [`Grid::drawn_transform`]: crate::game::Grid::drawn_transform
pub fn build_snapshot_blended(engine: &mut GameEngine, t: u32) -> RenderSnapshot {
    let view = engine.view_grid().id;
    let view_transform = engine.view_grid().drawn_transform(t);
    let player_action = engine
        .player_action()
        .map(|action| PlayerActionView::from_action(&action, engine.defs()));

    let view_z = engine.view_z();
    let mut snapshot = grid_layer_snapshot(engine, view, view_z);
    // Other grids are seen at the viewer's world level.
    let world_level = i32::from(view_transform.level) + i32::from(view_z);
    let others: Vec<(GridId, i16)> = engine
        .grids
        .iter()
        .filter(|g| g.id != view)
        .filter_map(|g| {
            let z = i16::try_from(world_level - i32::from(g.transform.level)).ok()?;
            g.levels.contains(z).then_some((g.id, z))
        })
        .collect();
    let mut layers = Vec::with_capacity(others.len());
    for (id, z) in others {
        let pose = engine
            .grids
            .get(id)
            .expect("listed grid exists")
            .drawn_transform(t)
            .relative_to(&view_transform);
        layers.push(GridLayer {
            pose,
            snapshot: grid_layer_snapshot(engine, id, z),
        });
    }
    snapshot.grids = GridLayers {
        world_pose: GridTransform::IDENTITY.relative_to(&view_transform),
        others: layers,
    };

    let (map_w, map_h) = {
        let tile_map = &engine.view_level().tile_map;
        (tile_map.width(), tile_map.height())
    };

    let player_position = engine
        .player_position()
        .map(|p| (u32::from(p.x), u32::from(p.y)));
    let player_facing = engine.player_facing().map(Heading::offset);

    // The tile the player faces: player position + facing, clamped to the map.
    let faced_tile = player_position
        .and_then(|(px, py)| {
            engine
                .player_facing()
                .map(|h| (px as i32 + h.dx() as i32, py as i32 + h.dy() as i32))
        })
        .and_then(|(tx, ty)| {
            if tx >= 0 && ty >= 0 && (tx as u16) < map_w && (ty as u16) < map_h {
                Some((tx as u16, ty as u16))
            } else {
                None
            }
        });

    // Build inventory rows for the player
    let inventory = if let Some(player) = engine.player() {
        if let Some(container) = engine.ecs.get::<crate::game::world::ItemContainer>(player) {
            container
                .inventory
                .slots
                .iter()
                .enumerate()
                .filter_map(|(slot, item_opt)| {
                    item_opt.map(|item| {
                        let name = engine.defs().item_name(item.item_type_id).to_string();
                        InventoryRow {
                            slot: slot as u8,
                            name,
                            count: item.stack_count,
                        }
                    })
                })
                .collect()
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    // Build menu for the faced tile.
    let site_menu = match faced_tile {
        Some((fx, fy)) => site_menu_at(engine, fx, fy),
        None => Vec::new(),
    };
    let sites = &snapshot.sites;

    let faced_site = sites
        .iter()
        .find(|s| {
            faced_tile
                .map(|(fx, fy)| s.x == fx && s.y == fy)
                .unwrap_or(false)
        })
        .map(|site| (site.label.clone(), site.progress));

    snapshot.level = view_z;
    snapshot.player_position = player_position;
    snapshot.player_facing = player_facing;
    snapshot.tick_count = engine.tick_count();
    snapshot.site_menu = site_menu;
    snapshot.faced_site = faced_site;
    snapshot.player_action = player_action;
    snapshot.inventory = inventory;
    snapshot.ground_items = engine.ground_items();
    snapshot.crew = engine.crew_debug();
    snapshot
}

/// A snapshot of level `z` of a grid, in the grid's tile coordinates:
/// tiles, tile states, air, light, power, entities and construction sites.
/// Player, menu and UI fields are left empty.
fn grid_layer_snapshot(engine: &mut GameEngine, grid: GridId, z: i16) -> RenderSnapshot {
    let sites: Vec<SiteView> = engine
        .construction_sites_on(grid, z)
        .into_iter()
        .map(|(x, y, action, progress)| SiteView {
            x,
            y,
            label: site_label(engine.defs(), &action),
            progress,
            deconstruct: matches!(action, SiteAction::Deconstruct),
        })
        .collect();
    let entities = engine.render_entities_on(grid, z);

    let the_grid = engine.grids.get(grid).expect("the grid exists");
    let level = the_grid.level(z).expect("the level exists");
    let tile_map = &level.tile_map;
    let width = tile_map.width_u32();
    let height = tile_map.height_u32();
    let cells = width as usize * height as usize;

    let mut tiles = Vec::with_capacity(cells);
    let mut tile_states = Vec::with_capacity(cells);
    let mut pressure_pa = Vec::with_capacity(cells);
    let mut temperature_ck = Vec::with_capacity(cells);
    let mut light = Vec::with_capacity(cells);
    let mut ladders = std::collections::BTreeMap::new();
    for y in 0..tile_map.height() {
        for x in 0..tile_map.width() {
            let kind = tile_map.tile(x, y).expect("in-bounds tile");
            tiles.push(kind);
            if kind == TileKind::Ladder {
                let (up, down) = ladder_ends(the_grid, Position::new(grid, x, y, z));
                let look = LadderLook::from_ends(up, down);
                if look != LadderLook::default() {
                    ladders.insert((u32::from(x), u32::from(y)), look);
                }
            }
            tile_states.push(tile_map.state(x, y));
            // Atmosphere readout: 0 for tiles that hold no air.
            if holds_air(tile_map, x, y) {
                let mix = level.atmos.mix(x, y);
                pressure_pa.push(mix.pressure_pa() as u32);
                temperature_ck.push(mix.temperature);
            } else {
                pressure_pa.push(0);
                temperature_ck.push(0);
            }
            light.push(level.light.light(x, y).level);
        }
    }

    let headings = drawn_headings(engine.defs(), tile_map);

    RenderSnapshot {
        tiles,
        width,
        height,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities,
        ui: Vec::new(),
        sites,
        site_menu: Vec::new(),
        faced_site: None,
        player_action: None,
        tile_states,
        headings,
        inventory: Vec::new(),
        ground_items: Vec::new(),
        crew: Vec::new(),
        power: power_view(level),
        atmos: AtmosView {
            pressure_pa,
            temperature_ck,
        },
        atmos_overlay: AtmosOverlayMode::default(),
        light,
        lighting_enabled: true,
        grids: GridLayers::default(),
        level: 0,
        ladders,
    }
}

/// Build the [`PowerView`] for a snapshot from a level's current
/// `PowerStatus`.
fn power_view(level: &Level) -> PowerView {
    let power_status = &level.power;
    let powered: HashSet<(u16, u16)> = power_status.powered.iter().copied().collect();

    let tile_map = &level.tile_map;
    let mut unpowered_machines = Vec::new();
    for y in 0..tile_map.height() {
        for x in 0..tile_map.width() {
            if tile_map.tile(x, y) == Some(TileKind::Machine) && !powered.contains(&(x, y)) {
                unpowered_machines.push((x, y));
            }
        }
    }
    unpowered_machines.sort();

    PowerView {
        unpowered_machines,
        networks: power_status.networks.clone(),
    }
}

/// The row-major heading list for [`RenderSnapshot::headings`]: the stored
/// heading of each tile whose kind is drawn per heading, `Heading::S`
/// everywhere else. Empty when no such tile is turned, which is the usual
/// case, so most grids cost nothing here.
fn drawn_headings(defs: &Defs, tile_map: &TileMap) -> Vec<Heading> {
    let drawn = |&(&(x, y), _): &(&(u16, u16), &Heading)| {
        tile_map
            .tile(x, y)
            .is_some_and(|kind| defs.tile(kind).heading.sprite_per_heading)
    };
    if !tile_map.headings().iter().any(|e| drawn(&e)) {
        return Vec::new();
    }
    let width = tile_map.width() as usize;
    let mut headings = vec![Heading::S; width * tile_map.height() as usize];
    for (&(x, y), &heading) in tile_map.headings().iter().filter(drawn) {
        headings[y as usize * width + x as usize] = heading;
    }
    headings
}
