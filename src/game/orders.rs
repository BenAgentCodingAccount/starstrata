//! Orders: commands for actors. Every person has their own queue
//! ([`CommandQueues`]) and gets one command a tick from it, so one who waits
//! (under a heavy load, say) never holds up another. The window's input goes
//! to the possessed actor ([`crate::game::engine::PossessedActor`]); an order
//! can name anyone else just as well, with nobody possessed too.
//!
//! Each tick the engine takes everyone's next commands into
//! [`TickCommands`], by `PersistId`, and each input system takes its own
//! kinds out of it ([`take_commands`]) and carries them out for the actor
//! each names. What a system leaves goes back to the front of its queue.

use std::collections::{BTreeMap, VecDeque};

use bevy_ecs::prelude::*;

use crate::game::world::{PersistId, PlayerCommand};

/// The most commands one actor's queue holds. Past it the oldest is
/// dropped, so an input source faster than the ticks can't grow it forever.
pub const MAX_QUEUED_COMMANDS: usize = 1000;

/// A command and who carries it out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActorCommand {
    /// Who does it.
    pub actor: Entity,
    /// What they do.
    pub command: PlayerCommand,
}

/// The commands this tick resolves: each actor's, by `PersistId`, a turn
/// before the command that goes with it.
#[derive(Resource, Debug, Default)]
pub struct TickCommands(pub Vec<ActorCommand>);

/// Take this tick's commands that are `wanted` out of [`TickCommands`], in
/// order; the others stay for the other systems.
pub fn take_commands(
    world: &mut World,
    wanted: impl Fn(&PlayerCommand) -> bool,
) -> Vec<ActorCommand> {
    let mut all = world.resource_mut::<TickCommands>();
    if !all.0.iter().any(|order| wanted(&order.command)) {
        return Vec::new();
    }
    let (taken, left) = std::mem::take(&mut all.0)
        .into_iter()
        .partition(|order| wanted(&order.command));
    all.0 = left;
    taken
}

/// Have `actor` do `commands` next tick, before what they have queued: a
/// system that runs after the input systems leaves them in
/// [`TickCommands`], and what no system takes goes to the front of its
/// actor's queue. (Commands of `medical_system`, which runs later still,
/// are done this tick.) The queue is saved, so they are never lost.
pub(crate) fn give_next_tick(
    world: &mut World,
    actor: Entity,
    commands: impl IntoIterator<Item = PlayerCommand>,
) {
    let orders = commands
        .into_iter()
        .map(|command| ActorCommand { actor, command });
    world.resource_mut::<TickCommands>().0.extend(orders);
}

/// Everyone's queued commands, by the `PersistId` of the actor.
#[derive(Debug, Default)]
pub(crate) struct CommandQueues(BTreeMap<u64, Queue>);

#[derive(Debug)]
struct Queue {
    actor: Entity,
    commands: VecDeque<PlayerCommand>,
}

impl CommandQueues {
    /// Queue `command` last for `actor`, whose `PersistId` is `id`.
    pub(crate) fn push(&mut self, id: u64, actor: Entity, command: PlayerCommand) {
        let commands = self.commands_of(id, actor);
        if commands.len() >= MAX_QUEUED_COMMANDS {
            commands.pop_front();
        }
        commands.push_back(command);
    }

    /// Drop every command the actor `id` has queued.
    pub(crate) fn forget(&mut self, id: u64) {
        self.0.remove(&id);
    }

    /// How many commands the actor `id` has queued.
    pub(crate) fn len(&self, id: u64) -> usize {
        self.0.get(&id).map_or(0, |queue| queue.commands.len())
    }

