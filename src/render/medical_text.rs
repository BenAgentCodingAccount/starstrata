//! Bodies in words (`docs/design/medical.md`, decisions 22 and 23): the
//! health analyzer's readout, and what anyone sees looking at someone
//! (never numbers).

use crate::game::defs::Defs;
use crate::game::medical::{BodyPart, Organ, Stage};
use crate::game::view::{Feeling, InjuryView, PartCondition, PartScan, ScanView};
use crate::render::health_hud::share_ink;
use crate::render::ui::theme::{self, Rgba};
use crate::render::ui::units;
use crate::render::ui::widgets::{Ink, Rich};

/// A part's name in a sentence.
pub fn part_name(part: BodyPart) -> &'static str {
    match part {
        BodyPart::Head => "head",
        BodyPart::Chest => "chest",
        BodyPart::LeftArm => "left arm",
        BodyPart::RightArm => "right arm",
        BodyPart::LeftLeg => "left leg",
        BodyPart::RightLeg => "right leg",
    }
}

pub fn organ_name(organ: Organ) -> &'static str {
    match organ {
        Organ::Brain => "Brain",
        Organ::LeftEye => "Left eye",
        Organ::RightEye => "Right eye",
        Organ::Heart => "Heart",
        Organ::Lungs => "Lungs",
        Organ::Liver => "Liver",
        Organ::Stomach => "Stomach",
        Organ::LeftArm => "Left arm",
        Organ::RightArm => "Right arm",
        Organ::LeftLeg => "Left leg",
        Organ::RightLeg => "Right leg",
    }
}

/// A menu row for a surgery option: "Operate: take out the heart",
/// "Operate: clamp the bleeders".
pub fn surgery_label(option: &crate::game::medical::surgery::SurgeryOption) -> String {
    use crate::game::medical::{OperationKind, SurgeryStep};
    let organ = |o: Organ| organ_name(o).to_lowercase();
    if let Some((kind, o)) = option.start {
        let what = match kind {
            OperationKind::Repair => format!("repair the {}", organ(o)),
            OperationKind::Remove => format!("take out the {}", organ(o)),
            OperationKind::Insert => format!("put in a new {}", organ(o)),
            OperationKind::Replace => format!("replace the {}", organ(o)),
        };
        return format!("Operate: {what}");
    }
    let step = match option.step {
        SurgeryStep::Incise => "make the incision",
        SurgeryStep::Clamp => "clamp the bleeders",
        SurgeryStep::Retract => "open the incision",
        SurgeryStep::Saw => "saw through the bone",
        SurgeryStep::Mend => "mend the organ",
        SurgeryStep::Extract => "take the organ out",
        SurgeryStep::Implant => "put the organ in",
        SurgeryStep::Cauterize => "close the incision",
    };
    format!("Operate: {step}")
}

/// Hundredths of a point as whole points, rounded up (any damage shows).
fn points(hundredths: u32) -> u32 {
    hundredths.div_ceil(100)
}

/// `hundredths` of damage as whole points, marked unless there is none.
fn harm(line: Rich, hundredths: u32) -> Rich {
    let n = points(hundredths).to_string();
    match hundredths {
        0 => line.plain(&n),
        _ => line.ink(Ink::Damage, &n),
    }
}

