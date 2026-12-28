//! A person's skills for the skills panel: each skill's level and what it
//! does for them now, by the main kind of work it governs (no sprites, no
//! words beyond names).

use crate::game::defs::{Skill, Work, MAX_SKILL};
use crate::game::skills;
use crate::game::world::PersistId;
use crate::game::GameEngine;

/// One skill's row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillRow {
    pub skill: Skill,
    pub level: u8,
    /// The highest level.
    pub max: u8,
    /// Experience towards the next level, and what it costs; `None` at the
    /// highest.
    pub progress: Option<(u32, u32)>,
    /// Whether they earned some just now.
    pub growing: bool,
    /// The work the row's effect is about: the first in `Work::ALL` that
    /// goes by the skill.
    pub work: Work,
    /// How well they do it now, in percent of a plain worker (the
    /// possessed person's own rate while possessed).
    pub rate_pct: u32,
    /// The chance finishing it fails, in 1/1000.
    pub fail_permille: u32,
}

/// One person's skills.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillSheet {
    /// Their `PersistId`.
    pub id: u64,
    pub name: String,
    /// Each of their traits: its name, and what it does.
    pub traits: Vec<(String, String)>,
    /// One row per skill, in `Skill::ALL` order.
    pub rows: Vec<SkillRow>,
}

impl GameEngine {
    /// The skills of the person with `PersistId` `id`, if there is one.
    pub fn skill_sheet(&self, id: u64) -> Option<SkillSheet> {
        let who = self.body_by_id(id)?;
        let def = &self.defs().skills;
        let rows = Skill::ALL
            .into_iter()
            .map(|skill| {
                let work = Work::ALL
                    .into_iter()
                    .find(|&w| def.work(w).skill == skill)
                    .unwrap_or(Work::Build);
                let (xp, cost) = skills::progress(&self.ecs, who, skill);
                SkillRow {
                    skill,
                    level: skills::level(&self.ecs, who, skill),
                    max: MAX_SKILL,
                    progress: cost.map(|cost| (xp, cost)),
                    growing: skills::is_growing(&self.ecs, who, skill),
                    work,
                    rate_pct: skills::rate(&self.ecs, who, work),
                    fail_permille: skills::fail_permille(&self.ecs, who, work),
                }
            })
            .collect();
        Some(SkillSheet {
            id,
            name: self.person_name(who),
            traits: crate::game::traits::of(&self.ecs, who)
                .map(|t| (t.name.clone(), t.words.clone()))
                .collect(),
            rows,
        })
    }

    /// The `PersistId` of the possessed person, if anyone is.
    pub fn player_id(&self) -> Option<u64> {
        let who = self.player()?;
        self.ecs.get::<PersistId>(who).map(|p| p.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_has_a_row_per_skill_with_what_it_does_now() {
        let mut engine = GameEngine::new_demo_scene();
        let id = engine.player_id().unwrap();
        let sheet = engine.skill_sheet(id).unwrap();
        assert_eq!(sheet.rows.len(), Skill::ALL.len());
        let build = sheet.rows[Skill::Construction.index()];
        assert_eq!((build.level, build.max, build.work), (2, 10, Work::Build));
        assert_eq!(build.rate_pct, 220, "possessed: 200 + 10 a level");
        assert_eq!(build.fail_permille, 70);
        assert_eq!(sheet.rows[Skill::Combat.index()].work, Work::Shooting);
        engine.release_player();
        let own = engine.skill_sheet(id).unwrap().rows[Skill::Construction.index()];
        assert_eq!(own.rate_pct, 100, "their own: 80 + 10 a level");
        assert_eq!(engine.skill_sheet(999_999), None);
    }
}
