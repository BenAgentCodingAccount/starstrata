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
use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::{EntityRef, EntityWorldMut, World};

use crate::game::building::MadeOf;
use crate::game::construction::{ConstructionSite, SiteAction};
use crate::game::crafting::InstalledParts;
use crate::game::defs::{Defs, StatOverrides};
use crate::game::equipment::{Contents, Equipment, StorageUnit};
use crate::game::grid::{GridId, Grids};
use crate::game::heading::Heading;
use crate::game::medical::{gear::VisorOpen, OrganPart};
use crate::game::pawn_orders::{GraceWait, OrderQueue, PawnOrder};
use crate::game::routine::Phase;
use crate::game::state::{
    ComponentRecord, EquipmentRecord, ItemRecord, PlaceRecord, RoutineRecord,
};
use crate::game::test_room::Crew;
use crate::game::world::{
    CrewRole, Decoration, Item, MoveSpeed, OpenedDoor, Path, PersistId, Piloting, Position,
    Routine, StepCooldown, WorkingOn,
};

/// A component a save keeps: its record. Reading it back is
/// [`ComponentRecord::insert`].
pub(crate) trait Persist: Component {
    /// Its record; `world` names other entities by `PersistId`.
    fn record(&self, world: &World) -> ComponentRecord;
}

/// One entry of [`CODECS`]: how to find and save one kind of component.
pub(crate) struct Codec {
    /// The record of the entity's component of this kind, if it has one.
    pub save: fn(&World, &EntityRef) -> Option<ComponentRecord>,
    /// The component's type name, for the coverage test.
    #[cfg(test)]
    pub type_name: fn() -> &'static str,
}

const fn codec<C: Persist>() -> Codec {
    Codec {
        save: |world, entity| entity.get::<C>().map(|c| c.record(world)),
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
    codec::<Contents>(),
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
    codec::<Equipment>(),
    codec::<StorageUnit>(),
    codec::<crate::game::medical::Body>(),
    codec::<crate::game::medical::GasTank>(),
    codec::<crate::game::medical::MedicineContents>(),
    codec::<crate::game::medical::Treating>(),
    codec::<crate::game::pull::Pulling>(),
    codec::<crate::game::medical::Lying>(),
    codec::<crate::game::medical::BloodLeft>(),
    codec::<crate::game::medical::IvLine>(),
    codec::<crate::game::medical::Operation>(),
    codec::<crate::game::medical::OrganDamage>(),
    codec::<crate::game::guns::Rounds>(),
    codec::<crate::game::guns::GunLoad>(),
    codec::<crate::game::guns::Stance>(),
    codec::<crate::game::guns::Projectile>(),
    codec::<OrderQueue>(),
    codec::<GraceWait>(),
    codec::<crate::game::reservations::ReservedFor>(),
    codec::<crate::game::blueprint::Blueprint>(),
    codec::<crate::game::jobs::JobAssignment>(),
    codec::<crate::game::power::fuel::ReactorFuel>(),
    codec::<crate::game::allegiance::Allegiance>(),
    codec::<crate::game::fire::ItemCondition>(),
    codec::<crate::game::fire::Burning>(),
    codec::<crate::game::skills::Skills>(),
    codec::<crate::game::power::fault::ReactorFault>(),
    codec::<crate::game::skills::Practice>(),
    codec::<crate::game::fire::TileFire>(),
    codec::<crate::game::defence::UnderArms>(),
    codec::<crate::game::jobs::outside::Outing>(),
    codec::<crate::game::looting::Looting>(),
    codec::<crate::game::mood::Mood>(),
    codec::<crate::game::spots::Spot>(),
    codec::<crate::game::left_alone::LeftAlone>(),
    codec::<crate::game::spacewalk::drift::Drifting>(),
    codec::<InstalledParts>(),
    codec::<VisorOpen>(),
    codec::<MadeOf>(),
    codec::<crate::game::clock::Schedule>(),
    codec::<crate::game::sleep::Rest>(),
    codec::<crate::game::fun::Fun>(),
    codec::<crate::game::traits::Traits>(),
    codec::<crate::game::ai::encounter::Encounter>(),
    codec::<crate::game::ai::encounter::danger::TurnedBack>(),
    codec::<crate::game::remains::holder::Holder>(),
    codec::<crate::game::remains::Remains>(),
    codec::<crate::game::remains::flung::Flung>(),
    codec::<crate::game::medical::MedicalOrders>(),
    codec::<crate::game::breach::ArmedCharge>(),
    codec::<crate::game::melee::Swing>(),
];

/// Every saved component of `entity`, in [`CODECS`] order.
pub(crate) fn save_components(world: &World, entity: &EntityRef) -> Vec<ComponentRecord> {
    CODECS
        .iter()
        .filter_map(|c| (c.save)(world, entity))
        .collect()
}

fn place(p: Position) -> PlaceRecord {
    (p.grid.0, p.x, p.y, p.z)
}

fn item_record(i: &Item) -> ItemRecord {
    ItemRecord {
        item_type_id: i.item_type_id,
        stack_count: i.stack_count,
        max_stack: i.max_stack,
        variant: i.variant,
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
        variant: r.variant,
    })
}

