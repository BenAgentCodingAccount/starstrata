//! Read-only views of the world for viewports: what stands where, the
//! items at the player's feet and the crew's plans. Plain data owned by
//! the simulation; renderers decide how each is drawn (sprites, layers),
//! so nothing here knows about drawing.

use bevy_ecs::world::EntityRef;

use crate::game::crafting::name_of;
use crate::game::engine::GameEngine;
use crate::game::grid::GridId;
use crate::game::read::with;
use crate::game::routine::{CrewRole, Phase};
use crate::game::world::{Heading, Item, Path, PersistId, Position};

mod adrift;
mod alerts;
mod ammo;
mod blueprints;
mod body_sheet;
mod breaking_in;
pub mod build_choices;
mod by_hand;
pub mod choices;
mod condition;
mod console;
mod copy;
pub mod crafting;
mod equipment;
mod fabricators;
mod fallen;
mod farming;
mod firefighting;
mod fun;
mod gear;
mod health;
mod held;
mod helm;
mod holders;
mod item;
mod load;
mod machines;
mod medicine;
mod mining;
mod mood;
mod order_tile;
mod parts;
mod people;
mod pipes;
mod power;
mod production;
mod pull;
mod resources;
mod rest;
mod rock;
mod scan;
mod schedule;
mod screens;
mod signals;
mod skills;
mod suit;
mod surgery;
mod system_map;
mod tile_things;
mod turrets;
mod under_floor;
mod way;
use crate::game::medical::surgery::parts::limbs_of;
pub use adrift::AdriftBody;
pub use alerts::{Alert, AlertKind};
pub use ammo::{AmmoView, StanceView};
pub use blueprints::BlueprintView;
pub use body_sheet::{BodySheet, OrderRow, PartRow, SocketRow};
pub use build_choices::{BuildSlot, Outcome};
pub use choices::{Choice, Choices, Column};
pub use condition::{ConditionView, Feeling, PartCondition};
pub use console::{FuelView, MachineIs, MachineView, Patient};
pub use equipment::{CarriedRow, ReachedContainer, SlotView, StorageUse};
pub use fabricators::{Expected, FabLine, FabRecipe, FabSlot, FabricatorView, MakerRow, Preview};
pub use fallen::{BodyView, Fallen};
pub use farming::{PlantView, TrayView};
pub use fun::FunView;
pub use gear::{Gear, Limbs};
pub use health::{HealthStatus, HealthView, PartHealth};
pub use helm::{HelmContact, HelmPost, HelmView};
pub use holders::{DrawerView, HolderView};
pub use item::ItemView;
pub use load::LoadView;
pub use medicine::MedicineView;
pub use mining::{DrillView, MiningView};
pub use mood::{MoodBand, MoodMark, MoodSheet, MoodState, ThoughtRow};
pub use order_tile::{OrderTile, StoredItems, TileItem};
pub use parts::{change_text, Fitted, PartsView, Socket};
pub use people::{Condition, PersonInView, RosterEntry};
pub use pipes::{EndView, GasView, WaterView};
pub use power::{GeneratorView, LightLoad};
pub use production::{ProductionMachine, Running, PRODUCTION};
pub(crate) use resources::for_sale;
pub(crate) use resources::owned_wares;
pub use resources::{Amount, ResourceCategory, ResourceGroup, ResourceRow};
pub use rest::RestView;
pub use scan::{InjuryView, PartScan, ScanView};
pub use schedule::ScheduleRow;
pub use screens::{Face, FaceLine, Graph, Series, Tone};
pub use signals::{WireView, WiredView};
pub use skills::{SkillRow, SkillSheet};
pub use suit::{ModuleState, SuitFlight, SuitModule, SuitTank, SuitView};
pub use system_map::{MapKnown, MapPing, MapSensor, MapShip, MapSite, SystemMapView};
pub use tile_things::TileThings;
pub use turrets::TurretAim;
pub use under_floor::LaidThing;
pub use way::{Leads, WayView};

/// What kind of thing stands on a tile, for drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThingKind {
    /// The player.
    Player,
    /// A crew member, by role when they have one.
    Crew(Option<CrewRole>),
    /// Someone of another side than the player's
    /// ([`crate::game::allegiance`]): a raider.
    Hostile,
    /// A decoration (a placed object), by kind (1 is the reactor).
    Decoration(u16),
    /// A loose item stack, by item type.
    Item(u16),
}