    /// Every queued command with its actor's `PersistId`: by id, then
    /// oldest first.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (u64, PlayerCommand)> + '_ {
        self.0
            .iter()
            .flat_map(|(&id, queue)| queue.commands.iter().map(move |&c| (id, c)))
    }

    /// Take the commands of the next tick: each actor's next, with the turn
    /// before it ([`next_commands`]). The queue of someone no longer in
    /// `world` is dropped.
    pub(crate) fn take_tick(&mut self, world: &World) -> TickCommands {
        let mut taken = Vec::new();
        self.0.retain(|_, queue| {
            let actor = queue.actor;
            if world.get_entity(actor).is_none() {
                return false;
            }
            let next = next_commands(&mut queue.commands);
            taken.extend(next.map(|command| ActorCommand { actor, command }));
            !queue.commands.is_empty()
        });
        TickCommands(taken)
    }

    /// Put back what no system took, to the front of each actor's queue.
    pub(crate) fn put_back(&mut self, world: &World, left: TickCommands) {
        for ActorCommand { actor, command } in left.0.into_iter().rev() {
            if let Some(id) = world.get::<PersistId>(actor) {
                self.commands_of(id.0, actor).push_front(command);
            }
        }
    }

    fn commands_of(&mut self, id: u64, actor: Entity) -> &mut VecDeque<PlayerCommand> {
        let queue = self.0.entry(id).or_insert_with(|| Queue {
            actor,
            commands: VecDeque::new(),
        });
        &mut queue.commands
    }
}

