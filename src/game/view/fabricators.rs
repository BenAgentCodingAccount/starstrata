//! A fabricator or stove for its window: what it can make, what is queued and
//! what is in the way of it, and how something would come out.

use super::choices::{columns, Choices};
use crate::game::crafting::{derive, formula, ItemVariants, Ware};
use crate::game::defs::{Boost, CraftStat, Defs, FabRecipeDef, FabTab, Skill, Stat, StatOverrides};
use crate::game::engine::GameEngine;
use crate::game::fabricator::{
    kind_in, listed_kinds, makers, status, stuck, Kept, Maker, Order, Owned, Pick, Status, Stuck,
};
use crate::game::names::person_name;
use crate::game::persist_index::by_id;
use crate::game::skills;
use crate::game::workplace::level_of;
use crate::game::world::{Position, TileKind};

/// A slot of a recipe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FabSlot {
    pub name: String,
    /// What it takes: "hardness 45 or more", or a thing by name.
    pub asks: String,
    pub count: u16,
    /// Whether it makes a difference which of what fits goes in.
    pub which: bool,
    /// The one kind it takes, if just one, and how many there are.
    pub exact: Option<(u16, u32)>,
}

/// One recipe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FabRecipe {
    pub id: u16,
    pub name: String,
    pub tab: FabTab,
    pub slots: Vec<FabSlot>,
    /// The item kind it makes, how many, and how many there are.
    pub item: u16,
    pub makes: u16,
    pub have: u32,
    pub skill: (Skill, u8),
    /// What eating it does for a while, and for how many seconds.
    pub boost: Option<(Boost, u32)>,
    /// How it is kept in stock, if it is.
    pub kept: Option<Kept>,
}

/// A line of the queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FabLine {
    pub recipe: u16,
    pub item: u16,
    pub name: String,
    /// What was chosen for it: "Steel 7, Copper".
    pub from: String,
    pub runs: u16,
    /// Whether it is being made, and how far that is in percent.
    pub now: Option<u32>,
    /// Why it can't be made for now.
    pub stuck: Option<String>,
}

/// A fabricator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FabricatorView {
    pub at: Position,
    /// Which it is, and its name.
    pub kind: TileKind,
    pub name: String,
    pub status: Status,
    /// [`Self::status`] in words.
    pub says: String,
    pub recipes: Vec<FabRecipe>,
    pub queue: Vec<FabLine>,
}

/// How good one stat of something would be, each out of 1000.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Expected {
    pub stat: CraftStat,
    /// The most what it is made of allows.
    pub best: u16,
    /// What the least and the most skilled who may make it get out of that.
    pub from: u16,
    pub to: u16,
}

/// How something would come out.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Preview {
    pub stats: Vec<Expected>,
    /// What it would do: a number of the thing, and what that is multiplied
    /// by, in 1/1000, from the least skilled and from the most.
    pub does: Vec<(Stat, u32, u32)>,
    /// Who makes it, if one person does, and at what level.
    pub maker: Option<(String, u8)>,
}

/// Someone who could make something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MakerRow {
    pub id: u64,
    pub name: String,
    pub level: u8,
}

impl GameEngine {
    /// The player's fabricator at `at`, if there is one.
    pub fn fabricator_view(&self, at: Position) -> Option<FabricatorView> {
        let kind = self.players_maker(at)?;
        let defs: &Defs = self.defs();
        let status = status(self.grids(), defs, at)?;
        let its = level_of(self.grids(), at)?.fabricators.get(&at.xy());
        let its = its.cloned().unwrap_or_default();
        let owned = Owned::now(&self.ecs, self.grids());
        let slots = |r: &FabRecipeDef| {
            let slot = |s| FabSlot {
                name: defs.slot_name(s).to_string(),
                asks: defs.slot_asks(s),
                count: s.count,
                which: defs.slot_asks_which(s),
                exact: s.exact().map(|item| (item, owned.of(item))),
            };
            r.slots.iter().map(slot).collect()
        };
        let own = defs.fabricator.recipes.iter();
        let own = own.filter(|r| r.tab.maker() == kind);
        let recipes = own.map(|r| FabRecipe {
            id: r.id,
            name: r.name.clone(),
            tab: r.tab,
            slots: slots(r),
            item: r.output.0,
            makes: r.output.1,
            have: owned.of(r.output.0),
            skill: r.min_skill,
            boost: defs.item(r.output.0).and_then(|i| i.food.as_ref()?.boost),
            kept: its.keep.iter().find(|k| k.recipe == r.id).cloned(),
        });
        let mut now = its.making.as_ref().zip(match status {
            Status::Making { pct, .. } => Some(pct),
            Status::Needs { .. } => Some(0),
            _ => None,
        });
        let line = |order: &Order| {
            let is_now = now.filter(|(run, _)| order.is_for(run)).map(|(_, p)| p);
            if is_now.is_some() {
                now = None;
            }
            self.line(at, order, is_now, &owned)
        };
        Some(FabricatorView {
            at,
            kind,
            name: defs.tile(kind).name.clone(),
            status,
            says: status.label(&self.ecs),
            recipes: recipes.collect(),
            queue: its.queue.iter().filter_map(line).collect(),
        })
    }

