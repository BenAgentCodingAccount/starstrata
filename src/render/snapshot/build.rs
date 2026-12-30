//! Building a [`RenderSnapshot`] from the engine: the view level, every
//! other grid's level at the same world level posed around it, and the
//! player's HUD data.

use super::flung::flung_layers;
use super::ground::{GroundCache, LevelGround, Shown};
use super::site_menu::{site_label, site_menu_at};
use super::*;
use crate::game::atmosphere::Gas;
use crate::game::construction::SiteAction;
use crate::game::sight::SightDown;
use crate::game::world::Heading;
use crate::game::{GameEngine, GridId};
use std::sync::Arc;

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
    let mut snapshot = build_unposed(engine, &mut GroundCache::default());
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
    let mut adrift = engine.adrift_in_view().into_iter();
    layers.adrift.retain_mut(|layer| {
        let Some(them) = adrift.next() else {
            return false;
        };
        layer.pose = them.body.pose(t).relative_to(&view_transform);
        layer.sprite_up = layer.pose.angle;
        layer.tile_up = layer.pose.angle;
        true
    });
    for flung in &mut layers.flung {
        flung.pose(t, &view_transform);
    }
    layers.afloat = afloat(engine, t);
}

/// The possessed person's view while they drift, `t` of the way through
/// the tick.
pub fn afloat(engine: &GameEngine, t: u32) -> Option<Afloat> {
    const HALF: i64 = crate::game::TRANSFORM_UNITS_PER_TILE / 2;
    let body = engine.player_adrift()?;
    let view = engine.view_grid().drawn_transform(t);
    Some(Afloat {
        middle: body.pose(t).relative_to(&view).to_parent(HALF, HALF),
        turn: view.angle.wrapping_sub(body.up(t)),
    })
}

/// `thing` alone on a layer of one tile of space, not posed yet.
pub(crate) fn person_layer(engine: &GameEngine, thing: crate::game::view::Thing) -> GridLayer {
    GridLayer {
        pose: GridTransform::IDENTITY,
        snapshot: RenderSnapshot::open_space(render_things(engine, vec![thing])).into(),
        sprite_up: 0,
        id: GridId(0),
        tile_up: 0,
        tile_fade: None,
    }
}

