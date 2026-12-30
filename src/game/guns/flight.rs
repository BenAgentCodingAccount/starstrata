//! Shots in flight (`docs/design/projectiles.md`, decisions 7, 8 and 10).
//!
//! A [`Projectile`] is an entity in world space, on a world level, with no
//! `Position`: it belongs to no grid. Each tick it moves its speed along
//! its exact line and is checked against everything on that stretch, on
//! every grid it crosses: people by their figure ([`super::figure`]), those
//! adrift between grids too, tiles
//! and objects whose kind stops shots, a tile only where it is solid
//! ([`super::surface`]). The nearest one ends it; else it
//! flies on until its range does.
//!
//! A shot keeps the motion of the ship it was fired from, and each grid is
//! met as it moved over the tick, so aboard a flying ship shots go as they
//! do in a still one.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{QueryState, With};
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::figure::{floating, people, Floating, Person};
use super::path::{Path, Point, END};
use super::trace::{self, ShotEnd, ShotTrace};
use super::weapon::Weapon;
use crate::game::activity::combat::{self as log, Miss};
use crate::game::allegiance::are_hostile;
use crate::game::defs::{scaled, Defs, ShotDef, PLAIN};
use crate::game::dock::pose_under_root;
use crate::game::equipment::stock;
use crate::game::fire::spread::scorch;
use crate::game::grid::{Grid, GridId, GridTransform, Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::lighting::kind_blocks_light;
use crate::game::medical::{armor::hit_body, BodyPart, DamageKind};
use crate::game::objects::footprint;
use crate::game::read;
use crate::game::schedule::with_grids;
use crate::game::sector::SectorId;
use crate::game::skills::{practise, Amount, Work};
use crate::game::structure_damage::hit_tile;
use crate::game::world::{Decoration, PersistId, Position, StepCooldown, TileMap};

/// A shot in flight. Distances are in 1/65536 tiles.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Projectile {
    /// The sector it flies in, whatever becomes of the grid it came from.
    pub sector: SectorId,
    /// Where it is in that sector's space.
    pub at: Point,
    /// The world level it flies on.
    pub level: i16,
    /// How far it moves each tick, besides `drift`.
    pub step: Point,
    /// The motion it keeps of the grid it was fired from, each tick.
    pub drift: Point,
    /// How far it has flown.
    pub flown: i64,
    /// How far off the place it was aimed at is.
    pub aim: i64,
    /// What fired it, whose `shot` it is.
    pub weapon: Weapon,
    /// The `PersistId` of who fired it: it never hits them. A turret's is
    /// nobody's.
    pub shooter: u64,
    /// The tile it was fired from, which never stops it.
    pub from: Position,
    /// The tile it was aimed at: only people lying there are hit.
    pub aimed: Option<Position>,
    /// The `PersistId` of whoever stood there: whom it is meant for. Only
    /// the activity log reads it. SAVE_VERSION 73+.
    pub meant: Option<u64>,
    /// What it does and how far it flies, in 1/1000 of its weapon's `shot`.
    /// SAVE_VERSION 124+.
    pub damage: u32,
    pub range: u32,
}

/// What can stop a shot besides tiles, gathered for each one: the shot
/// before it may have dropped someone.
struct Targets {
    people: Vec<Person>,
    /// Those adrift, on no grid.
    floating: Vec<Floating>,
    /// Tiles under objects that stop shots.
    objects: Vec<Position>,
}

impl Targets {
    fn gather(world: &World) -> Self {
        let defs = world.resource::<Defs>();
        let objects = read::with::<Decoration>(world)
            .filter(|(_, d)| defs.decoration(d.kind).is_some_and(|d| d.stops_shots))
            .filter_map(|(e, d)| Some(footprint(defs, d.kind, *e.get::<Position>()?)))
            .flatten()
            .collect();
        Self {
            people: people(world),
            floating: floating(world),
            objects,
        }
    }
}

/// What a shot ran into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Obstacle {
    Person(Person, BodyPart),
    /// Someone adrift.
    Floating(Entity, BodyPart),
    /// A tile, or an object on it; with the tile before it on its grid.
    Tile(Position, Option<Position>),
}

/// Where a grid was as the tick began and where it is now.
fn poses(grids: &Grids, grid: &Grid, still: bool) -> (GridTransform, GridTransform) {
    let now = grid.transform;
    let root = grids.get(grids.docks.root(grid.id));
    match root {
        Some(root) if !still && root.velocity != Default::default() => {
            let v = root.velocity;
            let before = GridTransform {
                x: root.transform.x - v.x,
                y: root.transform.y - v.y,
                angle: root.transform.angle.wrapping_sub(v.angle as u16),
                level: root.transform.level,
            };
            (pose_under_root(grids, grid.id, &before), now)
        }
        _ => (now, now),
    }
}

