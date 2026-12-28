//! What sits in each of a body's sockets, and what it all comes to
//! (`docs/design/organs.md`): grown organs and limbs, or ones that were
//! made, each with its own numbers ([`OrganPart`]).
//!
//! [`Abilities`] is worked out from the parts, by whole numbers, and kept
//! on the body. [`Body::refresh`] does it again only when a part is hurt,
//! mends, comes out or goes in; seeing, walking and working look it up.

use serde::{Deserialize, Serialize};

use super::{Body, BodyPart, Organ};
use crate::game::crafting::Ware;
use crate::game::defs::MedicalDef;

/// As good as a healthy human's, in the numbers here.
pub const NORMAL: u16 = 1000;

/// How good an organ or limb is unhurt, in 1/1000 of a human's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct OrganStats {
    /// At what it is for: seeing, holding, walking, pumping.
    pub works: u16,
    /// For an eye: at seeing in the dark.
    #[serde(default = "normal")]
    pub night: u16,
}

fn normal() -> u16 {
    NORMAL
}

impl OrganStats {
    /// What people are born with. Another species would be born with parts
    /// of its own item kinds (`items.ron`), with their own numbers.
    pub const HUMAN: Self = Self {
        works: NORMAL,
        night: NORMAL,
    };
}

/// One organ or limb in its socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrganPart {
    /// The item it was put in as; `None` for a human's own, which comes
    /// out as the plain item of its kind.
    pub ware: Option<Ware>,
    /// Whether it is of flesh. What was made neither bleeds nor heals: a
    /// surgeon mends it.
    pub grown: bool,
    pub stats: OrganStats,
}

impl OrganPart {
    pub const HUMAN: Self = Self {
        ware: None,
        grown: true,
        stats: OrganStats::HUMAN,
    };
}

/// What sits in each socket, in [`Organ::ALL`] order; `None` for nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sockets(pub [Option<OrganPart>; Organ::COUNT]);

/// What an item kind is as an organ or limb (`items.ron`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrganItemDef {
    /// The sockets it fits, left or right alike.
    pub kind: super::OrganKind,
    /// How good one is. Default: as a human's.
    #[serde(default = "human")]
    pub stats: OrganStats,
    /// Whether it is of flesh. Default: yes.
    #[serde(default = "yes")]
    pub grown: bool,
}

fn human() -> OrganStats {
    OrganStats::HUMAN
}

fn yes() -> bool {
    true
}

impl Default for Sockets {
    fn default() -> Self {
        Self([Some(OrganPart::HUMAN); Organ::COUNT])
    }
}

/// How well a body does what its organs and limbs are for, in 1/1000 of a
/// healthy human.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Abilities {
    /// How far it sees and how well it aims.
    pub sight: u16,
    /// How far it sees in the dark.
    pub night: u16,
    /// How fast its hands work.
    pub work: u16,
    /// How fast it walks.
    pub walk: u16,
    /// How fast it catches its breath and makes new blood.
    pub pulse: u16,
    /// How much of the air it breathes in it gets.
    pub breath: u16,
    /// How fast it clears toxins.
    pub filter: u16,
}

impl Default for Abilities {
    fn default() -> Self {
        Self {
            sight: NORMAL,
            night: NORMAL,
            work: NORMAL,
            walk: NORMAL,
            pulse: NORMAL,
            breath: NORMAL,
            filter: NORMAL,
        }
    }
}

/// How the two of a pair add up (`medical.ron`): the share of the better
/// one, in 1/1000, the other making up the rest. So a second good eye adds
/// little to one, while legs go at nearly the pace of the worse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbilitiesDef {
    pub eyes_best: u32,
    pub arms_best: u32,
    pub legs_best: u32,
    /// How much of what the heart is over or under a human one shows in
    /// walking and working, in 1/1000.
    pub heart_felt: u32,
}

impl AbilitiesDef {
    /// Whether every share is one.
    pub fn is_valid(&self) -> bool {
        [
            self.eyes_best,
            self.arms_best,
            self.legs_best,
            self.heart_felt,
        ]
        .iter()
        .all(|&n| n <= 1000)
    }
}

/// `a` and `b` of a pair together, the better counting `best` in 1/1000.
fn pair(best: u32, a: u32, b: u32) -> u32 {
    (a.max(b) * best + a.min(b) * (1000 - best)) / 1000
}

/// `n` in 1/1000 of `by`.
fn of(n: u32, by: u32) -> u32 {
    n * by / 1000
}

fn short(n: u32) -> u16 {
    u16::try_from(n).unwrap_or(u16::MAX)
}

impl Body {
    /// What sits in `organ`'s socket.
    pub fn socket(&self, organ: Organ) -> Option<OrganPart> {
        self.sockets.0[organ.index()]
    }

    /// Whether `organ`'s socket is empty.
    pub fn is_missing(&self, organ: Organ) -> bool {
        self.socket(organ).is_none()
    }