/// The analyzer's readout, one line each: health and state, the damage
/// kinds, each hurt part, hurt organs, blood, and what is in the blood.
pub fn scan_lines(defs: &Defs, scan: &ScanView) -> Vec<Rich> {
    let (state, ink) = match scan.stage {
        Stage::Dead => ("DEAD", Ink::Bad),
        Stage::Critical => ("CRITICAL", Ink::Bad),
        Stage::Hurt => ("hurt", Ink::Warn),
        Stage::Fine => ("fine", Ink::Good),
    };
    let (brute, burn): (u32, u32) = scan
        .parts
        .iter()
        .fold((0, 0), |(b, u), p| (b + p.brute, u + p.burn));
    let health = scan.health * 100 / scan.max.max(1) as i32;
    let mut kinds = Rich::default();
    for (name, amount) in [
        ("Brute ", brute),
        (" | Burn ", burn),
        (" | Toxin ", scan.toxin),
        (" | Oxygen ", scan.oxy),
    ] {
        kinds = harm(kinds.plain(name), amount);
    }
    if scan.starved > 0 {
        kinds = harm(kinds.plain(" | Hunger "), scan.starved);
    }
    let mut lines = vec![
        Rich::from("Health ")
            .ink(share_ink(health.into()), &format!("{health}%"))
            .plain(" (")
            .ink(ink, state)
            .plain(")"),
        kinds,
    ];
    lines.extend(hurt_lines(scan));
    let blood = i64::from(scan.blood) * 100 / i64::from(scan.blood_normal.max(1));
    lines.push(
        Rich::from("Blood ")
            .ink(share_ink(blood), &format!("{blood}%"))
            .plain(&format!(
                " ({}u), type {}",
                units(scan.blood),
                scan.blood_type.label()
            )),
    );
    if scan.reagents.is_empty() {
        lines.push("No reagents in the blood".into());
    }
    for &(reagent, amount) in &scan.reagents {
        lines.push(
            Rich::from("  ")
                .ink(Ink::Medicine, &defs.reagent(reagent).name)
                .plain(&format!(" {}u", units(amount))),
        );
    }
    if scan.overdosed {
        lines.push(Rich::inked("OVERDOSE", Ink::Bad));
    }
    lines
}

/// Each hurt part, then each hurt organ, a line each.
pub fn hurt_lines(scan: &ScanView) -> Vec<Rich> {
    let hurt = |p: &&PartScan| p.brute + p.burn + p.bleeding > 0;
    let parts = scan.parts.iter().filter(hurt).map(part_line);
    let organs = scan.organs.iter().filter(|(_, p)| *p > 0);
    let organs = organs.map(|&(organ, permille)| organ_line(organ, permille));
    parts.chain(organs).collect()
}

/// "  left arm: brute 12, burn 0, bleeding".
fn part_line(p: &PartScan) -> Rich {
    let line = Rich::from("  ")
        .ink(Ink::BodyPart, part_name(p.part))
        .plain(": brute ");
    let line = harm(harm(line, p.brute).plain(", burn "), p.burn);
    match p.bleeding {
        0 => line,
        _ => line.plain(", ").ink(Ink::Warn, "bleeding"),
    }
}

/// "  Heart: 40% damaged", worse the redder: at 100% it has failed.
fn organ_line(organ: Organ, permille: u32) -> Rich {
    let left = 100 - i64::from(permille / 10).min(100);
    Rich::from("  ")
        .ink(Ink::BodyPart, organ_name(organ))
        .plain(": ")
        .ink(
            match share_ink(left) {
                Ink::Good => Ink::Damage,
                worse => worse,
            },
            &format!("{}% damaged", permille / 10),
        )
}

