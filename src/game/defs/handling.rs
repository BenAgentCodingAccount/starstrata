//! How guns handle (`handling.ron`, `docs/design/projectiles.md`,
//! decision 3): a row per size class, and what one gun changes of it.

use serde::{Deserialize, Serialize};

use super::{Defs, SizeClass};

/// The most spread there is, whatever adds to it: a quarter turn to either
/// side, in hundredths of a degree.
pub const MAX_SPREAD: u32 = 9000;

/// How a gun shoots held one way. Spreads are in hundredths of a degree to
/// either side of the aim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldDef {
    /// Spread with the gun still and settled.
    pub spread: u32,
    /// Spread each shot adds.
    pub recoil: u32,
    /// Added spread that fades each tick.
    pub recovery: u32,
    /// Spread a step adds.
    pub moving: u32,
}

/// How a gun handles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandlingDef {
    /// Held in one hand.
    pub one: HoldDef,
    /// Wielded in two.
    pub two: HoldDef,
    /// Ticks after it is taken in hand before it can shoot.
    pub ready_ticks: u16,
    /// Ticks to raise it into both hands.
    pub wield_ticks: u16,
    /// Extra ticks each step takes while it is wielded.
    pub wield_step_ticks: u16,
}

/// One size class's handling.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassHandling {
    /// The class.
    pub class: SizeClass,
    /// How its guns handle.
    pub handling: HandlingDef,
}

/// `handling.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandlingTable {
    /// One row per class, in class order.
    pub classes: Vec<ClassHandling>,
    /// How people nobody possesses aim and shoot.
    pub ai: AiAimDef,
    /// Who takes up which arms when the alarm goes.
    pub alarm: AlarmDef,
}

/// Taking up arms (`crate::game::defence`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlarmDef {
    /// The Combat level from which someone fights; the others shelter.
    pub fighter_level: u8,
    /// The guns they look for, the best first.
    pub guns: Vec<u16>,
    /// How many spare magazines or cells they take.
    pub magazines: u8,
    /// What they put on.
    pub armour: Vec<u16>,
}

/// How the combat AI aims and shoots (`crate::game::ai::combat`), so a
/// possessed person, aimed by the player, shoots far better: the gun and
/// the person are the same, the hand on the mouse is not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiAimDef {
    /// How far off the target the AI's aim may be, to either side, in
    /// hundredths of a degree: on top of the gun's own spread.
    pub aim_error: u32,
    /// The AI pulls the trigger at most once in this many ticks.
    pub shot_every: u16,
    /// How far the AI looks for someone to fight, in tiles.
    pub sight_tiles: u16,
    /// How close beside the line of fire a friend may be, in hundredths of
    /// a tile, before the AI holds its fire (more further out, by its aim).
    #[serde(default = "AiAimDef::friend_gap")]
    pub friend_gap: u32,
    /// The same for someone on neither side.
    #[serde(default = "AiAimDef::neutral_gap")]
    pub neutral_gap: u32,
    /// How far past the target someone is still at risk, in tiles.
    #[serde(default = "AiAimDef::beyond_tiles")]
    pub beyond_tiles: u16,
    /// With an enemy this close, in tiles, the AI may take the risk.
    #[serde(default = "AiAimDef::close_tiles")]
    pub close_tiles: u16,
    /// How often it does, in percent, with a friend at risk.
    #[serde(default = "AiAimDef::friend_risk_pct")]
    pub friend_risk_pct: u8,
    /// And with someone on neither side at risk.
    #[serde(default = "AiAimDef::neutral_risk_pct")]
    pub neutral_risk_pct: u8,
}

/// What a save from before these numbers (SAVE_VERSION 71) plays with.
impl AiAimDef {
    fn friend_gap() -> u32 {
        75
    }
    fn neutral_gap() -> u32 {
        40
    }
    fn beyond_tiles() -> u16 {
        3
    }
    fn close_tiles() -> u16 {
        2
    }
    fn friend_risk_pct() -> u8 {
        10
    }
    fn neutral_risk_pct() -> u8 {
        30
    }
}

/// What one gun changes of a [`HoldDef`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HoldChange {
    /// Spread with the gun still and settled.
    pub spread: Option<u32>,
    /// Spread each shot adds.
    pub recoil: Option<u32>,
    /// Added spread that fades each tick.
    pub recovery: Option<u32>,
    /// Spread a step adds.
    pub moving: Option<u32>,
}

