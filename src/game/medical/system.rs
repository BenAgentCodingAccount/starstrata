//! The medical tick systems (`docs/design/medical.md`): `medical_system`
//! (medical commands, then every body's tick) and
//! `downed_input_system` (a downed person's commands go nowhere).

use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Or, QueryState, With, Without};
use bevy_ecs::world::World;

use super::exposure::{exposure, internals_tank};
use super::gear::{take_breath, worn};
use super::{gear, life, medicine, treatment, Body, BodyPart, Treating};
use crate::game::defs::Defs;
use crate::game::equipment::carried::find_by_id;
use crate::game::equipment::outside;
use crate::game::grid::Grids;
use crate::game::orders::{take_commands, TickCommands};
use crate::game::pull::Pulling;
use crate::game::rng::SimRng;
use crate::game::schedule::{with_grids, TickCount};
use crate::game::systems::notify;
use crate::game::test_room::{Crew, Player};
use crate::game::world::{PersistId, Piloting, PlayerCommand, Position, WorkingOn};

/// Medical system: gives every player and crew member without a body a
/// whole one, resolves everyone's medical commands (internals, the debug
/// hurt and heal), then runs a tick of every body, in `PersistId` order.
/// Runs just before `fall_system`, so a fall's damage lands next tick.
pub fn medical_system(
    world: &mut World,
    missing: &mut QueryState<Entity, Unbodied>,
    with_body: &mut QueryState<(Entity, Option<&PersistId>), With<Body>>,
    treating: &mut QueryState<(Entity, &PersistId, &Treating)>,
    iv_lines: &mut QueryState<(Entity, &PersistId, &super::IvLine)>,
) {
    let orders = take_commands(world, is_medical);
    with_grids(world, |world, grids| {
        let missing: Vec<Entity> = missing.iter(world).collect();
        give_bodies_to(world, missing);
        let under_way: Vec<_> = treating
            .iter(world)
            .map(|(e, id, t)| (id.0, e, *t))
            .collect();
        if !under_way.is_empty() {
            treatment::progress(world, under_way, is_downed);
        }
        for order in orders {
            resolve(world, grids, order.actor, order.command);
        }
        let lines: Vec<_> = iv_lines
            .iter(world)
            .map(|(e, id, l)| (id.0, e, *l))
            .collect();
        if !lines.is_empty() {
            super::iv::drip_all(world, grids, lines);
        }
        let everyone = bodies(world, with_body);
        let ticked: Vec<Ticked> = everyone
            .iter()
            .filter_map(|&who| tick_body(world, grids, who))
            .collect();
        for t in ticked {
            apply(world, t);
        }
        super::hunger::hunger_all(world, &everyone);
        super::exhale::exhale_all(world, grids, &everyone);
    });
}

/// A body's tick, worked out from the world as it was: its new state and
/// the breath it took from its tank.
struct Ticked {
    who: Entity,
    body: Body,
    from_tank: Option<Entity>,
    downed: bool,
}

/// A player or crew member without a body.
type Unbodied = (Or<(With<Player>, With<Crew>)>, Without<Body>);

/// Give a whole [`Body`] to every player and crew member without one.
pub fn give_bodies(world: &mut World) {
    let mut query = world.query_filtered::<Entity, Unbodied>();
    let missing: Vec<Entity> = query.iter(world).collect();
    give_bodies_to(world, missing);
}

/// Give each of `missing` a whole body, its blood type drawn from the
/// game's random numbers at `medical.ron`'s frequencies, in `PersistId`
/// order (so the draws don't depend on query order).
fn give_bodies_to(world: &mut World, mut missing: Vec<Entity>) {
    missing.sort_by_key(|&e| world.get::<PersistId>(e).map_or(u64::MAX, |p| p.0));
    for who in missing {
        let roll = world
            .get_resource_mut::<SimRng>()
            .map_or(0, |mut rng| rng.range(0, 999));
        // A bare world (a scene set up alone) reads the built-in numbers.
        let defs = world.get_resource::<Defs>().unwrap_or(Defs::builtin());
        let blood_type = defs.medical.blood_type_at(roll);
        world.entity_mut(who).insert(Body::whole(blood_type));
    }
}

/// Every entity with a body, by `PersistId`.
fn bodies(
    world: &World,
    query: &mut QueryState<(Entity, Option<&PersistId>), With<Body>>,
) -> Vec<Entity> {
    let mut found: Vec<(u64, Entity)> = query
        .iter(world)
        .map(|(e, id)| (id.map_or(u64::MAX, |p| p.0), e))
        .collect();
    found.sort_unstable();
    found.into_iter().map(|(_, e)| e).collect()
}