impl Persist for Position {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Position(place(*self))
    }
}

impl Persist for Crew {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Crew
    }
}

impl Persist for Item {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Item(item_record(self))
    }
}

/// The `PersistId` of `entity` (every carried item has one).
fn id_of(world: &World, entity: Entity) -> u64 {
    world.get::<PersistId>(entity).map_or(0, |p| p.0)
}

impl Persist for Contents {
    fn record(&self, world: &World) -> ComponentRecord {
        ComponentRecord::Contents(self.0.iter().map(|&e| id_of(world, e)).collect())
    }
}

impl Persist for Equipment {
    fn record(&self, world: &World) -> ComponentRecord {
        let mut worn: Vec<_> = self.filled().map(|(s, e)| (s, id_of(world, e))).collect();
        worn.sort_unstable_by_key(|&(s, _)| s);
        ComponentRecord::Equipment(EquipmentRecord {
            active: self.active,
            worn,
        })
    }
}

impl Persist for Heading {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Heading(*self)
    }
}

impl Persist for Path {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Path(self.0.iter().copied().map(place).collect())
    }
}

impl Persist for MoveSpeed {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::MoveSpeed(self.ticks_per_step)
    }
}

impl Persist for StepCooldown {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::StepCooldown(self.0)
    }
}

impl Persist for OpenedDoor {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::OpenedDoor(self.0.iter().copied().map(place).collect())
    }
}

impl Persist for CrewRole {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::CrewRole(self.0 as u8)
    }
}

impl Persist for Routine {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Routine(RoutineRecord {
            def_index: self.def_index,
            phase: match self.phase {
                Phase::Home => 0,
                Phase::Work => 1,
            },
            idle_ticks_left: self.idle_ticks_left,
            replan_ticks_left: self.replan_ticks_left,
        })
    }
}

impl Persist for crate::game::medical::Body {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Body(Box::new(self.clone()))
    }
}

impl Persist for crate::game::medical::GasTank {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::GasTank(self.0)
    }
}

impl Persist for crate::game::medical::MedicineContents {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Medicine(self.0)
    }
}

impl Persist for crate::game::medical::Treating {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Treating(*self)
    }
}

impl Persist for crate::game::guns::Rounds {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Rounds(self.0)
    }
}

impl Persist for crate::game::guns::GunLoad {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::GunLoad(*self)
    }
}

impl Persist for crate::game::guns::Stance {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Stance(*self)
    }
}

impl Persist for crate::game::guns::Projectile {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Projectile(*self)
    }
}

impl Persist for OrderQueue {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Orders(self.orders.iter().copied().collect(), self.acted)
    }
}

impl Persist for GraceWait {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::GraceWait(self.0)
    }
}

impl Persist for crate::game::power::fuel::ReactorFuel {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::ReactorFuel(self.0)
    }
}

impl Persist for crate::game::power::fault::ReactorFault {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::ReactorFault
    }
}