/// How far the grid's dock tree moved this tick.
pub(in crate::game) fn drift(grids: &Grids, id: GridId) -> Point {
    grids
        .get(grids.docks.root(id))
        .map_or((0, 0), |root| (root.velocity.x, root.velocity.y))
}

/// Whether the tile of `map` at `at` stops shots: its kind does and it is
/// not open.
fn stops(defs: &Defs, map: &TileMap, at: Position) -> bool {
    let kind_stops = defs.stops_shots_at(map, at.x, at.y);
    // Open means open to light and shots alike.
    kind_blocks_light(kind_stops, map.state(at.x, at.y))
}

/// The first thing on `grid` a shot meets on the way from `start` to `end`
/// (world space), and where.
fn first_on(
    defs: &Defs,
    targets: &Targets,
    shot: &Projectile,
    (grid, before, now): (&Grid, GridTransform, GridTransform),
    (start, end): (Point, Point),
) -> Option<(i64, Obstacle)> {
    let z = shot.level.checked_sub(now.level)?;
    let map = &grid.level(z)?.tile_map;
    let path = Path {
        a: before.from_parent(start.0, start.1),
        b: now.from_parent(end.0, end.1),
    };
    let (w, h) = (i64::from(map.width()), i64::from(map.height()));
    // Nowhere near it (a figure reaches a tile past its own).
    let (lo, hi) = ((-TILE, -TILE), ((w + 1) * TILE, (h + 1) * TILE));
    path.inside(lo, hi)?;

    let aimed = shot.aimed_t();
    let person = targets
        .people
        .iter()
        .filter(|p| (p.at.grid, p.at.z) == (grid.id, z) && p.id != shot.shooter)
        .filter(|p| !p.lying || shot.aimed == Some(p.at))
        .filter_map(|p| Some((p.meet(&defs.hitbox, &path, aimed)?, *p)))
        .min_by_key(|(meeting, p)| (meeting.t, p.id));

    let mut last = None;
    let mut tile = None;
    let cells = path.cells();
    for (i, cell) in cells.iter().enumerate() {
        if !(0..w).contains(&cell.x) || !(0..h).contains(&cell.y) {
            continue;
        }
        let at = Position::new(grid.id, cell.x as u16, cell.y as u16, z);
        if at != shot.from {
            let met = match targets.objects.contains(&at) {
                true => Some(cell.t),
                false if stops(defs, map, at) => path.stopped_in(map, &cells, i),
                false => None,
            };
            if let Some(t) = met {
                tile = Some((t, at));
                break;
            }
        }
        last = Some(at);
    }
    match (person, tile) {
        // Someone standing on the very tile (at a machine) is in front.
        (Some((m, p)), tile) if tile.is_none_or(|(t, at)| m.t <= t || p.at == at) => {
            Some((m.t, Obstacle::Person(p, m.part)))
        }
        (_, Some((t, at))) => Some((t, Obstacle::Tile(at, last))),
        _ => None,
    }
}

/// The first thing on any grid of its sector that `shot` meets on the way
/// from `start` to `end`, and where. `still`: the grids have moved already.
fn first_met(
    world: &World,
    grids: &Grids,
    shot: &Projectile,
    way: (Point, Point),
    still: bool,
) -> Option<(i64, Obstacle)> {
    let defs = world.resource::<Defs>();
    let targets = Targets::gather(world);
    let on_grids = grids.in_sector(shot.sector).filter_map(|grid| {
        let (before, now) = poses(grids, grid, still);
        first_on(defs, &targets, shot, (grid, before, now), way)
    });
    let here = |f: &&Floating| {
        (f.body.sector, f.body.z) == (shot.sector, shot.level) && f.person.id != shot.shooter
    };
    let adrift = targets.floating.iter().filter(here).filter_map(|f| {
        let met = f.meet(&defs.hitbox, way, shot.aimed_t(), still)?;
        Some((met.t, Obstacle::Floating(f.person.entity, met.part)))
    });
    on_grids.chain(adrift).min_by_key(|(t, _)| *t)
}

