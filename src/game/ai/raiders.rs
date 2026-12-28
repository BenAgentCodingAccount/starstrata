//! A faction's armed people: raiders, for scenes, tests and the debug
//! key, until ships bring them.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::allegiance::Allegiance;
use crate::game::crafting::gear::rated;
use crate::game::defs::{Defs, Who};
use crate::game::equipment::carried::carried;
use crate::game::equipment::{outfit::dress, EquipSlot, Equipment};
use crate::game::grid::{GridOwner, Grids};
use crate::game::medical::{BloodType, Body};
use crate::game::pathfinding::crew_can_stand;
use crate::game::rng::SimRng;
use crate::game::spawn_with_id;
use crate::game::world::{Heading, Item, MoveSpeed, OpenedDoor, Path, Position, StepCooldown};

/// The pistol a raider holds, loaded.
const PISTOL: u16 = 85;
/// The spare magazine in their other hand, full.
const PISTOL_MAGAZINE: u16 = 88;

/// The faction the debug key's raiders are of.
pub const RAIDER_FACTION: GridOwner = GridOwner::Faction(1);

/// A raider of `side` at `at`: a whole body, a loaded pistol in the
/// active hand and a full magazine in the other, in the raiders' outfit
/// (`outfits.ron`), walking at crew speed.
/// The combat AI does the rest ([`super::combat`]).
pub fn spawn_raider(world: &mut World, at: Position, side: GridOwner) -> Entity {
    let defs = world.resource::<Defs>();
    let pistol = defs.new_item(PISTOL, 1);
    let magazine = defs.new_item(PISTOL_MAGAZINE, 1);
    let skills = crate::game::skills::Skills(defs.skills.starting(Who::Hostile, None));
    let pistol = spawn_with_id(world, pistol);
    let magazine = spawn_with_id(world, magazine);
    let mut equipment = Equipment::default();
    equipment.set(EquipSlot::LeftHand, Some(pistol));
    equipment.set(EquipSlot::RightHand, Some(magazine));
    let who = spawn_with_id(
        world,
        (
            at,
            Allegiance(side),
            skills,
            Body::whole(BloodType::default()),
            equipment,
            Path(Vec::new()),
            MoveSpeed { ticks_per_step: 3 },
            StepCooldown(0),
            OpenedDoor(Vec::new()),
            Heading::S,
        ),
    );
    dress(world, who, Who::Hostile, None);
    who
}

/// All of `who`'s guns and gear are only so good: each `gear`, (least,
/// most) out of 1000.
pub fn shoddy(world: &mut World, who: Entity, gear: (u16, u16), rng: &mut SimRng) {
    for it in carried(world, who) {
        let kind = world.get::<Item>(it.item).map_or(0, |i| i.item_type_id);
        let good = rng.range(gear.0.into(), gear.1.into()) as u16;
        let variant = rated(world, kind, good);
        if let (Some(_), Some(mut item)) = (variant, world.get_mut::<Item>(it.item)) {
            item.variant = variant;
        }
    }
}

/// Up to `count` places for raiders round `near`, on its level: tiles
/// anyone can stand on, at least `from` and at most `to` tiles away
/// (the farther of the two axes), nearest first, then by row and column.
pub fn places_round(
    grids: &Grids,
    defs: &Defs,
    near: Position,
    (from, to): (u16, u16),
    count: usize,
) -> Vec<Position> {
    let Some(level) = grids.get(near.grid).and_then(|g| g.level(near.z)) else {
        return Vec::new();
    };
    let (width, height) = (level.tile_map.width(), level.tile_map.height());
    let span = |c: u16, most: u16| c.saturating_sub(to)..=c.saturating_add(to).min(most - 1);
    let mut found: Vec<(u16, u16, u16)> = Vec::new();
    for y in span(near.y, height) {
        for x in span(near.x, width) {
            let away = near.x.abs_diff(x).max(near.y.abs_diff(y));
            if away >= from && crew_can_stand(defs, level, x, y) {
                found.push((away, y, x));
            }
        }
    }
    found.sort_unstable();
    found
        .into_iter()
        .take(count)
        .map(|(_, y, x)| near.with_xy(x, y))
        .collect()
}
