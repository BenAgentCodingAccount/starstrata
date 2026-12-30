//! The rest in words: hauling, fuel, care, ships, fires and reactors.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::build::{a, capital};
use super::{did, happened, tell, Known, News, Tone, Topic, FROM, PLACE};
use crate::game::crafting;
use crate::game::defs::{Defs, Sound};
use crate::game::grid::{GridId, Grids};
use crate::game::medical::surgery::SurgeryStep;
use crate::game::names::full_name;
use crate::game::sector::trip::how_long;
use crate::game::sector::{IntelLevel, SectorId, SectorMap, SiteKind};
use crate::game::world::{Item, Position};

/// "5 Steel Sheet", of item `stack`.
fn stack_name(world: &World, stack: Entity) -> String {
    world.get::<Item>(stack).map_or("something".into(), |&i| {
        format!("{} {}", i.stack_count, crafting::name_of(world, i))
    })
}

/// `who` brought `stack` for the work planned as `label`.
pub fn supplied(world: &mut World, who: Entity, stack: Entity, label: &str) {
    let (name, what) = (full_name(world, who), stack_name(world, stack));
    let text = format!("{name} brought {what} for {label}{PLACE}");
    did(world, who, Topic::Other, text);
}

/// `who` lifted `stack` off the grid of `source`, to take it to another's
/// stockpile or refinery: said aloud, or a cargo would seem to vanish.
pub fn unloading(world: &mut World, who: Entity, stack: Entity, source: Position) {
    let (name, what) = (full_name(world, who), stack_name(world, stack));
    let news = News {
        topic: Topic::Other,
        tone: Tone::Plain,
        text: format!("{name} is unloading {what}{FROM}"),
        at: vec![source],
        known: Known::of(world, who),
        aloud: true,
    };
    tell(world, news);
}

/// `who` put `stack`, from `source` if that is known, away in a stockpile
/// or a store. The grid it came from is named if it was another.
pub fn stored(world: &mut World, who: Entity, stack: Entity, source: Option<Position>) {
    let (name, what) = (full_name(world, who), stack_name(world, stack));
    let here = world.get::<Position>(who).copied();
    let away = source.filter(|s| here.is_some_and(|h| h.grid != s.grid));
    let from = if away.is_some() { FROM } else { "" };
    let news = News {
        topic: Topic::Other,
        tone: Tone::Plain,
        text: format!("{name} hauled {what}{from} to storage{PLACE}"),
        at: here.into_iter().chain(away).collect(),
        known: Known::of(world, who),
        aloud: false,
    };
    tell(world, news);
}

/// `who` loaded `object` with `count` of `item`.
pub fn refuelled(world: &mut World, who: Entity, object: &str, count: u16, item: &str) {
    let name = full_name(world, who);
    let text = format!("{name} loaded {count} {item} into {}{PLACE}", a(object));
    did(world, who, Topic::Other, text);
}

/// `who` put `count` of `ore` into a refinery.
pub fn loaded_ore(world: &mut World, who: Entity, ore: Item, count: u16) {
    let name = full_name(world, who);
    let ore = crafting::name_of(world, ore);
    let text = format!("{name} loaded {count} {ore} into a Refinery{PLACE}");
    did(world, who, Topic::Other, text);
}

/// `who` finished refining `count` of `made`.
pub fn refined(world: &mut World, who: Entity, made: Item, count: u16) {
    let name = full_name(world, who);
    let made = crafting::name_of(world, made);
    let text = format!("{name} refined {count} {made}{PLACE}");
    did(world, who, Topic::Other, text);
}

/// `who` picked `count` of `kind` from a tray.
pub fn harvested(world: &mut World, who: Entity, kind: u16, count: u16) {
    let name = full_name(world, who);
    let made = world.resource::<Defs>().item_name(kind);
    let text = format!("{name} picked {count} {made}{PLACE}");
    did(world, who, Topic::Other, text);
}

/// `who` finished making `count` of `kind` at a fabricator.
pub fn fabricated(world: &mut World, who: Entity, made: Item, count: u16) {
    let name = full_name(world, who);
    let made = crafting::name_of(world, made);
    let text = format!("{name} made {count} {made}{PLACE}");
    did(world, who, Topic::Other, text);
}

