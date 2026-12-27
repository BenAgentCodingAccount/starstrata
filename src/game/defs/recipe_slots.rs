//! Slots: what a recipe asks for, each by name (`fabricator.ron`). A slot
//! takes one exact thing, or any material that meets its numbers. What a
//! property is of, metal or anything else, makes no difference: a material
//! without the property just doesn't fit.

use serde::{Deserialize, Serialize};

use super::{CraftMaterialDef, Defs, Prop};

/// One thing asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecipeSlot {
    /// What it is for ("Frame"). Default: the name of the one thing it takes.
    #[serde(default)]
    pub name: String,
    pub takes: Takes,
    pub count: u16,
}

/// What goes into a slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Takes {
    /// This item kind. A component can be any that was made.
    Item(u16),
    /// Any material that is all of this.
    Fits(Vec<Bound>),
}

/// A number a material has to meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bound {
    AtLeast(Prop, u8),
    AtMost(Prop, u8),
}

impl Bound {
    fn prop(self) -> Prop {
        match self {
            Self::AtLeast(of, _) | Self::AtMost(of, _) => of,
        }
    }

    /// Whether `material` meets it.
    pub fn met_by(self, material: &CraftMaterialDef) -> bool {
        let has = material.props.get(self.prop());
        has.is_some_and(|n| match self {
            Self::AtLeast(_, least) => n >= least,
            Self::AtMost(_, most) => n <= most,
        })
    }

    /// "hardness 45 or more".
    pub fn words(self) -> String {
        let name = self.prop().name().to_lowercase();
        match self {
            Self::AtLeast(_, n) => format!("{name} {n} or more"),
            Self::AtMost(_, n) => format!("{name} {n} or less"),
        }
    }
}

impl RecipeSlot {
    /// The one kind it takes, if it takes just one.
    pub fn exact(&self) -> Option<u16> {
        match self.takes {
            Takes::Item(item) => Some(item),
            Takes::Fits(_) => None,
        }
    }
}

impl Defs {
    /// What `slot` is called.
    pub fn slot_name<'a>(&'a self, slot: &'a RecipeSlot) -> &'a str {
        match slot.exact().filter(|_| slot.name.is_empty()) {
            Some(item) => self.item_name(item),
            None => &slot.name,
        }
    }

    /// What `slot` asks for, in words: "hardness 45 or more", or the name of
    /// the one thing.
    pub fn slot_asks(&self, slot: &RecipeSlot) -> String {
        match &slot.takes {
            Takes::Item(item) => self.item_name(*item).to_string(),
            Takes::Fits(bounds) => {
                let each = bounds.iter().map(|b| b.words());
                each.collect::<Vec<_>>().join(", ")
            }
        }
    }

    /// Why item kind `item` does not go into `slot`; `None` when it does.
    pub fn slot_refuses(&self, slot: &RecipeSlot, item: u16) -> Option<String> {
        let bounds = match &slot.takes {
            Takes::Item(only) if *only == item => return None,
            Takes::Item(only) => return Some(format!("needs {}", self.item_name(*only))),
            Takes::Fits(bounds) => bounds,
        };
        let Some(material) = self.crafting.material(item) else {
            return Some("no material".into());
        };
        if material.raw {
            return Some("needs refining".into());
        }
        let missed = bounds.iter().find(|b| !b.met_by(material))?;
        Some(format!("needs {}", missed.words()))
    }

    /// The item kinds that go into `slot`, in the order of `crafting.ron`.
    pub fn slot_kinds(&self, slot: &RecipeSlot) -> Vec<u16> {
        match slot.exact() {
            Some(item) => vec![item],
            None => {
                let all = self.crafting.materials.iter().map(|m| m.item);
                all.filter(|&m| self.slot_refuses(slot, m).is_none())
                    .collect()
            }
        }
    }

    /// Whether it makes a difference which of what goes into `slot` does.
    pub fn slot_asks_which(&self, slot: &RecipeSlot) -> bool {
        let made = |item| !self.crafting.stats_of(item).is_empty();
        slot.exact().is_none_or(made)
    }

    /// What is wrong with `slots`, if anything: each has a name of its own
    /// and takes something there is, at most a stack.
    pub(super) fn slots_fault(&self, slots: &[RecipeSlot]) -> Option<String> {
        for (i, slot) in slots.iter().enumerate() {
            let name = self.slot_name(slot);
            let kinds = self.slot_kinds(slot);
            let stack = |&k: &u16| {
                let def = self.item(k);
                def.is_some_and(|d| slot.count > 0 && slot.count <= d.max_stack)
            };
            if name.is_empty() || kinds.is_empty() || !kinds.iter().all(stack) {
                return Some(format!(
                    "slot {i} ({name}) needs a name and to take at most a stack of something \
                     there is"
                ));
            }
            if slots[..i].iter().any(|s| self.slot_name(s) == name) {
                return Some(format!("{name} is there twice"));
            }
        }
        slots.is_empty().then(|| "it has no slots".into())
    }
}