    fn line(&self, at: Position, order: &Order, now: Option<u32>, all: &Owned) -> Option<FabLine> {
        let (defs, variants) = (self.defs(), self.ecs.resource::<ItemVariants>());
        let recipe = defs.fabricator.recipe(order.recipe)?;
        let chosen: Vec<Ware> = (order.picks.iter())
            .filter_map(|p| match *p {
                Pick::This(ware) => Some(ware),
                Pick::Any(_) => None,
            })
            .collect();
        let names: Vec<String> = chosen.iter().map(|w| w.name(&self.ecs)).collect();
        let item = recipe.output.0;
        let shows = !defs.crafting.stats_of(item).is_empty();
        let of = chosen.first().and_then(|w| w.material(defs, variants));
        let why = |s| self.stuck_words(order, recipe, s);
        let stuck =
            stuck(&self.ecs, self.grids(), at, order, all).filter(|_| now.is_none_or(|p| p == 0));
        // What is in it already is not to be had any more.
        let loading = now.is_some() && matches!(stuck, Some(Stuck::Slot(_)));
        Some(FabLine {
            recipe: order.recipe,
            item,
            name: defs.made_name(item, of.filter(|_| shows)),
            from: names.join(", "),
            runs: order.runs,
            now,
            stuck: stuck.filter(|_| !loading || self.waits(at)).map(why),
        })
    }

    /// Why `order` of `recipe` is `stuck`.
    pub(super) fn stuck_words(&self, order: &Order, recipe: &FabRecipeDef, stuck: Stuck) -> String {
        match stuck {
            Stuck::NoMaker => match order.maker {
                Maker::This(_) => "who was to make it can't".to_string(),
                _ => format!("nobody has {:?} {}", recipe.min_skill.0, recipe.min_skill.1),
            },
            Stuck::Slot(i) => {
                let name = match order.picks[i] {
                    Pick::This(ware) => ware.name(&self.ecs),
                    Pick::Any(item) => self.defs().item_name(item).to_string(),
                };
                format!("needs {} {name}", recipe.slots[i].count)
            }
        }
    }

    /// Whether the fabricator at `at` lacks something there is none of.
    fn waits(&self, at: Position) -> bool {
        let status = status(self.grids(), self.defs(), at);
        let owned = Owned::now(&self.ecs, self.grids());
        matches!(status, Some(Status::Needs { ware, count, .. })
            if owned.of_ware(ware) < u32::from(count))
    }

    /// What there is for slot `i` of `recipe` at `at`.
    pub fn recipe_choices(&self, at: Position, recipe: u16, i: usize) -> Option<Choices> {
        let defs = self.defs();
        let recipe = defs.fabricator.recipe(recipe)?;
        let made = recipe.output.0;
        let effects = defs.crafting.gear(made).map_or(&[][..], |g| &g.effects);
        let formulas = defs.crafting.stats_of(made);
        let columns = columns(defs, &recipe.slots, i, formulas, effects);
        Some(self.slot_choices(at, recipe.slots.get(i)?, columns))
    }

