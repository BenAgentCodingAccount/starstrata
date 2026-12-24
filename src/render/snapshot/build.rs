//! Building a [`RenderSnapshot`] from the engine: the view level, every
//! other grid's level at the same world level posed around it, and the
//! player's HUD data.

use super::site_menu::{site_label, site_menu_at};
use super::*;
use crate::game::atmosphere::Gas;
use crate::game::construction::SiteAction;
use crate::game::sight::SightDown;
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
/// grid of its sector with a level at the same world level comes in
/// [`RenderSnapshot::grids`] with its pose in those coordinates.
pub fn build_snapshot(engine: &GameEngine) -> RenderSnapshot {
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
pub fn build_snapshot_blended(engine: &GameEngine, t: u32) -> RenderSnapshot {
    let mut snapshot = build_unposed(engine);
    pose_grids(&mut snapshot, engine, t);
    snapshot
}

/// Put the grids of `snapshot`, just built or kept since the last tick,
/// where they are drawn a fraction `t` of the way through the tick.
pub(super) fn pose_grids(snapshot: &mut RenderSnapshot, engine: &GameEngine, t: u32) {
    let grids = engine.grids();
    let view_transform = engine.view_grid().drawn_transform(t);
    // Sprites stand up along the root of their grid's dock tree.
    let sprite_up = |id: GridId| {
        grids.get(grids.docks.root(id)).map_or(0, |root| {
            let angle = root.drawn_transform(t).angle;
            angle.wrapping_sub(view_transform.angle)
        })
    };
    let layers = &mut snapshot.grids;
    layers.world_pose = GridTransform::IDENTITY.relative_to(&view_transform);
    layers.sprite_up = sprite_up(layers.id);
    layers.tile_up = layers.sprite_up;
    for layer in &mut layers.others {
        let grid = grids.get(layer.id).expect("listed grid exists");
        layer.pose = grid.drawn_transform(t).relative_to(&view_transform);
        layer.sprite_up = sprite_up(layer.id);
        layer.tile_up = layer.sprite_up;
    }
}

/// The snapshot with no grid posed yet ([`pose_grids`]): all that stays as
/// it is until the next tick.
pub(super) fn build_unposed(engine: &GameEngine) -> RenderSnapshot {
    let view = engine.view_grid().id;
    let player_action = engine
        .player_action()
        .map(|action| PlayerActionView::from_action(&action, engine.defs()));

    let view_z = engine.view_z();
    let mut snapshot = grid_stack_snapshot(engine, view, view_z);
    // Other grids are seen from the viewer's world level: their level
    // there, or, for a grid wholly below it, through the empty space above
    // it, down to SEE_BELOW_LEVELS. Grids wholly above are hidden.
    let world_level = i32::from(engine.view_grid().transform.level) + i32::from(view_z);
    let others: Vec<(GridId, i16)> = engine
        .grids()
        .in_sector(engine.view_grid().sector)
        .filter(|g| g.id != view)
        .filter_map(|g| {
            let z = i16::try_from(world_level - i32::from(g.transform.level)).ok()?;
            let below = i32::from(z) - i32::from(g.levels.highest());
            let seen = z >= g.levels.lowest() && below <= i32::from(SEE_BELOW_LEVELS);
            seen.then_some((g.id, z))
        })
        .collect();
    let layers = others.into_iter().map(|(id, z)| GridLayer {
        pose: GridTransform::IDENTITY,
        snapshot: grid_stack_snapshot(engine, id, z),
        sprite_up: 0,
        id,
        tile_up: 0,
        tile_fade: None,
    });
    snapshot.grids = GridLayers {
        others: layers.collect(),
        id: view,
        ..GridLayers::default()
    };

    let player_position = engine
        .player_position()
        .map(|p| (u32::from(p.x), u32::from(p.y)));
    let player_facing = engine.player_facing().map(Heading::offset);
    let faced_tile = faced_tile(engine);
    let inventory = inventory_rows(engine);
    let site_menu = faced_site_menu(engine);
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
    snapshot.vision = engine
        .player()
        .and_then(|p| engine.health_of(p))
        .map_or_else(Default::default, |h| crate::render::vision::Vision::of(&h));
    snapshot.inventory = inventory;
    snapshot.ground_items = engine.ground_items();
    snapshot.crew = engine.crew_debug();
    snapshot
}

/// The tile the player faces on the view level: their tile plus their
/// facing, `None` off the map or with no player.
pub fn faced_tile(engine: &GameEngine) -> Option<(u16, u16)> {
    let pos = engine.player_position()?;
    let heading = engine.player_facing()?;
    let tile_map = &engine.view_level().tile_map;
    let tx = i32::from(pos.x) + i32::from(heading.dx());
    let ty = i32::from(pos.y) + i32::from(heading.dy());
    let (tx, ty) = (u16::try_from(tx).ok()?, u16::try_from(ty).ok()?);
    (tx < tile_map.width() && ty < tile_map.height()).then_some((tx, ty))
}

/// The build menu for the tile the player faces (empty when they face none).
/// A key press needs only this, not a whole [`build_snapshot`].
pub fn faced_site_menu(engine: &GameEngine) -> Vec<SiteMenuRow> {
    match faced_tile(engine) {
        Some((fx, fy)) => site_menu_at(engine, fx, fy),
        None => Vec::new(),
    }
}

/// The player's inventory: everything they carry, in carried order, one
/// row per item. The inventory screen needs only this, not a whole
/// [`build_snapshot`].
pub fn inventory_rows(engine: &GameEngine) -> Vec<InventoryRow> {
    let Some(player) = engine.player() else {
        return Vec::new();
    };
    engine
        .carried_list(player)
        .into_iter()
        .enumerate()
        .map(|(row, item)| InventoryRow {
            slot: u8::try_from(row).unwrap_or(u8::MAX),
            id: item.id,
            name: item.name,
            count: item.count,
            depth: item.depth,
        })
        .collect()
}

/// The command that drops the whole stack on inventory row `row` (a
/// number key outside the menu), if there is such a row.
pub fn drop_row(engine: &GameEngine, row: u8) -> Option<PlayerCommand> {
    inventory_rows(engine)
        .into_iter()
        .find(|r| r.slot == row)
        .map(|r| PlayerCommand::Drop {
            item: r.id,
            count: u16::MAX,
        })
}

/// Level `z` of a grid with the levels seen below it through its holes
/// ([`RenderSnapshot::below`]). `z` may be above the grid's highest level
/// (a grid seen below the viewer's): the top layer is then empty space and
/// only the grid's own levels come in `below`, each at its depth from `z`.
fn grid_stack_snapshot(engine: &GameEngine, grid: GridId, z: i16) -> RenderSnapshot {
    let the_grid = engine.grids().get(grid).expect("the grid exists");
    let (see_depth, roofs) = see_depths(the_grid, engine.defs(), z);
    let deepest = see_depth.iter().copied().max().unwrap_or(0);
    let mut top = if the_grid.levels.contains(z) {
        grid_layer_snapshot(engine, grid, z, None)
    } else {
        space_layer(grid_layer_snapshot(
            engine,
            grid,
            the_grid.levels.highest(),
            Some(Shown {
                see_depth: &[],
                depth: 1,
            }),
        ))
    };
    let width = top.width as usize;
    for depth in 1..=deepest {
        if !the_grid.levels.contains(z - i16::from(depth)) {
            continue; // Empty space above the grid.
        }
        let shown = Shown {
            see_depth: &see_depth,
            depth,
        };
        let mut layer = grid_layer_snapshot(engine, grid, z - i16::from(depth), Some(shown));
        layer.depth = depth;
        layer.sites.clear();
        // Seen where the view reaches this layer, but not under a roof.
        layer.entities.retain(|e| {
            let idx = e.position.1 as usize * width + e.position.0 as usize;
            let roof = roofs.get(idx) == Some(&true);
            see_depth
                .get(idx)
                .is_some_and(|&d| d > depth || (d == depth && !roof))
        });
        light_roofs_from_above(
            engine,
            grid,
            z - i16::from(depth),
            &mut layer,
            &see_depth,
            &roofs,
        );
        layer.see_depth = see_depth.clone().into();
        layer.roofs = roofs.clone().into();
        top.below.push(layer);
    }
    top.see_depth = see_depth.into();
    top.roofs = roofs.into();
    top
}

/// A layer of empty space the size of `layer` (built with nothing shown,
/// so it is cheap): every tile Space, unlit, with nothing on it. It tops a
/// grid seen below the viewer's level.
fn space_layer(mut layer: RenderSnapshot) -> RenderSnapshot {
    layer.tiles.fill(TileKind::Space);
    layer.tile_states.fill(None);
    layer.light.fill(0);
    layer.light_hue.clear();
    layer.entities.clear();
    layer.sites.clear();
    layer.ladders.clear();
    layer.headings = Default::default();
    layer.power = PowerView::default();
    layer.laid = LaidView::default();
    layer.coats.clear();
    layer.marks.clear();
    layer
}

/// Give each roof drawn on `layer` (level `z`, `depth` levels down) the
/// light of the tile above it, on level `z + 1`: a ceiling is lit from
/// above, never by the room under it.
fn light_roofs_from_above(
    engine: &GameEngine,
    grid: GridId,
    z: i16,
    layer: &mut RenderSnapshot,
    see_depth: &[u8],
    roofs: &[bool],
) {
    // Above a grid's highest level is empty space, which nothing lights.
    let above = engine.grids().get(grid).and_then(|g| g.level(z + 1));
    let width = layer.width as usize;
    for (idx, _) in roofs.iter().enumerate().filter(|(_, roof)| **roof) {
        if see_depth.get(idx) != Some(&layer.depth) {
            continue;
        }
        let (x, y) = ((idx % width) as u16, (idx / width) as u16);
        if let Some(level) = layer.light.get_mut(idx) {
            *level = above.map_or(0, |a| a.light.light(x, y).level);
        }
        // Lit from above: its hue is not worked out here.
        if let Some(hue) = layer.light_hue.get_mut(idx) {
            *hue = [255; 3];
        }
    }
}

/// How far down the view sees at each tile of level `z` of `grid`, and
/// where it ends at a roof: row-major `(see_depth, roofs)`, by the shared
/// rule in [`crate::game::sight`] (through Open, ladders and Space, down
/// to [`SEE_BELOW_LEVELS`] levels; a room seen through Space shows its
/// roof). Both are empty when nothing is seen below.
pub fn see_depths(grid: &crate::game::Grid, defs: &Defs, z: i16) -> (Vec<u8>, Vec<bool>) {
    if z <= grid.levels.lowest() {
        return (Vec::new(), Vec::new());
    }
    let (depth, mut roofs) = SightDown::new(grid, defs).all(z, SEE_BELOW_LEVELS);
    if depth.iter().all(|&d| d == 0) {
        return (Vec::new(), Vec::new());
    }
    if !roofs.contains(&true) {
        roofs.clear();
    }
    (depth, roofs)
}

/// Which tiles of a level below are seen: those whose `see_depth` reaches
/// `depth`.
#[derive(Clone, Copy)]
struct Shown<'a> {
    see_depth: &'a [u8],
    depth: u8,
}

