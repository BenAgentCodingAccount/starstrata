//! What there is to choose before something is built: its slots, what could go
//! into each, and what that would make of it
//! ([`crate::game::building`]).

use std::collections::BTreeMap;

use super::choices::{columns, Choice, Choices, Column};
use crate::game::blueprint::{affords, set_picks, Need};
use crate::game::building::{Ask, MadeOf, Make};
use crate::game::construction::SiteAction;
use crate::game::crafting::parts::{fitted_at, machine_built, InstalledPart};
use crate::game::crafting::{derive, ItemVariants, VariantRecord, Ware};
use crate::game::defs::{combined, Defs, FormulaInput, Prop, RecipeSlot, Stat, Toughness, PLAIN};
use crate::game::engine::GameEngine;
use crate::game::fabricator::{goodness, makers, Maker, Order, Owned, Pick};
use crate::game::skills;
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

fn ware_of(part: InstalledPart) -> Ware {
    Ware {
        item: part.item,
        variant: part.variant,
    }
}

/// The very thing picked, or a plain one where it makes no difference.
fn ware_picked(pick: &Pick) -> Ware {
    match *pick {
        Pick::This(ware) => ware,
        Pick::Any(kind) => kind.into(),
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
    /// components. A machine at `at` that is to be changed stays as it is.
    pub fn build_picks(&self, at: Position, action: SiteAction) -> Vec<Pick> {
        let (defs, variants) = (self.defs(), self.ecs.resource::<ItemVariants>());
        let owned = Owned::now(&self.ecs, self.grids());
        let refit = matches!(action, SiteAction::Refit(_));
        let fitted = fitted_at(&self.ecs, self.grids(), at).filter(|_| refit);
        let usual = |ask: &Ask| {
            if refit {
                let part = fitted.and_then(|parts| parts.get(ask.of));
                return part.map_or(Pick::Any(ask.of), |p| Pick::This(ware_of(p)));
            }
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
        let own = self.set_aside_at(at, action);
        for row in &mut all.rows {
            row.have += own.get(&row.ware).copied().unwrap_or(0);
        }
        if let Some(part) = self.fitted_for(at, action, ask) {
            let mut rows = all.rows.iter();
            if let Some(i) = rows.position(|r| r.ware == part && r.order.is_none()) {
                let mut row = all.rows.remove(i);
                row.near = Some(0);
                all.rows.insert(0, row);
            } else {
                let row = self.choice(&all.columns, part, 1);
                all.rows.insert(
                    0,
                    Choice {
                        near: Some(0),
                        ..row
                    },
                );
            }
        }
        if ask.part {
            self.add_makeable(at, ask.of, &mut all);
        }
        Some(all)
    }

    /// The part in the machine at `at` in the place of `ask`, where that is
    /// what `action` changes.
    fn fitted_for(&self, at: Position, action: SiteAction, ask: &Ask) -> Option<Ware> {
        let refit = matches!(action, SiteAction::Refit(_));
        let parts = fitted_at(&self.ecs, self.grids(), at).filter(|_| refit)?;
        parts.get(ask.of).map(ware_of)
    }

    /// Where the nearest place to make `recipe` is from `at`, and how far:
    /// one there is somebody for.
    pub(in crate::game) fn nearest_maker(
        &self,
        at: Position,
        recipe: u16,
    ) -> Option<(Position, u32)> {
        let recipe = self.defs().fabricator.recipe(recipe)?;
        let kind = recipe.tab.maker();
        let mut best: Option<(u32, Position)> = None;
        for grid in self.grids().iter().filter(|g| g.owner.is_player()) {
            for (z, level) in grid.levels.iter() {
                let width = usize::from(level.tile_map.width());
                let tiles = level.tile_map.cells().0.iter().enumerate();
                for (i, _) in tiles.filter(|(_, k)| **k == kind) {
                    let (x, y) = ((i % width) as u16, (i / width) as u16);
                    let there = Position::new(grid.id, x, y, z);
                    let far = self.tiles_to(at, there).map(|far| (far, there));
                    if far.is_some_and(|f| best.is_none_or(|b| f.0 < b.0)) {
                        best = far;
                    }
                }
            }
        }
        let (far, there) = best?;
        let able = makers(&self.ecs, self.grids(), there, recipe);
        (!able.is_empty()).then_some((there, far))
    }

    /// How what `order` makes would come out, made at the nearest place to
    /// `at` by the best there.
    pub fn would_make(&self, at: Position, order: &Order) -> Option<VariantRecord> {
        let (defs, variants) = (self.defs(), self.ecs.resource::<ItemVariants>());
        let recipe = defs.fabricator.recipe(order.recipe)?;
        let (there, _) = self.nearest_maker(at, order.recipe)?;
        let who = *makers(&self.ecs, self.grids(), there, recipe).first()?;
        let level = skills::level(&self.ecs, who, recipe.min_skill.0);
        let fill: Vec<Ware> = order.picks.iter().map(ware_picked).collect();
        derive(defs, variants, recipe.output.0, &fill, level)
    }

    /// The material what `order` makes is named for.
    pub fn would_be_made_of(&self, order: &Order) -> String {
        let (defs, variants) = (self.defs(), self.ecs.resource::<ItemVariants>());
        let of = order.picks.first().map(ware_picked);
        let of = of.and_then(|w| w.material(defs, variants));
        let of = of.and_then(|m| defs.crafting.material(m));
        of.map_or("Plain".to_string(), |m| m.name.clone())
    }

    /// Add to `all` a row for each material a component of kind `part` could
    /// be made of now, with what it would be like.
    fn add_makeable(&self, at: Position, part: u16, all: &mut Choices) {
        let (defs, variants) = (self.defs(), self.ecs.resource::<ItemVariants>());
        let Some(recipe) = defs.fabricator.makes(part) else {
            return;
        };
        let Some((_, far)) = self.nearest_maker(at, recipe.id) else {
            return;
        };
        let Some((usual, slot)) = self.usual_picks(recipe.id).zip(recipe.slots.first()) else {
            return;
        };
        let owned = Owned::now(&self.ecs, self.grids());
        // It is named for what goes into the first slot.
        let kinds = defs.slot_kinds(slot).into_iter();
        let best = kinds.filter_map(|kind| {
            let free = owned.free_of(kind);
            let enough = free.filter(|&(_, n)| n >= u32::from(slot.count));
            enough.max_by_key(|&(w, n)| (goodness(variants, w), n))
        });
        for (ware, _) in best {
            let mut picks = usual.clone();
            if defs.slot_asks_which(slot) {
                picks[0] = Pick::This(ware);
            }
            let order = Order {
                recipe: recipe.id,
                runs: 1,
                picks,
                maker: Maker::Best,
                plan: None,
            };
            if order.next_run(recipe, variants, &owned).is_err() {
                continue;
            }
            let made = self.would_make(at, &order);
            let number = |c: &Column| match c.of {
                FormulaInput::Is(stat) => made.as_ref()?.stat(stat),
                FormulaInput::Has(_) => None,
            };
            all.rows.push(Choice {
                ware: part.into(),
                name: defs.made_name(part, ware.material(defs, variants)),
                grade: None,
                have: 0,
                near: Some(far),
                numbers: all.columns.iter().map(number).collect(),
                refused: None,
                order: Some(all.orders.len()),
            });
            all.orders.push(order);
        }
        // No use naming what there is none of, with those to choose.
        if !all.orders.is_empty() {
            all.rows.retain(|r| r.have > 0 || r.order.is_some());
        }
    }

    /// What is set aside for the plan at `at`, or in the machine `action`
    /// changes: that itself can have it.
    fn set_aside_at(&self, at: Position, action: SiteAction) -> BTreeMap<Ware, u32> {
        let mut all = BTreeMap::new();
        let plan = self.plan_at(at).map(|(_, plan)| &plan.needs);
        for need in plan.into_iter().flatten() {
            if let Pick::This(ware) = need.pick {
                *all.entry(ware).or_default() += u32::from(need.count);
            }
        }
        let asks = self.defs().build_asks(action);
        for part in asks.iter().filter_map(|a| self.fitted_for(at, action, a)) {
            *all.entry(part).or_default() += 1;
        }
        all
    }

    /// How many there are of each of `picks` to build with at `at`.
    pub fn build_stock(&self, at: Position, action: SiteAction, picks: &[Pick]) -> Vec<u32> {
        let owned = Owned::now(&self.ecs, self.grids());
        let own = self.set_aside_at(at, action);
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

    /// What `action` built of `picks` comes to; what is still to be made for
    /// one of them is like `made` says ([`Self::would_make`]).
    pub fn build_outcomes(
        &self,
        action: SiteAction,
        picks: &[Pick],
        made: &[Option<VariantRecord>],
    ) -> Vec<Outcome> {
        let (defs, variants) = (self.defs(), self.ecs.resource::<ItemVariants>());
        let asks = defs.build_asks(action);
        let materials = asks.iter().zip(picks).filter(|(ask, _)| !ask.part);
        let materials = materials.map(|(ask, p)| (ask.of, ware_picked(p)));
        let metal = MadeOf::new(defs, variants, materials);
        let make = match asks.iter().any(|a| !a.part && a.slot.exact().is_none()) {
            true => defs.make(Some(&metal)),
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
            // By the kind of component: a new one, or one there is.
            let like = |part: u16| {
                let i = asks.iter().position(|a| a.part && a.of == part)?;
                let there = || variants.get(ware_picked(picks.get(i)?).variant?);
                made.get(i).and_then(Option::as_ref).or_else(there)
            };
            let does = combined(&machine.effects, |e| like(e.part)?.stat(e.from));
            for (stat, m) in does {
                say(stat.name(), None, m.max(0) as u32, is_good(stat));
            }
        }
        out
    }

    /// Whether the possessed person carries all of `picks` for `action`.
    pub fn carries_picks(&self, at: Position, action: SiteAction, picks: &[Pick]) -> bool {
        let asks = self.defs().build_asks(action);
        let need = |(ask, &pick): (&Ask, &Pick)| Need {
            of: ask.of,
            pick,
            count: ask.slot.count,
            part: ask.part,
            coming: false,
        };
        let mut needs: Vec<Need> = asks.iter().zip(picks).map(need).collect();
        // What is in the machine already needs nobody to carry it.
        let what = (at, action);
        set_picks(&self.ecs, self.grids(), what, &mut needs, (picks, &[]));
        needs.retain(|n| n.count > 0);
        self.player()
            .is_some_and(|who| affords(&self.ecs, who, &needs))
    }

    /// What is planned at `at`, what each thing it takes is to be of and
    /// which of them are being made for it.
    pub fn plan_picks(&self, at: Position) -> Option<(SiteAction, Vec<Pick>, Vec<Option<Order>>)> {
        let (bp, plan) = self.plan_at(at)?;
        let picks = plan.needs.iter().map(|n| n.pick);
        let order = |need: &Need| {
            let order = self.order_for(bp, need.of).filter(|_| need.coming)?;
            let order = order.clone();
            Some(Order {
                plan: None,
                ..order
            })
        };
        let orders = plan.needs.iter().map(order);
        Some((plan.action, picks.collect(), orders.collect()))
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
        assert_eq!(
            engine.build_picks(Position::primary(80, 90), WALL),
            [Pick::This(STEEL.into())]
        );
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
        assert_eq!(
            engine.build_picks(Position::primary(80, 90), WALL),
            [Pick::This(TITANIUM.into())]
        );
        let there = engine.build_choices(at, WALL, 0).unwrap();
        assert!(there.rows.iter().any(|r| r.ware == TITANIUM.into()));
        assert_eq!(there.columns.len(), 3);
    }

    #[test]
    fn what_goes_in_shows_in_what_it_comes_to() {
        let engine = GameEngine::new_demo_scene();
        let of = |item: u16| engine.build_outcomes(WALL, &[Pick::This(item.into())], &[]);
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
        let picks = engine.build_picks(Position::primary(80, 90), bank);
        assert_eq!(picks.len(), slots.len());
        assert!(engine
            .build_choices(Position::primary(80, 90), bank, part)
            .is_some());
        assert!(!engine.build_outcomes(bank, &picks, &[]).is_empty());
    }
}
