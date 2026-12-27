//! What there is to put into a slot, for choosing: each different thing the
//! player owns with how many are free, how far off the nearest is and the
//! numbers that count, then what would fit and there is none of, then what
//! does not and why. Any window that asks what to make a thing of shows it.

use std::collections::BTreeMap;

use super::resources::each_stack;
use crate::game::crafting::formula::slot_of;
use crate::game::crafting::grade::{grade_of, NORMAL};
use crate::game::crafting::{ItemVariants, Ware};
use crate::game::defs::{Bound, Defs, EffectDef, FormulaInput, RecipeSlot, StatFormula, Takes};
use crate::game::engine::GameEngine;
use crate::game::fabricator::{spoken_for, Order, Owned};
use crate::game::grid::TRANSFORM_UNITS_PER_TILE as TILE;
use crate::game::world::{Item, Position};

/// One number about each thing that could go in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Column {
    pub of: FormulaInput,
    /// Whether more of it is the better, or less; `None` where it is both.
    pub more: Option<bool>,
}

/// One thing that could go in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub ware: Ware,
    pub name: String,
    /// From 1 to 10, for what comes in grades.
    pub grade: Option<u8>,
    /// How many there are that nothing else is to be made of.
    pub have: u32,
    /// How far off the nearest is, in tiles; `None` with none about.
    pub near: Option<u32>,
    /// Out of 1000, one for each [`Column`]; `None` for what can't be told.
    pub numbers: Vec<Option<u16>>,
    /// Why it doesn't go in, if so.
    pub refused: Option<String>,
    /// It is still to be made: by this one of [`Choices::orders`].
    pub order: Option<usize>,
}

/// All that could go into a slot, and what is told of it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Choices {
    pub columns: Vec<Column>,
    pub rows: Vec<Choice>,
    /// What to tell a fabricator for the rows that are still to be made.
    pub orders: Vec<Order>,
}

/// What counts of what goes into slot `i` of `slots`: by `formulas`, by the
/// `effects` a component has, or, with neither, what the slot asks for.
pub fn columns(
    defs: &Defs,
    slots: &[RecipeSlot],
    i: usize,
    formulas: &[StatFormula],
    effects: &[EffectDef],
) -> Vec<Column> {
    fn count(all: &mut Vec<Column>, of: FormulaInput, more: bool) {
        match all.iter_mut().find(|c| c.of == of) {
            Some(same) if same.more == Some(more) => {}
            Some(other) => other.more = None,
            None => all.push(Column {
                of,
                more: Some(more),
            }),
        }
    }
    let mut all: Vec<Column> = Vec::new();
    for term in formulas.iter().flat_map(|f| &f.from) {
        if slot_of(defs, slots, term) == Some(i) {
            count(&mut all, term.of, !term.less);
        }
    }
    let Some(slot) = slots.get(i) else {
        return all;
    };
    match &slot.takes {
        Takes::Item(item) => {
            // Whatever way it counts, more of a component's stat is better.
            let its = effects.iter().filter(|e| e.part == *item);
            its.for_each(|e| count(&mut all, FormulaInput::Is(e.from), true));
        }
        Takes::Fits(bounds) if all.is_empty() => {
            for bound in bounds {
                match *bound {
                    Bound::AtLeast(of, _) => count(&mut all, FormulaInput::Has(of), true),
                    Bound::AtMost(of, _) => count(&mut all, FormulaInput::Has(of), false),
                };
            }
        }
        Takes::Fits(_) => {}
    }
    all
}

/// How much of what `column` counts `ware` has, out of 1000.
fn number(defs: &Defs, variants: &ItemVariants, column: &Column, ware: Ware) -> Option<u16> {
    match column.of {
        FormulaInput::Has(prop) => {
            let material = defs.crafting.material(ware.item)?;
            Some(u16::from(material.props.get(prop)?) * 10)
        }
        FormulaInput::Is(stat) => variants.get(ware.variant?)?.stat(stat),
    }
}