/// Whether `command` is one `medical_system` carries out.
fn is_medical(command: &PlayerCommand) -> bool {
    matches!(
        command,
        PlayerCommand::ToggleInternals
            | PlayerCommand::ToggleHelmetSeal { .. }
            | PlayerCommand::DebugHurt { .. }
            | PlayerCommand::DebugHeal
            | PlayerCommand::Treat { .. }
            | PlayerCommand::TransferReagents { .. }
            | PlayerCommand::Rest { .. }
            | PlayerCommand::HangIv { .. }
            | PlayerCommand::HookIv { .. }
            | PlayerCommand::SleeperInject { .. }
            | PlayerCommand::Operate { .. }
    )
}

/// Carry out one medical command for `player`.
fn resolve(world: &mut World, grids: &Grids, player: Entity, command: PlayerCommand) {
    if medicine_command(world, player, command) {
        return;
    }
    if iv_command(world, grids, player, command) {
        return;
    }
    if let PlayerCommand::Rest { down } = command {
        super::lying::rest(world, player, down);
        return;
    }
    if let PlayerCommand::ToggleHelmetSeal { sealed } = command {
        let said = match sealed {
            true => gear::shut_visor(world, grids, player).then_some("Visor sealed"),
            false if gear::open_visor(world, player) => {
                Some("Visor open: you breathe the air here")
            }
            false => Some("You wear no helmet that seals"),
        };
        if let Some(said) = said {
            notify(world, player, said);
        }
        return;
    }
    let Some(mut body) = world.get::<Body>(player).cloned() else {
        return;
    };
    let def = world.resource::<Defs>().medical.clone();
    match command {
        PlayerCommand::ToggleInternals => {
            let gear = worn(world, player);
            let can = internals_tank(world, &gear).is_some();
            if !body.internals && !can && gear.visor_open {
                notify(world, player, "Shut the visor to breathe from the tank");
            }
            body.internals = !body.internals && can && !body.dead;
        }
        PlayerCommand::DebugHurt { kind, part, amount } => {
            let part = part.or_else(|| {
                let mut rng = world.resource_mut::<SimRng>();
                let i = rng.range(0, BodyPart::COUNT as u32 - 1) as usize;
                Some(BodyPart::ALL[i])
            });
            let part = part.filter(|_| kind.on_parts());
            body.hurt(&def, kind, part, u32::from(amount));
            body.check_death(&def);
        }
        PlayerCommand::DebugHeal => body = Body::whole(body.blood_type),
        _ => {}
    }
    world.entity_mut(player).insert(body);
}

/// Carry out an IV command for `player`, if `command` is one; refusals
/// change nothing. Returns whether it was one.
fn iv_command(world: &mut World, grids: &Grids, player: Entity, command: PlayerCommand) -> bool {
    match command {
        PlayerCommand::HangIv { item, dx, dy } => {
            if let Some(stand) = beside(world, player, dx, dy) {
                let _ = super::iv::hang(world, grids, player, item, stand);
            }
        }
        PlayerCommand::SleeperInject { dx, dy, reagent } => {
            if let Some(at) = beside(world, player, dx, dy) {
                let _ = super::sleeper::inject(world, grids, player, at, reagent);
            }
        }
        PlayerCommand::Operate { patient, start } => {
            let _ = super::surgery::operate(world, grids, player, patient, start);
        }
        PlayerCommand::HookIv { patient, hook } => {
            let _ = super::iv::hook(world, grids, player, patient, hook);
        }
        _ => return false,
    }
    true
}

/// The tile at offset `(dx, dy)` from `who`, on their level.
fn beside(world: &World, who: Entity, dx: i8, dy: i8) -> Option<Position> {
    let at = *world.get::<Position>(who)?;
    let x = u16::try_from(i32::from(at.x) + i32::from(dx)).ok()?;
    let y = u16::try_from(i32::from(at.y) + i32::from(dy)).ok()?;
    Some(Position { x, y, ..at })
}

