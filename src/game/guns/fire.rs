//! Pulling the trigger (`docs/design/projectiles.md`, decisions 3, 4 and
//! 6): the shot leaves towards the exact point aimed at, off it by a random
//! angle within the spread, and its recoil adds to the next one's. A gun
//! with pellets lets several go at once, each off by an angle of its own.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::ammo;
use super::figure::pointed_at;
use super::flight::{drift, fly, strike, tile_under, Projectile};
use super::path::Point;
use super::stance::{self, Stance};
use super::trace::{self, ShotEnd, ShotTrace};
use super::weapon::Weapon;
use crate::game::breach::cut::cut;
use crate::game::crafting::gear;
use crate::game::defs::{scaled, Defs, ShotDef, Stat, MAX_SPREAD, PLAIN};
use crate::game::equipment::stock;
use crate::game::grid::{Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::rng::SimRng;
use crate::game::skills::{practise, Amount, Work};
use crate::game::spawn_with_id;
use crate::game::trig::rotate;
use crate::game::world::{Heading, Item, PersistId, Position};

/// Why a gun does not fire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FireRefusal {
    /// There is no gun in the active hand.
    NoGun,
    /// It is not ready: just taken in hand, being raised, or just fired.
    NotReady,
    /// There is nothing in it to shoot.
    Empty,
    /// It is aimed at the shooter's own tile.
    OwnTile,
    /// It is a cutter, and nothing it can cut is there.
    NothingThere,
}

/// The farthest off a point can be aimed at, in 1/65536 tiles: past any
/// range, and small enough that nothing overflows.
const FARTHEST: i64 = 4096 * TILE;

/// `who` fires the gun in their active hand at `aim`, a point of their
/// grid's tile space in 1/65536 tiles. A click on someone on the next tile
/// is point blank: it hits them where it points, without spread.
pub fn fire(
    world: &mut World,
    grids: &mut Grids,
    who: Entity,
    aim: Point,
) -> Result<(), FireRefusal> {
    let gun = stance::gun_in_hand(world, who).ok_or(FireRefusal::NoGun)?;
    let stance = *world.get::<Stance>(who).ok_or(FireRefusal::NotReady)?;
    let from = *world.get::<Position>(who).ok_or(FireRefusal::NoGun)?;
    let kind = world.get::<Item>(gun).map_or(0, |i| i.item_type_id);
    let def = ammo::gun_def(world, gun)
        .cloned()
        .ok_or(FireRefusal::NoGun)?;
    let own = |stat| gear::mult(world, gun, stat);
    let (damage, range) = (own(Stat::Damage), own(Stat::Range));
    let grid = grids.get(from.grid).ok_or(FireRefusal::NoGun)?;
    let (pose, sector) = (grid.transform, grid.sector);

    let muzzle = (centre(from.x), centre(from.y));
    let reach = |v: i64, m: i64| v.clamp(m - FARTHEST, m + FARTHEST);
    let aim = (reach(aim.0, muzzle.0), reach(aim.1, muzzle.1));
    let tile = (aim.0.div_euclid(TILE), aim.1.div_euclid(TILE));
    if tile == (i64::from(from.x), i64::from(from.y)) {
        return Err(FireRefusal::OwnTile);
    }
    if stance.wait > 0 {
        return Err(FireRefusal::NotReady);
    }
    if def.cutter {
        return cut(world, grids, (who, gun, from), &def, aim);
    }
    let spread = stance::spread(world, who).unwrap_or(0);
    if !ammo::spend(world, gun) {
        return Err(FireRefusal::Empty);
    }
    stance::shot(world, who, def.shot_ticks);
    practise(world, who, Work::Shooting, Amount::Tick);
    let off = (aim.0 - muzzle.0, aim.1 - muzzle.1);
    face(world, who, off);
    if let Some(casing) = def.shot.casing {
        stock::put_down(world, from, casing, 1);
    }

    let world_aim = pose.to_parent(aim.0, aim.1);
    let level = pose.level.saturating_add(from.z);
    let aimed = own_tile(grids, from, tile).or_else(|| tile_under(grids, sector, world_aim, level));
    let on = aimed.unwrap_or(from);
    if let Some((person, part)) = pointed_at(world, aim, on, from, who) {
        let ids = [who, person.entity].map(|e| world.get::<PersistId>(e).map(|id| id.0));
        let told = crate::game::activity::combat::Shot {
            weapon: Weapon::Gun(kind),
            shooter: ids[0].unwrap_or(0),
            meant: ids[1],
            from,
        };
        let mut hit = def.shot.clone();
        hit.damage = scaled(hit.damage, damage);
        for _ in 0..def.pellets {
            strike(world, &told, person.entity, part, &hit);
        }
        let flew = ShotTrace {
            weapon: Weapon::Gun(kind),
            sector,
            level,
            from: pose.to_parent(muzzle.0, muzzle.1),
            to: world_aim,
            until: 0,
            drift: drift(grids, from.grid),
            fired: Some(from),
            end: Some(ShotEnd::Person(person.at)),
        };
        trace::keep(world, flew);
        if let Some(item) = def.shot.drops {
            stock::put_down(world, person.at, item, 1);
        }
        return Ok(());
    }

    let turn = stray(world, spread);
    let turns: Vec<u16> = (0..def.pellets)
        .map(|_| match def.pellet_spread {
            0 => turn,
            apart => turn.wrapping_add(stray(world, apart)),
        })
        .collect();
    let shooter = world.get::<PersistId>(who).map_or(0, |id| id.0);
    let by = (Weapon::Gun(kind), shooter);
    let defs = world.resource::<Defs>();
    let shots: Option<Vec<Projectile>> = (turns.into_iter())
        .map(|turn| leaving(defs, grids, by, from, off, turn))
        .collect();
    for shot in shots.ok_or(FireRefusal::NoGun)? {
        let shot = Projectile {
            aimed,
            damage,
            range,
            ..shot
        };
        let_fly(world, grids, shot);
    }
    Ok(())
}

