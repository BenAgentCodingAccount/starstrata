//! What there is to choose before something is built: its slots, what could go
//! into each, and what that would make of it
//! ([`crate::game::building`]).

use std::collections::BTreeMap;

use super::choices::{columns, Choices, Column};
use crate::game::blueprint::{affords, Need};
use crate::game::building::{Ask, MadeOf, Make};
use crate::game::construction::SiteAction;
use crate::game::crafting::parts::{effects_of, machine_built, InstalledPart, InstalledParts};
use crate::game::crafting::{ItemVariants, Ware};
use crate::game::defs::{Defs, FormulaInput, Prop, RecipeSlot, Stat, Toughness, PLAIN};
use crate::game::engine::GameEngine;
use crate::game::fabricator::{goodness, Owned, Pick};
use crate::game::world::{Position, TileKind};

/// One thing something takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildSlot {
    pub name: String,
    /// What it takes: "hardness 25 or more", or a thing by name.
    pub asks: String,
    pub count: u16,
    /// Whether it makes a difference which of what fits goes in.
    pub which: bool,
    /// Whether it is a component, and not a material.
    pub part: bool,
}

/// One thing that what goes in changes about what is built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub name: String,
    /// How much it is, where that is a number anyone knows it by.
    pub value: Option<u32>,
    /// Next to the plain thing, in 1/1000 of that.
    pub than_plain: u32,
    /// Whether more of it is the better.
    pub more: bool,
}

/// How tough what `action` builds is of plain steel, if it stands for itself.
fn toughness(defs: &Defs, action: SiteAction) -> Option<&Toughness> {
    match action {
        SiteAction::Build(s) => defs.tile(defs.structure(s).becomes).toughness.as_ref(),
        SiteAction::BuildMaterial(id) => {
            let made = defs.material(id)?;
            defs.toughness_of(made.of, Some(id))
        }
        _ => None,
    }
}

/// The tile `action` builds.
fn becomes(defs: &Defs, action: SiteAction) -> Option<TileKind> {
    match action {
        SiteAction::Build(s) => Some(defs.structure(s).becomes),
        SiteAction::BuildMaterial(id) => defs.material(id).map(|m| m.of),
        _ => None,
    }
}

/// Whether more of `stat` is the better.
fn is_good(stat: Stat) -> bool {
    use Stat as S;
    !matches!(
        stat,
        S::PowerDraw
            | S::PowerDrawMult
            | S::WasteOutputMult
            | S::FaultChanceMult
            | S::FuelBurnMult
            | S::SpreadMult
            | S::Mass
    )
}

impl GameEngine {
    /// What `action` takes, one for each of [`Defs::build_asks`].
    pub fn build_slots(&self, action: SiteAction) -> Vec<BuildSlot> {
        let defs = self.defs();
        let slot = |ask: &Ask| BuildSlot {
            name: defs.slot_name(&ask.slot).to_string(),
            asks: defs.slot_asks(&ask.slot),
            count: ask.slot.count,
            which: defs.slot_asks_which(&ask.slot),
            part: ask.part,
        };
        defs.build_asks(action).iter().map(slot).collect()
    }

    /// Whether there is anything to choose for `action`.
    pub fn asks_materials(&self, action: SiteAction) -> bool {
        let defs = self.defs();
        let asks = defs.build_asks(action);
        asks.iter().any(|a| defs.slot_asks_which(&a.slot))
    }

    /// What `action` is made of unless told otherwise: plain steel while
    /// there is enough, else the metal there is the most of, and the best
    /// components.
    pub fn build_picks(&self, action: SiteAction) -> Vec<Pick> {
        let (defs, variants) = (self.defs(), self.ecs.resource::<ItemVariants>());
        let owned = Owned::now(&self.ecs, self.grids());
        let usual = |ask: &Ask| {
            if !defs.slot_asks_which(&ask.slot) {
                return Pick::Any(ask.of);
            }
            let plain = Ware::from(ask.of);
            let kinds = defs.slot_kinds(&ask.slot);
            let free = kinds.iter().flat_map(|&kind| owned.free_of(kind));
            let enough = free.filter(|&(_, n)| n >= u32::from(ask.slot.count));
            let best = enough.max_by_key(|&(w, n)| match ask.part {
                true => (goodness(variants, w), n),
                false => (u32::from(w == plain), n),
            });
            Pick::This(best.map_or(plain, |(w, _)| w))
        };
        defs.build_asks(action).iter().map(usual).collect()
    }