/// What is wrong with a part, by looks: "badly bruised, bleeding".
pub fn condition_words(part: &PartCondition) -> String {
    if part.missing {
        return "missing".to_string();
    }
    let brute = [
        "",
        "slightly bruised",
        "bruised",
        "badly bruised",
        "mangled",
    ];
    let burn = ["", "slightly burned", "burned", "badly burned", "charred"];
    let bleeding = ["", "bleeding a little", "bleeding", "bleeding heavily"];
    let word = |list: &[&'static str], n: u8| list[usize::from(n).min(list.len() - 1)];
    let words = [
        part.fitted.as_deref().unwrap_or(""),
        word(&brute, part.brute),
        word(&burn, part.burn),
        word(&bleeding, part.bleeding),
    ];
    let said: Vec<&str> = words.into_iter().filter(|w| !w.is_empty()).collect();
    match said.is_empty() {
        true => "fine".to_string(),
        false => said.join(", "),
    }
}

/// A feeling in words, and how much it matters.
pub fn feeling_words(feeling: Feeling) -> (&'static str, Rgba) {
    let by = |n: u8, words: [&'static str; 3]| {
        let at = usize::from(n.clamp(1, 3) - 1);
        (words[at], [theme::TEXT, theme::WARN, theme::BAD][at])
    };
    match feeling {
        Feeling::Dead => ("Dead", theme::BAD),
        Feeling::Fading => ("Slipping away", theme::BAD),
        Feeling::Pain(n) => by(n, ["A dull ache", "In pain", "In agony"]),
        Feeling::Faint(n) => by(
            n,
            [
                "A little light-headed",
                "Pale and light-headed",
                "Cold and about to faint",
            ],
        ),
        Feeling::Breathless(n) => by(n, ["Short of breath", "Gasping for air", "Suffocating"]),
        Feeling::Sick(n) => by(n, ["Queasy", "Sick and feverish", "Violently ill"]),
        Feeling::Headache => ("A splitting headache", theme::WARN),
        Feeling::Dim => ("Hard to see", theme::WARN),
        Feeling::WeakHeart => ("Heart flutters, chest is tight", theme::WARN),
        Feeling::Cramps => ("Stomach cramps", theme::WARN),
        Feeling::Shaking => ("Shaking and sweating", theme::BAD),
        Feeling::WornOut => ("Worn out", theme::WARN),
        Feeling::Hungry(n) => by(n, ["Hungry", "Weak with hunger", "Starving"]),
        Feeling::Energetic => ("Full of energy", theme::GOOD),
        Feeling::Mending => ("Wounds itch as they heal", theme::GOOD),
        Feeling::Steady => ("Steady hands", theme::GOOD),
    }
}

/// What anyone sees of `injuries`, a line each; nothing when unhurt.
pub fn injury_lines(injuries: &InjuryView) -> Vec<String> {
    if injuries.dead {
        return vec!["Is dead".to_string()];
    }
    let mut lines = Vec::new();
    let brute = ["", "Has a few bruises", "Is badly bruised", "Is mangled"];
    let burn = ["", "Has minor burns", "Is badly burned", "Is charred"];
    for (level, words) in [(injuries.brute, brute), (injuries.burn, burn)] {
        if level > 0 {
            lines.push(words[usize::from(level.min(3))].to_string());
        }
    }
    let states = [
        (injuries.bleeding, "Is bleeding"),
        (injuries.pale, "Looks pale"),
        (injuries.unconscious, "Is unconscious"),
        (injuries.not_breathing, "Is not breathing"),
    ];
    lines.extend(
        states
            .into_iter()
            .filter(|(on, _)| *on)
            .map(|(_, w)| w.to_string()),
    );
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unhurt() -> InjuryView {
        InjuryView {
            brute: 0,
            burn: 0,
            bleeding: false,
            pale: false,
            unconscious: false,
            not_breathing: false,
            dead: false,
        }
    }

    #[test]
    fn a_readout_marks_parts_damage_and_how_bad_it_is() {
        let part = |part, brute, bleeding| PartScan {
            part,
            brute,
            burn: 0,
            bleeding,
        };
        let scan = ScanView {
            health: 3000,
            max: 10000,
            stage: Stage::Hurt,
            parts: vec![part(BodyPart::LeftArm, 1200, 5), part(BodyPart::Head, 0, 0)],
            toxin: 0,
            oxy: 0,
            starved: 0,
            organs: vec![
                (Organ::Heart, 700),
                (Organ::Liver, 100),
                (Organ::LeftEye, 0),
            ],
            blood: 30000,
            blood_normal: 50000,
            blood_type: crate::game::medical::BloodType::OPos,
            reagents: vec![(crate::game::medical::Reagent::Bicaridine, 500)],
            overdosed: true,
        };
        let lines = scan_lines(Defs::builtin(), &scan);
        let said: Vec<_> = lines.iter().flat_map(Rich::words).collect();
        let want = [
            (Ink::Bad, "30%"),
            (Ink::Warn, "hurt"),
            (Ink::Damage, "12"),
            (Ink::BodyPart, "left arm"),
            (Ink::Damage, "12"),
            (Ink::Warn, "bleeding"),
            (Ink::BodyPart, "Heart"),
            (Ink::Bad, "70% damaged"),
            (Ink::BodyPart, "Liver"),
            (Ink::Damage, "10% damaged"),
            (Ink::Warn, "60%"),
            (Ink::Medicine, "Bicaridine"),
            (Ink::Bad, "OVERDOSE"),
        ];
        assert_eq!(said, want);
    }

    #[test]
    fn injuries_read_as_words_never_numbers() {
        assert!(injury_lines(&unhurt()).is_empty());
        let hurt = InjuryView {
            brute: 3,
            burn: 1,
            bleeding: true,
            pale: true,
            ..unhurt()
        };
        assert_eq!(
            injury_lines(&hurt),
            vec!["Is mangled", "Has minor burns", "Is bleeding", "Looks pale"]
        );
        let dead = InjuryView { dead: true, ..hurt };
        assert_eq!(injury_lines(&dead), vec!["Is dead"]);
    }
}
