//! Explosions: what burns through and `explodes` (`items.ron`).

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::activity::combat::hurt_by;
use crate::game::attack::Attack;
use crate::game::defs::{Defs, ExplosionDef};
use crate::game::grid::Grids;
use crate::game::medical::armor::hit_body;
use crate::game::medical::{sever::by_blast, Body, BodyPart, DamageKind};
use crate::game::people::people;
use crate::game::sight::in_sight;
use crate::game::structure_damage::hit_tile;
use crate::game::world::{PersistId, Position};

/// `blast` goes off at `at`. Everything is found first, as it was before
/// the blast, then:
/// 1. every tile within `radius` the middle can see (a wall shields what
///    is behind it, not itself) is hit with brute damage, row by row
///    ([`hit_tile`], so the player's grid plans its mending);
/// 2. everyone alive within `radius` in sight takes half of it as brute
///    and half as burn, to the chest, by `PersistId`;
/// 3. the middle tile's air gets the blast's heat.
///
/// Damage falls off with distance `d` (in whole tiles):
/// `damage × (radius + 1 − d) / (radius + 1)`.
pub fn explode_at(world: &mut World, grids: &mut Grids, at: Position, blast: ExplosionDef) {
    let tiles = tiles_hit(world.resource::<Defs>(), grids, at, blast.radius);
    let hurt = people_hit(world, grids, at, blast.radius);
    for (tile, d) in tiles {
        let attack = Attack {
            damage: falloff(blast, d),
            kind: DamageKind::Brute,
            demolition_pct: blast.demolition_pct,
            sever: None,
        };
        let _ = hit_tile(world, grids, tile, attack);
    }
    for (who, d) in hurt {
        let damage = falloff(blast, d);
        let brute = damage / 2;
        let brute_and_burn = [
            Attack::new(brute, DamageKind::Brute),
            Attack::new(damage - brute, DamageKind::Burn),
        ];
        let mut through = 0;
        for attack in brute_and_burn {
            let landed = hit_body(world, who, BodyPart::Chest, &attack);
            hurt_by(world, who, BodyPart::Chest, "The explosion", &landed);
            through += landed.through;
        }
        by_blast(world, who, through);
    }
    if let Some(level) = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z)) {
        level.atmos.add_heat(at.x, at.y, blast.heat);
    }
}

/// The blast's damage `d` whole tiles from the middle.
fn falloff(blast: ExplosionDef, d: u16) -> u32 {
    let reach = u32::from(blast.radius) + 1;
    blast.damage * reach.saturating_sub(u32::from(d)) / reach
}

/// Whole tiles from `a` to `b` on one level, rounded down; `None` past
/// `radius`.
fn distance(a: (u16, u16), b: (u16, u16), radius: u16) -> Option<u16> {
    let dx = u32::from(a.0.abs_diff(b.0));
    let dy = u32::from(a.1.abs_diff(b.1));
    let d = (dx * dx + dy * dy).isqrt();
    (d <= u32::from(radius)).then_some(d as u16)
}

/// The tiles within `radius` of `at` the middle sees, row by row, with
/// how far each is.
fn tiles_hit(defs: &Defs, grids: &Grids, at: Position, radius: u16) -> Vec<(Position, u16)> {
    let Some(level) = grids.get(at.grid).and_then(|g| g.level(at.z)) else {
        return Vec::new();
    };
    let (width, height) = (level.tile_map.width(), level.tile_map.height());
    let (x0, x1) = (at.x.saturating_sub(radius), (at.x + radius).min(width - 1));
    let (y0, y1) = (at.y.saturating_sub(radius), (at.y + radius).min(height - 1));
    let mut found = Vec::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            let Some(d) = distance(at.xy(), (x, y), radius) else {
                continue;
            };
            if in_sight(defs, level, at.xy(), (x, y)) {
                found.push((at.with_xy(x, y), d));
            }
        }
    }
    found
}

/// Everyone alive within `radius` of `at` on its level that the middle
/// sees, by `PersistId`, with how far each is.
fn people_hit(world: &World, grids: &Grids, at: Position, radius: u16) -> Vec<(Entity, u16)> {
    let defs = world.resource::<Defs>();
    let Some(level) = grids.get(at.grid).and_then(|g| g.level(at.z)) else {
        return Vec::new();
    };
    let mut found: Vec<(u64, Entity, u16)> = people(world)
        .filter(|e| e.get::<Body>().is_some_and(|b| !b.dead))
        .filter_map(|e| {
            let p = *e.get::<Position>()?;
            if p.grid != at.grid || p.z != at.z {
                return None;
            }
            let d = distance(at.xy(), p.xy(), radius)?;
            in_sight(defs, level, at.xy(), p.xy()).then_some((e.get::<PersistId>()?.0, e.id(), d))
        })
        .collect();
    found.sort_unstable_by_key(|f| f.0);
    found.into_iter().map(|(_, e, d)| (e, d)).collect()
}