/// `who` fitted `part` into a machine.
pub fn fitted(world: &mut World, who: Entity, part: Item) {
    let name = full_name(world, who);
    let text = format!(
        "{name} fitted {}{PLACE}",
        a(&crafting::name_of(world, part))
    );
    did(world, who, Topic::Other, text);
}

/// `who` took `stack` off `from`.
pub fn looted(world: &mut World, who: Entity, from: Entity, stack: Entity) {
    let (name, whose) = (full_name(world, who), full_name(world, from));
    let what = stack_name(world, stack);
    let text = format!("{name} took {what} off {whose}{PLACE}");
    did(world, who, Topic::Other, text);
}

/// `who`, or "themself" when it is `by`.
fn patient_name(world: &World, by: Entity, who: Entity) -> String {
    match by == who {
        true => "themself".to_string(),
        false => full_name(world, who),
    }
}

/// `who` treated `patient` with item `with`, on `part` if on a part.
pub fn treated(world: &mut World, who: Entity, patient: Entity, with: &str, part: Option<&str>) {
    let (name, target) = (full_name(world, who), patient_name(world, who, patient));
    let on = part.map_or(String::new(), |p| format!(" on the {p}"));
    let text = format!("{name} treated {target}{on} with {}", a(with));
    care(world, who, patient, Tone::Good, text);
}

/// `who` ate a `food`, or fed it to `patient`.
pub fn ate(world: &mut World, who: Entity, patient: Entity, food: &str) {
    let name = full_name(world, who);
    let text = match who == patient {
        true => format!("{name} ate {}", a(food)),
        false => format!(
            "{name} fed {} {}",
            patient_name(world, who, patient),
            a(food)
        ),
    };
    care(world, who, patient, Tone::Plain, text);
}

/// `who` did a step of surgery on `patient`'s `organ`, or failed it.
pub fn operated(
    world: &mut World,
    who: Entity,
    patient: Entity,
    (step, organ): (SurgeryStep, &str),
    well: bool,
) {
    let (name, target) = (full_name(world, who), patient_name(world, who, patient));
    let organ = organ.to_lowercase();
    let what = match step {
        SurgeryStep::Incise => "making the incision".to_string(),
        SurgeryStep::Clamp => "clamping the bleeders".to_string(),
        SurgeryStep::Retract => "opening the incision".to_string(),
        SurgeryStep::Saw => "sawing through the bone".to_string(),
        SurgeryStep::Mend => format!("mending the {organ}"),
        SurgeryStep::Extract => format!("taking out the {organ}"),
        SurgeryStep::Implant => format!("putting in the {organ}"),
        SurgeryStep::Cauterize => "closing the incision".to_string(),
    };
    let (tone, how) = match well {
        true => (Tone::Plain, "succeeded in"),
        false => (Tone::Bad, "slipped while"),
    };
    let text = format!("{name}, operating on {target}, {how} {what}");
    care(world, who, patient, tone, text);
}

/// Care `who` gave `patient`: known if either is the player's.
fn care(world: &mut World, who: Entity, patient: Entity, tone: Tone, text: String) {
    let ours = [who, patient].map(|e| Known::of(world, e));
    let known = match ours.contains(&Known::Always) {
        true => Known::Always,
        false => Known::Seen,
    };
    let at = world.get::<Position>(patient).copied();
    let news = News {
        topic: Topic::Other,
        tone,
        text,
        at: at.into_iter().collect(),
        known,
        aloud: false,
    };
    tell(world, news);
}

/// The name of grid `id`.
fn grid_name(grids: &Grids, id: GridId) -> String {
    grids.get(id).map_or("a ship".to_string(), |g| g.label())
}

/// `who` docked `ship` to `with`, or undocked it.
pub fn docked(world: &mut World, grids: &Grids, who: Entity, ship: GridId, with: GridId, on: bool) {
    let what = if on { "docked" } else { "undocked" };
    let join = if on { "to" } else { "from" };
    let (ship, with) = (grid_name(grids, ship), grid_name(grids, with));
    let text = format!("{} {what} {ship} {join} {with}", full_name(world, who));
    did(world, who, Topic::Other, text);
}

