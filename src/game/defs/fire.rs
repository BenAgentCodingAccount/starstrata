//! Fire: what of an item kind burns and blows up (`items.ron` `burns`,
//! `explodes`), and the rules of fire (`fire.ron`). The burning itself
//! is `crate::game::fire`.

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::atmosphere::ROOM_TEMPERATURE;

/// How an item kind burns. Temperatures are in hundredths of a kelvin,
/// as the air's are (20 °C is 29_315).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BurnDef {
    /// The air temperature on its tile at which it catches fire.
    pub ignite_temp: u32,
    /// Ticks it burns before it is gone (a stack burns as one).
    pub burn_ticks: u16,
    /// Heat it gives its tile each tick it burns: how much it would warm
    /// a tile of standard air, in hundredths of a kelvin.
    pub heat: u32,
    /// Oxygen it burns each tick, into as much carbon dioxide, in the
    /// atmosphere's units (a tile of standard air holds 210_000).
    pub oxygen: u32,
}

/// How an item kind blows up when it has burnt through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplosionDef {
    /// Tiles from the middle it reaches (no farther than
    /// [`MAX_BLAST_RADIUS`]).
    pub radius: u16,
    /// Damage at the middle, falling off to a share at the edge: brute to
    /// tiles, half brute and half burn to people.
    pub damage: u32,
    /// Percent its damage counts for against structures.
    pub demolition_pct: u32,
    /// Heat it gives the middle tile, as [`BurnDef::heat`].
    pub heat: u32,
}

/// The lowest `ignite_temp`: 10 K above room temperature, so nothing
/// catches in air the hull has settled (within a fraction of a kelvin of
/// room temperature; `crate::game::atmosphere`'s cooling), which the fire
/// system skips.
pub const MIN_IGNITE_TEMP: u32 = ROOM_TEMPERATURE + 1_000;

/// The farthest a blast reaches, in tiles.
pub const MAX_BLAST_RADIUS: u16 = 8;

/// The rules of fire (`fire.ron`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FireDef {
    /// The least partial pressure of oxygen, in pascals, a fire catches
    /// and keeps burning in (standard air has 21_278). A pressure, not an
    /// amount, since hot air is thin: a burning tile holds less of every
    /// gas than its cool neighbours at the same pressure.
    pub min_oxygen_pa: u32,
    /// How often fire may spread, in ticks.
    pub spread_every: u16,
    /// How many tiles off it reaches.
    pub spread_reach: u8,
    /// The chance each time, in percent, of what burns on the next tile
    /// catching; less by the square of the distance.
    pub spread_pct: u32,
    /// The chance that a shot that burns sets light to what it hits.
    pub shot_pct: u32,
    /// The chance that a powered machine throws sparks that burn when it
    /// breaks.
    pub breakdown_pct: u32,
    /// How what sparks lit burns, on a bare floor.
    pub sparks: BurnDef,
    /// What puts fires out.
    pub extinguisher: ExtinguisherDef,
}

/// Fire extinguishers (`fire.ron` `extinguisher`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtinguisherDef {
    /// The item kind.
    pub item: u16,
    /// How many tiles off it sprays.
    pub reach: u8,
    /// How much of the air's heat over room temperature a spray takes from
    /// the tiles it wets, in percent.
    pub cool_pct: u32,
    /// Ticks between two sprays of crew.
    pub spray_every: u16,
    /// One of the crew goes for every so many burning tiles.
    pub fires_each: u8,
}

impl Defs {
    /// How item kind `id` burns, if it does.
    pub fn burns(&self, id: u16) -> Option<BurnDef> {
        self.item(id).and_then(|d| d.burns)
    }

    /// How item kind `id` blows up, if it does.
    pub fn explodes(&self, id: u16) -> Option<ExplosionDef> {
        self.item(id).and_then(|d| d.explodes)
    }

    /// Check fire: what burns catches above room temperature and burns a
    /// while; only what burns blows up, within [`MAX_BLAST_RADIUS`].
    pub(super) fn validate_fire(&self) -> Result<(), String> {
        let fire = &self.fire;
        if fire.spread_every == 0 || fire.sparks.burn_ticks == 0 || fire.spread_reach > 5 {
            return Err(
                "fire.ron: spread_every and sparks' burn_ticks above 0, spread_reach at most 5"
                    .into(),
            );
        }
        let ext = fire.extinguisher;
        if self.item(ext.item).is_none()
            || ext.reach == 0
            || ext.spray_every == 0
            || ext.fires_each == 0
        {
            return Err("fire.ron: extinguisher: an item kind, and reach, spray_every and fires_each above 0".into());
        }
        for tile in &self.tiles {
            let ok = |b: super::BurnDef| b.ignite_temp >= MIN_IGNITE_TEMP && b.burn_ticks > 0;
            if !tile.burns.is_none_or(ok) {
                return Err(format!(
                    "tiles.ron: {}: burns: ignite_temp at least {MIN_IGNITE_TEMP} and burn_ticks above 0",
                    tile.name
                ));
            }
        }
        for item in &self.items {
            let name = &item.name;
            if let Some(b) = item.burns {
                if b.ignite_temp < MIN_IGNITE_TEMP || b.burn_ticks == 0 {
                    return Err(format!(
                        "items.ron: {name}: burns: ignite_temp at least {MIN_IGNITE_TEMP} and burn_ticks above 0"
                    ));
                }
            }
            if let Some(e) = item.explodes {
                if item.burns.is_none() {
                    return Err(format!("items.ron: {name}: explodes, so it must burn"));
                }
                if e.radius == 0 || e.radius > MAX_BLAST_RADIUS || e.damage == 0 {
                    return Err(format!(
                        "items.ron: {name}: explodes: radius 1 to {MAX_BLAST_RADIUS}, damage above 0"
                    ));
                }
            }
        }
        Ok(())
    }
}
