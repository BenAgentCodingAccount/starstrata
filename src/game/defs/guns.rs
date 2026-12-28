//! Guns and what feeds them (`items.ron`'s `gun` and `clip`,
//! `docs/design/projectiles.md`, decision 14).

use serde::{Deserialize, Serialize};

use super::{Defs, ItemDef};
use crate::game::attack::Attack;
use crate::game::medical::{sever::Sever, DamageKind};

/// What makes an item a gun.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GunDef {
    /// What it shoots from.
    pub feed: GunFeed,
    /// What it changes of how its size class handles (`handling.ron`).
    /// Default: nothing.
    #[serde(default)]
    pub handling: super::HandlingChange,
    /// It cuts what is right in front of it and shoots nothing: each round
    /// is a bite of `shot` out of the tile beside, or a blow of its `melee`
    /// to whoever stands there ([`crate::game::breach::cut`]). Default: a gun.
    #[serde(default)]
    pub cutter: bool,
    /// Fewest ticks from one shot to the next.
    pub shot_ticks: u16,
    /// What it shoots.
    pub shot: ShotDef,
    /// How many of them leave at once for one round. Default 1.
    #[serde(default = "one")]
    pub pellets: u8,
    /// How far apart they scatter to either side, in hundredths of a
    /// degree, besides the gun's own spread. Default 0.
    #[serde(default)]
    pub pellet_spread: u32,
}

fn one() -> u8 {
    1
}

/// One shot, from the muzzle to what it hits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotDef {
    /// How far it flies each tick, in hundredths of a tile.
    pub speed: u32,
    /// How far it flies in all, in tiles.
    pub range: u16,
    /// Damage of a hit, in whole points. Default 0.
    #[serde(default)]
    pub damage: u32,
    /// What kind of damage.
    pub kind: DamageKind,
    /// Percent its damage counts for against structures. Default 100.
    #[serde(default = "plain")]
    pub demolition_pct: u32,
    /// Ticks whoever it hits stands still before their next step. Default
    /// 0.
    #[serde(default)]
    pub stagger_ticks: u16,
    /// Whether it can take a badly hurt limb off, and up to how many tiles
    /// away. Default: never.
    #[serde(default)]
    pub severs: Option<(Sever, u16)>,
    /// The item it is, left where it comes to rest (a foam dart). Default:
    /// nothing.
    #[serde(default)]
    pub drops: Option<u16>,
    /// The item each shot leaves at the shooter's feet. Default: nothing.
    #[serde(default)]
    pub casing: Option<u16>,
}

fn plain() -> u32 {
    100
}

impl ShotDef {
    /// What it does to what it hits.
    pub fn attack(&self) -> Attack {
        Attack {
            damage: self.damage,
            kind: self.kind,
            demolition_pct: self.demolition_pct,
            sever: self.severs.map(|(sever, _)| sever),
        }
    }
}

/// Where a gun's shots come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GunFeed {
    /// A magazine or power cell of kind `item` (an item with a `clip`)
    /// that goes in whole.
    Clip {
        /// The magazine's or cell's kind.
        item: u16,
    },
    /// Rounds of kind `item` loaded into the gun itself, up to `holds`.
    Loose {
        /// The round's kind.
        item: u16,
        /// Most it holds.
        holds: u32,
    },
    /// Its own charge, which nothing loads and which comes back by itself.
    Own {
        /// Most shots it holds.
        holds: u32,
        /// Ticks for each shot to come back.
        recharge_ticks: u32,
    },
}

impl GunFeed {
    /// The item kind that loads it, if one does.
    pub fn item(self) -> Option<u16> {
        match self {
            GunFeed::Clip { item } | GunFeed::Loose { item, .. } => Some(item),
            GunFeed::Own { .. } => None,
        }
    }
}