/// `who` set off with `ship` for `to`, `ticks` away.
pub fn set_off(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    ship: GridId,
    (to, ticks): (SectorId, u32),
) {
    let (ship, to) = (grid_name(grids, ship), sector_name(world, to));
    let (who_is, long) = (full_name(world, who), how_long(ticks));
    let text = format!("{who_is} set off in {ship} for {to}: {long} to go");
    did(world, who, Topic::Other, text);
}

/// `who` turned `ship`, under way, round to go to `to`, `ticks` away.
pub fn turned_round(
    world: &mut World,
    grids: &Grids,
    who: Entity,
    ship: GridId,
    (to, ticks): (SectorId, u32),
) {
    let (ship, to) = (grid_name(grids, ship), sector_name(world, to));
    let (who_is, long) = (full_name(world, who), how_long(ticks));
    let text = format!("{who_is} turned {ship} round for {to}: {long} to go");
    did(world, who, Topic::Other, text);
}

/// `ship` reached `to`.
pub fn arrived(world: &mut World, grids: &Grids, ship: GridId, to: SectorId) {
    let text = format!(
        "{} arrived: {}",
        grid_name(grids, ship),
        sector_name(world, to)
    );
    sensors(world, Tone::Good, capital(&text), Vec::new());
}

fn sector_name(world: &World, id: SectorId) -> String {
    world.resource::<SectorMap>().name_of(id)
}

/// What became of something on fire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fire {
    Caught,
    WentOut,
    BurntUp,
    Exploded,
}

/// The player's sensors now know `intel` of site `id`.
pub fn scanned(world: &mut World, id: SectorId, intel: IntelLevel) {
    let Some(site) = world.resource::<SectorMap>().get(id) else {
        return;
    };
    let what = site.kind.words();
    let text = match intel {
        IntelLevel::Unknown => return,
        IntelLevel::Blip => "Sensors picked up an unknown contact".to_string(),
        IntelLevel::RoughType => format!("Sensors: a contact looks like {}", a(what)),
        IntelLevel::Resolved => {
            let size = crate::game::sector::size_in_words(site.kind, site.tons);
            format!("Sensors identified {}: {}, {size}", site.name, a(what))
        }
    };
    let hostile = site.kind == SiteKind::HostileOutpost && intel > IntelLevel::Blip;
    let tone = match intel {
        _ if hostile => Tone::Warning,
        IntelLevel::Blip | IntelLevel::Unknown => Tone::Plain,
        _ => Tone::Good,
    };
    sensors(world, tone, text, Vec::new());
}

/// The player's active radar at `at` pinged, and something new `answered` or
/// not; or it tried to without the power.
pub fn pinged(world: &mut World, at: Position, went: bool, answered: bool) {
    let (tone, text) = match went {
        true if answered => return,
        true => (
            Tone::Plain,
            format!("The active radar{PLACE} pinged: nothing new answered"),
        ),
        false => (
            Tone::Warning,
            format!("The active radar{PLACE} had too little power to ping"),
        ),
    };
    sensors(world, tone, text, vec![at]);
}

/// News everyone hears, as of the player's sensors.
fn sensors(world: &mut World, tone: Tone, text: String, at: Vec<Position>) {
    let news = News {
        topic: Topic::Other,
        tone,
        text,
        at,
        known: Known::Always,
        aloud: true,
    };
    tell(world, news);
}

/// Stones from space will hit `at` in `left` ticks.
pub fn meteoroids_seen(world: &mut World, grids: &Grids, at: Vec<Position>, left: u32) {
    let hull = at.first().map(|at| grid_name(grids, at.grid));
    let text = format!(
        "Sensors: micrometeoroids will hit {} in {} seconds",
        hull.unwrap_or_default(),
        left / 10
    );
    sensors(world, Tone::Bad, text, at);
}

/// Stones from space hit `at`.
pub fn meteoroids_hit(world: &mut World, grids: &Grids, at: &[Position]) {
    let Some(first) = at.first() else {
        return;
    };
    let what = match at.len() {
        1 => "A micrometeoroid".to_string(),
        n => format!("{n} micrometeoroids"),
    };
    let text = format!("{what} hit {}", grid_name(grids, first.grid));
    sensors(world, Tone::Bad, text, at.to_vec());
}

