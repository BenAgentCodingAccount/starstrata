//! The saved components of an entity: one codec per component, in a fixed
//! order ([`CODECS`], the order of [`ComponentRecord`]'s variants).
//!
//! To save a new component: add a [`ComponentRecord`] variant, implement
//! [`Persist`] for it, add it to [`CODECS`] at the variant's place, and
//! give [`ComponentRecord::insert`] an arm that reads it back. Then bump
//! `SAVE_VERSION` (AGENTS.md, Tests). The coverage test in
//! `persistence::tests` fails for a component that entities have but no
//! codec saves.

use bevy_ecs::component::Component;
use bevy_ecs::world::{EntityRef, EntityWorldMut};

use crate::game::construction::{ConstructionSite, SiteAction};
use crate::game::defs::{Defs, StatOverrides};
use crate::game::grid::{GridId, Grids};
use crate::game::heading::Heading;
use crate::game::routine::Phase;
use crate::game::state::{ComponentRecord, ItemRecord, PlaceRecord, RoutineRecord};
use crate::game::test_room::Crew;
use crate::game::world::{
    CrewRole, Decoration, Item, ItemContainer, MoveSpeed, OpenedDoor, Path, Piloting, Position,
    Routine, StepCooldown, WorkingOn,
};

/// A component a save keeps: its record. Reading it back is
/// [`ComponentRecord::insert`].
pub(crate) trait Persist: Component {
    fn record(&self) -> ComponentRecord;
}

/// One entry of [`CODECS`]: how to find and save one kind of component.
pub(crate) struct Codec {
    /// The record of the entity's component of this kind, if it has one.
    pub save: fn(&EntityRef) -> Option<ComponentRecord>,
    /// The component's type name, for the coverage test.
    #[cfg(test)]
    pub type_name: fn() -> &'static str,
}

const fn codec<C: Persist>() -> Codec {
    Codec {
        save: |entity| entity.get::<C>().map(C::record),
        #[cfg(test)]
        type_name: std::any::type_name::<C>,
    }
}

/// Every saved component, in [`ComponentRecord`] variant order: entry `i`
/// writes variant `i`.
pub(crate) const CODECS: [Codec; ComponentRecord::KINDS] = [
    codec::<Position>(),
    codec::<Crew>(),
    codec::<Item>(),
    codec::<ItemContainer>(),
    codec::<Heading>(),
    codec::<Path>(),
    codec::<MoveSpeed>(),
    codec::<StepCooldown>(),
    codec::<OpenedDoor>(),
    codec::<CrewRole>(),
    codec::<Routine>(),
    codec::<Decoration>(),
    codec::<ConstructionSite>(),
    codec::<WorkingOn>(),
    codec::<Piloting>(),
    codec::<StatOverrides>(),
];

/// Every saved component of `entity`, in [`CODECS`] order.
pub(crate) fn save_components(entity: &EntityRef) -> Vec<ComponentRecord> {
    CODECS.iter().filter_map(|c| (c.save)(entity)).collect()
}

fn place(p: Position) -> PlaceRecord {
    (p.grid.0, p.x, p.y, p.z)
}

fn item_record(i: &Item) -> ItemRecord {
    ItemRecord {
        item_type_id: i.item_type_id,
        stack_count: i.stack_count,
        max_stack: i.max_stack,
    }
}

/// The item a record saves. A stack that can hold nothing is refused; a
/// count over the stack's size is cut down to it.
fn item_from(r: &ItemRecord) -> Result<Item, String> {
    if r.max_stack < 1 {
        return Err(format!(
            "an item of type {} with a stack size of 0",
            r.item_type_id
        ));
    }
    Ok(Item {
        item_type_id: r.item_type_id,
        stack_count: r.stack_count.min(r.max_stack),
        max_stack: r.max_stack,
    })
}

impl Persist for Position {
    fn record(&self) -> ComponentRecord {
        ComponentRecord::Position(place(*self))
    }
}

impl Persist for Crew {
    fn record(&self) -> ComponentRecord {
        ComponentRecord::Crew
    }
}