/// What one gun changes of its class's [`HandlingDef`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HandlingChange {
    /// Held in one hand.
    pub one: HoldChange,
    /// Wielded in two.
    pub two: HoldChange,
    /// Ticks before it can shoot once in hand.
    pub ready_ticks: Option<u16>,
    /// Ticks to raise it into both hands.
    pub wield_ticks: Option<u16>,
    /// Extra ticks each step takes while it is wielded.
    pub wield_step_ticks: Option<u16>,
}

impl HoldChange {
    fn on(self, base: HoldDef) -> HoldDef {
        HoldDef {
            spread: self.spread.unwrap_or(base.spread),
            recoil: self.recoil.unwrap_or(base.recoil),
            recovery: self.recovery.unwrap_or(base.recovery),
            moving: self.moving.unwrap_or(base.moving),
        }
    }
}

impl HandlingChange {
    fn on(self, base: HandlingDef) -> HandlingDef {
        HandlingDef {
            one: self.one.on(base.one),
            two: self.two.on(base.two),
            ready_ticks: self.ready_ticks.unwrap_or(base.ready_ticks),
            wield_ticks: self.wield_ticks.unwrap_or(base.wield_ticks),
            wield_step_ticks: self.wield_step_ticks.unwrap_or(base.wield_step_ticks),
        }
    }
}

impl Defs {
    /// How a gun of kind `item` handles: its class's row with its own
    /// changes. `None` when it is not a gun.
    pub fn handling(&self, item: u16) -> Option<HandlingDef> {
        let gun = self.item(item)?.gun.as_ref()?;
        let class = self.size_class(item)?;
        let row = self.handling.classes.iter().find(|c| c.class == class)?;
        Some(gun.handling.on(row.handling))
    }

    /// Check `handling.ron` and every gun's changes: a row per class in
    /// order, spreads up to [`MAX_SPREAD`], and added spread that fades.
    pub(super) fn validate_handling(&self) -> Result<(), String> {
        let classes = self.handling.classes.iter().map(|c| c.class);
        if !classes.eq(SizeClass::ALL) {
            return Err("handling.ron: one row per class, Tiny to Huge, in order".to_string());
        }
        let rows = (self.handling.classes.iter())
            .map(|c| (format!("handling.ron: {}", c.class.name()), c.handling));
        let guns = self.items.iter().filter_map(|d| {
            let handling = self.handling(d.id)?;
            Some((format!("items.ron: {}", d.name), handling))
        });
        let ai = self.handling.ai;
        if ai.aim_error > MAX_SPREAD || ai.shot_every == 0 || ai.sight_tiles == 0 {
            return Err(format!(
                "handling.ron: ai: aim_error up to {MAX_SPREAD}, shot_every and sight_tiles above 0"
            ));
        }
        for (what, h) in rows.chain(guns) {
            for hold in [h.one, h.two] {
                if hold.spread > MAX_SPREAD {
                    return Err(format!("{what}: spread is over {MAX_SPREAD}"));
                }
                if hold.recovery == 0 {
                    return Err(format!("{what}: recovery must be above 0"));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PISTOL: u16 = 85;

    fn changed(change: HandlingChange) -> Defs {
        let mut defs = Defs::builtin().clone();
        let pistol = defs.items.iter_mut().find(|d| d.id == PISTOL).unwrap();
        pistol.gun.as_mut().unwrap().handling = change;
        defs
    }

    #[test]
    fn a_gun_takes_its_class_row_and_changes_parts_of_it() {
        let defs = changed(HandlingChange::default());
        let row = defs.handling.classes[1].handling;
        assert_eq!(defs.size_class(PISTOL), Some(SizeClass::Small));
        assert_eq!(defs.handling(PISTOL), Some(row));
        assert_eq!(defs.handling(1), None, "a wrench is no gun");

        // A small scoped gun: hopeless in one hand, as its class in two.
        let mut change = HandlingChange::default();
        change.one.spread = Some(4000);
        let scoped = changed(change).handling(PISTOL).unwrap();
        assert_eq!(scoped.one.spread, 4000);
        assert_eq!(scoped.one.recoil, row.one.recoil);
        assert_eq!(scoped.two, row.two);
    }

    #[test]
    fn a_gun_that_never_settles_or_a_missing_row_is_refused() {
        let mut change = HandlingChange::default();
        change.two.recovery = Some(0);
        assert!(changed(change).validate_handling().is_err());
        let mut change = HandlingChange::default();
        change.one.spread = Some(MAX_SPREAD + 1);
        assert!(changed(change).validate_handling().is_err());
        let mut defs = Defs::builtin().clone();
        defs.handling.classes.pop();
        assert!(defs.validate_handling().is_err());
    }
}
