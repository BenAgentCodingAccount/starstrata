//! What an item does in a fight: guns, what feeds them, armour, edges, and
//! what burns.

use super::facts::{decimal, first_of, time, Better, Block};
use crate::game::crafting::gear::handled;
use crate::game::defs::{Defs, GunDef, GunFeed, ItemDef};
use crate::game::medical::DamageKind;
use crate::game::view::CarriedRow;
use crate::render::medical_text::part_name;
use crate::render::ui::widgets::{Ink, Rich};

/// What a kind of damage is called.
pub fn damage_name(kind: DamageKind) -> &'static str {
    match kind {
        DamageKind::Brute => "brute",
        DamageKind::Burn => "burn",
        DamageKind::Toxin => "poison",
        DamageKind::Oxy => "suffocation",
        DamageKind::Stamina => "stun",
    }
}

/// The most ticks in a second, for what happens every few of them.
const SECOND: i64 = 10;

/// What a gun shoots.
pub fn gun(defs: &Defs, def: &ItemDef, row: Option<&CarriedRow>) -> Option<Block> {
    use Better::More;
    let gun = def.gun.as_ref()?;
    let mut out = Block::new("Gun");
    shot(&mut out, gun);
    let shot = &gun.shot;
    let rate = SECOND * 100 / i64::from(gun.shot_ticks);
    out.number("Shots a second", rate, "", More);
    out.number("Range", i64::from(shot.range) * 100, " tiles", More);
    let speed = i64::from(shot.speed) * SECOND;
    out.number("Shot speed", speed, " tiles a second", More);
    if shot.demolition_pct != 100 {
        let to = i64::from(shot.demolition_pct) * 100;
        out.number("Damage to walls and machines", to, "%", More);
    }
    if shot.stagger_ticks > 0 {
        out.fact("Stops them walking for", time(shot.stagger_ticks.into()));
    }
    feed(&mut out, defs, gun, row);
    out.some()
}

/// How a gun that spreads its shots by `spread` thousandths is to hold.
pub fn handling(defs: &Defs, def: &ItemDef, spread: u32) -> Option<Block> {
    use Better::Less;
    let h = handled(defs.handling(def.id)?, spread);
    let mut out = Block::new("Handling");
    let holds = [("one hand", h.one), ("both hands", h.two)];
    for (hands, hold) in holds {
        out.number(format!("Spread, {hands}"), hold.spread, "°", Less);
    }
    for (hands, hold) in holds {
        out.number(format!("Recoil, {hands}"), hold.recoil, "°", Less);
    }
    for (hands, hold) in holds {
        out.number(format!("Spread a step, {hands}"), hold.moving, "°", Less);
    }
    let secs = |ticks: u16| i64::from(ticks) * 100 / SECOND;
    out.number("Ready once drawn", secs(h.ready_ticks), " s", Less);
    out.number("Raised in both hands", secs(h.wield_ticks), " s", Less);
    if h.wield_step_ticks > 0 {
        let slower = secs(h.wield_step_ticks);
        out.number("Slower a step while raised", slower, " s", Less);
    }
    out.some()
}

/// How hard a hit is.
fn shot(out: &mut Block, gun: &GunDef) {
    let shot = &gun.shot;
    let kind = damage_name(shot.kind);
    out.number("Damage", i64::from(shot.damage) * 100, "", Better::More);
    if let Some(fact) = out.facts.last_mut() {
        let times = match gun.pellets {
            1 => String::new(),
            n => format!(" x {n} pellets"),
        };
        fact.value = Rich::inked(format!("{} {kind}{times}", shot.damage), Ink::Damage);
    }
}

/// What it shoots from, and what is in it now.
fn feed(out: &mut Block, defs: &Defs, gun: &GunDef, row: Option<&CarriedRow>) {
    let plain = crate::game::guns::ammo::feed_holds(defs, gun);
    let holds = row.and_then(|r| r.ammo).map_or(plain, |a| a.holds);
    match gun.feed {
        GunFeed::Clip { item } | GunFeed::Loose { item, .. } => {
            let name = Rich::inked(defs.item_name(item), Ink::of_item(defs, item));
            out.fact("Loads", name);
        }
        GunFeed::Own { recharge_ticks, .. } => {
            let each = time(recharge_ticks.into());
            out.fact("Charges itself", format!("a shot every {each}"));
        }
    }
    let all = i64::from(holds) * 100;
    out.number("Shots before reloading", all, "", Better::More);
    if let Some(ammo) = row.and_then(|r| r.ammo) {
        let now = match (ammo.fed, ammo.chambered) {
            (Some(n), true) => format!("{n} and 1 chambered"),
            (Some(n), false) => n.to_string(),
            (None, true) => "1 chambered".to_string(),
            (None, false) => "nothing".to_string(),
        };
        out.fact("Loaded now", now);
    }
}

