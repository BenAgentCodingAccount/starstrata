//! The kinds the body is made of: its parts, its organs and the kinds of
//! damage (`docs/design/medical.md`, decisions 1 and 2). Every number about
//! them is in `assets/defs/medical.ron`.

use serde::{Deserialize, Serialize};

/// A body part. Brute and burn damage land on one.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
pub enum BodyPart {
    Head,
    #[default]
    Chest,
    LeftArm,
    RightArm,
    LeftLeg,
    RightLeg,
}

impl BodyPart {
    /// How many parts a body has.
    pub const COUNT: usize = 6;
    /// Every part, in body order (also the order of [`crate::game::medical::Body`]'s parts).
    pub const ALL: [BodyPart; BodyPart::COUNT] = [
        BodyPart::Head,
        BodyPart::Chest,
        BodyPart::LeftArm,
        BodyPart::RightArm,
        BodyPart::LeftLeg,
        BodyPart::RightLeg,
    ];

    /// Its place in [`BodyPart::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }
}

/// An organ, inside a body part (`medical.ron` says which).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Organ {
    /// Destroyed means death; suffocation hurts it.
    Brain,
    /// Damaged eyes blur, then black out, the view.
    Eyes,
    /// Pumps blood: when it fails, suffocation climbs fast.
    Heart,
    /// Breathing: damaged lungs take in less air.
    Lungs,
    /// Clears toxins: damaged, it clears them slower.
    Liver,
    /// No part to play until there is food.
    Stomach,
}

impl Organ {
    /// How many organs a body has.
    pub const COUNT: usize = 6;
    /// Every organ, in body order (also the order of [`crate::game::medical::Body`]'s organs).
    pub const ALL: [Organ; Organ::COUNT] = [
        Organ::Brain,
        Organ::Eyes,
        Organ::Heart,
        Organ::Lungs,
        Organ::Liver,
        Organ::Stomach,
    ];

    /// Its place in [`Organ::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }
}

/// A kind of damage, as in /tg/station (clone damage left out).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DamageKind {
    /// Cuts and bruises, on a body part.
    Brute,
    /// Burns, on a body part.
    Burn,
    /// Poisoning, on the whole body.
    Toxin,
    /// Suffocation (tg's oxyloss), on the whole body.
    Oxy,
    /// Exhaustion: at the most it knocks you down, but never kills.
    Stamina,
}

impl DamageKind {
    /// Whether it lands on a body part (brute and burn) rather than on the
    /// whole body.
    pub fn on_parts(self) -> bool {
        matches!(self, DamageKind::Brute | DamageKind::Burn)
    }
}

/// A blood type: ABO and Rh, as in life (`docs/design/medical.md`,
/// decision 5). How common each is lives in `medical.ron`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
pub enum BloodType {
    #[default]
    OPos,
    ONeg,
    APos,
    ANeg,
    BPos,
    BNeg,
    ABPos,
    ABNeg,
}

impl BloodType {
    /// Every type.
    pub const ALL: [BloodType; 8] = [
        BloodType::OPos,
        BloodType::ONeg,
        BloodType::APos,
        BloodType::ANeg,
        BloodType::BPos,
        BloodType::BNeg,
        BloodType::ABPos,
        BloodType::ABNeg,
    ];

    /// Its A and B antigens, and whether it is Rh positive.
    fn antigens(self) -> (bool, bool, bool) {
        use BloodType::*;
        match self {
            OPos => (false, false, true),
            ONeg => (false, false, false),
            APos => (true, false, true),
            ANeg => (true, false, false),
            BPos => (false, true, true),
            BNeg => (false, true, false),
            ABPos => (true, true, true),
            ABNeg => (true, true, false),
        }
    }

    /// Whether blood of this type can go into someone of `recipient`'s
    /// type: every antigen it has, they have too (O− gives to anyone, AB+
    /// takes from anyone).
    pub fn can_give_to(self, recipient: BloodType) -> bool {
        let (a, b, rh) = self.antigens();
        let (ra, rb, rrh) = recipient.antigens();
        (!a || ra) && (!b || rb) && (!rh || rrh)
    }

    /// How it is written: "O+", "AB-".
    pub fn label(self) -> &'static str {
        use BloodType::*;
        match self {
            OPos => "O+",
            ONeg => "O-",
            APos => "A+",
            ANeg => "A-",
            BPos => "B+",
            BNeg => "B-",
            ABPos => "AB+",
            ABNeg => "AB-",
        }
    }
}