/// A shot leaving the middle of tile `from` towards `off`, in its grid's
/// tile space, turned off it by `turn`: fired by a weapon and the
/// `PersistId` of who used it, aimed at no tile. `None` for a weapon that
/// shoots nothing or a tile on no grid.
pub(crate) fn leaving(
    defs: &Defs,
    grids: &Grids,
    (weapon, shooter): (Weapon, u64),
    from: Position,
    off: Point,
    turn: u16,
) -> Option<Projectile> {
    let grid = grids.get(from.grid)?;
    let pose = grid.transform;
    let turn = pose.angle.wrapping_add(turn);
    Some(Projectile {
        sector: grid.sector,
        at: pose.to_parent(centre(from.x), centre(from.y)),
        level: pose.level.saturating_add(from.z),
        step: step(off, weapon.shot(defs)?, turn),
        drift: drift(grids, from.grid),
        flown: 0,
        aim: length(off),
        weapon,
        shooter,
        from,
        aimed: None,
        meant: None,
        damage: PLAIN,
        range: PLAIN,
    })
}

/// `shot` is fired: it flies its first tick now.
pub(crate) fn let_fly(world: &mut World, grids: &mut Grids, shot: Projectile) {
    let on_it = |at| someone_on(world, at, shot.shooter);
    let meant = shot.meant.or_else(|| shot.aimed.and_then(on_it));
    let shot = spawn_with_id(world, Projectile { meant, ..shot });
    fly(world, grids, shot, true);
}

/// The `PersistId` of someone on `at` besides `shooter`: the lowest.
fn someone_on(world: &World, at: Position, shooter: u64) -> Option<u64> {
    crate::game::people::people(world)
        .filter(|e| e.get::<Position>() == Some(&at))
        .filter_map(|e| Some(e.get::<PersistId>()?.0))
        .filter(|&id| id != shooter)
        .min()
}

/// The middle of tile `v` on one axis.
fn centre(v: u16) -> i64 {
    i64::from(v) * TILE + TILE / 2
}

/// The tile `(x, y)` of the grid and level of `from`, when the map has it
/// and it is not blocked.
fn own_tile(grids: &Grids, from: Position, (x, y): (i64, i64)) -> Option<Position> {
    let at = from.with_xy(u16::try_from(x).ok()?, u16::try_from(y).ok()?);
    let level = grids.get(from.grid)?.level(from.z)?;
    (!level.is_blocked(at.x, at.y)).then_some(at)
}

/// The length of `(x, y)`, each at most [`FARTHEST`].
fn length((x, y): Point) -> i64 {
    (x * x + y * y).isqrt()
}

/// What the shot moves each tick: its speed towards `off`, turned by
/// `turn`.
fn step(off: Point, shot: &ShotDef, turn: u16) -> Point {
    let speed = speed(shot);
    let long = i128::from(length(off).max(1));
    let along = |v: i64| (i128::from(v) * i128::from(speed) / long) as i64;
    rotate(along(off.0), along(off.1), turn)
}

/// A shot's speed, in 1/65536 tiles a tick.
fn speed(shot: &ShotDef) -> i64 {
    i64::from(shot.speed) * TILE / 100
}

/// A random angle up to `spread` (hundredths of a degree) to either side,
/// in binary-angle steps. The sum of two rolls: shots gather at the middle
/// of the cone and thin out towards its edges.
pub(crate) fn stray(world: &mut World, spread: u32) -> u16 {
    let spread = spread.min(MAX_SPREAD);
    let mut rng = world.resource_mut::<SimRng>();
    let sum = i64::from(rng.range(0, spread)) + i64::from(rng.range(0, spread));
    let off = sum - i64::from(spread);
    (off * 65536 / 36000) as u16
}

/// Turn `who` towards `off`: the longer way, sideways when equal.
pub(crate) fn face(world: &mut World, who: Entity, (x, y): Point) {
    let to = if x.abs() >= y.abs() {
        (x.signum() as i8, 0)
    } else {
        (0, y.signum() as i8)
    };
    let to = Heading::from_offset(to.0, to.1);
    if let (Some(mut heading), Some(to)) = (world.get_mut::<Heading>(who), to) {
        *heading = to;
    }
}