/// One thing on a level, in its grid's tile coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thing {
    /// What it is.
    pub kind: ThingKind,
    /// Tile column and row.
    pub position: (u32, u32),
    /// The way it faces (`Heading::S` for things that don't turn).
    pub heading: Heading,
    /// What it holds and wears, for anything with `Equipment` (the player
    /// and crew); [`Gear::NONE`] otherwise.
    pub gear: Gear,
    /// Whether the player possesses them.
    pub possessed: bool,
    /// Where the head of a person lying down (resting or down) points:
    /// [`crate::game::medical::head_of`].
    pub lying: Option<Heading>,
    /// Where on its tile a loose item lies.
    pub spot: crate::game::spots::Spot,
}

/// An item lying loose that has burnt some.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BurntItem {
    pub at: Position,
    /// Its item kind.
    pub kind: u16,
    /// Whether it is on fire now.
    pub alight: bool,
}

/// A single item stack on the ground, for the pick-up list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroundItemRow {
    /// The item entity's `PersistId`.
    pub id: u64,
    /// Item name (e.g., "Ration").
    pub name: String,
    /// Stack count on the tile.
    pub count: u16,
    /// How many of these a pick-up would take (into the hands and worn
    /// storage).
    pub fits: u16,
}

/// Debug info for a crew member, shown in the F3 overlay and F4 path view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrewDebug {
    /// Crew entity's PersistId.
    pub id: u64,
    /// Crew role name.
    pub role: &'static str,
    /// Current phase: "home" or "work".
    pub phase: &'static str,
    /// Crew position in tile coordinates.
    pub position: (u32, u32),
    /// Remaining path steps (empty when idle).
    pub path: Vec<(u32, u32)>,
}

/// Tile coordinates of a position, as views carry them.
fn tile_of(pos: &Position) -> (u32, u32) {
    (u32::from(pos.x), u32::from(pos.y))
}

impl GameEngine {
    /// Every person, decoration and loose item on level `z` of `grid`, in
    /// that order, each group in query order.
    ///
    /// This is how viewports see entities: they never query `engine.ecs`.
    pub fn things_on(&self, grid: GridId, z: i16) -> Vec<Thing> {
        let here = |pos: &Position| pos.grid == grid && pos.z == z;
        let mut things = Vec::new();

        // Each kind's entities that stand here, with where and how they face.
        let on_here = |entity: &EntityRef| {
            let pos = entity.get::<Position>().filter(|p| here(p))?;
            let heading = entity.get::<Heading>().copied().unwrap_or_default();
            Some((tile_of(pos), heading))
        };
        for entity in crate::game::people::people(&self.ecs) {
            if let Some((position, heading)) = on_here(&entity) {
                things.push(self.person_thing(&entity, position, heading));
            }
        }
        for (entity, decoration) in with::<crate::game::world::Decoration>(&self.ecs) {
            if let Some((position, _)) = on_here(&entity) {
                let kind = ThingKind::Decoration(decoration.kind);
                things.push(Thing {
                    kind,
                    position,
                    heading: Heading::S,
                    gear: Gear::NONE,
                    possessed: false,
                    lying: None,
                    spot: Default::default(),
                });
            }
        }
        for (entity, charge) in with::<crate::game::breach::ArmedCharge>(&self.ecs) {
            if let Some((position, _)) = on_here(&entity) {
                things.push(Thing {
                    kind: ThingKind::Item(charge.item),
                    position,
                    heading: Heading::S,
                    gear: Gear::NONE,
                    possessed: false,
                    lying: None,
                    spot: Default::default(),
                });
            }
        }
        for (entity, item) in with::<Item>(&self.ecs) {
            if let Some((position, _)) = on_here(&entity) {
                let kind = ThingKind::Item(item.item_type_id);
                things.push(Thing {
                    kind,
                    position,
                    heading: Heading::S,
                    gear: Gear::NONE,
                    possessed: false,
                    lying: None,
                    spot: entity.get().copied().unwrap_or_default(),
                });
            }
        }
        things
    }

    /// How the person `entity` looks at `position`, facing `heading`.
    fn person_thing(&self, entity: &EntityRef, position: (u32, u32), heading: Heading) -> Thing {
        // Possessed or not, crew look like crew; another side's people look
        // like theirs.
        let side = crate::game::allegiance::allegiance_of(&self.ecs, entity.id());
        let kind = if !side.is_player() {
            ThingKind::Hostile
        } else if entity.contains::<crate::game::test_room::Crew>() {
            let role = entity.get::<crate::game::world::CrewRole>();
            ThingKind::Crew(role.map(|r| r.0))
        } else {
            ThingKind::Player
        };
        let stance = entity.get::<crate::game::guns::Stance>();
        let wielded = stance.is_some_and(|s| s.wielded);
        let lying = crate::game::medical::head_of(&self.ecs, self.grids(), entity.id());
        let body = entity.get::<crate::game::medical::Body>();
        // Without a leg to stand on they crawl the way they face.
        let crawls = body.is_some_and(|b| b.is_legless());
        let lying = lying.or(crawls.then_some(heading));
        Thing {
            kind,
            position,
            // Lying, they are on their back.
            heading: lying.map_or(heading, |_| Heading::S),
            gear: entity
                .get::<crate::game::equipment::Equipment>()
                .map_or(Gear::NONE, |e| Gear::of(&self.ecs, e, wielded))
                .with_limbs(body.and_then(|b| limbs_of(self.defs(), b))),
            possessed: self.player() == Some(entity.id()),
            lying,
            spot: Default::default(),
        }
    }