    /// Everything there is for slot `i` of `action` built at `at`.
    pub fn build_choices(&self, at: Position, action: SiteAction, i: usize) -> Option<Choices> {
        let defs = self.defs();
        let asks = defs.build_asks(action);
        let ask = asks.get(i)?;
        let shown = match ask.part {
            true => {
                let slots: Vec<RecipeSlot> = asks.iter().map(|a| a.slot.clone()).collect();
                let effects = machine_built(defs, action).map_or(&[][..], |m| &m.effects);
                columns(defs, &slots, i, &[], effects)
            }
            false => {
                let of = |prop, more| Column {
                    of: FormulaInput::Has(prop),
                    more: Some(more),
                };
                vec![
                    of(Prop::Hardness, true),
                    of(Prop::MeltingPoint, true),
                    of(Prop::Density, false),
                ]
            }
        };
        let mut all = self.slot_choices(at, &ask.slot, shown);
        let own = self.set_aside_at(at);
        for row in &mut all.rows {
            row.have += own.get(&row.ware).copied().unwrap_or(0);
        }
        Some(all)
    }

    /// What is set aside for the plan at `at`: that itself can have it.
    fn set_aside_at(&self, at: Position) -> BTreeMap<Ware, u32> {
        let mut all = BTreeMap::new();
        let plan = self.plan_at(at).map(|(_, plan)| &plan.needs);
        for need in plan.into_iter().flatten() {
            if let Pick::This(ware) = need.pick {
                *all.entry(ware).or_default() += u32::from(need.count);
            }
        }
        all
    }

    /// How many there are of each of `picks` to build with at `at`.
    pub fn build_stock(&self, at: Position, picks: &[Pick]) -> Vec<u32> {
        let owned = Owned::now(&self.ecs, self.grids());
        let own = self.set_aside_at(at);
        let have = |pick: &Pick| {
            let free = owned.free_of(pick.item());
            let of = |w: &Ware| pick.takes(*w);
            let free: u32 = free.filter(|(w, _)| of(w)).map(|(_, n)| n).sum();
            free + own
                .iter()
                .filter(|(w, _)| of(w))
                .map(|(_, n)| n)
                .sum::<u32>()
        };
        picks.iter().map(have).collect()
    }

    /// What `action` built of `picks` comes to.
    pub fn build_outcomes(&self, action: SiteAction, picks: &[Pick]) -> Vec<Outcome> {
        let (defs, variants) = (self.defs(), self.ecs.resource::<ItemVariants>());
        let asks = defs.build_asks(action);
        let ware = |pick: &Pick| match *pick {
            Pick::This(ware) => ware,
            Pick::Any(kind) => kind.into(),
        };
        let used = || asks.iter().zip(picks).map(|(ask, p)| (ask, ware(p)));
        let materials = used().filter(|(ask, _)| !ask.part);
        let made = MadeOf::new(defs, variants, materials.map(|(ask, w)| (ask.of, w)));
        let make = match asks.iter().any(|a| !a.part && a.slot.exact().is_none()) {
            true => defs.make(Some(&made)),
            false => Make::PLAIN,
        };
        let mut out = Vec::new();
        let mut say = |name: &str, value, than_plain, more| {
            out.push(Outcome {
                name: name.into(),
                value,
                than_plain,
                more,
            });
        };
        if let Some(plain) = toughness(defs, action) {
            let integrity = make.toughness(plain).integrity;
            say("Strength", Some(integrity), make.strength, true);
        }
        if becomes(defs, action).is_some() {
            say("Stands heat", None, make.heat, true);
            say("Weight on a ship", None, make.weight, false);
        }
        if let Some(machine) = machine_built(defs, action) {
            let parts = used().filter(|(ask, _)| ask.part);
            let parts = parts.map(|(_, w)| InstalledPart {
                item: w.item,
                variant: w.variant,
            });
            let parts = InstalledParts(parts.collect());
            for (stat, m) in effects_of(machine, variants, Some(&parts)) {
                say(stat.name(), None, m.max(0) as u32, is_good(stat));
            }
        }
        out
    }