impl Persist for crate::game::allegiance::Allegiance {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Allegiance(self.0)
    }
}

impl Persist for crate::game::fire::ItemCondition {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::ItemCondition(self.burn_left)
    }
}

impl Persist for crate::game::fire::Burning {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Burning
    }
}

impl Persist for crate::game::fire::TileFire {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::TileFire(*self)
    }
}

impl Persist for crate::game::defence::UnderArms {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::UnderArms(self.clone())
    }
}

impl Persist for crate::game::jobs::outside::Outing {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Outing(self.clone())
    }
}

impl Persist for crate::game::spots::Spot {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Spot(*self)
    }
}

impl Persist for crate::game::spacewalk::drift::Drifting {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Drifting(*self)
    }
}

impl Persist for VisorOpen {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::VisorOpen
    }
}

impl Persist for MadeOf {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::MadeOf(self.clone())
    }
}

impl Persist for InstalledParts {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::InstalledParts(self.clone())
    }
}

impl Persist for crate::game::left_alone::LeftAlone {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::LeftAlone
    }
}

impl Persist for crate::game::looting::Looting {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Looting(self.clone())
    }
}

impl Persist for crate::game::jobs::JobAssignment {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::JobAssignment(*self)
    }
}

impl Persist for crate::game::blueprint::Blueprint {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Blueprint(self.clone())
    }
}

impl Persist for crate::game::clock::Schedule {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Schedule(*self)
    }
}

impl Persist for crate::game::fun::Fun {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Fun(self.clone())
    }
}

impl Persist for crate::game::traits::Traits {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Traits(self.clone())
    }
}

impl Persist for crate::game::ai::encounter::Encounter {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Encounter(self.clone())
    }
}

impl Persist for crate::game::ai::encounter::danger::TurnedBack {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::TurnedBack(self.clone())
    }
}

impl Persist for crate::game::remains::holder::Holder {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Holder(self.clone())
    }
}

impl Persist for crate::game::remains::Remains {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Remains(*self)
    }
}

impl Persist for crate::game::remains::flung::Flung {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Flung(*self)
    }
}

impl Persist for crate::game::sleep::Rest {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Rest(self.clone())
    }
}

impl Persist for crate::game::mood::Mood {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Mood(self.clone())
    }
}

impl Persist for crate::game::skills::Skills {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Skills(*self)
    }
}

impl Persist for crate::game::skills::Practice {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Practice(*self)
    }
}

impl Persist for crate::game::reservations::ReservedFor {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::ReservedFor(*self)
    }
}

impl Persist for crate::game::pull::Pulling {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Pulling(self.0)
    }
}

impl Persist for crate::game::medical::Lying {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Lying
    }
}

impl Persist for crate::game::medical::BloodLeft {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::BloodLeft(self.0)
    }
}

impl Persist for crate::game::medical::IvLine {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::IvLine(*self)
    }
}

impl Persist for crate::game::medical::Operation {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Operation(*self)
    }
}

impl Persist for crate::game::medical::MedicalOrders {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::MedicalOrders(self.clone())
    }
}

impl Persist for crate::game::breach::ArmedCharge {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::ArmedCharge(*self)
    }
}

impl Persist for crate::game::melee::Swing {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Swing(*self)
    }
}

impl Persist for crate::game::medical::OrganDamage {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::OrganDamage(self.0)
    }
}

impl Persist for StorageUnit {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::StorageUnit
    }
}

impl Persist for Decoration {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::Decoration(self.kind)
    }
}

impl Persist for ConstructionSite {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::ConstructionSite(self.action, self.progress)
    }
}

impl Persist for WorkingOn {
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::WorkingOn(place(self.0))
    }
}

impl Persist for Piloting {
    fn record(&self, _: &World) -> ComponentRecord {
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
    fn record(&self, _: &World) -> ComponentRecord {
        ComponentRecord::StatOverrides(self.clone())
    }
}

/// What reading a record back checks against: the loaded grids (every
/// place is on a map) and the save's definitions.
pub(crate) struct LoadContext<'a> {
    pub grids: &'a Grids,
    pub defs: &'a Defs,
    pub sectors: &'a crate::game::sector::SectorMap,
    /// Every loaded entity by `PersistId`, for records that name others.
    pub ids: &'a BTreeMap<u64, Entity>,
}

