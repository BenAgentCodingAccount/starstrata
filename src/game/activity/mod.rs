//! The activity log: a line for everything worth telling the player, kept
//! with the game ([`ActivityLog`], saved).
//!
//! What happens is told as it happens ([`tell`]), wherever in the tick that
//! is; [`activity_system`] runs last and writes down what the player's side
//! would know of. News of their own people and grids always is; what others
//! do is only if one of their people or turrets has it in sight
//! ([`witness`]). Changes in how people are (bleeding, down, dead) are
//! found by comparing them with the tick before ([`condition`]).
//!
//! Only the log is written: no rule of the game reads it.

pub mod build;
pub mod combat;
mod condition;
pub mod other;
pub mod skills;
mod witness;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, VecDeque};

use bevy_ecs::entity::Entity;
use bevy_ecs::system::Resource;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::allegiance::allegiance_of;
use crate::game::grid::GridOwner;
use crate::game::schedule::{with_grids, TickCount};
use crate::game::world::Position;

pub use condition::Condition;

/// How many entries are kept: the oldest go first.
pub const KEPT: usize = 2000;
/// In a story, where it happened: written " on Station", from the grid.
pub const PLACE: &str = "{place}";
/// In a story, where something was taken from: written " from Shuttle",
/// from the grid of the last place it names.
pub const FROM: &str = "{from}";

/// What an entry is about: the tabs of the log's panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Topic {
    Construction,
    Combat,
    Other,
    /// Levels gained.
    Skills,
}

/// How an entry should catch the eye.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Tone {
    #[default]
    Plain,
    Good,
    Warning,
    Bad,
}

/// One line of the log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// The tick it happened in.
    pub tick: u64,
    pub topic: Topic,
    pub tone: Tone,
    pub text: String,
    /// Where, if anywhere.
    pub at: Option<Position>,
}

/// The log, oldest entry first.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityLog {
    pub entries: VecDeque<Entry>,
    /// How many were ever written, so a reader can tell what is new.
    pub written: u64,
    /// How everyone not well was when last looked at, by `PersistId`.
    conditions: BTreeMap<u64, Condition>,
}

impl ActivityLog {
    fn write(&mut self, entry: Entry) {
        if self.entries.len() == KEPT {
            self.entries.pop_front();
        }
        self.entries.push_back(entry);
        self.written += 1;
    }
}

/// Something that happened this tick, not yet in the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct News {
    pub topic: Topic,
    pub tone: Tone,
    pub text: String,
    /// Where it happened, and anywhere else it could be seen from.
    pub at: Vec<Position>,
    pub known: Known,
    /// Whether it is said on screen too ([`Bulletin`]).
    pub aloud: bool,
}

/// The last news said aloud, for the window to show: presentation only,
/// not saved or hashed. Taken by [`crate::game::GameEngine::take_bulletin`].
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct Bulletin(pub String);

/// When the player's side knows of something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Known {
    /// Always: one of theirs did it, or it was done to one.
    Always,
    /// On one of their grids, or seen: nobody did it, it only happened.
    Aboard,
    /// Only if seen: someone else's doing.
    Seen,
}

impl Known {
    /// What `who` does or goes through is known.
    pub fn of(world: &World, who: Entity) -> Self {
        match allegiance_of(world, who).is_player() {
            true => Known::Always,
            false => Known::Seen,
        }
    }
}

/// What happened this tick. Written down and emptied by its last system,
/// so never saved.
#[derive(Resource, Debug, Default)]
struct Told(Vec<News>);

/// Tell the log of `news`.
pub fn tell(world: &mut World, news: News) {
    world
        .get_resource_or_insert_with(Told::default)
        .0
        .push(news);
}

/// Tell the log that `who` did something where they stand.
pub fn did(world: &mut World, who: Entity, topic: Topic, text: String) {
    let at = world.get::<Position>(who).copied();
    let known = Known::of(world, who);
    let news = News {
        topic,
        tone: Tone::Plain,
        text,
        at: at.into_iter().collect(),
        known,
        aloud: false,
    };
    tell(world, news);
}

/// Tell the log of something at `at` that nobody did: known if it is on
/// one of the player's grids, or seen.
pub fn happened(world: &mut World, at: Position, topic: Topic, tone: Tone, text: String) {
    let news = News {
        topic,
        tone,
        text,
        at: vec![at],
        known: Known::Aboard,
        aloud: false,
    };
    tell(world, news);
}

/// Activity system: see the module docs.
pub fn activity_system(world: &mut World) {
    if !world.contains_resource::<ActivityLog>() {
        world.init_resource::<ActivityLog>();
    }
    condition::notice(world);
    let told = match world.get_resource_mut::<Told>() {
        Some(mut told) if !told.0.is_empty() => std::mem::take(&mut told.0),
        _ => return,
    };
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    let (known, aloud) = with_grids(world, |world, grids| {
        let on_ours = |at: &Position| {
            let grid = grids.get(at.grid);
            grid.is_some_and(|g| g.owner == GridOwner::Player)
        };
        let label = |at: Option<&Position>, how: &str| {
            let grid = at.and_then(|at| grids.get(at.grid));
            grid.map_or(String::new(), |g| format!(" {how} {}", g.label()))
        };
        let (mut known, mut aloud) = (Vec::new(), None);
        for news in told {
            let known_of = match news.known {
                Known::Always => true,
                Known::Aboard => news.at.iter().any(on_ours),
                Known::Seen => false,
            };
            if !known_of && !news.at.iter().any(|at| witness::seen(world, grids, *at)) {
                continue;
            }
            let at = news.at.first().copied();
            let (place, from) = (label(at.as_ref(), "on"), label(news.at.last(), "from"));
            let text = news.text.replace(PLACE, &place).replace(FROM, &from);
            if news.aloud {
                aloud = Some(Bulletin(text.clone()));
            }
            known.push(Entry {
                tick,
                topic: news.topic,
                tone: news.tone,
                text,
                at,
            });
        }
        (known, aloud)
    });
    if let Some(bulletin) = aloud {
        world.insert_resource(bulletin);
    }
    let mut log = world.resource_mut::<ActivityLog>();
    for entry in known {
        log.write(entry);
    }
}