    /// Whether what sits there was made, not grown.
    pub fn is_made(&self, organ: Organ) -> bool {
        self.socket(organ).is_some_and(|p| !p.grown)
    }

    /// Whether the body part `part` is a limb that was made.
    pub fn is_metal(&self, part: BodyPart) -> bool {
        part.socket().is_some_and(|o| self.is_made(o))
    }

    /// Whether the body part `part` is a limb that is gone.
    pub fn is_gone(&self, part: BodyPart) -> bool {
        part.socket().is_some_and(|o| self.is_missing(o))
    }

    /// Whether it has an arm to hold something in that hand.
    pub fn has_hand(&self, left: bool) -> bool {
        !self.is_missing(if left {
            Organ::LeftArm
        } else {
            Organ::RightArm
        })
    }

    /// Whether it has no leg to stand on: it can only crawl.
    pub fn is_legless(&self) -> bool {
        self.is_missing(Organ::LeftLeg) && self.is_missing(Organ::RightLeg)
    }

    /// Whether only surgery mends what is wrong with `organ`: not a wounded
    /// limb of flesh, which heals like any other wound.
    pub fn is_mended_by_surgery(&self, organ: Organ) -> bool {
        !self.is_missing(organ) && (organ.limb().is_none() || self.is_made(organ))
    }

    /// Put `part`, hurt by `damage`, into `organ`'s socket.
    pub fn install(&mut self, def: &MedicalDef, organ: Organ, part: OrganPart, damage: u32) {
        let damage = damage.min(def.organ(organ).max_damage);
        self.sockets.0[organ.index()] = Some(part);
        self.set_harm(organ, damage);
        if let Some(limb) = organ.limb() {
            self.bleeding[limb.index()] = 0;
        }
        self.refresh(def);
    }

    /// Take out what sits in `organ`'s socket, with its damage.
    pub fn take_out(&mut self, def: &MedicalDef, organ: Organ) -> Option<(OrganPart, u32)> {
        let part = self.sockets.0[organ.index()].take()?;
        let damage = self.organ(organ);
        self.set_harm(organ, 0);
        self.refresh(def);
        Some((part, damage))
    }

    /// Mend all of `organ`'s damage, whatever it is made of.
    pub fn mend(&mut self, def: &MedicalDef, organ: Organ) {
        self.set_harm(organ, 0);
        self.refresh(def);
    }

    fn set_harm(&mut self, organ: Organ, damage: u32) {
        match organ.limb() {
            Some(limb) => {
                self.parts[limb.index()] = super::PartDamage {
                    brute: damage,
                    burn: 0,
                }
            }
            None => self.organs[organ.index()] = damage,
        }
    }

    /// How good `organ` is now, hurt as it is; 0 for none.
    pub fn works(&self, def: &MedicalDef, organ: Organ) -> u32 {
        let part = self.socket(organ);
        part.map_or(0, |p| {
            of(p.stats.works.into(), self.organ_permille(def, organ))
        })
    }

    /// Work out what its organs and limbs come to now.
    pub fn refresh(&mut self, def: &MedicalDef) {
        let share = &def.abilities;
        let works = |o| self.works(def, o);
        let night = |o| {
            let part = self.socket(o);
            part.map_or(0, |p| of(p.stats.night.into(), self.organ_permille(def, o)))
        };
        let heart = works(Organ::Heart);
        let felt = 1000 - share.heart_felt + of(heart, share.heart_felt);
        let both = |best, l, r| pair(best, works(l), works(r));
        let arms = both(share.arms_best, Organ::LeftArm, Organ::RightArm);
        let legs = both(share.legs_best, Organ::LeftLeg, Organ::RightLeg);
        let eyes = (Organ::LeftEye, Organ::RightEye);
        self.abilities = Abilities {
            sight: short(both(share.eyes_best, eyes.0, eyes.1)),
            night: short(pair(share.eyes_best, night(eyes.0), night(eyes.1))),
            work: short(of(arms, felt)),
            walk: short(of(legs, felt)),
            pulse: short(heart),
            breath: short(works(Organ::Lungs)),
            filter: short(works(Organ::Liver)),
        };
    }

    /// The ticks a step of `ticks` takes on its legs, `at` counting up so
    /// that parts of a tick add up over the steps.
    pub fn paced(&self, ticks: u32, at: u64) -> u32 {
        paced(ticks, self.abilities.walk, at)
    }
}

/// `ticks` for one who goes at `pace` thousandths, at the moment `at`.
fn paced(ticks: u32, pace: u16, at: u64) -> u32 {
    if pace == NORMAL {
        return ticks;
    }
    // Crawling is another matter: slower than this nobody limps.
    let pace = u32::from(pace.max(200));
    let parts = ticks * 1000;
    let left = u64::from(parts % pace) * 1000 / u64::from(pace);
    parts / pace + u32::from(at * 617 % 1000 < left)
}
