//! Shots in words: who shot whom with what, where it hit, the damage, what
//! armour stopped, and what a miss hit instead.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::build::a;
use super::{tell, Known, News, Tone, Topic, PLACE};
use crate::game::defs::Defs;
use crate::game::guns::Weapon;
use crate::game::medical::armor::Landed;
use crate::game::medical::{Body, BodyPart, DamageKind};
use crate::game::names::full_name;
use crate::game::people::people;
use crate::game::structure_damage::TileHit;
use crate::game::world::{PersistId, Position};

/// A shot, as far as the log tells of it.
#[derive(Debug, Clone, Copy)]
pub struct Shot {
    pub weapon: Weapon,
    /// The `PersistId` of who fired it; a turret's is nobody's.
    pub shooter: u64,
    /// The `PersistId` of whom it was meant for, if anyone.
    pub meant: Option<u64>,
    /// Where it was fired from.
    pub from: Position,
}

/// How a miss ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Miss {
    /// It flew its range.
    Spent,
    /// It hit an object at this tile, which it never harms.
    Object(Position),
    /// It hit the tile here.
    Tile(Position, TileHit),
}

fn by_id(world: &World, id: u64) -> Option<Entity> {
    let mut all = people(world);
    all.find(|e| e.get::<PersistId>().is_some_and(|p| p.0 == id))
        .map(|e| e.id())
}

/// Hundredths of a point, in points.
fn points(hundredths: u32) -> String {
    match (hundredths / 100, hundredths % 100 / 10) {
        (whole, 0) => whole.to_string(),
        (whole, tenth) => format!("{whole}.{tenth}"),
    }
}

/// Who fired `shot`, and with what.
fn who_and_what(world: &World, shot: &Shot) -> (String, String) {
    let defs = world.resource::<Defs>();
    match shot.weapon {
        Weapon::Meteoroid => ("A micrometeoroid".to_string(), String::new()),
        Weapon::LaserTurret => (format!("A laser turret{PLACE}"), String::new()),
        Weapon::Gun(kind) => {
            let who = by_id(world, shot.shooter);
            let who = who.map_or("Someone".to_string(), |w| full_name(world, w));
            (who, format!(" with a {}", defs.item_name(kind)))
        }
    }
}

/// When a shot is known: always when one of the player's people fired it,
/// it was meant for them or it hit them (`hit`).
fn known(world: &World, shot: &Shot, hit: Option<Entity>) -> Known {
    let of = |id: u64| by_id(world, id);
    let involved = [of(shot.shooter), shot.meant.and_then(of), hit];
    let ours = |who: &Entity| Known::of(world, *who) == Known::Always;
    match involved.iter().flatten().any(ours) {
        true => Known::Always,
        false => Known::Seen,
    }
}

/// How hurt a part with `lost` of its `most` is.
fn state(lost: u32, most: u32, kind: DamageKind) -> &'static str {
    let burnt = kind == DamageKind::Burn;
    match (u64::from(lost) * 100 / u64::from(most.max(1)), burnt) {
        (0..=14, false) => "bruised",
        (0..=14, true) => "singed",
        (15..=39, false) => "gashed",
        (15..=39, true) => "blistered",
        (40..=74, false) => "torn open",
        (40..=74, true) => "badly burnt",
        (75..=99, false) => "mangled",
        (75..=99, true) => "charred",
        _ => "ruined",
    }
}

/// What `landed` did to `who`'s `part`: ": 12 burn damage to the left arm,
/// now blistered (Ballistic Vest stopped 8)".
fn effect(world: &World, who: Entity, part: BodyPart, landed: &Landed) -> String {
    let def = &world.resource::<Defs>().medical;
    let kind = match landed.kind {
        DamageKind::Brute => "brute",
        DamageKind::Burn => "burn",
        DamageKind::Toxin => "toxin",
        DamageKind::Oxy => "suffocation",
        DamageKind::Stamina => "stun",
    };
    let defs = world.resource::<Defs>();
    let worn: Vec<&str> = landed.worn.iter().map(|&k| defs.item_name(k)).collect();
    let armour = worn.join(" and ");
    if landed.through == 0 {
        return match armour.is_empty() {
            true => "no damage".to_string(),
            false => format!(
                "no damage, the {armour} stopped all {}",
                points(landed.stopped)
            ),
        };
    }
    let mut out = format!("{} {kind} damage", points(landed.through));
    if let Some(body) = world.get::<Body>(who).filter(|_| landed.kind.on_parts()) {
        let lost = body.part(part).total();
        let state = state(lost, def.part(part).max_damage, landed.kind);
        out.push_str(&format!(", now {state}"));
    }
    if !armour.is_empty() {
        out.push_str(&format!(" ({armour} stopped {})", points(landed.stopped)));
    }
    out
}