/// Whom `shot` would strike if it flew straight to the middle of the tile it
/// is aimed at, with nothing moving; `None` when a tile or an object is in
/// the way first, or nobody is.
pub(crate) fn first_struck(world: &World, grids: &Grids, shot: &Projectile) -> Option<Entity> {
    let pace = shot.pace().max(1);
    // All of the way in one step, and a little past the middle.
    let go = i128::from(shot.aim + TILE / 4);
    let part = |v: i64| (i128::from(v) * go / i128::from(pace)) as i64;
    let mut probe = *shot;
    probe.step = (part(shot.step.0), part(shot.step.1));
    let end = (shot.at.0 + probe.step.0, shot.at.1 + probe.step.1);
    match first_met(world, grids, &probe, (shot.at, end), true)?.1 {
        Obstacle::Person(person, _) => Some(person.entity),
        Obstacle::Floating(who, _) => Some(who),
        Obstacle::Tile(..) => None,
    }
}

impl Projectile {
    /// What the activity log tells of it.
    fn told(&self) -> log::Shot {
        log::Shot {
            weapon: self.weapon,
            shooter: self.shooter,
            meant: self.meant,
            from: self.from,
        }
    }

    /// Where on this tick's way the place it was aimed at is, as a `t` of
    /// the way.
    fn aimed_t(&self) -> i64 {
        let left = (self.aim - self.flown).max(-1);
        let pace = self.pace().max(1);
        let aimed = i128::from(left) * i128::from(END) / i128::from(pace);
        aimed.min(i128::from(END) * 2) as i64
    }

    /// How far it flies each tick.
    fn pace(&self) -> i64 {
        let square = |v: i64| v.unsigned_abs().saturating_mul(v.unsigned_abs());
        square(self.step.0)
            .saturating_add(square(self.step.1))
            .isqrt() as i64
    }
}

/// Fly the shot `entity` for one tick; it despawns when it ends. `still`
/// on the tick it is fired, after the grids have already moved.
pub(super) fn fly(world: &mut World, grids: &mut Grids, entity: Entity, still: bool) {
    let Some(mut shot) = world.get::<Projectile>(entity).copied() else {
        return;
    };
    let defs = world.resource::<Defs>();
    let Some(def) = shot.weapon.shot(defs) else {
        world.despawn(entity);
        return;
    };
    let range = i64::from(def.range) * TILE * i64::from(shot.range) / i64::from(PLAIN);
    let pace = shot.pace().max(1);
    let go = pace.min(range - shot.flown).max(0);
    let part = |v: i64| (i128::from(v) * i128::from(go) / i128::from(pace)) as i64;
    let drift = if still { (0, 0) } else { shot.drift };
    let start = shot.at;
    let end = (
        start.0 + part(shot.step.0) + drift.0,
        start.1 + part(shot.step.1) + drift.1,
    );
    let stop = first_met(world, grids, &shot, (start, end), still);
    let (mut def, spent) = (def.clone(), shot.flown + go >= range);
    def.damage = scaled(def.damage, shot.damage);
    let t = stop.map_or(END, |(t, _)| t);
    let on = |a: i64, b: i64| a + (i128::from(b - a) * i128::from(t) / i128::from(END)) as i64;
    let flew = ShotTrace {
        weapon: shot.weapon,
        sector: shot.sector,
        level: shot.level,
        from: start,
        to: (on(start.0, end.0), on(start.1, end.1)),
        until: (i128::from(t) * 65536 / i128::from(END)) as u32,
        drift: shot.drift,
        fired: still.then_some(shot.from),
        end: match stop {
            Some((_, Obstacle::Person(person, _))) => Some(ShotEnd::Person(person.at)),
            Some((_, Obstacle::Floating(..))) => Some(ShotEnd::Adrift),
            Some((_, Obstacle::Tile(at, _))) => Some(ShotEnd::Tile(at)),
            None => spent.then_some(ShotEnd::Spent),
        },
    };
    trace::keep(world, flew);
    let rests_at = match stop {
        Some((_, obstacle)) => land(world, grids, &shot, &def, obstacle),
        None if spent => {
            log::missed(world, &shot.told(), Miss::Spent, "");
            tile_under(grids, shot.sector, end, shot.level)
        }
        None => {
            shot.at = end;
            shot.flown += go;
            world.entity_mut(entity).insert(shot);
            return;
        }
    };
    world.despawn(entity);
    if let (Some(item), Some(at)) = (def.drops, rests_at) {
        stock::put_down(world, at, item, 1);
    }
}