impl GameEngine {
    /// How far `to` is from `at`, in tiles in a straight line, a level
    /// counting as many as it is high; `None` in another sector.
    pub(super) fn tiles_to(&self, at: Position, to: Position) -> Option<u32> {
        const LEVEL: i64 = 10;
        let home = self.grids().get(at.grid)?;
        let grid = self
            .grids()
            .get(to.grid)
            .filter(|g| g.sector == home.sector)?;
        let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
        let pose = grid.transform.relative_to(&home.transform);
        let (x, y) = pose.to_parent(middle(to.x), middle(to.y));
        let (dx, dy) = ((x - middle(at.x)) / TILE, (y - middle(at.y)) / TILE);
        let up = i64::from(grid.transform.level) + i64::from(to.z)
            - i64::from(home.transform.level)
            - i64::from(at.z);
        let flat = (dx * dx + dy * dy).unsigned_abs().isqrt();
        Some((flat + (up.abs() * LEVEL).unsigned_abs()) as u32)
    }

    /// How far each thing the player owns in the sector of `at` is from
    /// there: the nearest of each.
    fn distances(&self, at: Position) -> BTreeMap<Ware, u32> {
        let mut near: BTreeMap<Ware, u32> = BTreeMap::new();
        each_stack(&self.ecs, self.grids(), |stack| {
            let item = self.ecs.get::<Item>(stack.item);
            let Some((item, far)) = item.zip(self.tiles_to(at, stack.at)) else {
                return;
            };
            let best = near.entry(Ware::of(item)).or_insert(u32::MAX);
            *best = (*best).min(far);
        });
        near
    }

    /// How many of each thing is to go into something already.
    fn spoken(&self, owned: &Owned) -> BTreeMap<Ware, u32> {
        let mut all: BTreeMap<Ware, u32> = owned.building().clone();
        let levels = self.grids().iter().filter(|g| g.owner.is_player());
        let levels = levels.flat_map(|g| g.levels.iter());
        for its in levels.flat_map(|(_, l)| l.fabricators.values()) {
            for (ware, n) in spoken_for(self.defs(), its) {
                *all.entry(ware).or_default() += n;
            }
        }
        all
    }

    /// `have` of `ware` as a row told by `columns`.
    pub(super) fn choice(&self, columns: &[Column], ware: Ware, have: u32) -> Choice {
        let (defs, variants) = (self.defs(), self.ecs.resource::<ItemVariants>());
        let of = ware.material(defs, variants).filter(|&m| m != ware.item);
        let graded = defs.crafting.material(ware.item).is_some_and(|m| m.graded);
        let numbers = columns.iter().map(|c| number(defs, variants, c, ware));
        Choice {
            ware,
            name: defs.made_name(ware.item, of),
            grade: graded.then(|| grade_of(variants, ware.variant)),
            have,
            near: None,
            numbers: numbers.collect(),
            refused: None,
            order: None,
        }
    }

    /// All that could go into `slot` of something at `at`, told by `columns`.
    pub fn slot_choices(&self, at: Position, slot: &RecipeSlot, columns: Vec<Column>) -> Choices {
        let defs = self.defs();
        let owned = Owned::now(&self.ecs, self.grids());
        let (spoken, near) = (self.spoken(&owned), self.distances(at));
        let row = |ware: Ware, have: u32, refused: Option<String>| Choice {
            have: have.saturating_sub(spoken.get(&ware).copied().unwrap_or(0)),
            near: near.get(&ware).copied(),
            refused,
            ..self.choice(&columns, ware, 0)
        };
        let kinds = defs.slot_kinds(slot);
        let fits = kinds.iter().flat_map(|&kind| owned.wares_of(kind));
        let mut rows: Vec<Choice> = fits.map(|(w, n)| row(w, n, None)).collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.have));
        let none = kinds.iter().filter(|&&k| owned.of(k) == 0);
        rows.extend(none.map(|&k| row(k.into(), 0, None)));
        // What does not fit says why; an exact thing speaks for itself.
        if slot.exact().is_none() {
            // Fuel is a material to the formulas, and nobody builds of it.
            let others = defs.crafting.materials.iter();
            let others = others.filter(|m| m.graded || !m.raw).map(|m| m.item);
            let others = others.filter(|k| owned.of(*k) > 0);
            let others = others.filter_map(|k| Some((k, defs.slot_refuses(slot, k)?)));
            rows.extend(others.map(|(k, why)| {
                let mut all = row(k.into(), owned.of(k), Some(why));
                all.grade = all.grade.filter(|&g| g != NORMAL);
                all
            }));
        }
        Choices {
            columns,
            rows,
            orders: Vec::new(),
        }
    }
}