    /// The materials that can be on the list of slot `i` of `recipe` for what
    /// is kept in stock, with how many of what is made of each there are.
    pub fn recipe_kinds(&self, recipe: u16, i: usize) -> Vec<(u16, String, u32)> {
        let (defs, variants) = (self.defs(), self.ecs.resource::<ItemVariants>());
        let recipe = defs.fabricator.recipe(recipe);
        let Some(slot) = recipe.and_then(|r| r.slots.get(i)) else {
            return Vec::new();
        };
        let owned = Owned::now(&self.ecs, self.grids());
        let have = |kind: u16| {
            let all = owned.wares_of(slot.exact().unwrap_or(kind));
            let its = all.filter(|&(w, _)| kind_in(defs, variants, w) == kind);
            its.map(|(_, n)| n).sum()
        };
        let name = |kind: u16| match slot.exact() {
            Some(item) if item != kind => defs.made_name(item, Some(kind)),
            Some(item) => format!("Plain {}", defs.item_name(item)),
            None => defs.item_name(kind).to_string(),
        };
        let kinds = listed_kinds(defs, slot).into_iter();
        kinds.map(|k| (k, name(k), have(k))).collect()
    }

    /// Everyone who could make `recipe` at `at`, the best first.
    pub fn recipe_makers(&self, at: Position, recipe: u16) -> Vec<MakerRow> {
        let Some(recipe) = self.defs().fabricator.recipe(recipe) else {
            return Vec::new();
        };
        let all = makers(&self.ecs, self.grids(), at, recipe).into_iter();
        let row = |who| {
            Some(MakerRow {
                id: self.persist_id(who)?,
                name: person_name(&self.ecs, who),
                level: skills::level(&self.ecs, who, recipe.min_skill.0),
            })
        };
        all.filter_map(row).collect()
    }

    /// How `recipe` at `at` would come out of `picks` by `maker`'s hands.
    pub fn recipe_preview(
        &self,
        at: Position,
        recipe: u16,
        picks: &[Pick],
        maker: Maker,
    ) -> Option<Preview> {
        let (defs, variants) = (self.defs(), self.ecs.resource::<ItemVariants>());
        let recipe = defs.fabricator.recipe(recipe)?;
        let fill: Vec<Ware> = (picks.iter())
            .map(|p| match *p {
                Pick::This(ware) => ware,
                Pick::Any(item) => item.into(),
            })
            .collect();
        let all = makers(&self.ecs, self.grids(), at, recipe);
        let level = |who| skills::level(&self.ecs, who, recipe.min_skill.0);
        let least = recipe.min_skill.1;
        let one = match maker {
            Maker::Best => all.first().copied(),
            Maker::This(id) => by_id(&self.ecs, id),
            Maker::Anyone => None,
        };
        let (low, high) = match (maker, one) {
            (_, Some(who)) => (level(who), level(who)),
            (Maker::Anyone, _) if !all.is_empty() => (level(*all.last()?), level(*all.first()?)),
            _ => (least, least),
        };
        let made = recipe.output.0;
        let formulas = defs.crafting.stats_of(made);
        let filled = (&recipe.slots[..], &fill[..]);
        let outcomes = |level| formula::outcomes(defs, variants, formulas, filled, level);
        let stats = outcomes(low).into_iter().zip(outcomes(high));
        let sets = |level| {
            let record = derive(defs, variants, made, &fill, level);
            record.map(|r| r.sets).unwrap_or_default()
        };
        let (worse, better) = (sets(low), sets(high));
        let does = worse.0.keys().chain(better.0.keys()).copied();
        let mut does: Vec<Stat> = does.collect();
        does.sort_unstable();
        does.dedup();
        let of = |sets: &StatOverrides, stat| StatOverrides::mult(Some(sets), stat);
        Some(Preview {
            stats: stats
                .map(|(low, high)| Expected {
                    stat: low.stat,
                    best: low.best,
                    from: low.reached,
                    to: high.reached,
                })
                .collect(),
            does: (does.into_iter())
                .map(|s| (s, of(&worse, s), of(&better, s)))
                .collect(),
            maker: one.map(|who| (person_name(&self.ecs, who), level(who))),
        })
    }

    /// The player's fabricator the possessed person faces, when E there
    /// has nothing to put in or to work at: its window opens instead.
    pub fn faced_idle_fabricator(&self) -> Option<Position> {
        use crate::game::fabricator::{faced_maker, is_ready, takes};
        let who = self.player()?;
        let at = faced_maker(&self.ecs, self.grids(), who)
            .filter(|&at| self.is_players_fabricator(at))?;
        let hand = crate::game::equipment::carried::active_stack(&self.ecs, who);
        let puts_in = hand.is_some_and(|i| takes(&self.ecs, self.grids(), at, i) > 0);
        let site = crate::game::workplace::has_site(&self.ecs, at);
        let busy = puts_in || is_ready(self.grids(), self.defs(), at) || site;
        (!busy).then_some(at)
    }
}