    /// Whether the possessed person carries all of `picks` for `action`.
    pub fn carries_picks(&self, action: SiteAction, picks: &[Pick]) -> bool {
        let asks = self.defs().build_asks(action);
        let need = |(ask, &pick): (&Ask, &Pick)| Need {
            of: ask.of,
            pick,
            count: ask.slot.count,
            part: ask.part,
            coming: false,
        };
        let needs: Vec<Need> = asks.iter().zip(picks).map(need).collect();
        self.player()
            .is_some_and(|who| affords(&self.ecs, who, &needs))
    }

    /// What is planned at `at`, and what each thing it takes is to be of.
    pub fn plan_picks(&self, at: Position) -> Option<(SiteAction, Vec<Pick>)> {
        let (_, plan) = self.plan_at(at)?;
        let picks = plan.needs.iter().map(|n| n.pick);
        Some((plan.action, picks.collect()))
    }
}

impl Outcome {
    /// "+20%", or nothing where it is as plain.
    pub fn change(&self) -> Option<String> {
        let change = i64::from(self.than_plain) - i64::from(PLAIN);
        let pct = (change as f64 / 10.0).round() as i64;
        (pct != 0).then(|| format!("{pct:+}%"))
    }

    /// Whether it is better than plain, or worse; `None` for alike.
    pub fn is_better(&self) -> Option<bool> {
        (self.than_plain != PLAIN).then_some((self.than_plain > PLAIN) == self.more)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::construction::Structure;

    const STEEL: u16 = 4;
    const TITANIUM: u16 = 99;
    const WALL: SiteAction = SiteAction::Build(Structure::Wall);

    #[test]
    fn a_wall_is_of_steel_until_it_runs_out() {
        let mut engine = GameEngine::new_demo_scene();
        assert!(engine.asks_materials(WALL));
        assert_eq!(engine.build_picks(WALL), [Pick::This(STEEL.into())]);
        let steel: Vec<_> = crate::game::read::with::<crate::game::world::Item>(&engine.ecs)
            .filter(|(_, i)| i.item_type_id == STEEL)
            .map(|(e, _)| e.id())
            .collect();
        for stack in steel {
            engine
                .ecs
                .entity_mut(stack)
                .remove::<crate::game::world::Item>();
        }
        let at = Position::primary(80, 90);
        crate::game::equipment::stock::put_down(&mut engine.ecs, at, TITANIUM, 500);
        assert_eq!(engine.build_picks(WALL), [Pick::This(TITANIUM.into())]);
        let there = engine.build_choices(at, WALL, 0).unwrap();
        assert!(there.rows.iter().any(|r| r.ware == TITANIUM.into()));
        assert_eq!(there.columns.len(), 3);
    }

    #[test]
    fn what_goes_in_shows_in_what_it_comes_to() {
        let engine = GameEngine::new_demo_scene();
        let of = |item: u16| engine.build_outcomes(WALL, &[Pick::This(item.into())]);
        assert!(of(STEEL).iter().all(|o| o.change().is_none()));
        let titanium = of(TITANIUM);
        assert_eq!(titanium[0].name, "Strength");
        assert_eq!(titanium[0].is_better(), Some(true));
        assert!(titanium[0].value > of(STEEL)[0].value);
        // Lighter is better.
        assert_eq!(titanium[2].is_better(), Some(true));
    }

    #[test]
    fn a_machine_asks_for_its_components_and_shows_what_they_do() {
        let engine = GameEngine::new_demo_scene();
        let bank = SiteAction::Build(Structure::Battery);
        let slots = engine.build_slots(bank);
        let part = slots.iter().position(|s| s.part).unwrap();
        assert!(slots[part].which);
        let picks = engine.build_picks(bank);
        assert_eq!(picks.len(), slots.len());
        assert!(engine
            .build_choices(Position::primary(80, 90), bank, part)
            .is_some());
        assert!(!engine.build_outcomes(bank, &picks).is_empty());
    }
}
