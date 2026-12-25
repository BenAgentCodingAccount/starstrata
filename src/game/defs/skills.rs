//! Skills (`skills.ron`): each kind of person's starting levels, and the
//! rules of the work each skill governs: who may take it as a job, how
//! fast it goes, how often it fails. The skill levels themselves live on
//! people ([`crate::game::skills::Skills`]).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Defs, Who};
use crate::game::construction::Structure;
use crate::game::routine::CrewRole;

/// The highest skill level.
pub const MAX_SKILL: u8 = 10;

/// A skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Skill {
    Engineering,
    Construction,
    Medicine,
    Combat,
    /// Growing and cooking food.
    Farming,
}

/// How many skills there are.
pub const SKILL_COUNT: usize = 5;

impl Skill {
    pub const ALL: [Skill; SKILL_COUNT] = [
        Self::Engineering,
        Self::Construction,
        Self::Medicine,
        Self::Combat,
        Self::Farming,
    ];

    /// Its place in [`Skill::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }
}

/// A kind of work a skill governs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Work {
    /// Building a structure, a material or a fixture, laying a cable.
    Build,
    /// Building one of `machines`.
    Machines,
    /// Taking things down, taking up what is laid.
    Deconstruct,
    /// Mending damage and wrecks.
    Repair,
    /// Loading fuel into a reactor.
    Refuel,
    /// Working at a refinery.
    Refine,
    /// Working at a fabricator. Which skill it takes and teaches is each
    /// recipe's (`fabricator.ron`); only the pace is this one's.
    Fabricate,
    /// At a sensor console: `rate` is how good its sensors are.
    Sensors,
    /// A surgery step: `rate` scales its chance.
    Surgery,
    /// Caring for someone otherwise: wounds, medicine, a drip.
    Treat,
    /// Shooting, for people nobody possesses: `rate` shrinks the aim error.
    Shooting,
    /// Seeing to crops.
    Farm,
}

impl Work {
    pub const ALL: [Work; 12] = [
        Self::Build,
        Self::Machines,
        Self::Deconstruct,
        Self::Repair,
        Self::Refuel,
        Self::Refine,
        Self::Fabricate,
        Self::Sensors,
        Self::Surgery,
        Self::Treat,
        Self::Shooting,
        Self::Farm,
    ];
}

/// A number that goes with the level: `base + per_level * level`, never
/// below 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scale {
    pub base: i32,
    #[serde(default)]
    pub per_level: i32,
}

impl Scale {
    /// The number at `level`.
    pub fn at(self, level: u8) -> u32 {
        let n = self.base + self.per_level * i32::from(level);
        u32::try_from(n).unwrap_or(0)
    }
}

const fn hundred() -> Scale {
    Scale {
        base: 100,
        per_level: 0,
    }
}

const fn never() -> Scale {
    Scale {
        base: 0,
        per_level: 0,
    }
}

const fn twice() -> Scale {
    Scale {
        base: 200,
        per_level: 0,
    }
}

/// The experience a kind of work earns in its skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PracticeDef {
    /// For each tick of it; for Shooting, each shot; for Surgery, a step
    /// that failed.
    #[serde(default)]
    pub tick: u32,
    /// For each time it is finished; for Shooting, an enemy hit.
    #[serde(default)]
    pub done: u32,
}

/// The rules of one kind of work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkDef {
    pub work: Work,
    /// The skill it goes by.
    pub skill: Skill,
    /// The least level to take it as a job (orders are not held to it).
    #[serde(default)]
    pub min_level: u8,
    /// How well it goes, in percent of a plain worker's: speed on a site,
    /// a surgery step's chance, the inverse of the aim error.
    #[serde(default = "hundred")]
    pub rate: Scale,
    /// For the possessed person, `rate` in their place: they work better
    /// than anyone left to themselves.
    #[serde(default = "twice")]
    pub possessed: Scale,
    /// The chance, in 1/1000, that finishing it fails.
    #[serde(default = "never")]
    pub fail_permille: Scale,
    /// What doing it teaches.
    #[serde(default)]
    pub practice: PracticeDef,
}

/// The starting levels of one kind of person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillProfile {
    pub who: Who,
    /// The crew role it is for; `None` for anyone of `who` with no entry
    /// of their own.
    #[serde(default)]
    pub role: Option<CrewRole>,
    /// Levels; a skill not listed is 0.
    pub levels: BTreeMap<Skill, u8>,
}

/// `skills.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillsDef {
    pub profiles: Vec<SkillProfile>,
    /// One entry per [`Work`].
    pub work: Vec<WorkDef>,
    /// The structures whose building is [`Work::Machines`].
    pub machines: Vec<Structure>,
    /// The share of a site's work a failure loses, in percent.
    pub fail_loses_pct: u8,
    /// The experience each level costs, from 0 up: `MAX_SKILL` of them.
    pub levels: Vec<u32>,
    /// How many ticks after earning experience a skill counts as growing.
    pub growing_ticks: u32,
}

impl SkillsDef {
    /// The experience it takes to go up from `level`; `None` from the
    /// highest.
    pub fn level_cost(&self, level: u8) -> Option<u32> {
        self.levels.get(usize::from(level)).copied()
    }

    /// The rules of `work`.
    pub fn work(&self, work: Work) -> &WorkDef {
        self.work
            .iter()
            .find(|d| d.work == work)
            .expect("validated: one entry per work")
    }

    /// The starting levels of a `who` of `role`: their role's, else their
    /// kind's.
    pub fn starting(&self, who: Who, role: Option<CrewRole>) -> [u8; SKILL_COUNT] {
        let exact = |r: Option<CrewRole>| {
            self.profiles
                .iter()
                .find(move |p| p.who == who && p.role == r)
        };
        let mut levels = [0; SKILL_COUNT];
        if let Some(profile) = exact(role).or_else(|| exact(None)) {
            for (&skill, &level) in &profile.levels {
                levels[skill.index()] = level;
            }
        }
        levels
    }
}

impl Defs {
    /// `skills.ron`: one entry per work, a profile for each kind of
    /// person, no level over [`MAX_SKILL`], a share lost of at most 100, a cost
    /// above 0 for every level.
    pub(super) fn validate_skills(&self) -> Result<(), String> {
        let def = &self.skills;
        for work in Work::ALL {
            let n = def.work.iter().filter(|d| d.work == work).count();
            if n != 1 {
                return Err(format!(
                    "skills.ron: {work:?} has {n} entries, needs exactly 1"
                ));
            }
        }
        for who in [Who::Player, Who::Crew, Who::Hostile] {
            if !def
                .profiles
                .iter()
                .any(|p| p.who == who && p.role.is_none())
            {
                return Err(format!("skills.ron: no profile for {who:?}"));
            }
        }
        let levels = def.profiles.iter().flat_map(|p| p.levels.values());
        let mins = def.work.iter().map(|d| &d.min_level);
        if levels.chain(mins).any(|&l| l > MAX_SKILL) {
            return Err(format!("skills.ron: a level over {MAX_SKILL}"));
        }
        if def.levels.len() != usize::from(MAX_SKILL) || def.levels.contains(&0) {
            return Err(format!(
                "skills.ron: levels needs {MAX_SKILL} costs, all above 0"
            ));
        }
        if def.fail_loses_pct > 100 {
            return Err("skills.ron: fail_loses_pct over 100".to_string());
        }
        Ok(())
    }
}