/// `shot` hit `who` on `part`.
pub fn hit(world: &mut World, shot: &Shot, who: Entity, part: BodyPart, landed: &Landed) {
    let (shooter, weapon) = who_and_what(world, shot);
    let name = &world.resource::<Defs>().medical.part(part).name;
    let target = full_name(world, who);
    let id = world.get::<PersistId>(who).map(|p| p.0);
    let meant = shot.meant.filter(|m| Some(*m) != id);
    let meant = meant.and_then(|m| by_id(world, m));
    let meant = meant.map_or(String::new(), |m| {
        format!(", aiming at {}", full_name(world, m))
    });
    let effect = effect(world, who, part, landed);
    let text = format!("{shooter} hit {target} in the {name}{weapon}{meant}: {effect}");
    let known = known(world, shot, Some(who));
    let hurt_ours = Known::of(world, who) == Known::Always && landed.through > 0;
    let at = world.get::<Position>(who).copied();
    let news = News {
        topic: Topic::Combat,
        tone: if hurt_ours { Tone::Bad } else { Tone::Plain },
        text,
        at: at.into_iter().chain([shot.from]).collect(),
        known,
        aloud: false,
    };
    tell(world, news);
}

/// `shot`, over the tiles `names` gives a name to, hit nobody. One pellet
/// of several is not told of: the others may have hit.
pub fn missed(world: &mut World, shot: &Shot, miss: Miss, name: &str) {
    if shot.weapon.scatters(world.resource::<Defs>()) {
        return;
    }
    let (shooter, weapon) = who_and_what(world, shot);
    let meant = shot.meant.and_then(|m| by_id(world, m));
    let did = match meant {
        Some(who) => format!("missed {}{weapon}", full_name(world, who)),
        None => format!("fired{weapon}"),
    };
    let (ended, at) = match miss {
        Miss::Spent => ("the shot flew off".to_string(), shot.from),
        Miss::Object(at) => (format!("the shot hit {}", a(name)), at),
        Miss::Tile(at, hit) => {
            let what = match hit {
                TileHit::Unbreakable | TileHit::Deflected => "without a mark".to_string(),
                TileHit::Damaged { left } => format!("which has {left} integrity left"),
                TileHit::Broken { .. } => "and broke it".to_string(),
            };
            (format!("the shot hit {}, {what}", a(name)), at)
        }
    };
    let news = News {
        topic: Topic::Combat,
        tone: Tone::Plain,
        text: format!("{shooter} {did}: {ended}"),
        at: vec![at, shot.from],
        known: known(world, shot, None),
        aloud: false,
    };
    tell(world, news);
}

/// `who` lost their `limb`.
pub fn lost_limb(world: &mut World, who: Entity, limb: &str) {
    let news = News {
        topic: Topic::Combat,
        tone: Tone::Bad,
        text: format!("{} lost their {limb}{PLACE}", full_name(world, who)),
        at: world.get::<Position>(who).copied().into_iter().collect(),
        known: Known::of(world, who),
        aloud: true,
    };
    tell(world, news);
}

/// `who` was hit on `part` by `what`, which nobody aimed.
pub fn hurt_by(world: &mut World, who: Entity, part: BodyPart, what: &str, landed: &Landed) {
    let name = &world.resource::<Defs>().medical.part(part).name;
    let (target, effect) = (full_name(world, who), effect(world, who, part, landed));
    let text = format!("{what} hit {target} in the {name}: {effect}");
    let news = News {
        topic: Topic::Combat,
        tone: Tone::Bad,
        text,
        at: world.get::<Position>(who).copied().into_iter().collect(),
        known: Known::of(world, who),
        aloud: false,
    };
    tell(world, news);
}