/// The shot hits `obstacle`. Returns where it comes to rest.
fn land(
    world: &mut World,
    grids: &mut Grids,
    shot: &Projectile,
    def: &ShotDef,
    obstacle: Obstacle,
) -> Option<Position> {
    match obstacle {
        Obstacle::Person(person, part) => {
            strike(
                world,
                &shot.told(),
                person.entity,
                part,
                &up_close(shot, def),
            );
            Some(person.at)
        }
        // What it leaves behind is lost in space.
        Obstacle::Floating(who, part) => {
            strike(world, &shot.told(), who, part, &up_close(shot, def));
            None
        }
        Obstacle::Tile(at, before) => {
            // An object on it takes the shot and is never harmed.
            let under_object = grids
                .get(at.grid)
                .and_then(|g| g.level(at.z))
                .is_some_and(|l| {
                    let defs = world.resource::<Defs>();
                    !defs.stops_shots_at(&l.tile_map, at.x, at.y)
                });
            if under_object {
                let name = object_name(world, at);
                log::missed(world, &shot.told(), Miss::Object(at), &name);
            } else {
                let name = tile_name(world, grids, at);
                let hit = hit_tile(world, grids, at, def.attack());
                log::missed(world, &shot.told(), Miss::Tile(at, hit), &name);
                if def.attack().kind == DamageKind::Burn {
                    scorch(world, grids, at, before);
                }
            }
            before
        }
    }
}

/// What `shot` does to someone now: past a point it takes off no limb.
fn up_close(shot: &Projectile, def: &ShotDef) -> ShotDef {
    let near = |&(_, tiles): &(_, u16)| shot.flown <= i64::from(tiles) * TILE;
    ShotDef {
        severs: def.severs.filter(near),
        ..def.clone()
    }
}

/// What the object covering `at` is called.
fn object_name(world: &World, at: Position) -> String {
    let defs = world.resource::<Defs>();
    let kind = crate::game::objects::object_at(world, at).map(|o| o.kind);
    let def = kind.and_then(|k| defs.decoration(k));
    def.map_or("machine".to_string(), |d| d.name.clone())
}

/// What the tile at `at` is called.
fn tile_name(world: &World, grids: &Grids, at: Position) -> String {
    let level = grids.get(at.grid).and_then(|g| g.level(at.z));
    let defs = world.resource::<Defs>();
    let name = level.and_then(|l| defs.tile_name_at(&l.tile_map, at.x, at.y));
    name.unwrap_or("wall".to_string())
}

/// A shot hits `who` on `part`: its damage, less armour, and its stagger,
/// which makes their next step wait.
pub(in crate::game) fn strike(
    world: &mut World,
    shot: &log::Shot,
    who: Entity,
    part: BodyPart,
    def: &ShotDef,
) {
    if def.damage > 0 {
        let landed = hit_body(world, who, part, &def.attack());
        log::hit(world, shot, who, part, &landed);
        let by = crate::game::jobs::by_id(world, shot.shooter);
        if let Some(by) = by.filter(|&by| are_hostile(world, by, who)) {
            // Each pellet teaches a little, so a blast is no six hits.
            let amount = match shot.weapon.scatters(world.resource::<Defs>()) {
                true => Amount::Tick,
                false => Amount::Done,
            };
            practise(world, by, Work::Shooting, amount);
        }
    }
    if def.stagger_ticks > 0 {
        let waits = world.get::<StepCooldown>(who).map_or(0, |c| c.0);
        let waits = waits.max(def.stagger_ticks);
        world.entity_mut(who).insert(StepCooldown(waits));
    }
}

/// The tile under point `at` of `sector` on world level `level` something can
/// rest on: not a blocked one, and not space. The lowest grid id first.
pub(super) fn tile_under(
    grids: &Grids,
    sector: SectorId,
    at: Point,
    level: i16,
) -> Option<Position> {
    grids.in_sector(sector).find_map(|grid| {
        let z = level.checked_sub(grid.transform.level)?;
        let (x, y) = grid.transform.from_parent(at.0, at.1);
        let x = u16::try_from(x.div_euclid(TILE)).ok()?;
        let y = u16::try_from(y.div_euclid(TILE)).ok()?;
        let free = !grid.level(z)?.is_blocked(x, y);
        free.then_some(Position::new(grid.id, x, y, z))
    })
}

/// Projectile system: flies every shot in flight for a tick, in
/// `PersistId` order. Runs before the gun system, which flies a new shot's
/// first tick itself, so each flies once a tick.
pub fn projectile_system(
    world: &mut World,
    shots: &mut QueryState<(Entity, &PersistId), With<Projectile>>,
) {
    trace::clear(world);
    let mut flying: Vec<(u64, Entity)> = shots.iter(world).map(|(e, id)| (id.0, e)).collect();
    if flying.is_empty() {
        return;
    }
    flying.sort_unstable();
    with_grids(world, |world, grids| {
        for (_, shot) in flying {
            fly(world, grids, shot, false);
        }
    });
}