/// What is wrong with a saved [`Drifting`], if anything: in no sector, or
/// further out or faster than sums on it are safe for.
///
/// [`Drifting`]: crate::game::spacewalk::drift::Drifting
fn drift_fault(
    body: &crate::game::spacewalk::drift::Drifting,
    sectors: &crate::game::sector::SectorMap,
) -> Option<&'static str> {
    use crate::game::grid::TRANSFORM_UNITS_PER_TILE as TILE;
    let within = |v: i64, tiles: i64| (-tiles * TILE..=tiles * TILE).contains(&v);
    if !sectors.has(body.sector) {
        return Some("in no sector there is");
    }
    if !within(body.x, 10_000_000) || !within(body.y, 10_000_000) {
        return Some("too far out");
    }
    (!within(body.vx, 100) || !within(body.vy, 100)).then_some("too fast")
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

    /// `Err` when `action` is of a material the save's definitions lack.
    fn site_action(&self, action: &SiteAction) -> Result<(), String> {
        if action.shape().is_some() && !action.takes_shape(&self.defs) {
            return Err("a site for a shape of what has none".to_string());
        }
        match &action.plain() {
            SiteAction::BuildMaterial(id) if self.defs.material(*id).is_none() => {
                Err(format!("a site of unknown material {}", id.0))
            }
            SiteAction::BuildObject(kind)
                if self.defs.decoration(*kind).is_none_or(|d| !d.buildable) =>
            {
                Err(format!("a site of unknown object kind {kind}"))
            }
            SiteAction::Refit(host) if self.defs.crafting.machine(*host).is_none() => {
                Err("new parts for what takes none".to_string())
            }
            SiteAction::RepairObject(kind) if self.defs.decoration(*kind).is_none() => {
                Err(format!("a repair of unknown object kind {kind}"))
            }
            SiteAction::Repair(repair) => {
                let fits = |id| self.defs.material(id).is_some_and(|m| m.of == repair.of);
                if repair.material.is_none_or(fits) {
                    Ok(())
                } else {
                    Err("a repair of an unknown material".to_string())
                }
            }
            _ => Ok(()),
        }
    }

    /// The entity with `PersistId` `id`; `Err` when the save has none.
    fn entity(&self, id: u64) -> Result<Entity, String> {
        self.ids
            .get(&id)
            .copied()
            .ok_or_else(|| format!("it names entity {id}, which the save does not have"))
    }
}

impl ComponentRecord {
    /// How many kinds of component a save keeps: the length of `CODECS`.
    pub const KINDS: usize = 67;

