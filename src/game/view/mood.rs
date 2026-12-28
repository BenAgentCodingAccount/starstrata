//! A person's mood for the window: how they feel, where it is heading, what
//! it does to their work, every thought behind it, whether they are near
//! breaking down or have, and talking them round.

use crate::game::mood::{self, breakdown, talk, Mood};
use crate::game::people::people;
use crate::game::world::{PersistId, PlayerCommand, Position};
use crate::game::GameEngine;

/// One thought's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThoughtRow {
    pub words: String,
    pub points: i32,
    /// The seconds until it is forgotten; `None` while it is simply so.
    pub left: Option<u32>,
}

/// How near someone is to breaking down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoodState {
    Fine,
    /// They may break down after `wait` seconds more, with this chance a
    /// minute.
    Near {
        wait: u32,
        pct_a_minute: u32,
    },
    /// They did: what they do, and the seconds until it passes.
    Broken {
        words: String,
        left: u32,
    },
}

/// The mark over someone unhappy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoodMark {
    /// In a bad mood.
    Unhappy,
    /// Near breaking down, or broken.
    Breaking,
    Asleep,
}

/// One person's mood.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoodSheet {
    /// How they feel, 0 to 100.
    pub points: u8,
    /// What it moves toward.
    pub heading: u8,
    /// What it is with nothing on their mind.
    pub base: u8,
    /// How fast it has them work, in percent.
    pub work_pct: u32,
    /// What is so now first, then what they remember.
    pub thoughts: Vec<ThoughtRow>,
    pub state: MoodState,
    /// How rested they are, for those who tire.
    pub rest: Option<super::RestView>,
    /// How much fun they have had, for those who need any.
    pub fun: Option<super::FunView>,
}

/// How someone's mood is, at a glance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoodBand {
    /// Works slower.
    Bad,
    Plain,
    /// Works faster.
    Good,
}

impl GameEngine {
    /// The mood of the person with `PersistId` `id`, if they have one.
    pub fn mood_sheet(&self, id: u64) -> Option<MoodSheet> {
        let who = self.body_by_id(id)?;
        let points = self.ecs.get::<Mood>(who)?.points();
        let def = &self.defs().mood;
        let thoughts = mood::thoughts(&self.ecs, self.grids(), who);
        Some(MoodSheet {
            points,
            heading: mood::heading_for(&self.ecs, who, &thoughts),
            base: mood::plain(&self.ecs, who),
            work_pct: mood::pace_pct(&self.ecs, who),
            rest: self.rest_of(who),
            fun: self.fun_of(who),
            state: self.mood_state(self.ecs.get::<Mood>(who)?),
            thoughts: thoughts
                .into_iter()
                .map(|t| ThoughtRow {
                    words: def.thought(t.cause).words.clone(),
                    points: t.points,
                    left: t.left,
                })
                .collect(),
        })
    }

    fn mood_state(&self, mood: &Mood) -> MoodState {
        let def = &self.defs().mood.breakdown;
        if let Some(broken) = mood.broken {
            return MoodState::Broken {
                words: def.kind(broken.kind).words.clone(),
                left: broken.left,
            };
        }
        if mood.low == 0 {
            return MoodState::Fine;
        }
        let stays = 1.0 - f64::from(def.risk_permille) / 1000.0;
        MoodState::Near {
            wait: def.warn_secs.saturating_sub(mood.low),
            pct_a_minute: ((1.0 - stays.powi(60)) * 100.0).round() as u32,
        }
    }

    /// Everyone unhappy or asleep in view, by where the middle of their tile is
    /// ([`crate::game::view::PersonInView::middle`]).
    pub fn unhappy_in_view(&self) -> Vec<((i64, i64), MoodMark)> {
        let mark = |p: crate::game::view::PersonInView| {
            let mood = self.ecs.get::<Mood>(p.who)?;
            let dead = self.ecs.get::<crate::game::medical::Body>(p.who)?.dead;
            let mark = match mood.broken.is_some() || mood.low > 0 {
                true => MoodMark::Breaking,
                false if crate::game::sleep::is_asleep(&self.ecs, p.who) => MoodMark::Asleep,
                false if self.mood_band(mood.points()) == MoodBand::Bad => MoodMark::Unhappy,
                false => return None,
            };
            (!dead).then_some((p.middle, mark))
        };
        self.people_in_view().into_iter().filter_map(mark).collect()
    }

    /// The player's people who `broken` down, or are near it.
    pub(super) fn breaking(&self, broken: bool) -> Vec<super::alerts::Found> {
        let ours = self.roster().into_iter();
        let found = ours.filter(|r| {
            let mood = self.ecs.get::<Mood>(r.who);
            mood.is_some_and(|m| match broken {
                true => m.broken.is_some(),
                false => m.broken.is_none() && m.low > 0,
            })
        });
        let told = |r: super::RosterEntry| {
            let at = *self.ecs.get::<Position>(r.who)?;
            Some(self.about(r.who, at))
        };
        found.filter_map(told).collect()
    }

    /// Talking round each person broken down at `at`, with the odds, for the
    /// possessed.
    pub(super) fn talks_at(&self, at: Position) -> Vec<(String, PlayerCommand)> {
        if self.player().is_none() {
            return Vec::new();
        }
        let mut found: Vec<(u64, String)> = people(&self.ecs)
            .filter(|e| e.get::<Position>() == Some(&at))
            .filter(|e| breakdown::is_broken(&self.ecs, e.id()))
            .filter_map(|e| {
                let name = self.person_name(e.id());
                let label = match e.get::<Mood>()?.unmoved {
                    0 => {
                        let odds = talk::odds(&self.ecs, e.id());
                        format!("Talk {name} down ({odds}% chance)")
                    }
                    wait => format!("{name} won't listen for {wait} s"),
                };
                Some((e.get::<PersistId>()?.0, label))
            })
            .collect();
        found.sort_unstable();
        let row = |(who, label)| (label, PlayerCommand::TalkDown { who });
        found.into_iter().map(row).collect()
    }

    /// Talking down whoever broke down on the tile the possessed person
    /// faces.
    pub fn talk_ahead(&self) -> Option<PlayerCommand> {
        let who = self.player()?;
        let at = self.player_position()?;
        let facing = *self.ecs.get::<crate::game::world::Heading>(who)?;
        let (x, y) = at.faced(facing)?;
        let first = self.talks_at(at.with_xy(x, y)).into_iter().next();
        first.map(|(_, command)| command)
    }

    /// How good a mood of `points` is.
    pub fn mood_band(&self, points: u8) -> MoodBand {
        let def = &self.defs().mood;
        match points {
            n if n >= def.good_from => MoodBand::Good,
            n if n < def.bad_below => MoodBand::Bad,
            _ => MoodBand::Plain,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_adds_up() {
        let mut engine = GameEngine::new_demo_scene();
        let id = engine.player_id().unwrap();
        assert_eq!(engine.mood_sheet(id), None, "not yet");
        for _ in 0..10 {
            engine.tick();
        }
        let who = engine.player().unwrap();
        mood::remember(&mut engine.ecs, who, mood::Cause::Raided);
        let sheet = engine.mood_sheet(id).unwrap();
        let sum: i32 = sheet.thoughts.iter().map(|t| t.points).sum();
        assert_eq!(i32::from(sheet.heading), i32::from(sheet.base) + sum);
        let last = sheet.thoughts.last().unwrap();
        assert_eq!((last.points, last.left), (-8, Some(600)));
        assert_eq!(engine.mood_band(sheet.points), MoodBand::Plain);
    }
}
