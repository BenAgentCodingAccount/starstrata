//! Numbers of morale (`morale.ron`), traits (`traits.ron`) and sounds
//! (`sounds.ron`). The rules are [`crate::game::morale`]'s,
//! [`crate::game::traits`]' and [`crate::game::sound`]'s.

use serde::{Deserialize, Serialize};

use super::{Cause, Defs};

/// What moves every roll of nerve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NerveDef {
    pub per_mood: i32,
    pub per_head: i32,
    pub most_heads: i32,
}

/// The odds of what someone does who sees an enemy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReactDef {
    pub fight: i32,
    pub panic: i32,
    pub per_level: i32,
}

/// When someone fighting is badly hurt, and the odds that they go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HurtDef {
    pub below: u32,
    pub fight_on: i32,
}

/// How long each part of an encounter lasts, in ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncounterTimes {
    pub back_off: u64,
    pub panic: u64,
    pub hold: u64,
    pub patrol: u64,
    pub armed: u64,
    pub avoid: u64,
    pub forget: u64,
}

/// See `morale.ron`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoraleDef {
    pub nerve: NerveDef,
    pub react: ReactDef,
    pub hurt: HurtDef,
    pub times: EncounterTimes,
    pub patrol_sight: u16,
}

/// A kind of sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sound {
    /// Someone calling out to those near.
    Shout,
    /// A breaching charge about to go off.
    ChargeBeep,
    /// A cutter at work in a wall.
    Cutting,
}

impl Sound {
    pub const ALL: [Sound; 3] = [Sound::Shout, Sound::ChargeBeep, Sound::Cutting];
}

/// How far a sound carries at best.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoundDef {
    pub sound: Sound,
    pub tiles: u16,
}

/// A personality trait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Trait {
    Brave,
    Cowardly,
    Cheerful,
    Gloomy,
    ColdBlooded,
    Squeamish,
}

impl Trait {
    pub const ALL: [Trait; 6] = [
        Self::Brave,
        Self::Cowardly,
        Self::Cheerful,
        Self::Gloomy,
        Self::ColdBlooded,
        Self::Squeamish,
    ];
}

/// What a trait is about: nobody has two about the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum About {
    Fighting,
    Outlook,
    Death,
}

/// What one trait does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraitDef {
    pub kind: Trait,
    pub about: About,
    pub name: String,
    pub words: String,
    #[serde(default)]
    pub nerve: i32,
    #[serde(default)]
    pub mood: i32,
    #[serde(default)]
    pub thoughts: Vec<(Cause, i32)>,
}

/// See `traits.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraitsDef {
    /// The weights of having none, one, two and so on.
    pub counts: Vec<u32>,
    pub traits: Vec<TraitDef>,
}

impl TraitsDef {
    pub fn of(&self, kind: Trait) -> &TraitDef {
        let mut all = self.traits.iter();
        all.find(|t| t.kind == kind)
            .expect("validated definitions cover every trait")
    }
}

impl Defs {
    /// How far `sound` is heard at best, in tiles.
    pub fn sound_tiles(&self, sound: Sound) -> u16 {
        let mut all = self.sounds.iter();
        all.find(|s| s.sound == sound)
            .expect("validated definitions cover every sound")
            .tiles
    }

    /// Check `morale.ron`, `traits.ron` and `sounds.ron`.
    pub(super) fn validate_morale(&self) -> Result<(), String> {
        let m = &self.morale;
        let react = m.react;
        if react.fight < 0 || react.panic < 0 || react.fight + react.panic > 100 {
            return Err("morale.ron: the odds of react make no sense".to_string());
        }
        if m.times.avoid > m.times.forget || m.patrol_sight == 0 {
            return Err("morale.ron: avoid is longer than forget, or patrol_sight 0".to_string());
        }
        for kind in Trait::ALL {
            if self.traits.traits.iter().filter(|t| t.kind == kind).count() != 1 {
                return Err(format!("traits.ron: {kind:?} needs exactly 1 entry"));
            }
        }
        if self.traits.counts.iter().sum::<u32>() == 0 || self.traits.counts.len() > 4 {
            return Err("traits.ron: counts make no sense".to_string());
        }
        for sound in Sound::ALL {
            if self.sounds.iter().filter(|s| s.sound == sound).count() != 1 {
                return Err(format!("sounds.ron: {sound:?} needs exactly 1 entry"));
            }
        }
        Ok(())
    }
}