/// Raiders in `ship` are on their way to `target`.
pub fn raid_coming(world: &mut World, grids: &Grids, ship: GridId, target: GridId) {
    let text = format!("A raider craft is heading for {}", grid_name(grids, target));
    let middle = Position::new(ship, 2, 3, 0);
    sensors(world, Tone::Bad, text, vec![middle]);
}

/// Raiders are at the hull at `at` and mean to break through it.
pub fn raid_breaching(world: &mut World, grids: &Grids, at: Position) {
    let hull = grid_name(grids, at.grid);
    let text = format!("Raiders are breaking into {hull}");
    sensors(world, Tone::Bad, text, vec![at]);
}

/// Raiders in suits push off their craft for `at`.
pub fn raid_crossing(world: &mut World, grids: &Grids, at: Position) {
    let hull = grid_name(grids, at.grid);
    let text = format!("Raiders in suits are drifting over to {hull}");
    sensors(world, Tone::Bad, text, vec![at]);
}

/// Somebody not of the player's was heard breaking in at `at`.
pub fn breaking_in(world: &mut World, at: Position, sound: Sound) {
    let text = match sound {
        Sound::ChargeBeep => format!("Something is beeping{PLACE}: a breaching charge"),
        _ => format!("Somebody is cutting their way in{PLACE}"),
    };
    sensors(world, Tone::Bad, text, vec![at]);
}

/// A breaching charge went off at `at`.
pub fn breached(world: &mut World, grids: &Grids, at: Position) {
    let hull = grid_name(grids, at.grid);
    let text = format!("A breaching charge went off on {hull}");
    sensors(world, Tone::Bad, text, vec![at]);
}

/// Raiders docked at `at` and are coming aboard.
pub fn raid_aboard(world: &mut World, at: Position) {
    let text = format!("Raiders forced their way in{PLACE}");
    sensors(world, Tone::Bad, text, vec![at]);
}

/// How `who` feels, `what` of it worth stopping for.
pub fn mood(world: &mut World, who: Entity, tone: Tone, what: &str) {
    let name = crate::game::names::full_name(world, who);
    let at = world.get::<Position>(who).copied();
    sensors(
        world,
        tone,
        format!("{name} {what}"),
        at.into_iter().collect(),
    );
}

/// `who` flies the player's ship no longer; `what` became of them.
pub fn left_helm(world: &mut World, who: Entity, what: &str) {
    let name = crate::game::names::person_name(world, who);
    let at = world.get::<Position>(who).copied();
    let text = format!("{name} {what}");
    sensors(world, Tone::Warning, text, at.into_iter().collect());
}

/// The sensors see raiders from the outpost at `from`, here in `left` ticks.
pub fn raid_seen(world: &mut World, from: SectorId, left: u32) {
    let site = world.resource::<SectorMap>().get(from);
    let whence = match site {
        Some(s) if s.intel == IntelLevel::Resolved => format!(" from {}", s.name),
        _ => String::new(),
    };
    let text = format!(
        "Sensors: raiders{whence} will be here in {} seconds",
        left / 10
    );
    sensors(world, Tone::Bad, text, Vec::new());
}

/// A beacon turned up on the system map.
pub fn distress_call(world: &mut World) {
    let text = "A distress call came in: see the system map".to_string();
    sensors(world, Tone::Warning, text, Vec::new());
}

/// `who`, waiting at a beacon, was found.
pub fn joined(world: &mut World, who: Entity) {
    let name = crate::game::names::full_name(world, who);
    let at = world.get::<Position>(who).copied();
    let text = format!("{name} joins your crew");
    sensors(world, Tone::Good, text, at.into_iter().collect());
}

/// Nobody holds the outpost at `at` any more.
pub fn outpost_cleared(world: &mut World, at: SectorId) {
    let site = world.resource::<SectorMap>().get(at);
    let name = site.map_or("The outpost".to_string(), |s| s.name.clone());
    let text = format!("{name} is cleared: no more raids from there");
    sensors(world, Tone::Good, text, Vec::new());
}

