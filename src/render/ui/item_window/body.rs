//! What an item does for a body: food, medicine, dressings, blood, surgery,
//! and what keeps out the cold and lets it breathe.

use super::combat::damage_name;
use super::facts::{decimal, listed, time, Better, Block};
use crate::game::defs::{Boost, Defs, ItemDef, MedicineKind};
use crate::game::medical::surgery::SurgeryStep;
use crate::game::medical::{BloodType, OrganKind, Reagents};
use crate::game::view::{CarriedRow, ItemView};
use crate::render::ui::widgets::{Ink, Rich};

pub fn food(defs: &Defs, def: &ItemDef) -> Option<Block> {
    let food = def.food.as_ref()?;
    let hunger = &defs.medical.hunger;
    let mut out = Block::new("Food");
    let kept = u64::from(food.feeds) * u64::from(hunger.every);
    out.fact("Holds off hunger for", Rich::inked(time(kept), Ink::Good));
    out.fact("Takes to eat", time(food.ticks.into()));
    let taste = match food.taste {
        0 => "plain",
        1 => "good",
        2 => "very good",
        _ => "wonderful",
    };
    out.fact("Taste", taste);
    if let Some((boost, seconds)) = food.boost {
        let over = |pct: u32| pct.saturating_sub(100);
        let does = match boost {
            Boost::Energy => format!("Works {}% faster", over(hunger.energy_work_pct)),
            Boost::Steady => format!("Aims {}% better", over(hunger.steady_aim_pct)),
            Boost::Mending => {
                let mends = decimal(i64::from(hunger.mends) * 60);
                format!("Wounds heal by {mends} a minute")
            }
        };
        out.fact("Afterwards", Rich::inked(does, Ink::Good));
        out.fact("Which lasts", time(u64::from(seconds) * 10));
    }
    out.some()
}

pub fn protection(def: &ItemDef) -> Option<Block> {
    let p = &def.protection;
    let mut out = Block::new("Protection");
    out.or_none = true;
    if p.seals {
        out.fact("Against vacuum", Rich::inked("sealed", Ink::Good));
    }
    let keeps = [
        ("Keeps out cold", p.cold_pct),
        ("Keeps out heat", p.heat_pct),
    ];
    for (label, pct) in keeps.into_iter().filter(|(_, pct)| *pct > 0) {
        out.number(label, i64::from(pct) * 100, "%", Better::More);
    }
    if p.breath_mask {
        out.fact("Breathing", Rich::inked("from an oxygen tank", Ink::Air));
    }
    if def.lamp > 0 {
        out.fact("Lamp", "lights the way ahead");
    }
    out.some()
}

pub fn medicine(defs: &Defs, def: &ItemDef, row: Option<&CarriedRow>) -> Option<Block> {
    let mut out = Block::new("Medicine");
    if def.scans {
        out.words("Shows every wound, organ and drug of the body it is held to.");
    }
    if let Some(m) = &def.medicine {
        out.fact(
            "Given",
            match m.kind {
                MedicineKind::Pill => "swallowed, works slowly",
                MedicineKind::Bottle => "with a syringe",
                MedicineKind::Syringe => "injected, works at once",
                MedicineKind::Medipen => "injected once, works at once",
            },
        );
        if m.ticks > 0 {
            out.fact("Takes to give", time(m.ticks.into()));
        }
        if m.capacity > 0 {
            out.fact("Holds up to", units(m.capacity));
        }
        let made = m.made_with();
        let now = row.and_then(|r| r.medicine.as_ref());
        contents(&mut out, defs, now.map_or(&made, |now| &now.contents));
    }
    out.some()
}

fn units(hundredths: u32) -> String {
    format!("{} units", decimal(hundredths.into()))
}

/// What `mix` holds, and what each of it does.
fn contents(out: &mut Block, defs: &Defs, mix: &Reagents) {
    let mut any = false;
    for (reagent, amount) in mix.present() {
        any = true;
        let r = defs.reagent(reagent);
        out.fact(&*r.name, Rich::inked(units(amount), Ink::Medicine));
        // What is done each tick, a second.
        let a_second = |n: u32| decimal(i64::from(n) * 10);
        for &(kind, heals) in &r.heal {
            let heals = format!("{} a second", a_second(heals));
            let label = format!("  Heals {}", damage_name(kind));
            out.fact(label, Rich::inked(heals, Ink::Good));
        }
        if !r.organs.is_empty() {
            let named = |&(organ, _): &(OrganKind, u32)| organ.name().to_string();
            let organs: Vec<String> = r.organs.iter().map(named).collect();
            let whole = organs.len() == OrganKind::ALL.len();
            let organs = if whole {
                "every organ".into()
            } else {
                listed(&organs)
            };
            out.fact("  Mends", Rich::inked(organs, Ink::BodyPart));
        }
        let does = [
            (r.blood > 0, "makes new blood"),
            (r.clot > 0, "slows bleeding"),
            (r.purge > 0, "clears other drugs"),
            (r.stabilise, "keeps the dying alive"),
            (r.heart_support, "stands in for a failed heart"),
        ];
        for (_, does) in does.into_iter().filter(|(does, _)| *does) {
            out.fact("  Also", does);
        }
        if let Some(ticks) = amount.checked_div(r.metabolism) {
            out.fact("  Works for", time(ticks.into()));
        }
        if r.overdose > 0 {
            let over = format!("over {}", units(r.overdose));
            out.fact("  Too much", Rich::inked(over, Ink::Warn));
        }
    }
    if !any {
        out.fact("Inside", "empty");
    }
}