impl Persist for Item {
    fn record(&self) -> ComponentRecord {
        ComponentRecord::Item(item_record(self))
    }
}

impl Persist for ItemContainer {
    fn record(&self) -> ComponentRecord {
        let slots = self.inventory.slots.iter();
        ComponentRecord::Inventory(slots.map(|s| s.as_ref().map(item_record)).collect())
    }
}

impl Persist for Heading {
    fn record(&self) -> ComponentRecord {
        ComponentRecord::Heading(*self)
    }
}

impl Persist for Path {
    fn record(&self) -> ComponentRecord {
        ComponentRecord::Path(self.0.iter().copied().map(place).collect())
    }
}

impl Persist for MoveSpeed {
    fn record(&self) -> ComponentRecord {
        ComponentRecord::MoveSpeed(self.ticks_per_step)
    }
}

impl Persist for StepCooldown {
    fn record(&self) -> ComponentRecord {
        ComponentRecord::StepCooldown(self.0)
    }
}

impl Persist for OpenedDoor {
    fn record(&self) -> ComponentRecord {
        ComponentRecord::OpenedDoor(self.0.iter().copied().map(place).collect())
    }
}

impl Persist for CrewRole {
    fn record(&self) -> ComponentRecord {
        ComponentRecord::CrewRole(self.0 as u8)
    }
}

impl Persist for Routine {
    fn record(&self) -> ComponentRecord {
        ComponentRecord::Routine(RoutineRecord {
            def_index: self.def_index,
            phase: match self.phase {
                Phase::Home => 0,
                Phase::Work => 1,
            },
            phase_ticks_left: self.phase_ticks_left,
            idle_ticks_left: self.idle_ticks_left,
            replan_ticks_left: self.replan_ticks_left,
        })
    }
}

impl Persist for Decoration {
    fn record(&self) -> ComponentRecord {
        ComponentRecord::Decoration(self.kind)
    }
}

impl Persist for ConstructionSite {
    fn record(&self) -> ComponentRecord {
        ComponentRecord::ConstructionSite(self.action.as_u8(), self.progress)
    }
}

impl Persist for WorkingOn {
    fn record(&self) -> ComponentRecord {
        ComponentRecord::WorkingOn(place(self.0))
    }
}

impl Persist for Piloting {
    fn record(&self) -> ComponentRecord {
        let (x, y) = self.helm;
        ComponentRecord::Piloting(
            self.grid.0,
            self.z,
            x,
            y,
            self.forward,
            self.strafe,
            self.turn,
        )
    }
}

impl Persist for StatOverrides {
    fn record(&self) -> ComponentRecord {
        ComponentRecord::StatOverrides(self.clone())
    }
}

/// What reading a record back checks against: the loaded grids (every
/// place is on a map) and the save's definitions.
pub(crate) struct LoadContext<'a> {
    pub grids: &'a Grids,
    pub defs: &'a Defs,
}

impl LoadContext<'_> {
    /// The position `at` names, when it is a tile of a level of a grid in
    /// the save; `Err` says `what` it was.
    fn place(&self, at: PlaceRecord, what: &str) -> Result<Position, String> {
        let (g, x, y, z) = at;
        let on_map = self
            .grids
            .get(GridId(g))
            .and_then(|grid| grid.level(z))
            .is_some_and(|level| level.tile_map.in_bounds(x, y));
        if on_map {
            Ok(Position::new(GridId(g), x, y, z))
        } else {
            Err(format!("{what} is not on any map"))
        }
    }
}

impl ComponentRecord {
    /// How many kinds of component a save keeps: the length of `CODECS`.
    pub const KINDS: usize = 16;

