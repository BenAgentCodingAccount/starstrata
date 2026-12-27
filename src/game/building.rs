//! What things that are built are made of, and what that does.
//!
//! A cost names item kinds ([`SiteAction::cost`]); its plating
//! (`crafting.ron` `building`) can be any metal that will do, and a grade of
//! it. What was used is kept with the thing as its [`MadeOf`]: a tile's by
//! place and layer ([`crate::game::world::TileMap::made`]), an object's and a
//! building site's on its entity. Only what is not just the plain kind is
//! kept, so what stood there from the start costs nothing to remember.
//!
//! The metal says how strong the thing is, how it stands fire and what it
//! weighs ([`Make`]); what comes back when it is taken down is what went in.
//!
//! [`SiteAction::cost`]: crate::game::construction::SiteAction::cost

use std::collections::BTreeMap;

use bevy_ecs::component::Component;
use serde::{Deserialize, Serialize};

use crate::game::construction::SiteAction;
use crate::game::crafting::grade::{grade_of, NORMAL};
use crate::game::crafting::parts::machine_built;
use crate::game::crafting::{ItemVariants, Ware};
use crate::game::defs::{BurnDef, Defs, Prop, RecipeSlot, Takes, Toughness, PLAIN};
use crate::game::fabricator::Pick;
use crate::game::medical::DamageKind;
use crate::game::world::{TileKind, TileMap};

/// So many of each thing.
pub type Wares = Vec<(Ware, u16)>;

/// What something was built from where that is not just the plain kind its
/// cost names. Saved.
#[derive(Component, Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MadeOf {
    /// By the kind the cost names.
    of: BTreeMap<u16, Ware>,
    /// How good the plating is.
    grade: u8,
}

impl MadeOf {
    /// Built from `all`: for each kind a cost names, what was used.
    pub fn new(
        defs: &Defs,
        variants: &ItemVariants,
        all: impl IntoIterator<Item = (u16, Ware)>,
    ) -> Self {
        let mut of: BTreeMap<u16, Ware> = all.into_iter().collect();
        of.retain(|&kind, ware| *ware != Ware::from(kind));
        let plate = of.get(&defs.crafting.building.plate);
        Self {
            grade: plate.map_or(NORMAL, |w| grade_of(variants, w.variant)),
            of,
        }
    }

    /// Whether there is nothing to tell of it.
    pub fn is_plain(&self) -> bool {
        self.of.is_empty()
    }

    /// What was used for what a cost calls `kind`.
    pub fn ware(&self, kind: u16) -> Ware {
        self.of.get(&kind).copied().unwrap_or(kind.into())
    }

    /// `cost` as it was paid.
    pub fn wares(&self, cost: &[(u16, u16)]) -> Wares {
        cost.iter().map(|&(kind, n)| (self.ware(kind), n)).collect()
    }

    /// Its metal and how good that is.
    pub fn plating(&self, defs: &Defs) -> (u16, u8) {
        (self.ware(defs.crafting.building.plate).item, self.grade)
    }

    /// Whether it can be, for loading a save.
    pub(crate) fn is_valid(&self, defs: &Defs, variants: &ItemVariants) -> bool {
        let plate = defs.crafting.building.plate;
        let fine = |(&kind, ware): (&u16, &Ware)| {
            let same = kind == ware.item || (kind == plate && defs.is_plating(ware.item));
            same && *ware != Ware::from(kind) && variants.fits(ware.item, ware.variant)
        };
        !self.is_plain() && self.of.iter().all(fine)
    }
}

/// `cost` as `made` says it was paid; just as it is for something plain.
pub fn paid(made: Option<&MadeOf>, cost: &[(u16, u16)]) -> Wares {
    match made {
        Some(made) => made.wares(cost),
        None => plain(cost),
    }
}

/// `cost` in the plain kinds it names.
pub fn plain(cost: &[(u16, u16)]) -> Wares {
    cost.iter().map(|&(kind, n)| (kind.into(), n)).collect()
}

/// How a thing's metal compares to plain plating, each in 1/1000 of that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Make {
    /// How much it takes to break.
    pub strength: u32,
    /// How well it stands fire.
    pub heat: u32,
    pub weight: u32,
}

impl Make {
    pub const PLAIN: Self = Self {
        strength: PLAIN,
        heat: PLAIN,
        weight: PLAIN,
    };

    /// `toughness` of plain plating in this. What of a fire gets through it
    /// is less the more it stands.
    pub fn toughness(self, toughness: &Toughness) -> Toughness {
        let mut own = toughness.clone();
        own.integrity = scaled(own.integrity, self.strength).max(1);
        if self.heat != PLAIN {
            let kept = toughness.resist_pct(DamageKind::Burn).min(100);
            let through = (100 - kept) * PLAIN / self.heat.max(1);
            own.resist.retain(|(kind, _)| *kind != DamageKind::Burn);
            own.resist.push((DamageKind::Burn, 100 - through.min(100)));
        }
        own
    }