/// The raiders flew off with loot worth `worth` credits.
pub fn raid_left(world: &mut World, worth: u64) {
    let text = match worth {
        0 => "The raiders left with nothing".to_string(),
        _ => format!("The raiders got away with goods worth {worth} credits"),
    };
    sensors(world, Tone::Warning, text, Vec::new());
}

/// The raiders are all down.
pub fn raid_beaten(world: &mut World) {
    let text = "The raiders are beaten. Their craft is yours".to_string();
    sensors(world, Tone::Good, text, Vec::new());
}

/// `item`, loose at `at`, caught fire or stopped burning.
pub fn fire(world: &mut World, item: Entity, at: Position, what: Fire) {
    let defs = world.resource::<Defs>();
    let kind = world.get::<Item>(item).map(|i| i.item_type_id);
    let name = capital(&a(kind.map_or("thing", |k| defs.item_name(k))));
    let (tone, text) = match what {
        Fire::Caught => (Tone::Warning, format!("{name}{PLACE} caught fire")),
        Fire::WentOut => (
            Tone::Good,
            format!("{name}{PLACE} stopped burning for lack of air"),
        ),
        Fire::BurntUp => (Tone::Plain, format!("{name}{PLACE} burnt up")),
        Fire::Exploded => (Tone::Bad, format!("{name}{PLACE} exploded")),
    };
    happened(world, at, Topic::Other, tone, text);
}

/// What stands on the tile at `at` (its `name`), or sparks there, caught fire
/// or stopped burning.
pub fn tile_fire(world: &mut World, at: Position, name: Option<&str>, what: Fire) {
    let name = name.map(|n| capital(&a(&n.to_lowercase())));
    let (tone, text) = match (what, name) {
        (Fire::Caught, Some(name)) => (Tone::Bad, format!("{name}{PLACE} caught fire")),
        (Fire::Caught, None) => (Tone::Bad, format!("A fire broke out{PLACE}")),
        (Fire::WentOut, _) => (
            Tone::Good,
            format!("The fire{PLACE} went out for lack of air"),
        ),
        (_, Some(name)) => (Tone::Bad, format!("{name}{PLACE} burnt up")),
        (_, None) => (Tone::Good, format!("The fire{PLACE} burnt itself out")),
    };
    happened(world, at, Topic::Other, tone, text);
}

/// A ship's frame was built.
pub fn ship_begun(world: &mut World, at: Position, name: &str) {
    let text = format!("A ship's frame is docked: the {name} can be built");
    happened(world, at, Topic::Other, Tone::Good, text);
}

/// A ship was launched.
pub fn ship_launched(world: &mut World, at: Position, name: &str) {
    let text = format!("The {name} is launched, and flies from its helm");
    happened(world, at, Topic::Other, Tone::Good, text);
}

/// What a trader's ship does.
pub fn trader(world: &mut World, text: &str) {
    sensors(world, Tone::Plain, text.to_string(), Vec::new());
}

/// A deal with the trader `name`, who owed the player `balance` for it.
pub fn deal(world: &mut World, name: &str, balance: i64) {
    let text = match balance {
        0 => format!("Traded goods with {name}"),
        1.. => format!("Traded with {name} and got {balance} credits"),
        _ => format!("Traded with {name} and paid {} credits", -balance),
    };
    sensors(world, Tone::Good, text, Vec::new());
}

/// The player raised the alarm, or called it off.
pub fn alarm(world: &mut World, on: bool) {
    let (tone, text) = match on {
        true => (Tone::Bad, "The alarm was raised"),
        false => (Tone::Good, "All clear: the alarm is off"),
    };
    sensors(world, tone, text.to_string(), Vec::new());
}

/// `who` put out a fire at `at`.
pub fn put_out(world: &mut World, who: Entity, at: Position) {
    let text = format!("{} put out a fire{PLACE}", full_name(world, who));
    happened(world, at, Topic::Other, Tone::Good, text);
}

/// The object of `kind` at `at` went wrong.
pub fn fault(world: &mut World, at: Position, kind: u16) {
    let defs = world.resource::<Defs>();
    let name = defs.decoration(kind).map_or("reactor", |d| d.name.as_str());
    let text = format!(
        "{}{PLACE} developed a fault and is leaking heat",
        capital(&a(name))
    );
    happened(world, at, Topic::Other, Tone::Bad, text);
}
