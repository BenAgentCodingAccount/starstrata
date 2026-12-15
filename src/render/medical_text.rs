//! Bodies in words (`docs/design/medical.md`, decisions 22 and 23): the
//! health analyzer's readout, and what anyone sees looking at someone
//! (never numbers).

use crate::game::defs::Defs;
use crate::game::medical::{BodyPart, Organ, Stage};
use crate::game::view::{InjuryView, ScanView};
use crate::render::ui::units;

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

fn organ_name(organ: Organ) -> &'static str {
    match organ {
        Organ::Brain => "Brain",
        Organ::Eyes => "Eyes",
        Organ::Heart => "Heart",
        Organ::Lungs => "Lungs",
        Organ::Liver => "Liver",
        Organ::Stomach => "Stomach",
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
            OperationKind::Insert => format!("put in new {}", organ(o)),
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

/// The analyzer's readout, one line each: health and state, the damage
/// kinds, each hurt part, hurt organs, blood, and what is in the blood.
pub fn scan_lines(defs: &Defs, scan: &ScanView) -> Vec<String> {
    let state = match scan.stage {
        Stage::Dead => "DEAD",
        Stage::Critical => "CRITICAL",
        Stage::Hurt => "hurt",
        Stage::Fine => "fine",
    };
    let (brute, burn): (u32, u32) = scan
        .parts
        .iter()
        .fold((0, 0), |(b, u), p| (b + p.brute, u + p.burn));
    let mut lines = vec![
        format!(
            "Health {}% ({state})",
            scan.health * 100 / scan.max.max(1) as i32
        ),
        format!(
            "Brute {} | Burn {} | Toxin {} | Oxygen {}",
            points(brute),
            points(burn),
            points(scan.toxin),
            points(scan.oxy)
        ),
    ];
    for p in scan
        .parts
        .iter()
        .filter(|p| p.brute + p.burn + p.bleeding > 0)
    {
        let mut line = format!(
            "  {}: brute {}, burn {}",
            part_name(p.part),
            points(p.brute),
            points(p.burn)
        );
        if p.bleeding > 0 {
            line.push_str(", bleeding");
        }
        lines.push(line);
    }
    for &(organ, permille) in scan.organs.iter().filter(|(_, p)| *p > 0) {
        lines.push(format!(
            "  {}: {}% damaged",
            organ_name(organ),
            permille / 10
        ));
    }
    lines.push(format!(
        "Blood {}% ({}u), type {}",
        scan.blood as u64 * 100 / u64::from(scan.blood_normal.max(1)),
        units(scan.blood),
        scan.blood_type.label()
    ));
    if scan.reagents.is_empty() {
        lines.push("No reagents in the blood".to_string());
    } else {
        for &(reagent, amount) in &scan.reagents {
            lines.push(format!(
                "  {} {}u",
                defs.reagent(reagent).name,
                units(amount)
            ));
        }
    }
    if scan.overdosed {
        lines.push("OVERDOSE".to_string());
    }
    lines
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