    /// Every tile something burns on, tiles' own fires first, by `PersistId`.
    pub fn fires(&self) -> Vec<Position> {
        let mut found: Vec<(u64, Position)> = with::<crate::game::fire::TileFire>(&self.ecs)
            .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, *e.get::<Position>()?)))
            .collect();
        found.sort_unstable();
        let mut all: Vec<Position> = found.into_iter().map(|f| f.1).collect();
        for item in self.burnt_items().iter().filter(|i| i.alight) {
            if !all.contains(&item.at) {
                all.push(item.at);
            }
        }
        all
    }

    /// Every loose item that has burnt some, on fire or not, by
    /// `PersistId`.
    pub fn burnt_items(&self) -> Vec<BurntItem> {
        let mut found: Vec<(u64, BurntItem)> = with::<crate::game::fire::ItemCondition>(&self.ecs)
            .filter_map(|(e, _)| {
                let item = BurntItem {
                    at: *e.get::<Position>()?,
                    kind: e.get::<Item>()?.item_type_id,
                    alight: e.contains::<crate::game::fire::Burning>(),
                };
                Some((e.get::<PersistId>()?.0, item))
            })
            .collect();
        found.sort_unstable_by_key(|f| f.0);
        found.into_iter().map(|f| f.1).collect()
    }

    /// Items on the player's tile, sorted by ascending `PersistId`, with how
    /// many of each a pick-up would take.
    pub fn ground_items(&self) -> Vec<GroundItemRow> {
        let Some(player) = self.player() else {
            return Vec::new();
        };
        let Some(player_pos) = self.ecs.get::<Position>(player).copied() else {
            return Vec::new();
        };
        let mut rows: Vec<GroundItemRow> = Vec::new();
        for (entity, item) in with::<Item>(&self.ecs) {
            let (Some(persist_id), Some(pos)) =
                (entity.get::<PersistId>(), entity.get::<Position>())
            else {
                continue;
            };
            if *pos == player_pos {
                let space =
                    crate::game::equipment::rules::pickup_room(&self.ecs, player, entity.id());
                let name = name_of(&self.ecs, *item);
                rows.push(GroundItemRow {
                    id: persist_id.0,
                    name,
                    count: item.stack_count,
                    fits: item.stack_count.min(space),
                });
            }
        }
        rows.sort_by_key(|row| row.id);
        rows
    }

    /// Crew debug data for the F3 overlay and F4 path view: the crew on the
    /// view level, sorted by PersistId.
    pub fn crew_debug(&self) -> Vec<CrewDebug> {
        let (grid, z) = (self.view_grid().id, self.view_z());
        let mut crew: Vec<CrewDebug> = Vec::new();
        for (entity, _) in with::<crate::game::test_room::Crew>(&self.ecs) {
            let (Some(persist_id), Some(pos)) =
                (entity.get::<PersistId>(), entity.get::<Position>())
            else {
                continue;
            };
            if pos.grid != grid || pos.z != z {
                continue;
            }
            let role = entity.get::<crate::game::world::CrewRole>();
            let routine = entity.get::<crate::game::world::Routine>();
            let path = entity.get::<Path>();
            let role_name = role
                .map(|r| match r.0 {
                    CrewRole::Engineer => "engineer",
                    CrewRole::Quartermaster => "quartermaster",
                    CrewRole::Assistant => "assistant",
                    CrewRole::Medic => "medic",
                })
                .unwrap_or("crew");
            let phase_name = routine
                .map(|r| match r.phase {
                    Phase::Home => "home",
                    Phase::Work => "work",
                })
                .unwrap_or("idle");
            crew.push(CrewDebug {
                id: persist_id.0,
                role: role_name,
                phase: phase_name,
                position: tile_of(pos),
                path: path
                    .map(|p| {
                        p.0.iter()
                            .filter(|s| s.grid == pos.grid && s.z == pos.z)
                            .map(tile_of)
                            .collect()
                    })
                    .unwrap_or_default(),
            });
        }
        crew.sort_by_key(|c| c.id);
        crew
    }
}