    /// The variant's place in declaration order, which is its place in
    /// `CODECS` and in an entity's list of records.
    pub fn kind(&self) -> usize {
        match self {
            Self::Position(_) => 0,
            Self::Crew => 1,
            Self::Item(_) => 2,
            Self::Contents(_) => 3,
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
            Self::Equipment(_) => 16,
            Self::StorageUnit => 17,
            Self::Body(_) => 18,
            Self::GasTank(_) => 19,
            Self::Medicine(_) => 20,
            Self::Treating(_) => 21,
            Self::Pulling(_) => 22,
            Self::Lying => 23,
            Self::BloodLeft(_) => 24,
            Self::IvLine(_) => 25,
            Self::Operation(_) => 26,
            Self::OrganDamage(_) => 27,
            Self::Rounds(_) => 28,
            Self::GunLoad(_) => 29,
            Self::Stance(_) => 30,
            Self::Projectile(_) => 31,
            Self::Orders(..) => 32,
            Self::GraceWait(_) => 33,
            Self::ReservedFor(_) => 34,
            Self::Blueprint(_) => 35,
            Self::JobAssignment(_) => 36,
            Self::ReactorFuel(_) => 37,
            Self::Allegiance(_) => 38,
            Self::ItemCondition(_) => 39,
            Self::Burning => 40,
            Self::Skills(_) => 41,
            Self::ReactorFault => 42,
            Self::Practice(_) => 43,
            Self::TileFire(_) => 44,
            Self::UnderArms(_) => 45,
            Self::Outing(_) => 46,
            Self::Looting(_) => 47,
            Self::Mood(_) => 48,
            Self::Spot(_) => 49,
            Self::LeftAlone => 50,
            Self::Drifting(_) => 51,
            Self::InstalledParts(_) => 52,
            Self::VisorOpen => 53,
            Self::MadeOf(_) => 54,
            Self::Schedule(_) => 55,
            Self::Rest(_) => 56,
            Self::Fun(_) => 57,
            Self::Traits(_) => 58,
            Self::Encounter(_) => 59,
            Self::TurnedBack(_) => 60,
            Self::Holder(_) => 61,
            Self::Remains(_) => 62,
            Self::Flung(_) => 63,
            Self::MedicalOrders(_) => 64,
            Self::ArmedCharge(_) => 65,
            Self::Swing(_) => 66,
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
            Self::Contents(ids) => {
                let inside = ids
                    .iter()
                    .map(|&id| ctx.entity(id))
                    .collect::<Result<_, _>>()?;
                entity.insert(Contents(inside));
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
                    2 => crate::game::routine::CrewRole::Assistant,
                    3 => crate::game::routine::CrewRole::Medic,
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
                    idle_ticks_left: r.idle_ticks_left,
                    replan_ticks_left: r.replan_ticks_left,
                });
            }
            Self::Decoration(kind) => {
                entity.insert(Decoration { kind: *kind });
            }
            Self::ConstructionSite(action, progress) => {
                ctx.site_action(action)?;
                entity.insert(ConstructionSite {
                    action: *action,
                    progress: *progress,
                });
            }
            Self::Orders(orders, acted) => {
                for order in orders {
                    ctx.place(place(order.at()), "an order's tile")?;
                    if let PawnOrder::Build { action, .. } = order {
                        ctx.site_action(action)?;
                    }
                }
                entity.insert(OrderQueue {
                    orders: orders.iter().copied().collect(),
                    acted: *acted,
                });
            }
            Self::GraceWait(ticks) => {
                entity.insert(GraceWait(*ticks));
            }
            Self::ReservedFor(claim) => {
                entity.insert(*claim);
            }
            Self::Blueprint(blueprint) => {
                ctx.site_action(&blueprint.action)?;
                if !blueprint.has_sane_needs(ctx.defs) {
                    return Err("a blueprint asks for parts that don't go in".into());
                }
                entity.insert(blueprint.clone());
            }
            Self::JobAssignment(assignment) => {
                entity.insert(*assignment);
            }
            Self::ReactorFuel(left) => {
                entity.insert(crate::game::power::fuel::ReactorFuel(*left));
            }
            Self::Allegiance(side) => {
                entity.insert(crate::game::allegiance::Allegiance(*side));
            }
            Self::ItemCondition(burn_left) => {
                entity.insert(crate::game::fire::ItemCondition {
                    burn_left: *burn_left,
                });
            }
            Self::UnderArms(under) => {
                entity.insert(under.clone());
            }
            Self::Spot(spot) => {
                entity.insert(*spot);
            }
            Self::Drifting(body) => {
                if let Some(why) = self::drift_fault(body, ctx.sectors) {
                    return Err(format!("adrift {why}"));
                }
                if entity.contains::<Position>() {
                    return Err("adrift, and on a grid as well".to_string());
                }
                entity.insert(*body);
            }
            Self::LeftAlone => {
                entity.insert(crate::game::left_alone::LeftAlone);
            }
            Self::Looting(looting) => {
                entity.insert(looting.clone());
            }
            Self::Outing(outing) => {
                entity.insert(outing.clone());
            }
            Self::TileFire(fire) => {
                entity.insert(*fire);
            }
            Self::Burning => {
                entity.insert(crate::game::fire::Burning);
            }
            Self::Practice(practice) => {
                entity.insert(*practice);
            }
            Self::Schedule(schedule) => {
                entity.insert(*schedule);
            }
            Self::Fun(fun) => {
                entity.insert(fun.clone());
            }
            Self::Traits(kept) => {
                entity.insert(kept.clone());
            }
            Self::Encounter(kept) => {
                entity.insert(kept.clone());
            }
            Self::TurnedBack(kept) => {
                entity.insert(kept.clone());
            }
            Self::Holder(kept) => {
                entity.insert(kept.clone());
            }
            Self::Remains(kept) => {
                entity.insert(*kept);
            }
            Self::Flung(kept) => {
                if entity.contains::<Position>() {
                    return Err("flying off, and on a grid as well".to_string());
                }
                entity.insert(*kept);
            }
            Self::Rest(rest) => {
                entity.insert(rest.clone());
            }
            Self::Mood(mood) => {
                entity.insert(mood.clone());
            }
            Self::Skills(skills) => {
                if skills.0.iter().any(|&l| l > crate::game::skills::MAX_SKILL) {
                    return Err(format!("a skill level over the most: {skills:?}"));
                }
                entity.insert(*skills);
            }
            Self::ReactorFault => {
                entity.insert(crate::game::power::fault::ReactorFault);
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
            Self::VisorOpen => {
                entity.insert(VisorOpen);
            }
            Self::MadeOf(made) => {
                entity.insert(made.clone());
            }
            Self::InstalledParts(parts) => {
                entity.insert(parts.clone());
            }
            Self::StatOverrides(overrides) => {
                entity.insert(overrides.clone());
            }
            Self::Equipment(record) => {
                let mut equipment = Equipment::default();
                equipment.active = record.active;
                for &(slot, id) in &record.worn {
                    equipment.set(slot, Some(ctx.entity(id)?));
                }
                entity.insert(equipment);
            }
            Self::StorageUnit => {
                // Its tile's kind and sides are filled in once every unit is
                // placed.
                entity.insert(StorageUnit {
                    kind: crate::game::world::TileKind::Storage,
                    access: Default::default(),
                });
            }
            Self::Body(body) => {
                if let Some(why) = body.over_limits(&ctx.defs.medical) {
                    return Err(format!("a body with {why}"));
                }
                let known = |p: &OrganPart| {
                    p.ware
                        .is_none_or(|w| ctx.defs.item(w.item).is_some_and(|d| d.organ.is_some()))
                };
                if !body.sockets.0.iter().flatten().all(known) {
                    return Err("a body with a part that is none".into());
                }
                entity.insert((**body).clone());
            }
            Self::GasTank(mix) => {
                entity.insert(crate::game::medical::GasTank(*mix));
            }
            Self::Medicine(mix) => {
                entity.insert(crate::game::medical::MedicineContents(*mix));
            }
            Self::Treating(t) => {
                entity.insert(*t);
            }
            Self::Pulling(id) => {
                entity.insert(crate::game::pull::Pulling(*id));
            }
            Self::Rounds(n) => {
                entity.insert(crate::game::guns::Rounds(*n));
            }
            Self::GunLoad(load) => {
                entity.insert(*load);
            }
            Self::Stance(stance) => {
                entity.insert(*stance);
            }
            Self::Projectile(shot) => {
                entity.insert(*shot);
            }
            Self::Lying => {
                entity.insert(crate::game::medical::Lying);
            }
            Self::BloodLeft(left) => {
                entity.insert(crate::game::medical::BloodLeft(*left));
            }
            Self::IvLine(line) => {
                entity.insert(*line);
            }
            Self::MedicalOrders(orders) => {
                entity.insert(orders.clone());
            }
            Self::ArmedCharge(charge) => {
                entity.insert(*charge);
            }
            Self::Swing(swing) => {
                entity.insert(*swing);
            }
            Self::Operation(op) => {
                entity.insert(*op);
            }
            Self::OrganDamage(damage) => {
                entity.insert(crate::game::medical::OrganDamage(*damage));
            }
        }
        Ok(())
    }
}