    /// The variant's place in declaration order, which is its place in
    /// `CODECS` and in an entity's list of records.
    pub fn kind(&self) -> usize {
        match self {
            Self::Position(_) => 0,
            Self::Crew => 1,
            Self::Item(_) => 2,
            Self::Inventory(_) => 3,
            Self::Heading(_) => 4,
            Self::Path(_) => 5,
            Self::MoveSpeed(_) => 6,
            Self::StepCooldown(_) => 7,
            Self::OpenedDoor(_) => 8,
            Self::CrewRole(_) => 9,
            Self::Routine(_) => 10,
            Self::Decoration(_) => 11,
            Self::ConstructionSite(..) => 12,
            Self::WorkingOn(_) => 13,
            Self::Piloting(..) => 14,
            Self::StatOverrides(_) => 15,
        }
    }

    /// Give `entity` the component this record holds. `Err` says what
    /// does not fit: a place on no map, or a code that means nothing.
    pub(crate) fn insert(
        &self,
        entity: &mut EntityWorldMut,
        ctx: &LoadContext,
    ) -> Result<(), String> {
        match self {
            Self::Position(at) => {
                entity.insert(ctx.place(*at, "its position")?);
            }
            Self::Crew => {
                entity.insert(Crew);
            }
            Self::Item(item) => {
                entity.insert(item_from(item)?);
            }
            Self::Inventory(slots) => {
                let mut container = ItemContainer::new(slots.len());
                for (slot, saved) in container.inventory.slots.iter_mut().zip(slots) {
                    *slot = saved.as_ref().map(item_from).transpose()?;
                }
                entity.insert(container);
            }
            Self::Heading(heading) => {
                entity.insert(*heading);
            }
            Self::Path(steps) => {
                let steps = steps
                    .iter()
                    .map(|&step| ctx.place(step, "a path step"))
                    .collect::<Result<_, _>>()?;
                entity.insert(Path(steps));
            }
            Self::MoveSpeed(ticks_per_step) => {
                entity.insert(MoveSpeed {
                    ticks_per_step: *ticks_per_step,
                });
            }
            Self::StepCooldown(ticks) => {
                entity.insert(StepCooldown(*ticks));
            }
            Self::OpenedDoor(doors) => {
                let doors = doors
                    .iter()
                    .map(|&d| ctx.place(d, "an opened door"))
                    .collect::<Result<_, _>>()?;
                entity.insert(OpenedDoor(doors));
            }
            Self::CrewRole(role) => {
                let role = match role {
                    0 => crate::game::routine::CrewRole::Engineer,
                    1 => crate::game::routine::CrewRole::Quartermaster,
                    _ => return Err(format!("unknown crew role {role}")),
                };
                entity.insert(CrewRole(role));
            }
            Self::Routine(r) => {
                if ctx.defs.routine(r.def_index).is_none() {
                    return Err(format!("unknown routine {}", r.def_index));
                }
                let phase = match r.phase {
                    0 => Phase::Home,
                    1 => Phase::Work,
                    other => return Err(format!("unknown routine phase {other}")),
                };
                entity.insert(Routine {
                    def_index: r.def_index,
                    phase,
                    phase_ticks_left: r.phase_ticks_left,
                    idle_ticks_left: r.idle_ticks_left,
                    replan_ticks_left: r.replan_ticks_left,
                });
            }
            Self::Decoration(kind) => {
                entity.insert(Decoration { kind: *kind });
            }
            Self::ConstructionSite(action, progress) => {
                let action = SiteAction::from_u8(*action)
                    .ok_or_else(|| format!("unknown site action {action}"))?;
                entity.insert(ConstructionSite {
                    action,
                    progress: *progress,
                });
            }
            Self::WorkingOn(site) => {
                entity.insert(WorkingOn(ctx.place(*site, "its work site")?));
            }
            Self::Piloting(grid, z, x, y, forward, strafe, turn) => {
                ctx.place((*grid, *x, *y, *z), "its helm")?;
                entity.insert(Piloting {
                    grid: GridId(*grid),
                    z: *z,
                    helm: (*x, *y),
                    forward: *forward,
                    strafe: *strafe,
                    turn: *turn,
                });
            }
            Self::StatOverrides(overrides) => {
                entity.insert(overrides.clone());
            }
        }
        Ok(())
    }
}
