//! What comes for the player, and how hard (`threats.ron`): all of it in one
//! file, since how hard the game is depends on these and nothing else.

use serde::{Deserialize, Serialize};

use super::{Defs, LootDef};

/// `threats.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreatsDef {
    /// Raids (`crate::game::raid`).
    pub raid: RaidDef,
    /// When the next one comes (`crate::game::raid`).
    pub menace: MenaceDef,
    /// Who holds a hostile outpost, and what is in it.
    pub outpost: OutpostDef,
    /// Micrometeoroids (`crate::game::meteoroids`).
    pub meteoroids: MeteoroidsDef,
}

/// Stones from space that hit the player's station.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeteoroidsDef {
    /// None before this tick of a game.
    pub calm_ticks: u32,
    /// Ticks from one shower to the next, (least, most).
    pub every_ticks: (u32, u32),
    /// How many stones are in one, (least, most).
    pub stones: (u16, u16),
    /// What each does to what it hits, (least, most).
    pub damage: (u32, u32),
    /// How long before they hit a sensor sees them, in ticks.
    pub warn_ticks: u32,
}

/// A hostile outpost.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutpostDef {
    /// How many hold it, (least, most).
    pub guards: (u16, u16),
    /// How many stacks are in its stores, (least, most).
    pub stacks: (u16, u16),
    /// What they may be.
    pub loot: Vec<LootDef>,
    /// How good the guns and armour among it are, (least, most) out of 1000.
    pub gear: (u16, u16),
    /// The same for a good find, and how often one is, in percent.
    pub fine_gear: (u16, u16),
    pub fine_percent: u8,
}

/// How raiders come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaidDef {
    /// How many come in one ship.
    pub people: u16,
    /// How far out their ship is first seen, in tiles.
    pub from_tiles: u16,
    /// How far it moves each tick, in 1/65536 tiles.
    pub speed: i64,
    /// Ticks they try to break in for at the most.
    pub breach_ticks: u16,
    /// How often they bring charges rather than a cutter, in percent.
    pub charge_percent: u8,
    /// How good what they carry is, (least, most) out of 1000.
    pub gear: (u16, u16),
    /// Ticks they stay aboard at the most.
    pub stay_ticks: u16,
    /// How many stacks a robber takes.
    pub loot_stacks: u8,
    /// How often they cross over in suits instead of docking, in percent.
    pub eva_board_percent: u8,
    /// How far off the hull their ship waits then, in tiles.
    pub eva_standoff_tiles: u16,
}

/// When raids come, from where and how many are in them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenaceDef {
    /// No raid sets out before this tick.
    pub calm_ticks: u32,
    /// Nothing brews for this long after one.
    pub rest_ticks: u32,
    /// How much menace makes a raid.
    pub needed: u32,
    /// At what percent of its pace it grows with only far outposts left.
    pub far_percent: u32,
    /// How much of it each minute brings by itself.
    pub each_minute: u32,
    /// Credits of what the player owns that add one more a minute.
    pub wealth_per_point: u32,
    /// Percent of what an outpost hears of a ping that is added.
    pub per_ping: u32,
    /// How many come, the least and the most.
    pub people: (u16, u16),
    /// Credits of what the player owns that bring one more of them.
    pub wealth_per_raider: u32,
    /// An outpost that heard this much is annoyed, and kills.
    pub annoyed_at: u32,
    /// How often it does, in percent.
    pub kill_percent: u32,
    /// What beating its raid adds to what it heard.
    pub grudge: u32,
    /// How long they are on their way across the system.
    pub travel_ticks: u32,
}

impl Defs {
    /// `threats.ron` makes sense.
    pub(super) fn validate_threats(&self) -> Result<(), String> {
        let raid = &self.threats.raid;
        if raid.people == 0 || raid.people > crate::game::raid::MOST || raid.speed <= 0 {
            return Err("threats.ron: raid: people from 1 to 7, speed above 0".into());
        }
        if raid.eva_board_percent > 100 || !(4..=raid.from_tiles).contains(&raid.eva_standoff_tiles)
        {
            return Err("threats.ron: raid: eva_board_percent at most 100, \
                 eva_standoff_tiles from 4 to from_tiles"
                .into());
        }
        let grades = |(least, most): (u16, u16)| least <= most && most <= 1000;
        if raid.breach_ticks == 0 || raid.charge_percent > 100 || !grades(raid.gear) {
            return Err(
                "threats.ron: raid: breach_ticks above 0, charge_percent at most \
                 100, gear (least, most) up to 1000"
                    .into(),
            );
        }
        let menace = &self.threats.menace;
        let (least, most) = menace.people;
        if least == 0 || least > most || most > crate::game::raid::MOST {
            return Err("threats.ron: menace: people from 1 to 7, the least first".into());
        }
        if menace.needed == 0 || menace.wealth_per_point == 0 || menace.wealth_per_raider == 0 {
            return Err("threats.ron: menace: needed and wealth_per_... above 0".into());
        }
        let stones = &self.threats.meteoroids;
        let long = 0 < stones.every_ticks.0 && stones.every_ticks.0 <= stones.every_ticks.1;
        let some = 0 < stones.stones.0 && stones.stones.0 <= stones.stones.1;
        if !long || !some || stones.damage.0 > stones.damage.1 || stones.warn_ticks == 0 {
            return Err(
                "threats.ron: meteoroids: every_ticks, stones and warn_ticks \
                 above 0, the least first"
                    .into(),
            );
        }
        let outpost = &self.threats.outpost;
        let ordered = |(least, most): (u16, u16)| 0 < least && least <= most;
        let fine = |l: &LootDef| {
            l.weight > 0 && ordered(l.count) && self.items.iter().any(|i| i.id == l.item)
        };
        if !ordered(outpost.guards)
            || !ordered(outpost.stacks)
            || outpost.loot.is_empty()
            || !outpost.loot.iter().all(fine)
        {
            return Err("threats.ron: outpost: (least, most), and loot that there is".into());
        }
        if !grades(outpost.gear) || !grades(outpost.fine_gear) || outpost.fine_percent > 100 {
            return Err(
                "threats.ron: outpost: gear (least, most) up to 1000, fine_percent \
                 at most 100"
                    .into(),
            );
        }
        Ok(())
    }
}
