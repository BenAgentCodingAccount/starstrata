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
    /// Ticks they take to cut through a wall.
    pub cut_ticks: u16,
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
        let menace = &self.threats.menace;
        let (least, most) = menace.people;
        if least == 0 || least > most || most > crate::game::raid::MOST {
            return Err("threats.ron: menace: people from 1 to 7, the least first".into());
        }
        if menace.needed == 0 || menace.wealth_per_point == 0 || menace.wealth_per_raider == 0 {
            return Err("threats.ron: menace: needed and wealth_per_... above 0".into());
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
        Ok(())
    }
}