    /// How what burns like `burns` in plain plating does in this.
    pub fn burns(self, burns: BurnDef) -> BurnDef {
        let ticks = scaled(u32::from(burns.burn_ticks), self.heat);
        BurnDef {
            burn_ticks: u16::try_from(ticks).unwrap_or(u16::MAX).max(1),
            ignite_temp: scaled(burns.ignite_temp, self.heat),
            ..burns
        }
    }
}

fn scaled(n: u32, by: u32) -> u32 {
    let all = u64::from(n) * u64::from(by) / u64::from(PLAIN);
    u32::try_from(all).unwrap_or(u32::MAX)
}

/// Something to be chosen for what is built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// The kind its cost names, or the kind of component.
    pub of: u16,
    pub slot: RecipeSlot,
    /// Whether it is a component of a machine.
    pub part: bool,
}

impl Defs {
    /// Whether plating can be of item kind `item`.
    pub fn is_plating(&self, item: u16) -> bool {
        let slot = self.plating_slot(1);
        self.slot_refuses(&slot, item).is_none()
    }

    fn plating_slot(&self, count: u16) -> RecipeSlot {
        let building = &self.crafting.building;
        RecipeSlot {
            name: building.name.clone(),
            takes: Takes::Fits(building.takes.clone()),
            count,
        }
    }

    /// How metal `item` of `grade` compares to plain plating.
    pub fn metal_make(&self, (item, grade): (u16, u8)) -> Make {
        let plate = self.crafting.building.plate;
        if (item, grade) == (plate, NORMAL) {
            return Make::PLAIN;
        }
        let has = |item, prop| {
            let material = self.crafting.material(item);
            u32::from(material.and_then(|m| m.props.get(prop)).unwrap_or(0))
        };
        let than = |prop| has(item, prop) * PLAIN / has(plate, prop).max(1);
        let lift = self.crafting.lift(grade);
        Make {
            strength: scaled(than(Prop::Hardness), lift),
            heat: scaled(than(Prop::MeltingPoint), lift),
            weight: than(Prop::Density),
        }
    }

    /// How what `made` says compares to plain plating.
    pub fn make(&self, made: Option<&MadeOf>) -> Make {
        made.map_or(Make::PLAIN, |m| self.metal_make(m.plating(self)))
    }

    /// How tough the tile at `(x, y)` is, of its material and metal.
    pub fn toughness_at(&self, map: &TileMap, x: u16, y: u16) -> Option<Toughness> {
        let own = self.toughness_of(map.tile(x, y)?, map.material(x, y))?;
        Some(self.make(map.made_top(x, y)).toughness(own))
    }

    /// All that goes into what `action` builds. A repair takes just what the
    /// thing is made of, so there is nothing to ask.
    pub fn build_asks(&self, action: SiteAction) -> Vec<Ask> {
        let plate = self.crafting.building.plate;
        let mends = matches!(action, SiteAction::Repair(_) | SiteAction::RepairObject(_));
        let exact = |item, count| RecipeSlot {
            name: String::new(),
            takes: Takes::Item(item),
            count,
        };
        let cost = action.cost(self);
        let mut all: Vec<Ask> = (cost.iter())
            .map(|&(of, count)| Ask {
                of,
                slot: match of == plate && !mends {
                    true => self.plating_slot(count),
                    false => exact(of, count),
                },
                part: false,
            })
            .collect();
        let machine = machine_built(self, action);
        all.extend(machine.iter().flat_map(|m| &m.parts).map(|&of| Ask {
            of,
            slot: exact(of, 1),
            part: true,
        }));
        all
    }
}

/// What was chosen for each thing something asks for, in the order of
/// [`Defs::build_asks`]; at most [`Picks::MOST`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Picks([Option<Pick>; Picks::MOST]);

impl Picks {
    pub const MOST: usize = 12;

    pub fn to_vec(self) -> Vec<Pick> {
        self.0.into_iter().flatten().collect()
    }
}

impl FromIterator<Pick> for Picks {
    fn from_iter<T: IntoIterator<Item = Pick>>(all: T) -> Self {
        let mut all = all.into_iter();
        Self(std::array::from_fn(|_| all.next()))
    }
}

/// The parts of a tile that are each built of something of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Layer {
    Subfloor,
    Floor,
    /// What stands on the floor.
    Top,
    /// Laid on the subfloor.
    Laid(crate::game::world::SubfloorKind),
    /// Hanging on this side of the wall there.
    On(crate::game::world::Heading),
}

impl Layer {
    /// What a tile of `kind` is on top; `None` for one nobody built.
    pub fn of(kind: TileKind) -> Option<Self> {
        match kind {
            TileKind::Ground | TileKind::Space | TileKind::Open => None,
            TileKind::Subfloor => Some(Self::Subfloor),
            TileKind::Floor => Some(Self::Floor),
            _ => Some(Self::Top),
        }
    }
}

#[cfg(test)]
mod tests;