pub fn wound_care(defs: &Defs, def: &ItemDef) -> Option<Block> {
    let care = def.wound_care.as_ref()?;
    let mut out = Block::new("Wound care");
    for &(kind, heals) in &care.heal {
        let label = format!("Heals {}", damage_name(kind));
        out.fact(label, Rich::inked(decimal(heals.into()), Ink::Good));
    }
    if care.stops_bleeding {
        out.fact("Bleeding", Rich::inked("stops it", Ink::Good));
    }
    let own = u64::from(care.ticks) * u64::from(defs.medical.self_treat_permille) / 1000;
    out.fact("Takes on someone else", time(care.ticks.into()));
    out.fact("Takes on yourself", time(own));
    out.some()
}

pub fn blood(def: &ItemDef, row: Option<&CarriedRow>) -> Option<Block> {
    let bag = def.blood_bag.as_ref()?;
    let mut out = Block::new("Blood");
    let kind = match bag.blood_type {
        BloodType::OPos => "O+",
        BloodType::ONeg => "O-",
        BloodType::APos => "A+",
        BloodType::ANeg => "A-",
        BloodType::BPos => "B+",
        BloodType::BNeg => "B-",
        BloodType::ABPos => "AB+",
        BloodType::ABNeg => "AB-",
    };
    out.fact("Type", kind);
    let types = BloodType::ALL.into_iter();
    if types.clone().all(|t| bag.blood_type.can_give_to(t)) {
        out.fact("Safe for", Rich::inked("everyone", Ink::Good));
    }
    let left = row
        .and_then(|r| r.blood)
        .map_or(bag.capacity, |(left, _)| left);
    let full = units(bag.capacity);
    out.fact("Left in it", format!("{} of {full}", decimal(left.into())));
    out.some()
}

pub fn surgery(defs: &Defs, def: &ItemDef) -> Option<Block> {
    let mut out = Block::new("Surgery");
    if let Some(tool) = defs.surgery.tool(def.id) {
        let steps = tool.steps.iter().map(|step| match step {
            SurgeryStep::Incise => "cuts the skin",
            SurgeryStep::Clamp => "clamps what bleeds",
            SurgeryStep::Retract => "holds the cut open",
            SurgeryStep::Saw => "saws through bone",
            SurgeryStep::Mend => "mends the organ",
            SurgeryStep::Extract => "takes the organ out",
            SurgeryStep::Implant => "puts an organ in",
            SurgeryStep::Cauterize => "closes the cut",
        });
        for step in steps {
            out.fact("Step", step);
        }
        out.number("Goes well", i64::from(tool.chance) * 100, "%", Better::More);
        out.words("On an operating table. Elsewhere it fails more often.");
    }
    if let Some(organ) = def.organ {
        let name = organ.kind.name();
        out.fact("Replaces", Rich::inked(name, Ink::BodyPart));
        if !organ.grown {
            let percent = |n: u16| i64::from(n / 10);
            out.number("Works", percent(organ.stats.works), "%", Better::More);
            if organ.kind == OrganKind::Eye {
                out.number("In the dark", percent(organ.stats.night), "%", Better::More);
            }
            out.words("Never bleeds or heals. A surgeon mends it.");
        }
    }
    out.some()
}

pub fn tank(defs: &Defs, def: &ItemDef, view: Option<&ItemView>) -> Option<Block> {
    if def.gas_capacity == 0 {
        return None;
    }
    let mut out = Block::new("Oxygen");
    let breath = u64::from(defs.medical.breathing.breath_amount).max(1);
    let full = u64::from(def.gas_capacity);
    out.fact(
        "A full one lasts",
        Rich::inked(time(full / breath), Ink::Air),
    );
    if let Some((left, full)) = view.and_then(|v| v.gas) {
        let pct = left * 100 / full.max(1);
        let ink = if pct < 25 { Ink::Bad } else { Ink::Good };
        let left = format!("{pct}%, {}", time(left / breath));
        out.fact("Left in this one", Rich::inked(left, ink));
    }
    out.some()
}