/// What makes an item a magazine or a power cell. One is made full.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipDef {
    /// Most rounds (or shots' worth of charge) it holds.
    pub holds: u32,
    /// The round it holds, loaded by hand. Default: none, a power cell.
    #[serde(default)]
    pub round: Option<u16>,
}

impl Defs {
    /// The magazine or cell that feeds gun `gun`, if one does.
    pub fn clip_of(&self, gun: &GunDef) -> Option<&ClipDef> {
        match gun.feed {
            GunFeed::Clip { item } => self.item(item)?.clip.as_ref(),
            GunFeed::Loose { .. } | GunFeed::Own { .. } => None,
        }
    }

    /// Check every gun, magazine and cell: one to a stack, holding
    /// something, fed by what can feed it.
    pub(super) fn validate_guns(&self) -> Result<(), String> {
        for def in &self.items {
            if let Some(fault) = self.gun_fault(def) {
                return Err(format!("items.ron: {} {fault}", def.name));
            }
        }
        Ok(())
    }

    fn gun_fault(&self, def: &ItemDef) -> Option<&'static str> {
        if (def.gun.is_some() || def.clip.is_some()) && def.max_stack != 1 {
            return Some("(a gun, magazine or cell) needs max_stack 1");
        }
        if def.gun.is_some() && def.clip.is_some() {
            return Some("is both a gun and a magazine");
        }
        if let Some(clip) = &def.clip {
            if clip.holds == 0 {
                return Some("clip must hold something");
            }
            if clip.round.is_some_and(|r| self.item(r).is_none()) {
                return Some("clip holds an unknown round");
            }
        }
        let gun = def.gun.as_ref()?;
        if gun.shot_ticks == 0 || gun.shot.speed == 0 || gun.shot.range == 0 {
            return Some("gun needs shot_ticks, a speed and a range");
        }
        if gun.pellets == 0 {
            return Some("gun needs a pellet to shoot");
        }
        let left = [gun.shot.drops, gun.shot.casing];
        if left.into_iter().flatten().any(|i| self.item(i).is_none()) {
            return Some("shot leaves an unknown item");
        }
        match gun.feed {
            GunFeed::Clip { item } if self.item(item)?.clip.is_none() => {
                Some("gun is fed by an item with no clip")
            }
            GunFeed::Loose { holds: 0, .. } | GunFeed::Own { holds: 0, .. } => {
                Some("gun must hold something")
            }
            GunFeed::Own {
                recharge_ticks: 0, ..
            } => Some("gun needs recharge_ticks"),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, change: impl FnOnce(&mut ItemDef)) -> Result<(), String> {
        let mut defs = Defs::builtin().clone();
        let def = defs.items.iter_mut().find(|d| d.name == name).unwrap();
        change(def);
        defs.validate_guns()
    }

    #[test]
    fn bad_guns_and_clips_are_refused() {
        assert!(check("Pistol", |_| ()).is_ok());
        assert!(check("Pistol", |d| d.max_stack = 2).is_err());
        let fed_by = |item| GunFeed::Clip { item };
        assert!(check("Pistol", |d| d.gun.as_mut().unwrap().feed = fed_by(1)).is_err());
        assert!(check("Shotgun", |d| d.gun.as_mut().unwrap().pellets = 0).is_err());
        let own = |holds, recharge_ticks| GunFeed::Own {
            holds,
            recharge_ticks,
        };
        for (feed, good) in [(own(5, 5), true), (own(0, 5), false), (own(5, 0), false)] {
            let fed = check("Pistol", |d| d.gun.as_mut().unwrap().feed = feed);
            assert_eq!(fed.is_ok(), good, "{feed:?}");
        }
        let clip = |holds, round| Some(ClipDef { holds, round });
        assert!(check("Pistol", |d| d.clip = clip(5, None)).is_err());
        assert!(check("Pistol Magazine", |d| d.clip = clip(0, None)).is_err());
        assert!(check("Pistol Magazine", |d| d.clip = clip(5, Some(9999))).is_err());
    }
}
