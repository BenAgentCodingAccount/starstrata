//! A person's mood for the window: how they feel, where it is heading, what
//! it does to their work, and every thought behind it.

use crate::game::mood::{self, Mood};
use crate::game::GameEngine;

/// One thought's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThoughtRow {
    pub words: String,
    pub points: i32,
    /// The seconds until it is forgotten; `None` while it is simply so.
    pub left: Option<u32>,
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
            heading: mood::heading_for(&self.ecs, &thoughts),
            base: def.base,
            work_pct: mood::pace_pct(&self.ecs, who),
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
