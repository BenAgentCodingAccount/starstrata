//! Plasma cutters (a gun with `cutter` in `items.ron`): they are fed, loaded
//! and aimed as guns are ([`crate::game::guns`]), but reach no farther than
//! the next tile. Each round is a bite out of what stands there, or a burn to
//! whoever does.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::{harms, heard, kind_of};
use crate::game::defs::{GunDef, Sound};
use crate::game::grid::{Grids, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::guns::ammo;
use crate::game::guns::figure::pointed_at;
use crate::game::guns::fire::{face, FireRefusal};
use crate::game::guns::path::Point;
use crate::game::guns::stance;
use crate::game::guns::trace::{self, ShotEnd, ShotTrace};
use crate::game::guns::Weapon;
use crate::game::melee;
use crate::game::structure_damage::hit_tile;
use crate::game::workplace::level_of;
use crate::game::world::Position;

/// Whether `item` is a cutter.
pub fn is_cutter(world: &World, item: Entity) -> bool {
    ammo::gun_def(world, item).is_some_and(|g| g.cutter)
}

/// `who`, standing at `from`, cuts with the ready cutter `gun` at `aim`, a
/// point of their grid's tile space in 1/65536 tiles. Nothing is used up
/// where there is nothing it can cut.
pub(in crate::game) fn cut(
    world: &mut World,
    grids: &mut Grids,
    (who, gun, from): (Entity, Entity, Position),
    def: &GunDef,
    aim: Point,
) -> Result<(), FireRefusal> {
    let kind = kind_of(world, gun);
    let step = |v: i64, from: u16| (v.div_euclid(TILE) - i64::from(from)).clamp(-2, 2) as i8;
    let way = (step(aim.0, from.x), step(aim.1, from.y));
    let beside = (way.0.abs() + way.1.abs() == 1)
        .then(|| grids.docks.neighbour(from, way))
        .flatten();
    let tile = |v: i64| u16::try_from(v.div_euclid(TILE)).unwrap_or(u16::MAX);
    let on = beside.unwrap_or(from.with_xy(tile(aim.0), tile(aim.1)));
    let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
    let off = (aim.0 - middle(from.x), aim.1 - middle(from.y));

    let blow = world.resource::<crate::game::defs::Defs>().item(kind);
    let blow = blow.and_then(|d| d.melee);
    if let (Some((person, part)), Some(blow)) = (pointed_at(world, aim, on, from, who), blow) {
        if !ammo::spend(world, gun) {
            return Err(FireRefusal::Empty);
        }
        stance::shot(world, who, blow.ticks);
        face(world, who, off);
        melee::land(world, who, person.entity, part, (kind, blow));
        sparks(world, grids, (kind, from), aim, ShotEnd::Person(person.at));
        return Ok(());
    }

    let attack = def.shot.attack();
    let target = beside
        .filter(|&at| harms(world.resource(), grids, at, &attack))
        .ok_or(FireRefusal::NothingThere)?;
    if !ammo::spend(world, gun) {
        return Err(FireRefusal::Empty);
    }
    stance::shot(world, who, def.shot_ticks);
    face(world, who, off);
    let whole =
        |g: &Grids| level_of(g, target).is_some_and(|l| l.tile_map.damage(target.x, target.y) == 0);
    if whole(grids) {
        heard(world, grids, who, Sound::Cutting, target);
    }
    sparks(world, grids, (kind, from), aim, ShotEnd::Tile(target));
    let _ = hit_tile(world, grids, target, attack);
    Ok(())
}

/// The flame of a cutter of `kind` at `from`, for viewports.
fn sparks(
    world: &mut World,
    grids: &Grids,
    (kind, from): (u16, Position),
    aim: Point,
    end: ShotEnd,
) {
    let Some(grid) = grids.get(from.grid) else {
        return;
    };
    let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
    let flame = ShotTrace {
        weapon: Weapon::Gun(kind),
        sector: grid.sector,
        level: grid.transform.level.saturating_add(from.z),
        from: grid.transform.to_parent(middle(from.x), middle(from.y)),
        to: grid.transform.to_parent(aim.0, aim.1),
        until: 0,
        drift: crate::game::guns::flight::drift(grids, from.grid),
        fired: Some(from),
        end: Some(end),
    };
    trace::keep(world, flame);
}