/// A snapshot of level `z` of a grid, in the grid's tile coordinates:
/// tiles, tile states, air, light, power, entities, construction sites and
/// what is laid on the subfloor.
/// Player, menu and UI fields are left empty.
///
/// For a level seen below another, `shown` says which tiles show: the
/// others keep their kind (cable and ledge masks read neighbours) but no
/// state, air, light or ladder look, which saves most of the work.
fn grid_layer_snapshot(
    engine: &GameEngine,
    grid: GridId,
    z: i16,
    shown: Option<Shown>,
) -> RenderSnapshot {
    // A level seen below shows no sites.
    let sites: Vec<SiteView> = engine
        .construction_sites_on(grid, z)
        .into_iter()
        .filter(|_| shown.is_none())
        .map(|(x, y, action, progress)| SiteView {
            x,
            y,
            label: site_label(engine.defs(), &action),
            progress,
            deconstruct: matches!(action, SiteAction::Deconstruct),
        })
        .collect();
    // Nor what is planned, nor the stockpiles' tints.
    let (ghosts, marks) = match shown {
        None => (
            super::ghosts::ghosts(engine, grid, z),
            super::stockpiles::tints(engine, grid, z),
        ),
        Some(_) => Default::default(),
    };
    let entities = render_entities_on(engine, grid, z);

    let the_grid = engine.grids().get(grid).expect("the grid exists");
    let level = the_grid.level(z).expect("the level exists");
    let tile_map = &level.tile_map;
    let width = tile_map.width_u32();
    let height = tile_map.height_u32();
    let cells = width as usize * height as usize;

    let (kinds, states) = tile_map.cells();
    let tiles = shown_tiles(the_grid, kinds, z);
    let mut tile_states = vec![None; cells];
    let mut pressure_pa = vec![0; cells];
    let mut temperature_ck = vec![0; cells];
    let mut breath_pa = vec![(0, 0); cells];
    let mut light = vec![0; cells];
    let mut ladders = std::collections::BTreeMap::new();
    let map_width = usize::from(tile_map.width());
    for (idx, &kind) in kinds.iter().enumerate() {
        if let Some(shown) = shown {
            if shown.see_depth.get(idx).is_none_or(|&d| d < shown.depth) {
                continue;
            }
        }
        let (x, y) = ((idx % map_width) as u16, (idx / map_width) as u16);
        if kind == TileKind::Ladder {
            let (up, down) = ladder_ends(the_grid, Position::new(grid, x, y, z));
            let look = LadderLook::from_ends(up, down);
            if look != LadderLook::default() {
                ladders.insert((u32::from(x), u32::from(y)), look);
            }
        }
        tile_states[idx] = states[idx];
        // Atmosphere readout: 0 for tiles that hold no air.
        if super::air::holds(kind, states[idx]) {
            let mix = level.atmos.mix(x, y);
            let pressure = mix.pressure_pa();
            pressure_pa[idx] = pressure as u32;
            temperature_ck[idx] = mix.temperature;
            breath_pa[idx] = (
                mix.partial_of(pressure, Gas::O2) as u32,
                mix.partial_of(pressure, Gas::CO2) as u32,
            );
        }
        light[idx] = level.light.light(x, y).level;
    }

    let light_hue = level.light.hues().to_vec();
    let settled = level.atmos.settled(tile_map);
    let super::air::AirLook { flow, thin, heat } =
        super::air::air_look(tile_map, &pressure_pa, &temperature_ck, settled);
    let headings = drawn_headings(engine.defs(), tile_map);
    let laid = LaidView::of(tile_map, sites.iter().map(|s| (s.x, s.y)));

    let layer = RenderSnapshot {
        tiles: tiles.into(),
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
        vision: Default::default(),
        tile_states: tile_states.into(),
        headings: headings.into(),
        inventory: Vec::new(),
        ground_items: Vec::new(),
        crew: Vec::new(),
        power: PowerView {
            generators: engine.generators(grid, z),
            dark_lights: super::power::dark_lights(level, engine.defs()),
            light_loads: engine.light_loads(grid, z),
            ..super::power::power_view(level)
        },
        atmos: AtmosView {
            flow: flow.into(),
            thin: thin.into(),
            heat: heat.into(),
            pressure_pa: pressure_pa.into(),
            temperature_ck: temperature_ck.into(),
            breath_pa: breath_pa.into(),
        },
        atmos_overlay: AtmosOverlayMode::default(),
        light: light.into(),
        light_hue: light_hue.into(),
        lighting_enabled: true,
        grids: GridLayers::default(),
        level: 0,
        ladders,
        below: Vec::new(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid,
        coats: super::coats::tile_coats(engine.defs(), tile_map).into(),
        ghosts,
        marks,
        shots: Vec::new(),
    };
    #[cfg(feature = "graphics")]
    let layer = crate::render::turret_heads::with_resting(engine, layer, |idx| {
        shown.is_none_or(|s| s.see_depth.get(idx).is_some_and(|&d| d >= s.depth))
    });
    layer
}

/// Level `z`'s tiles (`kinds`, row-major) as they are drawn: each through
/// [`crate::game::sight::shown_as`] with the same tile of the level
/// beneath, so a hole onto Space shows as Space.
fn shown_tiles(grid: &crate::game::Grid, kinds: &[TileKind], z: i16) -> Vec<TileKind> {
    let below = z
        .checked_sub(1)
        .and_then(|bz| grid.level(bz))
        .map(|l| l.tile_map.cells().0);
    match below {
        Some(below) => kinds
            .iter()
            .zip(below)
            .map(|(&kind, &b)| crate::game::sight::shown_as(kind, Some(b)))
            .collect(),
        None => kinds.to_vec(),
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