/// The snapshot with no grid posed yet ([`pose_grids`]): all that stays as
/// it is until the next tick. The grids' ground is `kept` from the last
/// one where no tile changed.
pub(super) fn build_unposed(engine: &GameEngine, kept: &mut GroundCache) -> RenderSnapshot {
    let view = engine.view_grid().id;
    let player_action = engine
        .player_action()
        .map(|action| PlayerActionView::from_action(&action, engine.defs()));

    let view_z = engine.view_z();
    let mut snapshot = grid_stack_snapshot(engine, kept, view, view_z);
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
    kept.keep(|id| id == view || others.iter().any(|&(other, _)| other == id));
    let layers = others.into_iter().map(|(id, z)| GridLayer {
        pose: GridTransform::IDENTITY,
        snapshot: grid_stack_snapshot(engine, kept, id, z).into(),
        sprite_up: 0,
        id,
        tile_up: 0,
        tile_fade: None,
    });
    snapshot.grids = GridLayers {
        others: layers.collect(),
        id: view,
        adrift: engine
            .adrift_in_view()
            .into_iter()
            .map(|them| person_layer(engine, them.thing))
            .collect(),
        flung: flung_layers(engine),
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
    snapshot.atmos.breath_pa = breath_of_player(engine);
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
    snapshot.crew = engine.crew_debug().into();
    snapshot
}

/// The pressure of oxygen, then of carbon dioxide, where the player stands,
/// 0 on a tile that holds no air, and adrift. `None` with no player.
fn breath_of_player(engine: &GameEngine) -> Option<(u32, u32)> {
    if engine.player_adrift().is_some() {
        return Some((0, 0));
    }
    let at = engine.player_position()?;
    let level = engine.view_level();
    let kind = level.tile_map.tile(at.x, at.y)?;
    if !super::air::holds(kind, level.tile_map.state(at.x, at.y)) {
        return Some((0, 0));
    }
    let mix = level.atmos.mix(at.x, at.y);
    let of = |gas| mix.partial_of(mix.pressure_pa(), gas) as u32;
    Some((of(Gas::O2), of(Gas::CO2)))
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
fn grid_stack_snapshot(
    engine: &GameEngine,
    kept: &mut GroundCache,
    grid: GridId,
    z: i16,
) -> RenderSnapshot {
    let the_grid = engine.grids().get(grid).expect("the grid exists");
    let ground = kept.of(engine.defs(), the_grid, z);
    let (see_depth, roofs) = (&ground.see_depth.clone(), &ground.roofs.clone());
    let mut levels = ground.levels();
    let (_, top_ground) = levels.next().expect("there is a top");
    let mut top = if the_grid.levels.contains(z) {
        grid_layer_snapshot(engine, grid, z, top_ground, None)
    } else {
        let highest = the_grid.levels.highest();
        let nothing = Some(Shown::NOTHING);
        space_layer(grid_layer_snapshot(
            engine, grid, highest, top_ground, nothing,
        ))
    };
    let width = top.width as usize;
    // Levels above the grid are empty space, and not among these.
    for (depth, level) in levels {
        let below = z - i16::from(depth);
        let shown = Shown { see_depth, depth };
        let mut layer = grid_layer_snapshot(engine, grid, below, level, Some(shown));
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
        layer.screens = screens_in_view(&layer, see_depth, roofs).into();
        light_roofs_from_above(engine, grid, below, &mut layer, see_depth, roofs);
        layer.see_depth = see_depth.clone();
        layer.roofs = roofs.clone();
        top.below.push(layer);
    }
    top.see_depth = see_depth.clone();
    top.roofs = roofs.clone();
    top
}

/// The screens of `layer`, seen from above, that no roof is over.
fn screens_in_view(layer: &RenderSnapshot, see_depth: &[u8], roofs: &[bool]) -> Vec<ScreenView> {
    let open = |view: &&ScreenView| {
        let idx = usize::from(view.at.1) * layer.width as usize + usize::from(view.at.0);
        let deep = see_depth.get(idx).is_some_and(|&d| d >= layer.depth);
        deep && roofs.get(idx) != Some(&true)
    };
    layer.screens.iter().filter(open).cloned().collect()
}

/// A layer of empty space the size of `layer` (built with nothing shown,
/// so it is cheap): every tile Space, unlit, with nothing on it. It tops a
/// grid seen below the viewer's level.
fn space_layer(mut layer: RenderSnapshot) -> RenderSnapshot {
    let cells = layer.tiles.len();
    layer.tiles = vec![TileKind::Space; cells].into();
    layer.tile_states = vec![None; cells].into();
    layer.light = vec![0; cells].into();
    layer.light_hue = Default::default();
    layer.entities.clear();
    layer.sites.clear();
    layer.ladders.clear();
    layer.headings = Default::default();
    layer.shapes = Default::default();
    layer.power = PowerView::default();
    layer.laid = LaidView::default();
    layer.coats = Default::default();
    layer.paint = Default::default();
    layer.marks.clear();
    layer.screens = Default::default();
    layer
}

/// The light level a roof is drawn at with nothing else to light it: the
/// stars are enough to see a hull by.
pub(super) const STARLIGHT: u8 = 9;

/// The light a window needs behind it to be seen shining from outside.
const SHINES_OUT: u8 = 4;

/// Give each roof drawn on `layer` (level `z`, `depth` levels down) the
/// light of the tile above it, on level `z + 1`, and at least
/// [`STARLIGHT`]: a ceiling is lit from above, never by the room under it.
/// A window in it with a dark room behind joins the dark lights: it does
/// not shine out.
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
    let starlight = STARLIGHT + layer.depth * DEPTH_DIM;
    let mut dark = Vec::new();
    for (idx, _) in roofs.iter().enumerate().filter(|(_, roof)| **roof) {
        if see_depth.get(idx) != Some(&layer.depth) {
            continue;
        }
        let (x, y) = ((idx % width) as u16, (idx / width) as u16);
        if let Some(level) = layer.light.get_mut(idx) {
            if *level < SHINES_OUT && layer.tiles.get(idx) == Some(&TileKind::Window) {
                dark.push((x, y));
            }
            let lit = above.map_or(0, |a| a.light.light(x, y).level);
            *level = lit.max(starlight);
        }
        // Lit from above: its hue is not worked out here.
        if let Some(hue) = layer.light_hue.get_mut(idx) {
            *hue = [255; 3];
        }
    }
    if !dark.is_empty() {
        layer.power.dark_lights.extend(dark);
        layer.power.dark_lights.sort_unstable();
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

/// A snapshot of level `z` of a grid, in the grid's tile coordinates:
/// tiles, tile states, air, light, power, entities, construction sites and
/// what is laid on the subfloor. What its tiles alone say is in `ground`.
/// Player, menu and UI fields are left empty.
///
/// For a level seen below another, `shown` says which tiles show: the
/// others keep their kind (cable and ledge masks read neighbours) but no
/// state, air, light or ladder look, which saves most of the work.
fn grid_layer_snapshot(
    engine: &GameEngine,
    grid: GridId,
    z: i16,
    ground: &mut LevelGround,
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

    let is_shown = |idx: usize| shown.is_none_or(|s| s.at(idx));
    // The air: 0 for tiles that hold none.
    let mut pressure_pa = vec![0; cells];
    let mut temperature_ck = vec![0; cells];
    for idx in ground.airy.iter().map(|&idx| idx as usize) {
        if !is_shown(idx) {
            continue;
        }
        let (x, y) = ((idx % width as usize) as u16, (idx / width as usize) as u16);
        let mix = level.atmos.gas_at(idx).in_room(tile_map.room(x, y));
        pressure_pa[idx] = mix.pressure_pa() as u32;
        temperature_ck[idx] = mix.temperature;
    }
    let settled = level.atmos.settled(tile_map);
    let super::air::AirLook { flow, thin, heat } = super::air::air_look(
        tile_map,
        &ground.airy,
        &pressure_pa,
        &temperature_ck,
        settled,
    );
    let mut laid = ground.laid.clone();
    laid.open(width as usize, sites.iter().map(|s| (s.x, s.y)));

    let layer = RenderSnapshot {
        tiles: ground.tiles.clone(),
        width,
        height,
        player_position: None,
        player_facing: None,
        tick_count: 0,
        debug_text: String::new(),
        entities: entities.into(),
        ui: Vec::new(),
        sites,
        site_menu: Vec::new(),
        faced_site: None,
        player_action: None,
        vision: Default::default(),
        tile_states: ground.states.clone(),
        headings: ground.headings.clone(),
        shapes: ground.shapes.clone(),
        inventory: Vec::new(),
        ground_items: Vec::new(),
        crew: Cells::default(),
        power: PowerView {
            generators: engine.generators(grid, z),
            dark_lights: super::power::dark_lights(level, &ground.lamps),
            light_loads: engine.light_loads(grid, z),
            ..super::power::power_view(level, &ground.switched)
        },
        atmos: AtmosView {
            flow: flow.into(),
            thin: thin.into(),
            heat: heat.into(),
            pressure_pa: pressure_pa.into(),
            temperature_ck: temperature_ck.into(),
            breath_pa: None,
        },
        atmos_overlay: AtmosOverlayMode::default(),
        light: ground.light(level.light.cells(), shown),
        light_hue: Arc::clone(level.light.hues()).into(),
        lighting_enabled: true,
        grids: GridLayers::default(),
        level: 0,
        ladders: ground.ladders.clone(),
        below: Cells::default(),
        depth: 0,
        see_depth: Vec::new().into(),
        roofs: Vec::new().into(),
        laid,
        coats: ground.coats.clone(),
        paint: ground.paint.clone(),
        ghosts,
        marks,
        screens: super::screens::screens(engine, grid, z).into(),
        shots: Vec::new(),
    };
    #[cfg(feature = "graphics")]
    let layer = crate::render::turret_heads::with_resting(engine, layer, &ground.turrets);
    layer
}