/// A magazine, a cell or loose rounds: what they hold and what shoots them.
pub fn ammunition(defs: &Defs, def: &ItemDef, row: Option<&CarriedRow>) -> Option<Block> {
    let mut out = Block::new("Ammunition");
    if let Some(clip) = &def.clip {
        let left = row.and_then(|r| r.ammo).and_then(|a| a.fed);
        let what = if clip.round.is_some() {
            "rounds"
        } else {
            "shots"
        };
        let holds = match left {
            Some(n) => format!("{n} of {} {what}", clip.holds),
            None => format!("{} {what}", clip.holds),
        };
        out.fact("Holds", holds);
        if let Some(round) = clip.round {
            out.fact("Takes", defs.item_name(round));
        }
    }
    // The guns it loads, and by way of which magazine.
    let clips = |item: u16| {
        let round = defs.item(item).and_then(|d| d.clip.as_ref()?.round);
        round == Some(def.id)
    };
    for d in &defs.items {
        let Some(gun) = &d.gun else { continue };
        if (gun.feed.item()).is_some_and(|fed| fed == def.id || clips(fed)) {
            let mut its = Block::new("");
            shot(&mut its, gun);
            let hit = its.facts.remove(0).value;
            out.fact(format!("From a {}", d.name.to_lowercase()), hit);
        }
    }
    out.some()
}

pub fn armour(def: &ItemDef) -> Option<Block> {
    let armor = def.armor.as_ref()?;
    let mut out = Block::new("Armour");
    out.or_none = true;
    let covers = armor.covers.iter().map(|&p| part_name(p).to_string());
    let covers = first_of(covers.collect(), 6);
    out.fact("Covers", Rich::inked(covers, Ink::BodyPart));
    for r in &armor.against {
        let kind = damage_name(r.kind);
        let pct = i64::from(r.pct) * 100;
        out.number(format!("Takes off {kind} damage"), pct, "%", Better::More);
        if r.threshold > 0 {
            let all = i64::from(r.threshold) * 100;
            out.number(format!("Stops {kind} hits up to"), all, "", Better::More);
        }
    }
    out.some()
}

pub fn sharp(def: &ItemDef) -> Option<Block> {
    let sharp = def.sharp?;
    let mut out = Block::new("Sharp");
    out.words(Rich::inked(
        "Cuts bare hands that take it and bare feet that step on it.",
        Ink::Warn,
    ));
    out.fact(
        "Damage",
        Rich::inked(format!("{} brute", sharp.damage), Ink::Damage),
    );
    if sharp.bleed > 0 {
        out.fact("Then", Rich::inked("the cut bleeds", Ink::Bad));
    }
    out.some()
}

/// Room temperature is 20 °C, 293.15 K.
fn celsius(hundredths_of_a_kelvin: u32) -> i64 {
    (i64::from(hundredths_of_a_kelvin) - 27_315) / 100
}

pub fn fire(defs: &Defs, def: &ItemDef) -> Option<Block> {
    let mut out = Block::new("Fire");
    let puts_out = &defs.fire.extinguisher;
    if puts_out.item == def.id {
        out.fact("Sprays", format!("{} tiles far", puts_out.reach));
        out.fact(
            "Cools the air by",
            format!("{}% a spray", puts_out.cool_pct),
        );
    }
    if let Some(burns) = &def.burns {
        let at = format!("{} °C", celsius(burns.ignite_temp));
        out.fact("Catches fire at", Rich::inked(at, Ink::Hot));
        out.fact("Burns for", time(burns.burn_ticks.into()));
    }
    if let Some(blast) = &def.explodes {
        let hit = format!("{} damage", blast.damage);
        out.fact("Then blows up", Rich::inked(hit, Ink::Bad));
        out.fact("Blast reaches", format!("{} tiles", blast.radius));
        if blast.demolition_pct != 100 {
            let to = decimal(i64::from(blast.demolition_pct) * 100);
            out.fact("Blast on walls and machines", format!("{to}%"));
        }
    }
    out.some()
}