/// Carry out a medicine command for `player`, if `command` is one;
/// refusals change nothing. Returns whether it was one.
fn medicine_command(world: &mut World, player: Entity, command: PlayerCommand) -> bool {
    let find = |world: &World, id: u64| {
        find_by_id(world, player, id)
            .or_else(|| outside::find_by_id(world, player, id))
            .map(|c| c.item)
    };
    match command {
        PlayerCommand::Treat {
            item,
            part,
            patient,
        } => {
            let _ = treatment::start(world, player, item, part, patient);
        }
        PlayerCommand::TransferReagents { from, to } => {
            if let (Some(from), Some(to)) = (find(world, from), find(world, to)) {
                let _ = medicine::transfer(world, from, to);
            }
        }
        _ => return false,
    }
    true
}

/// One tick of `who`'s body: what its tile and gear do to it, then
/// [`life::live`]. Each body is worked out alone, so reading them all
/// before writing any changes nothing. The dead don't tick.
fn tick_body(world: &World, grids: &Grids, who: Entity) -> Option<Ticked> {
    let now = world.get::<Body>(who).filter(|b| !b.dead)?;
    let def = &world.resource::<Defs>().medical;
    let exposure = exposure(world, grids, who, now);
    // Unhurt in good air with nothing to breathe from: nothing changes.
    let harmless = exposure.breath_ok
        && !exposure.hypercapnia
        && !exposure.vacuum
        && exposure.burn_per_tick == 0;
    if harmless && now.is_unhurt() {
        return None;
    }
    let mut body = now.clone();
    if exposure.from_tank.is_none() {
        // The mask came off, the tank went or ran dry.
        body.internals = false;
    }
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    let defs = world.resource::<Defs>();
    let rules = life::Rules {
        body: def,
        reagents: &defs.reagents,
    };
    let bed = super::lying::bed_of(world, grids, who);
    life::live(rules, &mut body, &exposure, bed, tick);
    Some(Ticked {
        who,
        downed: body.downed(def),
        body,
        from_tank: exposure.from_tank,
    })
}

/// Write a body's tick back: its state, the breath from its tank. A body
/// that is down lets go of work and the helm.
fn apply(world: &mut World, t: Ticked) {
    if let Some(tank) = t.from_tank {
        let amount = world.resource::<Defs>().medical.breathing.breath_amount;
        take_breath(world, tank, amount);
    }
    let mut who = world.entity_mut(t.who);
    // Written only when it changed: an unhurt body in good air stays put.
    if let Some(mut body) = who.get_mut::<Body>() {
        if *body != t.body {
            *body = t.body;
        }
    }
    if t.downed && (who.contains::<WorkingOn>() || who.contains::<Piloting>()) {
        who.remove::<(WorkingOn, Piloting)>();
    }
}

/// Whether `who` can't act: dead, critical or knocked down.
pub fn is_downed(world: &World, who: Entity) -> bool {
    let def = &world.resource::<Defs>().medical;
    world.get::<Body>(who).is_some_and(|b| b.downed(def))
}

/// Extra ticks per step for `who`'s injuries (0 without a body).
pub fn injury_step_ticks(world: &World, who: Entity) -> u16 {
    let def = &world.resource::<Defs>().medical;
    world.get::<Body>(who).map_or(0, |b| b.slow_ticks(def))
}

/// The ticks a step of `ticks` takes `who`, on the legs they have.
pub fn paced(world: &World, who: Entity, ticks: u16) -> u16 {
    let Some(body) = world.get::<Body>(who) else {
        return ticks;
    };
    let now = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    u16::try_from(body.paced(ticks.into(), now)).unwrap_or(u16::MAX)
}

/// Downed input system: this tick's commands of whoever is down are dropped,
/// all but the debug hurt and heal (so a test can bring them back), and they
/// let go of what they pulled. Someone lying by choice keeps only some
/// ([`super::lying::allowed_lying`]). Runs right after `objects_system`,
/// before any system takes input.
pub fn downed_input_system(world: &mut World) {
    let mut pulling = world.query_filtered::<Entity, With<Pulling>>();
    let pulling: Vec<Entity> = pulling.iter(world).collect();
    for who in pulling {
        if is_downed(world, who) {
            world.entity_mut(who).remove::<Pulling>();
        }
    }
    let mut orders = std::mem::take(&mut world.resource_mut::<TickCommands>().0);
    orders.retain(|order| {
        if is_downed(world, order.actor) {
            return matches!(
                order.command,
                PlayerCommand::DebugHurt { .. } | PlayerCommand::DebugHeal
            );
        }
        let lying = world.get::<super::Lying>(order.actor).is_some();
        !lying || super::lying::allowed_lying(&order.command)
    });
    world.resource_mut::<TickCommands>().0 = orders;
}