/// The commands one actor does in one tick, taken off the front of `queue`:
/// the next command, and when that is a turn (`Face`), the command after it
/// too (unless it is another turn), so a turn and the move or action it sets
/// up happen together.
///
/// Every other command waits for its own tick, whatever its kind. Each
/// input system takes only its own kinds of command, so without this the
/// schedule's order would decide how many a tick took: `[Move, PickUp]`
/// in one tick but `[PickUp, Move]` in two.
fn next_commands(queue: &mut VecDeque<PlayerCommand>) -> impl Iterator<Item = PlayerCommand> {
    let first = queue.pop_front();
    let turn = matches!(first, Some(PlayerCommand::Face { .. }));
    let second = if turn && !matches!(queue.front(), Some(PlayerCommand::Face { .. })) {
        queue.pop_front()
    } else {
        None
    };
    first.into_iter().chain(second)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::test_support::*;
    use crate::game::world::{Heading, StepCooldown};

    #[test]
    fn a_turn_takes_the_next_command_with_it() {
        let face = |dx| PlayerCommand::Face { dx, dy: 0 };
        let walk = PlayerCommand::Move(MoveIntent::right());
        let mut queue = VecDeque::from([face(1), walk, face(-1), face(1), walk]);
        let mut next = || next_commands(&mut queue).collect::<Vec<_>>();
        assert_eq!(next(), [face(1), walk]);
        assert_eq!(next(), [face(-1)], "two turns: one per tick");
        assert_eq!(next(), [face(1), walk]);
        assert!(next().is_empty());
    }

    /// A second person in the test room, at `(x, y)`.
    fn person(engine: &mut GameEngine, x: u16, y: u16) -> Entity {
        let who = (
            crate::game::test_room::Crew,
            Position::primary(x, y),
            Heading::S,
            crate::game::equipment::Equipment::default(),
        );
        engine.spawn_with_id(who)
    }

    fn at(engine: &GameEngine, who: Entity) -> Position {
        *engine.ecs.get::<Position>(who).unwrap()
    }

    #[test]
    fn everyone_gets_a_command_each_tick() {
        let mut engine = engine_with_test_room();
        let player = engine.player().unwrap();
        let (a, b) = (person(&mut engine, 2, 2), person(&mut engine, 2, 7));
        let right = PlayerCommand::Move(MoveIntent::right());
        for who in [b, player, a] {
            engine.enqueue_for(who, right);
        }
        engine.tick();
        assert_eq!(at(&engine, player), Position::primary(6, 5));
        assert_eq!(at(&engine, a), Position::primary(3, 2));
        assert_eq!(at(&engine, b), Position::primary(3, 7));
    }

    #[test]
    fn one_who_waits_holds_up_nobody_else() {
        let mut engine = engine_with_test_room();
        let player = engine.player().unwrap();
        let other = person(&mut engine, 2, 2);
        engine.ecs.entity_mut(player).insert(StepCooldown(5));
        let right = PlayerCommand::Move(MoveIntent::right());
        engine.enqueue_for(player, right);
        engine.enqueue_for(other, right);
        engine.tick();
        assert_eq!(at(&engine, player), Position::primary(5, 5), "waits");
        assert_eq!(engine.queued_intents(), 1, "and keeps the step");
        assert_eq!(at(&engine, other), Position::primary(3, 2));
    }

    #[test]
    fn orders_need_nobody_possessed() {
        let mut engine = GameEngine::new(TileMap::filled(10, 10, TileKind::Floor));
        let who = person(&mut engine, 2, 2);
        engine.enqueue(PlayerCommand::Move(MoveIntent::right()));
        assert_eq!(engine.sim_state().input_buffer, [], "input goes to nobody");
        engine.enqueue_for(who, PlayerCommand::Move(MoveIntent::down()));
        engine.tick();
        assert_eq!(at(&engine, who), Position::primary(2, 3));
    }

    #[test]
    fn work_goes_on_for_someone_no_longer_possessed() {
        use crate::game::construction::{SiteAction, Structure};
        let mut engine = engine_with_test_room();
        plain_work(&mut engine);
        let player = engine.player().unwrap();
        let other = person(&mut engine, 2, 2);
        give(&mut engine, player, 4, 10);
        let action = SiteAction::Build(Structure::Wall);
        engine.enqueue(PlayerCommand::PlaceSite { action });
        engine.tick();
        engine.set_player(other);
        // At their own pace now: half as fast.
        for _ in 0..38 {
            engine.tick();
        }
        assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Wall));
    }

    #[test]
    fn crew_under_orders_walk_at_their_own_pace() {
        use crate::game::world::{MoveSpeed, Path};
        let mut engine = engine_with_test_room();
        let who = person(&mut engine, 2, 2);
        engine.ecs.entity_mut(who).insert((
            MoveSpeed { ticks_per_step: 3 },
            StepCooldown(0),
            Path(Vec::new()),
        ));
        for _ in 0..2 {
            engine.enqueue_for(who, PlayerCommand::Move(MoveIntent::right()));
        }
        let mut steps = Vec::new();
        for tick in 0..10 {
            let before = at(&engine, who);
            engine.tick();
            if at(&engine, who) != before {
                steps.push(tick);
            }
        }
        assert_eq!(steps, walked_path_steps());
    }

    /// The ticks the same person steps on, walking two tiles of a `Path`.
    fn walked_path_steps() -> Vec<i32> {
        use crate::game::world::{MoveSpeed, Path};
        let mut engine = engine_with_test_room();
        let who = person(&mut engine, 2, 2);
        engine.ecs.entity_mut(who).insert((
            MoveSpeed { ticks_per_step: 3 },
            StepCooldown(0),
            Path(vec![Position::primary(3, 2), Position::primary(4, 2)]),
        ));
        let mut steps = Vec::new();
        for tick in 0..10 {
            let before = at(&engine, who);
            engine.tick();
            if at(&engine, who) != before {
                steps.push(tick);
            }
        }
        assert_eq!(steps.len(), 2, "both steps were walked");
        steps
    }

    #[test]
    fn the_queue_of_someone_gone_is_dropped() {
        let mut engine = engine_with_test_room();
        let who = person(&mut engine, 2, 2);
        for _ in 0..3 {
            engine.enqueue_for(who, PlayerCommand::SwapHands);
        }
        assert_eq!(engine.sim_state().input_buffer.len(), 3);
        engine.ecs.despawn(who);
        engine.tick();
        assert!(engine.sim_state().input_buffer.is_empty());
    }

    #[test]
    fn a_queue_drops_its_oldest_past_the_most() {
        let mut engine = engine_with_test_room();
        for _ in 0..MAX_QUEUED_COMMANDS + 5 {
            engine.enqueue(PlayerCommand::SwapHands);
        }
        assert_eq!(engine.queued_intents(), MAX_QUEUED_COMMANDS);
    }
}
