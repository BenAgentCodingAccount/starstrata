//! Save-format fingerprint test (Issue #128).
//!
//! Test-only: changes no game code. Asserts that the canonical save format
//! fingerprint stays pinned to `SAVE_VERSION`, so a format change without a
//! `SAVE_VERSION` bump fails.
//!
//! The fingerprint has two parts:
//!   * `structure_fingerprint`: the *shape* of `SimState` (field names and
//!     value kinds, never values), read from the serialized `ron::Value`.
//!   * `encodings_fingerprint`: the structural encodings the struct shape
//!     cannot show (tile discriminants, `SiteAction` codes, the RON text of
//!     every `PlayerCommand` and `TileState` variant, and the `underlay` u8),
//!     each read from the code itself.
//!
//! A change to either part changes the total fingerprint.

use starstrata::game::construction::{SiteAction, Structure};
use starstrata::game::engine::GameEngine;
use starstrata::game::fabricator::{self, Maker, Pick};
use starstrata::game::state::{ComponentRecord, SimState, TileStateRecord};
use starstrata::game::world::{
    tile_to_discriminant, PlayerCommand, SubfloorKind, SubfloorSet, TileKind, TileMap, TileState,
    Underlay,
};
use starstrata::launcher::save_system::SAVE_VERSION;

/// FNV-1a 64-bit parameters (same style as `GameEngine::canonical_hash`).
const FNV_OFFSET: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;

/// Hash bytes into an FNV-1a running hash.
fn feed(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= b as u64;
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

/// Hash a single `ron::Value`'s shape: field names and value kinds, never
/// values. Numbers contribute only the kind `number`, so changing a number's
/// value (e.g. a tick count) does not change the fingerprint.
fn hash_value(hash: &mut u64, value: &ron::Value) {
    match value {
        ron::Value::Bool(_) => feed(hash, b"bool"),
        ron::Value::Char(_) => feed(hash, b"char"),
        ron::Value::Number(_) => feed(hash, b"number"),
        ron::Value::String(s) => {
            feed(hash, b"string");
            feed(hash, s.as_bytes());
        }
        ron::Value::Unit => feed(hash, b"unit"),
        ron::Value::Option(opt) => {
            feed(hash, b"option");
            match opt {
                Some(v) => {
                    feed(hash, b"some");
                    hash_value(hash, v);
                }
                None => feed(hash, b"none"),
            }
        }
        ron::Value::Seq(seq) => {
            feed(hash, b"seq");
            feed(hash, &(seq.len() as u64).to_ne_bytes());
            for v in seq {
                hash_value(hash, v);
            }
        }
        ron::Value::Map(map) => {
            feed(hash, b"map");
            feed(hash, &(map.len() as u64).to_ne_bytes());
            for (k, v) in map.iter() {
                if let ron::Value::String(name) = k {
                    feed(hash, b"key");
                    feed(hash, name.as_bytes());
                } else {
                    hash_value(hash, k);
                }
                hash_value(hash, v);
            }
        }
    }
}

/// Hash one structural encoding value explicitly (its bytes matter, unlike
/// generic numbers inside the struct shape).
fn feed_u8(hash: &mut u64, label: &[u8], value: u8) {
    feed(hash, label);
    feed(hash, &[value]);
}

/// Fingerprint of the structural encodings that `SimState`'s shape can't show.
///
/// Every encoding is read from the code itself — never hard-coded literals:
///   * one `tile_discriminant:` entry per `TileKind`, via `tile_to_discriminant`;
///   * the RON text of every `Structure`'s build and one example of every
///     other `SiteAction`;
///   * the RON text of one example of every `PlayerCommand` and every
///     `TileState` variant, as a save writes them (variant and field names);
///   * every `underlay:` meaning, read from `sim_state()` of engines whose
///     map underlay is `Ground`, `Space` and `Open`.
fn default_encodings() -> Vec<(&'static [u8], u8)> {
    let mut table: Vec<(&'static [u8], u8)> = Vec::new();

    for kind in [
        TileKind::Wall,
        TileKind::Floor,
        TileKind::Door,
        TileKind::Airlock,
        TileKind::Machine,
        TileKind::Storage,
        TileKind::Ground,
        TileKind::Space,
        TileKind::Subfloor,
        TileKind::Lamp,
        TileKind::Helm,
    ] {
        table.push((b"tile_discriminant:", tile_to_discriminant(kind)));
    }

    for kind in SubfloorKind::ALL {
        for byte in SubfloorSet::only(kind).bits().to_le_bytes() {
            table.push((b"laid_bits:", byte));
        }
    }
    push_ron_texts(&mut table, "site_action", &sample_site_actions());

    // Every saved component's name and place in an entity's list: a RON
    // value keeps neither (`ron::Value` drops enum variant names).
    let components = sample_components();
    assert_eq!(components.len(), ComponentRecord::KINDS, "one of each kind");
    for record in &components {
        let text = ron::ser::to_string(record).expect("ron serialize");
        let name = text.split('(').next().unwrap_or_default();
        let label = format!("component {name}:").into_bytes().leak();
        table.push((label, record.kind() as u8));
    }

    // Every saved command and tile state as the save writes it: renaming a
    // variant or a field changes its text. `ron::Value` drops variant
    // names, so the structure fingerprint can't see them.
    push_ron_texts(&mut table, "command", &sample_commands());
    push_ron_texts(&mut table, "variant", &[sample_variant()]);
    push_ron_texts(&mut table, "tile_state", &sample_tile_states());

    // Every `underlay` meaning, read from `sim_state().underlay`.
    for underlay in [Underlay::Ground, Underlay::Space, Underlay::Open] {
        let mut map = TileMap::filled(4, 4, TileKind::Floor);
        map.set_underlay(underlay);
        let eng = GameEngine::new(map);
        table.push((b"underlay:", eng.sim_state().grids[0].levels[0].underlay));
    }

    table
}

/// One example of every `PlayerCommand` variant, in declaration order.
/// `every_variant_has_an_example` checks the list against the variants
/// serde knows, so a new variant fails until it is added here.
fn sample_commands() -> Vec<PlayerCommand> {
    vec![
        PlayerCommand::Move(starstrata::game::MoveIntent::right()),
        PlayerCommand::Interact,
        PlayerCommand::UseTile { dx: 1, dy: 1 },
        PlayerCommand::PickUp { item: 7, count: 2 },
        PlayerCommand::Drop { item: 4, count: 3 },
        PlayerCommand::Place {
            item: 4,
            count: 5,
            dx: 1,
            dy: 0,
            spot: starstrata::game::spots::Spot { x: 5, y: -5 },
        },
        PlayerCommand::MoveItem {
            item: 4,
            count: 1,
            to: starstrata::game::equipment::ItemPlace::Slot(
                starstrata::game::equipment::EquipSlot::Back,
            ),
        },
        PlayerCommand::SwapHands,
        PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        },
        PlayerCommand::PlaceTurned {
            action: SiteAction::Build(Structure::Bunk),
            facing: starstrata::game::world::Heading::E,
        },
        PlayerCommand::PlaceMade {
            action: SiteAction::Deconstruct,
            facing: Some(starstrata::game::heading::Heading::W),
            picks: [starstrata::game::fabricator::Pick::This(sample_ware())]
                .into_iter()
                .collect(),
        },
        PlayerCommand::CancelSite,
        PlayerCommand::Face { dx: 1, dy: 0 },
        PlayerCommand::DebugBoardNextGrid,
        PlayerCommand::Dock,
        PlayerCommand::Undock,
        PlayerCommand::Transit {
            to: starstrata::game::sector::SectorId(1),
        },
        PlayerCommand::SetMining { on: true },
        PlayerCommand::SetAutoMine { on: true },
        PlayerCommand::MarkRock {
            at: starstrata::game::world::Position::primary(1, 2),
            on: true,
        },
        PlayerCommand::Helm {
            forward: 1,
            strafe: -1,
            turn: 0,
        },
        PlayerCommand::LeaveHelm,
        PlayerCommand::Climb { up: true },
        PlayerCommand::ToggleInternals,
        PlayerCommand::ToggleHelmetSeal { sealed: true },
        PlayerCommand::DebugHurt {
            kind: starstrata::game::medical::DamageKind::Burn,
            part: Some(starstrata::game::medical::BodyPart::LeftArm),
            amount: 500,
        },
        PlayerCommand::DebugHeal,
        PlayerCommand::HangIv {
            item: 6,
            dx: 1,
            dy: 0,
        },
        PlayerCommand::HookIv {
            patient: 2,
            hook: true,
        },
        PlayerCommand::SleeperInject {
            dx: 0,
            dy: -1,
            reagent: starstrata::game::medical::Reagent::Dexalin,
        },
        PlayerCommand::Operate {
            patient: 2,
            start: Some((
                starstrata::game::medical::OperationKind::Repair,
                starstrata::game::medical::Organ::Liver,
            )),
        },
        PlayerCommand::Rest { down: true },
        PlayerCommand::Pull { target: Some(3) },
        PlayerCommand::ThrowOut { target: 3 },
        PlayerCommand::Treat {
            item: 4,
            part: starstrata::game::medical::BodyPart::RightLeg,
            patient: Some(9),
        },
        PlayerCommand::TransferReagents { from: 4, to: 5 },
        PlayerCommand::Fire { x: 65536, y: -1 },
        PlayerCommand::Wield,
        PlayerCommand::LoadAmmo { ammo: 4, into: 5 },
        PlayerCommand::Unload { item: 5 },
        PlayerCommand::Reload,
        PlayerCommand::Refuel { item: 6 },
        PlayerCommand::Refine { item: Some(6) },
        PlayerCommand::Fabricate { item: Some(6) },
        PlayerCommand::Stock { item: 7 },
        PlayerCommand::Fit { item: 7 },
        PlayerCommand::ManSensors,
        PlayerCommand::Farm,
        PlayerCommand::Loot {
            from: 2,
            item: Some(7),
        },
        PlayerCommand::Spray { dx: 2, dy: -1 },
        PlayerCommand::PlantCharge {
            at: starstrata::game::world::Position::primary(2, 3),
        },
        PlayerCommand::Strike { who: 3 },
        PlayerCommand::TalkDown { who: 3 },
        PlayerCommand::TakeBunk {
            at: starstrata::game::world::Position::primary(2, 3),
        },
        PlayerCommand::Play {
            at: starstrata::game::world::Position::primary(2, 3),
        },
        PlayerCommand::Holder {
            at: starstrata::game::world::Position::primary(2, 3),
            act: starstrata::game::remains::holder::HolderAct::Open(1),
        },
        PlayerCommand::PushOff { dx: 1, dy: 0 },
        PlayerCommand::ToggleSuitRcs { on: true },
        PlayerCommand::SteerDrift {
            thrust: 1,
            strafe: 0,
            turn: -1,
        },
    ]
}

/// Every structure's build, then one example of every other `SiteAction`
/// variant, in declaration order (checked like [`sample_commands`]).
fn sample_site_actions() -> Vec<SiteAction> {
    let builds = Structure::ALL.into_iter().map(SiteAction::Build);
    let side = starstrata::game::world::Heading::N;
    let kind = starstrata::game::world::FixtureKind::WALL_LIGHT;
    let slanted = sample_shape();
    builds
        .chain([
            SiteAction::BuildMaterial(starstrata::game::defs::MaterialId(1)),
            SiteAction::Shaped(
                starstrata::game::construction::Shapeable::Structure(Structure::Wall),
                slanted,
            ),
            SiteAction::Shaped(
                starstrata::game::construction::Shapeable::Material(
                    starstrata::game::defs::MaterialId(1),
                ),
                slanted,
            ),
            SiteAction::BuildObject(1),
            SiteAction::Deconstruct,
            SiteAction::Mount { kind, side },
            SiteAction::Unmount { side },
            SiteAction::Lay(SubfloorKind::Cable),
            SiteAction::Lay(SubfloorKind::Cable2),
            SiteAction::Lay(SubfloorKind::Cable3),
            SiteAction::TakeUp(SubfloorKind::Cable),
            SiteAction::TakeUp(SubfloorKind::Cable2),
            SiteAction::TakeUp(SubfloorKind::Cable3),
            SiteAction::Repair(starstrata::game::repair::Repair {
                of: TileKind::Window,
                material: Some(starstrata::game::defs::MaterialId(1)),
                harm: starstrata::game::repair::Harm::Damaged(
                    starstrata::game::structure_damage::DamageStage::Light,
                ),
            }),
            SiteAction::Repair(starstrata::game::repair::Repair {
                of: TileKind::Helm,
                material: None,
                harm: starstrata::game::repair::Harm::Broken,
            }),
            SiteAction::RepairObject(1),
            SiteAction::Refit(starstrata::game::defs::Host::Object(1)),
        ])
        .collect()
}

fn sample_shape() -> starstrata::game::world::TileShape {
    use starstrata::game::world::{ShapeForm, TileShape};
    TileShape::new(ShapeForm::Low, 1, true)
}

/// One example of every `TileState` variant, in declaration order (checked
/// like [`sample_commands`]).
fn sample_tile_states() -> Vec<TileState> {
    vec![
        TileState::Door { open: true },
        TileState::Airlock { sealed: true },
        TileState::Machine { on: true },
        TileState::Working { on: true },
    ]
}

/// Push the RON text of each value as a label, with its place in the list.
fn push_ron_texts<T: serde::Serialize>(
    table: &mut Vec<(&'static [u8], u8)>,
    what: &str,
    values: &[T],
) {
    for (i, value) in values.iter().enumerate() {
        let text = ron::ser::to_string(value).expect("ron serialize");
        let label = format!("{what} {text}:").into_bytes().leak();
        table.push((label, i as u8));
    }
}

/// The variant name a value's RON text starts with: `Helm(...)` is `Helm`.
fn variant_name<T: serde::Serialize>(value: &T) -> String {
    let text = ron::ser::to_string(value).expect("ron serialize");
    text.split('(').next().unwrap_or_default().to_string()
}

/// Every variant name `T`'s derived `Deserialize` accepts, in declaration
/// order, read from the error a made-up variant gets.
fn serde_variants<T: serde::de::DeserializeOwned + std::fmt::Debug>() -> Vec<String> {
    match ron::de::from_str::<T>("NoSuchVariantEver").map(|_| ()) {
        Err(ron::error::SpannedError {
            code: ron::Error::NoSuchEnumVariant { expected, .. },
            ..
        }) => expected.iter().map(|s| s.to_string()).collect(),
        other => panic!("expected an unknown-variant error, got {other:?}"),
    }
}

/// Fingerprint of an encoding table: each `(label, u8)` entry hashed with its
/// bytes. The table is a parameter so a test can feed a changed table.
fn encodings_fingerprint(table: &[(&'static [u8], u8)]) -> u64 {
    let mut hash: u64 = FNV_OFFSET;
    for &(label, value) in table {
        feed_u8(&mut hash, label, value);
    }
    hash
}

/// Fingerprint of `SimState`'s structure: field names and value kinds, never
/// values. Changing a sample value (tick count etc.) does not change this.
fn structure_fingerprint(state: &SimState) -> u64 {
    let mut hash: u64 = FNV_OFFSET;

    let ron_text = ron::ser::to_string(state).expect("ron serialize");
    let value: ron::Value = ron::de::from_str(&ron_text).expect("ron parse");
    hash_value(&mut hash, &value);

    hash
}

/// Total save-format fingerprint: structure plus encodings.
fn save_format_fingerprint(state: &SimState) -> u64 {
    let mut hash: u64 = FNV_OFFSET;
    let structure = structure_fingerprint(state).to_ne_bytes();
    let encodings = encodings_fingerprint(&default_encodings()).to_ne_bytes();
    feed(&mut hash, &structure[..]);
    feed(&mut hash, &encodings[..]);
    hash
}

/// A fixed definitions table with one entry per table and every field set.
/// Built by hand, not read from `assets/defs/`, so editing the files never
/// changes the fingerprint.
fn sample_defs() -> starstrata::game::Defs {
    use starstrata::game::defs::{
        CharacterDef, DecorationDef, EncumbranceDef, HeadingLayers, ItemDef, Layer, LayersDef,
        OutfitDef, OutfitItem, SlotDef, SlotFit, StorageDef, StructureDef, TileDef, Who,
    };
    use starstrata::game::equipment::EquipSlot;
    use starstrata::game::routine::{CrewRole, RoomRect, RoutineDef, RoutineSpot};
    let spot = RoutineSpot {
        grid: 1,
        z: -1,
        x: 2,
        y: 3,
        room: RoomRect {
            min: (1, 2),
            max: (3, 4),
        },
    };
    use starstrata::game::defs::{CropDef, CropsDef, TrayDef};
    starstrata::game::Defs {
        crops: CropsDef {
            tray: TrayDef {
                step_s: 5,
                holds_ml: 60,
                drinks_ml: 1,
                tend_from_s: 600,
                neglected_s: 1200,
                rots_s: 900,
                least_pa: 30_000,
                cold_ck: 27_800,
                hot_ck: 31_800,
                breathes: 800,
                mends: 6,
                plant_ticks: 40,
                tend_ticks: 41,
                harvest_ticks: 42,
                clear_ticks: 30,
            },
            strains: [(starstrata::game::farming::Strain::Dry, 5)].into(),
            crops: vec![CropDef {
                id: 1,
                name: "Potatoes".to_string(),
                item: 118,
                gives: 3,
                grow_s: 1200,
                sprite: "tiles/crops/potato".to_string(),
            }],
        },
        build_menu: Vec::new(),
        item_text: Vec::new(),
        signals: starstrata::game::defs::SignalsDef {
            button_ticks: 1,
            people_reach: 2,
            most: 3,
        },
        pipes: starstrata::game::defs::PipesDef {
            water: starstrata::game::Defs::builtin().pipes.water,
            pipe_volume: 1,
            tank_volume: 2,
            most_kpa: 5,
            step_kpa: 6,
            movers: vec![starstrata::game::defs::MoverDef {
                kind: TileKind::AirVent,
                per_tick: 1,
                kpa: 2,
                gas: Some(starstrata::game::atmosphere::Gas::N2),
                behind: Some(1),
                ahead: Some(2),
                makes: 3,
                cleans: true,
                oxygen_pa: 4,
            }],
        },
        paint: starstrata::game::defs::PaintDefs {
            colors: vec![starstrata::game::defs::PaintColorDef {
                id: starstrata::game::defs::PaintColorId(1),
                name: "White".to_string(),
                color: (1, 2, 3),
            }],
            patterns: vec![starstrata::game::defs::PaintPatternDef {
                id: starstrata::game::defs::PaintPatternId(1),
                name: "Border".to_string(),
                sprite: "tiles/paint/border".to_string(),
                turns: true,
            }],
            emblems: vec![starstrata::game::defs::EmblemDef {
                id: starstrata::game::defs::EmblemId(1),
                name: "Crest".to_string(),
                sprite: "tiles/emblems/crest".to_string(),
                size: (4, 4),
            }],
        },
        displays: starstrata::game::defs::DisplaysDef {
            station_names: vec!["Port Verity".to_string()],
            departments: vec![starstrata::game::defs::DepartmentDef {
                id: starstrata::game::defs::DepartmentId(1),
                name: "Cargo".to_string(),
                color: (1, 2, 3),
                emblem: starstrata::game::defs::EmblemId(1),
            }],
            pictures: vec![starstrata::game::defs::PictureDef {
                id: starstrata::game::defs::PictureId(1),
                name: "Lake".to_string(),
                sprite: "entities/pictures/lake".to_string(),
            }],
        },
        materials: vec![starstrata::game::defs::MaterialDef {
            id: starstrata::game::defs::MaterialId(1),
            of: TileKind::Window,
            name: "Reinforced window".to_string(),
            frame: (1, 2, 3),
            glass: Some(starstrata::game::defs::GlassDef {
                color: (1, 2, 3),
                opacity: 110,
            }),
            cost: vec![(1, 4)],
            toughness: Some(starstrata::game::defs::Toughness {
                integrity: 300,
                threshold: 30,
                resist: vec![(starstrata::game::medical::DamageKind::Burn, 80)],
                debris: vec![(1, 1)],
                salvage: vec![(1, 2)],
            }),
        }],
        items: vec![ItemDef {
            sharp: Some(starstrata::game::defs::SharpDef {
                damage: 5,
                bleed: 10,
            }),
            melee: Some(starstrata::game::defs::MeleeDef {
                damage: 8,
                kind: starstrata::game::medical::DamageKind::Brute,
                ticks: 8,
                cuts_user_pct: 50,
            }),
            thrown: Some(starstrata::game::defs::ThrownDef {
                damage: 6,
                kind: starstrata::game::medical::DamageKind::Brute,
            }),
            burns: Some(starstrata::game::defs::BurnDef {
                ignite_temp: 60_000,
                burn_ticks: 200,
                heat: 1500,
                oxygen: 450,
            }),
            explodes: Some(starstrata::game::defs::ExplosionDef {
                radius: 3,
                damage: 120,
                demolition_pct: 200,
                heat: 30_000,
            }),
            id: 1,
            name: "Wrench".to_string(),
            max_stack: 1,
            mass_g: 300,
            volume_ml: 200,
            value: 4,
            default_use: starstrata::game::Use::PickUp,
            slots: vec![EquipSlot::Belt],
            storage: Some(StorageDef {
                capacity_ml: 4000,
                max_item_ml: 1000,
                allows: vec!["tool".to_string()],
                passes_on: true,
            }),
            tags: vec!["tool".to_string()],
            suit_storage_allows: vec!["tank".to_string()],
            sprite: "entities/items/wrench".to_string(),
            worn_sprite: "entities/worn/wrench".to_string(),
            held_sprite: "entities/held/wrench".to_string(),
            size: Some(starstrata::game::defs::SizeClass::Bulky),
            protection: starstrata::game::defs::Protection {
                seals: true,
                cold_pct: 50,
                heat_pct: 10,
                breath_mask: true,
            },
            armor: Some(starstrata::game::defs::ArmorDef {
                covers: vec![starstrata::game::medical::BodyPart::Chest],
                against: vec![starstrata::game::defs::ArmorRating {
                    kind: starstrata::game::medical::DamageKind::Brute,
                    threshold: 8,
                    pct: 50,
                }],
            }),
            charge: Some(starstrata::game::defs::ChargeDef {
                fuse_ticks: 50,
                breach: (600, 400),
                blast: starstrata::game::defs::ExplosionDef {
                    radius: 1,
                    damage: 40,
                    demolition_pct: 50,
                    heat: 0,
                },
                gas: starstrata::game::defs::HotGas {
                    gas: starstrata::game::atmosphere::Gas::CO2,
                    amount: 2_000_000,
                    temperature: 90_000,
                },
            }),
            gun: Some(starstrata::game::defs::GunDef {
                cutter: true,
                feed: starstrata::game::defs::GunFeed::Loose { item: 1, holds: 6 },
                handling: starstrata::game::defs::HandlingChange {
                    one: starstrata::game::defs::HoldChange {
                        spread: Some(1),
                        recoil: Some(2),
                        recovery: Some(3),
                        moving: Some(4),
                    },
                    two: starstrata::game::defs::HoldChange::default(),
                    ready_ticks: Some(1),
                    wield_ticks: Some(2),
                    wield_step_ticks: Some(3),
                },
                shot_ticks: 3,
                shot: starstrata::game::defs::ShotDef {
                    speed: 300,
                    range: 30,
                    damage: 20,
                    kind: starstrata::game::medical::DamageKind::Brute,
                    demolition_pct: 100,
                    stagger_ticks: 1,
                    drops: Some(1),
                    casing: Some(1),
                    severs: Some((
                        starstrata::game::medical::sever::Sever {
                            from: 5,
                            permille: 6,
                        },
                        7,
                    )),
                },
                pellets: 6,
                pellet_spread: 5,
            }),
            clip: Some(starstrata::game::defs::ClipDef {
                holds: 12,
                round: Some(1),
            }),
            lamp: 5,
            gas_capacity: 100,
            medicine: Some(starstrata::game::defs::MedicineDef {
                kind: starstrata::game::defs::MedicineKind::Syringe,
                capacity: 1500,
                contents: vec![(starstrata::game::medical::Reagent::Kelotane, 500)],
                ticks: 30,
            }),
            food: Some(starstrata::game::defs::FoodDef {
                feeds: 1,
                ticks: 2,
                taste: 3,
                boost: Some((starstrata::game::defs::Boost::Energy, 4)),
            }),
            wound_care: Some(starstrata::game::defs::WoundCareDef {
                heal: vec![(starstrata::game::medical::DamageKind::Burn, 2000)],
                stops_bleeding: true,
                ticks: 40,
            }),
            organ: Some(starstrata::game::medical::sockets::OrganItemDef {
                kind: starstrata::game::medical::OrganKind::Eye,
                stats: starstrata::game::medical::OrganStats {
                    works: 900,
                    night: 1100,
                },
                grown: false,
            }),
            blood_bag: Some(starstrata::game::defs::BloodBagDef {
                blood_type: starstrata::game::medical::BloodType::ONeg,
                capacity: 20000,
            }),
            scans: true,
            starts_with: vec![starstrata::game::defs::StartItem {
                item: 1,
                count: 2,
                fill: vec![(starstrata::game::medical::Reagent::Dexalin, 100)],
            }],
        }],
        structures: vec![StructureDef {
            structure: Structure::Wall,
            name: "Wall".to_string(),
            cost: vec![(1, 1)],
            builds_on: vec![TileKind::Floor],
            becomes: TileKind::Wall,
        }],
        tiles: vec![TileDef {
            burns: Some(starstrata::game::defs::BurnDef {
                ignite_temp: 60_000,
                burn_ticks: 5,
                heat: 6,
                oxygen: 7,
            }),
            wreck: Some(TileKind::BrokenWindow),
            cross_ticks: 8,
            path_cost: 30,
            glass: Some(starstrata::game::defs::GlassDef {
                color: (1, 2, 3),
                opacity: 110,
            }),
            damage_art: starstrata::game::defs::DamageArt::Glass,
            stops_shots: true,
            kind: TileKind::Wall,
            name: "Wall".to_string(),
            default_use: starstrata::game::Use::Toggle,
            power_draw: 1,
            heading: starstrata::game::heading::HeadingDef {
                oriented: true,
                sprite_per_heading: true,
                used_from: starstrata::game::heading::UsedFrom::Any,
                mirror_west: false,
            },
            vertical: starstrata::game::defs::Vertical {
                fall: true,
                air: true,
                light: true,
                sight: true,
            },
            light: 1,
            light_color: starstrata::game::defs::LightColor(1, 2, 3),
            blocks_light: true,
            walkable: false,
            room: starstrata::game::defs::RoomPart::Bound,
            collides: true,
            storage: Some(starstrata::game::defs::StorageDef {
                capacity_ml: 100_000,
                max_item_ml: 25_000,
                allows: vec!["food".to_string()],
                passes_on: true,
            }),
            battery: Some(starstrata::game::defs::BatteryDef {
                capacity: 100,
                max_charge_rate: 2,
                max_discharge_rate: 3,
            }),
            mining: Some(starstrata::game::defs::MiningDef {
                range_tiles: 6,
                mine_ticks: 100,
                helm_pct: 200,
                mounts_on: vec![TileKind::Wall],
            }),
            turret: Some(starstrata::game::defs::TurretDef {
                range_tiles: 14,
                arc: 180,
                fire_cooldown_ticks: 8,
                spread: 100,
                mounts_on: vec![TileKind::Wall],
                shot: starstrata::game::Defs::builtin().turret().shot.clone(),
            }),
            ores: vec![(4, 3)],
            glow: 2,
            recharge_ticks: 20,
            tank_fill: 200,
            life_support: Some(starstrata::game::defs::LifeSupport::Scrub {
                per_tick: 600,
                reach: 3,
            }),
            toughness: Some(starstrata::game::defs::Toughness {
                salvage: vec![(1, 2)],
                integrity: 600,
                threshold: 40,
                resist: vec![(starstrata::game::medical::DamageKind::Burn, 50)],
                debris: vec![(4, 2)],
            }),
            sprite: "tiles/wall".to_string(),
        }],
        decorations: vec![DecorationDef {
            stops_shots: true,
            kind: 1,
            name: "Reactor".to_string(),
            default_use: starstrata::game::Use::Nothing,
            power_output: 20,
            heading: starstrata::game::heading::HeadingDef {
                oriented: true,
                sprite_per_heading: true,
                used_from: starstrata::game::heading::UsedFrom::Any,
                mirror_west: false,
            },
            light: 10,
            light_color: starstrata::game::defs::LightColor(4, 5, 6),
            blocks_building: true,
            size: (2, 2),
            walkable: false,
            cost: vec![(4, 5), (6, 3)],
            buildable: true,
            sprite: "entities/reactor".to_string(),
            fuel: Some(starstrata::game::defs::FuelDef {
                item: 95,
                per_item: 100,
                capacity: 200,
                burn_per_tick: 1,
                idle_pct: 20,
                refuel_below: 100,
                urgent_below: 150,
                warn_ticks: 200,
            }),
            fault: Some(starstrata::game::defs::FaultDef {
                every: 600,
                chance_ppm: 10,
                crew_reach: 8,
                surge_heat: 9000,
                leak_heat: 300,
                repair: vec![(6, 1)],
            }),
        }],
        fixtures: vec![starstrata::game::defs::FixtureDef {
            kind: starstrata::game::world::FixtureKind::WALL_LIGHT,
            name: "Wall light".to_string(),
            mounts_on: vec![TileKind::Wall],
            power_draw: 2,
            light: 15,
            light_color: starstrata::game::defs::LightColor(7, 8, 9),
            cost: vec![(4, 1), (5, 1)],
            screen: true,
            status: true,
            sprite: "entities/fixtures/wall_light".to_string(),
        }],
        routines: vec![RoutineDef {
            station: starstrata::game::routine::Station::Small,
            role: CrewRole::Engineer,
            home: spot,
            work: spot,
            medbay: Some(spot),
        }],
        characters: vec![CharacterDef {
            who: Who::Crew,
            role: Some(CrewRole::Engineer),
            heading: starstrata::game::heading::HeadingDef {
                oriented: true,
                sprite_per_heading: true,
                used_from: starstrata::game::heading::UsedFrom::Any,
                mirror_west: false,
            },
            sprite: "entities/crew_engineer".to_string(),
            badge: Some(1),
        }],
        slots: vec![SlotDef {
            slot: EquipSlot::Belt,
            name: "Belt".to_string(),
            max_volume_ml: 2000,
            fit: SlotFit::Listed,
            allows: vec!["tool".to_string()],
            requires: Some(EquipSlot::Jumpsuit),
            drawn: true,
            strip_ticks: 20,
        }],
        layers: LayersDef {
            base: vec![Layer::Body, Layer::Hair, Layer::Slot(EquipSlot::Back)],
            headings: vec![HeadingLayers {
                heading: starstrata::game::heading::Heading::N,
                raise: vec![(Layer::Slot(EquipSlot::Back), Layer::Hair)],
                swap_hands: true,
            }],
        },
        repair: starstrata::game::defs::RepairDef {
            light_pct: 25,
            medium_pct: 50,
            heavy_pct: 75,
        },
        encumbrance: EncumbranceDef {
            soft_g: 20000,
            hard_g: 50000,
            tiers: vec![(20000, 1)],
        },
        outfits: vec![OutfitDef {
            who: Who::Crew,
            role: Some(CrewRole::Engineer),
            worn: vec![OutfitItem {
                slot: EquipSlot::Back,
                item: 1,
                contents: vec![(1, 2)],
            }],
        }],
        // Every field and list of the body's numbers, as the game has them.
        medical: starstrata::game::Defs::builtin().medical.clone(),
        reagents: starstrata::game::Defs::builtin().reagents.clone(),
        subfloor: vec![starstrata::game::defs::SubfloorDef {
            kind: SubfloorKind::Cable,
            name: "Cable".to_string(),
            color: (250, 214, 78),
            cost: vec![(1, 1)],
            lays_on: vec![TileKind::Subfloor],
            joins: vec![TileKind::Machine],
            sprite: "subfloor/cable".to_string(),
        }],
        // Every field and list of surgery, as the game has them.
        surgery: starstrata::game::Defs::builtin().surgery.clone(),
        // Every band, as the game has them.
        sizes: starstrata::game::Defs::builtin().sizes.clone(),
        handling: starstrata::game::Defs::builtin().handling.clone(),
        hitbox: starstrata::game::Defs::builtin().hitbox.clone(),
        trade: starstrata::game::Defs::builtin().trade.clone(),
        flight: starstrata::game::Defs::builtin().flight.clone(),
        spacewalk: starstrata::game::Defs::builtin().spacewalk,
        threats: starstrata::game::defs::ThreatsDef {
            raid: starstrata::game::defs::RaidDef {
                people: 4,
                from_tiles: 60,
                speed: 16384,
                breach_ticks: 1200,
                charge_percent: 50,
                gear: (100, 350),
                stay_ticks: 1800,
                loot_stacks: 3,
                eva_board_percent: 35,
                eva_standoff_tiles: 12,
            },
            menace: starstrata::game::defs::MenaceDef {
                far_percent: 1,
                calm_ticks: 18000,
                rest_ticks: 6000,
                needed: 1000,
                each_minute: 30,
                wealth_per_point: 1500,
                per_ping: 25,
                people: (3, 7),
                wealth_per_raider: 25000,
                annoyed_at: 1500,
                kill_percent: 60,
                grudge: 500,
                travel_ticks: 1800,
            },
            outpost: starstrata::game::defs::OutpostDef {
                guards: (3, 6),
                stacks: (10, 16),
                loot: starstrata::game::Defs::builtin().threats.outpost.loot[..1].to_vec(),
                gear: (300, 550),
                fine_gear: (650, 750),
                fine_percent: 8,
            },
            meteoroids: starstrata::game::defs::MeteoroidsDef {
                calm_ticks: 72000,
                every_ticks: (115_200, 201_600),
                stones: (1, 3),
                damage: (120, 700),
                warn_ticks: 200,
            },
        },
        fire: starstrata::game::defs::FireDef {
            spread_every: 20,
            spread_reach: 2,
            spread_pct: 8,
            shot_pct: 20,
            breakdown_pct: 50,
            sparks: starstrata::game::defs::BurnDef {
                ignite_temp: 60_000,
                burn_ticks: 5,
                heat: 6,
                oxygen: 7,
            },
            extinguisher: starstrata::game::defs::ExtinguisherDef {
                item: 1,
                reach: 3,
                cool_pct: 60,
                spray_every: 4,
                fires_each: 3,
            },
            min_oxygen_pa: 15_000,
        },
        stockpiles: starstrata::game::Defs::builtin().stockpiles.clone(),
        skills: starstrata::game::Defs::builtin().skills.clone(),
        day: starstrata::game::Defs::builtin().day.clone(),
        mood: starstrata::game::Defs::builtin().mood.clone(),
        morale: starstrata::game::Defs::builtin().morale,
        traits: starstrata::game::Defs::builtin().traits.clone(),
        sounds: starstrata::game::Defs::builtin().sounds.clone(),
        alerts: starstrata::game::Defs::builtin().alerts.clone(),
        bodies: starstrata::game::Defs::builtin().bodies.clone(),
        sectors: starstrata::game::Defs::builtin().sectors.clone(),
        refining: starstrata::game::Defs::builtin().refining.clone(),
        fabricator: starstrata::game::Defs::builtin().fabricator.clone(),
        crafting: starstrata::game::Defs::builtin().crafting.clone(),
        sensors: starstrata::game::Defs::builtin().sensors.clone(),
    }
}

/// One override of every `Stat`.
fn sample_overrides() -> starstrata::game::StatOverrides {
    let mut o = starstrata::game::StatOverrides::default();
    o.set(starstrata::game::Stat::PowerOutput, 30);
    o.set(starstrata::game::Stat::PowerDraw, 4);
    use starstrata::game::Stat as S;
    for stat in [
        S::SpeedMult,
        S::PowerDrawMult,
        S::PowerOutputMult,
        S::WasteOutputMult,
        S::FaultChanceMult,
        S::FuelBurnMult,
        S::BatteryCapacity,
        S::BatteryChargeRate,
        S::BatteryDischargeRate,
        S::Range,
        S::Damage,
        S::SpreadMult,
        S::Mass,
        S::AmmoCap,
        S::Integrity,
    ] {
        o.set(stat, 1100);
    }
    o
}

/// A part that is `sample_variant`.
fn sample_part() -> starstrata::game::crafting::InstalledPart {
    starstrata::game::crafting::InstalledPart {
        item: 146,
        variant: Some(starstrata::game::crafting::VariantId(0)),
    }
}

/// A made thing with every stat there is and a mineral's numbers.
fn sample_made_of() -> starstrata::game::building::MadeOf {
    let (defs, variants) = (starstrata::game::Defs::builtin(), Default::default());
    starstrata::game::building::MadeOf::new(defs, &variants, [(4, sample_ware())])
}

fn sample_need() -> starstrata::game::blueprint::Need {
    starstrata::game::blueprint::Need {
        of: 4,
        pick: starstrata::game::fabricator::Pick::This(sample_ware()),
        count: 2,
        part: true,
        coming: true,
    }
}

fn sample_ware() -> starstrata::game::crafting::Ware {
    starstrata::game::crafting::Ware {
        item: 4,
        variant: Some(starstrata::game::crafting::VariantId(0)),
    }
}

fn sample_variant() -> starstrata::game::crafting::VariantRecord {
    use starstrata::game::defs::CraftStat as S;
    let stats = [
        S::Integrity,
        S::HeatTolerance,
        S::Lightness,
        S::Capacity,
        S::Precision,
        S::Speed,
        S::Efficiency,
        S::ChargeRate,
        S::Sensitivity,
        S::Power,
        S::Focus,
    ];
    starstrata::game::crafting::VariantRecord {
        base_item: 146,
        material: Some(4),
        stats: stats.map(|s| (s, 500)).to_vec(),
        sets: sample_overrides(),
        grade: Some(7),
    }
}

/// A trader docked.
fn sample_trade() -> starstrata::game::trade::Trade {
    use starstrata::game::trade::{Good, Stage, Trade, Trader};
    let raid = sample_raids().here.remove(0);
    Trade {
        credits: 700,
        next: 40,
        here: Some(Trader {
            name: "Fair Margin".to_string(),
            ship: raid.ship,
            link: raid.link,
            goods: vec![Good {
                ware: 4.into(),
                count: 30,
            }],
            credits: 1500,
            stage: Stage::Docked { left: 50 },
        }),
    }
}

/// A raid on its way.
fn sample_raids() -> starstrata::game::raid::Raids {
    use starstrata::game::dock::{DockLink, PortRef};
    use starstrata::game::raid::{Aim, Coming, EntryMode, Raid, Raids, Stage};
    use starstrata::game::sector::SectorId;
    let port = |grid, normal| PortRef {
        grid: starstrata::game::GridId(grid),
        tile: (1, 1),
        z: 0,
        normal,
    };
    let raid = Raid {
        ship: starstrata::game::GridId(1),
        from: Some(SectorId(3)),
        aim: Aim::Rob,
        mode: EntryMode::EvaBoard,
        link: DockLink::new(port(0, (1, 0)), port(1, (0, -1))),
        crew: vec![5],
        tried: vec![2],
        sated: vec![5],
        stage: Stage::Coming { stuck: 2 },
    };
    Raids {
        here: vec![raid],
        coming: Some(Coming {
            from: SectorId(3),
            aim: Aim::Kill,
            people: 4,
            left: 900,
            seen: true,
        }),
        menace: 300,
        rest: 20,
        heard: 40,
    }
}

/// An activity log with an entry.
fn sample_log() -> starstrata::game::activity::ActivityLog {
    use starstrata::game::activity::{ActivityLog, Entry, Tone, Topic};
    let mut log = ActivityLog::default();
    log.written = 1;
    log.entries.push_back(Entry {
        tick: 1,
        topic: Topic::Combat,
        tone: Tone::Bad,
        text: "Someone hit someone".to_string(),
        at: Some(starstrata::game::world::Position::primary(1, 1)),
    });
    log
}

/// An alert log with one that goes on and one that is over.
fn sample_alerts() -> starstrata::game::alert_log::AlertLog {
    use starstrata::game::alert_log::{AlertLog, Case};
    let case = Case {
        number: 1,
        kind: starstrata::game::defs::AlertKind::Fire,
        what: "Station".to_string(),
        who: Some(1),
        at: starstrata::game::world::Position::primary(1, 1),
        began: 1,
        seen: 2,
        ended: None,
    };
    let over = Case {
        number: 0,
        ended: Some(2),
        ..case.clone()
    };
    AlertLog {
        open: vec![case],
        past: [over].into(),
        count: 2,
    }
}

/// Build a sample `SimState` by hand with every `Option` set to `Some` and
/// every `Vec` holding at least one element, including all nested records.
fn sample_state() -> SimState {
    SimState {
        defs: sample_defs(),
        tick_count: 7,
        next_persist_id: 3,
        rng_state: 0xDEAD_BEEF,
        player: Some(1),
        grids: vec![starstrata::game::state::GridRecord {
            machine_log: starstrata::game::machine_log::MachineLog(
                [starstrata::game::machine_log::Machines {
                    running: 3,
                    without: 1,
                }]
                .into(),
            ),
            id: 0,
            transform: (1, -2, 3, -4),
            sector: starstrata::game::sector::SectorId(1),
            anchored: true,
            velocity: (4, -5, 6),
            lowest: -1,
            owner: starstrata::game::grid::GridOwner::Faction(2),
            mining_on: false,
            auto_mine: true,
            mined: starstrata::game::mining::Trip(vec![(105, 12)]),
            unfinished: false,
            pipes: vec![starstrata::game::pipes::PipeNet {
                water: 7,
                nodes: vec![starstrata::game::pipes::Node {
                    z: 0,
                    y: 2,
                    x: 3,
                    layer: 1,
                }],
                gas: starstrata::game::pipes::Gases {
                    amounts: [1, 2, 3],
                    heat: 6,
                },
            }],
            name: "Grid with a name".to_string(),
            levels: vec![starstrata::game::state::LevelRecord {
                stockpiles: [((3, 3), starstrata::game::defs::StockpileFilter::Materials)]
                    .into_iter()
                    .collect(),
                veins: starstrata::game::world::Veins {
                    main: Some(105),
                    tiles: [(
                        (1, 2),
                        starstrata::game::world::Vein {
                            ore: 105,
                            rich: starstrata::game::world::Richness::Rich,
                        },
                    )]
                    .into_iter()
                    .collect(),
                    marked: [(1, 2)].into_iter().collect(),
                },
                tile_headings: [((2, 3), starstrata::game::heading::Heading::W)]
                    .into_iter()
                    .collect(),
                tile_made: [(
                    (2, 3, starstrata::game::building::Layer::Top),
                    sample_made_of(),
                )]
                .into(),
                batteries: [((1, 2), 50)].into_iter().collect(),
                mining: [((1, 3), 700)].into_iter().collect(),
                turrets: [((1, 5), 7)].into_iter().collect(),
                melters: [((6, 7), 1500)].into(),
                trays: [(
                    (7, 7),
                    starstrata::game::farming::Tray {
                        sow: Some(1),
                        plant: Some(starstrata::game::farming::Plant {
                            crop: 2,
                            grown: 400,
                            health: 800,
                            untended: 60,
                            ripe_for: 5,
                            strains: vec![
                                starstrata::game::farming::Strain::Dry,
                                starstrata::game::farming::Strain::Rotting,
                            ],
                        }),
                        water: 40,
                        done: 300,
                    },
                )]
                .into(),
                refining: [(
                    (2, 5),
                    starstrata::game::refining::Refining {
                        ore: 97,
                        variant: None,
                        count: 4,
                        done: 100,
                    },
                )]
                .into_iter()
                .collect(),
                fabricators: [(
                    (3, 5),
                    starstrata::game::fabricator::Fabricating {
                        queue: vec![fabricator::Order {
                            recipe: 1,
                            runs: 2,
                            picks: vec![Pick::This(sample_ware()), Pick::Any(5)],
                            maker: Maker::This(3),
                            plan: Some(7),
                        }],
                        keep: vec![fabricator::Kept {
                            recipe: 2,
                            count: 5,
                            lists: vec![vec![4, 99], vec![]],
                            maker: Maker::Best,
                        }],
                        making: Some(fabricator::Run {
                            recipe: 1,
                            fill: vec![sample_ware()],
                            maker: Maker::Anyone,
                            plan: Some(7),
                        }),
                        loaded: vec![1],
                        done: 100,
                    },
                )]
                .into_iter()
                .collect(),
                radars: [(
                    (4, 5),
                    starstrata::game::sensors::Radar {
                        wait: 12,
                        pinging: Some(starstrata::game::sensors::PingAim {
                            angle: 9000,
                            width: 30,
                        }),
                    },
                )]
                .into_iter()
                .collect(),
                wired: [(
                    (3, 4),
                    starstrata::game::signals::Wired {
                        reads: Some(1),
                        sends: Some(2),
                        sense: starstrata::game::signals::Sense::People,
                        op: starstrata::game::signals::Op::Below,
                        second: Some(3),
                        number: 5,
                        more: 6,
                        memory: 1,
                        out: 7,
                    },
                )]
                .into_iter()
                .collect(),
                fittings: [(
                    (5, 5),
                    starstrata::game::pipes::Fitting {
                        from: Some(2),
                        to: None,
                        kpa: 300,
                        gas: Some(starstrata::game::atmosphere::Gas::CO2),
                    },
                )]
                .into_iter()
                .collect(),
                installed_parts: [(
                    (2, 4),
                    starstrata::game::crafting::InstalledParts(vec![sample_part()]),
                )]
                .into_iter()
                .collect(),
                tile_damage: [((2, 4), 30)].into_iter().collect(),
                tile_wrecks: [(
                    (1, 4),
                    starstrata::game::world::Wreck {
                        was: TileKind::Window,
                        heading: starstrata::game::heading::Heading::E,
                    },
                )]
                .into_iter()
                .collect(),
                tile_materials: [((2, 4), starstrata::game::defs::MaterialId(1))]
                    .into_iter()
                    .collect(),
                tile_shapes: [((2, 5), sample_shape())].into_iter().collect(),
                tile_paint: [(
                    (2, 4),
                    starstrata::game::world::Paint {
                        floor: Some(starstrata::game::defs::PaintColorId(1)),
                        marking: Some(starstrata::game::world::Marking {
                            pattern: starstrata::game::defs::PaintPatternId(1),
                            turn: starstrata::game::heading::Heading::E,
                            color: starstrata::game::defs::PaintColorId(2),
                        }),
                        art: None,
                    },
                )]
                .into_iter()
                .collect(),
                fixtures: [(
                    (2, 4, starstrata::game::heading::Heading::N),
                    starstrata::game::world::Fixture {
                        kind: starstrata::game::world::FixtureKind::WALL_LIGHT,
                        on: false,
                        shows: starstrata::game::world::Shows::Machines,
                    },
                )]
                .into_iter()
                .collect(),
                tile_overrides: [(
                    (1, 2),
                    starstrata::game::grid::TileOverride {
                        kind: TileKind::Machine,
                        stats: sample_overrides(),
                    },
                )]
                .into_iter()
                .collect(),
                map_width: 4,
                map_height: 4,
                tiles: vec![tile_to_discriminant(TileKind::Floor); 16],
                underlay: 1,
                subfloor: vec![true; 16],
                laid: vec![1; 16],
                atmos_amounts: vec![vec![0; 16]; starstrata::game::atmosphere::GAS_COUNT],
                atmos_temperatures: vec![0; 16],
                atmos_energy: vec![0; 16],
                atmos_pending: (true, false),
                tile_states: vec![TileStateRecord {
                    x: 0,
                    y: 0,
                    state: TileState::Door { open: true },
                }],
            }],
        }],
        docks: vec![starstrata::game::dock::DockLink::new(
            starstrata::game::dock::PortRef {
                grid: starstrata::game::grid::GridId(0),
                tile: (3, 1),
                normal: (1, 0),
                z: -1,
            },
            starstrata::game::dock::PortRef {
                grid: starstrata::game::grid::GridId(1),
                tile: (0, 2),
                normal: (-1, 0),
                z: 2,
            },
        )],
        entities: vec![starstrata::game::state::EntityRecord {
            id: 1,
            components: sample_components(),
        }],
        first_free_grid: starstrata::game::GridId(4),
        raids: sample_raids(),
        meteoroids: starstrata::game::meteoroids::Meteoroids {
            wait: Some(70),
            coming: Some(starstrata::game::meteoroids::Shower {
                grid: starstrata::game::GridId(1),
                z: 0,
                way: starstrata::game::world::Heading::E,
                lanes: vec![4],
                left: 30,
                seen: true,
            }),
        },
        trade: sample_trade(),
        item_variants: vec![sample_variant()].into(),
        alarm: true,
        activity: sample_log(),
        alerts: sample_alerts(),
        system_map: starstrata::game::sector::SectorMap {
            trips: vec![starstrata::game::sector::trip::Trip {
                ship: starstrata::game::GridId(1),
                sector: starstrata::game::sector::SectorId(60_000),
                from: starstrata::game::sector::SectorId(0),
                to: starstrata::game::sector::SectorId(1),
                gone: 7,
                long: 300,
                back: true,
            }],
            ..starstrata::game::sector::SectorMap::generate(
                &starstrata::game::Defs::builtin().sectors,
                1,
            )
        },
        input_buffer: sample_commands()
            .into_iter()
            .map(|command| starstrata::game::persistence::CommandRecord { actor: 1, command })
            .collect(),
    }
}

/// One record of every saved component kind, in kind order: the sample
/// entity has them all, so each payload's shape is in the fingerprint.
fn sample_components() -> Vec<ComponentRecord> {
    use starstrata::game::state::{ItemRecord, RoutineRecord};
    vec![
        ComponentRecord::Position((0, 5, 5, -1)),
        ComponentRecord::Crew,
        ComponentRecord::Item(ItemRecord {
            item_type_id: 1,
            stack_count: 2,
            max_stack: 10,
            variant: Some(starstrata::game::crafting::VariantId(0)),
        }),
        ComponentRecord::Contents(vec![2, 3]),
        ComponentRecord::Heading(starstrata::game::heading::Heading::E),
        ComponentRecord::Path(vec![(0, 6, 5, -1)]),
        ComponentRecord::MoveSpeed(3),
        ComponentRecord::StepCooldown(0),
        ComponentRecord::OpenedDoor(vec![(0, 7, 5, -1)]),
        ComponentRecord::CrewRole(0),
        ComponentRecord::Routine(RoutineRecord {
            def_index: 0,
            phase: 0,
            idle_ticks_left: 2,
            replan_ticks_left: 1,
        }),
        ComponentRecord::Decoration(1),
        ComponentRecord::ConstructionSite(SiteAction::Deconstruct, 5),
        ComponentRecord::WorkingOn((0, 5, 6, 0)),
        ComponentRecord::Piloting(1, 2, 3, 1, 1, -1, 0),
        ComponentRecord::StatOverrides(sample_overrides()),
        ComponentRecord::Equipment(starstrata::game::state::EquipmentRecord {
            active: starstrata::game::equipment::Hand::Right,
            worn: vec![(starstrata::game::equipment::EquipSlot::Back, 2)],
        }),
        ComponentRecord::StorageUnit,
        ComponentRecord::Body(Box::new(starstrata::game::medical::Body {
            knocked_ticks: 3,
            internals: true,
            ..Default::default()
        })),
        ComponentRecord::GasTank(starstrata::game::atmosphere::GasMix::standard()),
        ComponentRecord::Medicine(starstrata::game::medical::Reagents::of(&[(
            starstrata::game::medical::Reagent::Dexalin,
            700,
        )])),
        ComponentRecord::Treating(starstrata::game::medical::Treating {
            item: 4,
            patient: 1,
            part: starstrata::game::medical::BodyPart::LeftArm,
            left: 3,
            total: 45,
            at: starstrata::game::world::Position::primary(1, 2),
            patient_at: starstrata::game::world::Position::primary(1, 2),
        }),
        ComponentRecord::Pulling(5),
        ComponentRecord::Lying,
        ComponentRecord::BloodLeft(12000),
        ComponentRecord::IvLine(starstrata::game::medical::IvLine {
            stand: starstrata::game::world::Position::primary(2, 3),
            bag: 8,
        }),
        ComponentRecord::Operation(starstrata::game::medical::Operation {
            kind: starstrata::game::medical::OperationKind::Remove,
            organ: starstrata::game::medical::Organ::LeftEye,
            done: 2,
        }),
        ComponentRecord::OrganDamage(450),
        ComponentRecord::Rounds(7),
        ComponentRecord::GunLoad(starstrata::game::guns::GunLoad {
            fed: Some(5),
            chambered: true,
            clip: Some(starstrata::game::crafting::VariantId(0)),
        }),
        ComponentRecord::Stance(starstrata::game::guns::Stance {
            gun: 3,
            wielded: true,
            wait: 2,
            kick: 100,
            sway: 50,
            at: starstrata::game::world::Position::primary(1, 1),
        }),
        ComponentRecord::Projectile(starstrata::game::guns::Projectile {
            sector: starstrata::game::sector::SectorId(1),
            at: (1, 2),
            level: 0,
            step: (3, 4),
            drift: (0, 0),
            flown: 5,
            aim: 6,
            weapon: starstrata::game::guns::Weapon::Gun(85),
            shooter: 1,
            from: starstrata::game::world::Position::primary(1, 1),
            aimed: Some(starstrata::game::world::Position::primary(2, 1)),
            meant: Some(5),
            damage: 1000,
            range: 1200,
        }),
        ComponentRecord::Orders(sample_orders(), true),
        ComponentRecord::GraceWait(15),
        ComponentRecord::ReservedFor(starstrata::game::reservations::ReservedFor {
            owner: 2,
            hauler: Some(1),
        }),
        ComponentRecord::Blueprint(starstrata::game::blueprint::Blueprint {
            action: SiteAction::Deconstruct,
            needs: vec![sample_need()],
            auto: true,
        }),
        ComponentRecord::JobAssignment(starstrata::game::jobs::JobAssignment {
            job: starstrata::game::jobs::JobKind::HaulToBlueprint {
                blueprint: 3,
                item_type: 4,
                count: 2,
                source: starstrata::game::world::Position::primary(1, 1),
                source_item: 4,
                target: starstrata::game::world::Position::primary(2, 2),
            },
            stage: starstrata::game::jobs::JobStage::Deliver,
            acted: false,
        }),
        ComponentRecord::ReactorFuel(5000),
        ComponentRecord::Allegiance(starstrata::game::grid::GridOwner::Faction(2)),
        ComponentRecord::ItemCondition(40),
        ComponentRecord::Burning,
        ComponentRecord::TileFire(starstrata::game::fire::TileFire {
            left: 9,
            sparks: true,
        }),
        ComponentRecord::UnderArms(starstrata::game::defence::UnderArms {
            taken: vec![3],
            told: true,
            fitted: false,
            stand_down: false,
        }),
        ComponentRecord::Outing(starstrata::game::jobs::outside::Outing {
            taken: vec![3],
            off: vec![4],
            coming_in: false,
        }),
        ComponentRecord::Spot(starstrata::game::spots::Spot { x: -3, y: 9 }),
        ComponentRecord::LeftAlone,
        ComponentRecord::Drifting(starstrata::game::spacewalk::drift::Drifting {
            sector: starstrata::game::sector::SectorId(1),
            x: 70_000,
            y: -5,
            vx: 9830,
            vy: -3,
            z: 1,
            heading_angle: 40_000,
            ang_vel: -910,
            camera_angle: 16_384,
            rcs_armed: true,
            left_grid: Some((starstrata::game::GridId(1), 7)),
            left_cleared: true,
            ejected: true,
        }),
        ComponentRecord::InstalledParts(starstrata::game::crafting::InstalledParts(vec![
            sample_part(),
        ])),
        ComponentRecord::MadeOf(sample_made_of()),
        ComponentRecord::VisorOpen,
        ComponentRecord::Looting(starstrata::game::looting::Looting {
            from: 2,
            wanted: vec![3],
            all: true,
            left: 5,
            total: 20,
            at: starstrata::game::world::Position::primary(1, 1),
            from_at: starstrata::game::world::Position::primary(2, 1),
        }),
        ComponentRecord::Skills(starstrata::game::skills::Skills([2, 3, 4, 5, 6])),
        ComponentRecord::ReactorFault,
        ComponentRecord::Practice(starstrata::game::skills::Practice {
            xp: [1, 20, 300, 0, 5],
            grew: [None, Some(7), Some(900), None, None],
        }),
        ComponentRecord::Schedule(starstrata::game::clock::Schedule(
            [starstrata::game::clock::Slot::Sleep; 24],
        )),
        ComponentRecord::Rest(starstrata::game::sleep::Rest {
            level: 5,
            asleep: true,
            bunk: Some(starstrata::game::world::Position::primary(2, 3)),
        }),
        ComponentRecord::Fun(starstrata::game::fun::Fun {
            level: 7,
            at: Some(starstrata::game::world::Position::primary(3, 3)),
        }),
        ComponentRecord::Traits(starstrata::game::traits::Traits(vec![
            starstrata::game::defs::Trait::Brave,
        ])),
        ComponentRecord::Encounter(starstrata::game::ai::encounter::Encounter {
            reaction: starstrata::game::ai::encounter::Reaction::Fight,
            foe: 9,
            foe_at: starstrata::game::world::Position::primary(1, 1),
            since: 1,
            seen_at: 2,
            search: starstrata::game::ai::encounter::Search::Hold(5),
            looked: vec![starstrata::game::world::Position::primary(1, 1)],
            fights_on: Some(true),
        }),
        ComponentRecord::TurnedBack(starstrata::game::ai::encounter::danger::TurnedBack(vec![(
            starstrata::game::world::Position::primary(1, 1),
            30,
        )])),
        ComponentRecord::Holder(starstrata::game::remains::holder::Holder {
            slots: vec![starstrata::game::remains::holder::Slot {
                body: Some(3),
                things: vec![4],
                since: 5,
            }],
            open: Some(0),
            left: 6,
            rider: Some(7),
        }),
        ComponentRecord::Remains(starstrata::game::remains::Remains {
            fate: Some(starstrata::game::remains::Deed::Burn { strip: true }),
            worked: 8,
            ready: true,
            place: Some(starstrata::game::world::Position::primary(1, 1)),
            to: Some(starstrata::game::world::Position::primary(2, 1)),
            again: 9,
            laid: true,
        }),
        ComponentRecord::MedicalOrders(starstrata::game::medical::MedicalOrders(vec![
            starstrata::game::medical::MedicalOrder::Tend,
            starstrata::game::medical::MedicalOrder::Extract(
                starstrata::game::medical::Organ::Liver,
            ),
            starstrata::game::medical::MedicalOrder::Install {
                organ: starstrata::game::medical::Organ::RightArm,
                item: 9,
            },
        ])),
        ComponentRecord::ArmedCharge(starstrata::game::breach::ArmedCharge {
            item: 167,
            push: (0, -1),
            left: 9,
        }),
        ComponentRecord::Swing(starstrata::game::melee::Swing(4)),
        ComponentRecord::Flung(starstrata::game::remains::flung::Flung {
            sector: starstrata::game::sector::SectorId(1),
            x: 70_000,
            y: -5,
            vx: 52_429,
            vy: -3,
            angle: 7,
            spin: -9,
            flown: 3,
            of: 625,
        }),
        ComponentRecord::Mood(starstrata::game::mood::Mood {
            level: 4200,
            memories: vec![(starstrata::game::mood::Cause::Raided, 7)],
            mourned: false,
            low: 3,
            broken: Some(starstrata::game::mood::breakdown::Breakdown {
                kind: starstrata::game::defs::BreakKind::Binge,
                left: 9,
            }),
            unmoved: 5,
            talk: Some(starstrata::game::mood::talk::Talk {
                to: 2,
                left: 5,
                total: 100,
                at: starstrata::game::world::Position::primary(1, 1),
                to_at: starstrata::game::world::Position::primary(2, 1),
            }),
        }),
    ]
}

/// One of each order.
fn sample_orders() -> Vec<starstrata::game::pawn_orders::PawnOrder> {
    use starstrata::game::construction::SiteAction;
    use starstrata::game::pawn_orders::PawnOrder;
    let at = starstrata::game::world::Position::primary(1, 1);
    vec![
        PawnOrder::Move(at),
        PawnOrder::Build {
            action: SiteAction::Deconstruct,
            at,
        },
        PawnOrder::Deconstruct(at),
        PawnOrder::Repair(at),
        PawnOrder::PickUp { item: 1, from: at },
        PawnOrder::Drop { item: 1, at },
        PawnOrder::Refine { item: None, at },
        PawnOrder::Fabricate { item: None, at },
        PawnOrder::Stock { item: 7, at },
        PawnOrder::ManSensors(at),
        PawnOrder::Farm(at),
        PawnOrder::Attack { who: 3, at },
        PawnOrder::Loot {
            who: 3,
            item: None,
            at,
        },
        PawnOrder::Hold(at),
        PawnOrder::Body {
            body: 3,
            deed: starstrata::game::remains::Deed::Strip,
            at,
        },
        PawnOrder::Body {
            body: 3,
            deed: starstrata::game::remains::Deed::Space { strip: true },
            at,
        },
        PawnOrder::Bring {
            item: 1,
            kind: 4,
            count: 9,
            from: at,
            at,
        },
        PawnOrder::Use {
            item: 1,
            kind: 4,
            at,
        },
        PawnOrder::Breach { at },
        PawnOrder::Fly(at),
    ]
}

/// One entry per save format: (SAVE_VERSION, fingerprint).
///
/// Changed the format? Bump `SAVE_VERSION` and append a new entry. Never
/// edit old entries.
const SAVE_FORMAT_HISTORY: &[(u32, u64)] = &[
    (5, 0xaccd18dc318d8b62),
    (6, 0x4b74b670559c7404),
    (7, 0xe0178eeb4e619922),
    (8, 0xc04d8d03a87f49da),
    (9, 0xc5eb79b6aac2f4e6),
    (10, 0x39d22de613528c47),
    (11, 0x17612ecad25bdd5b),
    (12, 0xce0e560193f92108),
    (13, 0x553a0783cb7f3dff),
    (14, 0xbf1964d3569ed10a),
    (15, 0xf86160f76ba3a245),
    (16, 0x2aec3481f5f3de1e),
    (17, 0xf59ec5527216e77a),
    (18, 0xb370dc7081776191),
    (19, 0xcc21d3cd3cc42660),
    // 20: entities save a list of component records, one codec each.
    (20, 0x2b0c2ccd6278b5e1),
    // 21: tile definitions gain `room` (rooms and roofs seen from above).
    (21, 0x34e89804ec5f5815),
    // 22: tile definitions gain `collides` (ships stop against other grids).
    (22, 0x9bc5129f52dd09eb),
    (23, 0xf289ee5f7fde1301),
    // 24: `OpenedDoor` saves a list of doors (crew remember every door they open).
    (24, 0x351eca6717942479),
    // 25: definitions hold sprite keys (`sprite` on items, tiles and
    // decorations) and the characters table.
    (25, 0x8366916dcd8dfdbe),
    // 26: tile states and queued commands are saved by serde (`TileState`
    // and `PlayerCommand` under their own names), not as codes; the
    // fingerprint holds the text of every variant.
    (26, 0xb5085da384b64cf6),
    // 27: definitions gain item mass, volume, slots, storage, tags and
    // worn/held sprites, and the slots, layers, encumbrance and outfits
    // tables (inventory and equipment, PR 1).
    (27, 0xc54205fcd9b7f79e),
    // 28: carried items are entities: `Contents` (was `Inventory`) and
    // `Equipment` components; `Drop` names an item, and the `MoveItem` and
    // `SwapHands` commands (inventory and equipment, PR 2).
    (28, 0x78546970651b8add),
    // 29: storage units (`StorageUnit` components) and tile `storage`.
    (29, 0xfba85e6dd034a68e),
    // 30: wall fixtures (`fixtures` on levels, the `fixtures` table) and
    // the `Mount` and `Unmount` site actions.
    (30, 0xd284d612aa464ab5),
    // 31: bodies (`Body` components, `medical.ron` in the defs), gas tanks
    // (`GasTank`), item `protection` and `gas_capacity`, and the
    // `ToggleInternals`, `DebugHurt` and `DebugHeal` commands.
    (31, 0x2d116fb63e609976),
    // 32: blood (`Body`'s blood type, blood lost, bleeds and wrong-type
    // blood; `medical.ron`'s blood, bleed and reaction numbers).
    (32, 0x9196c1295c6860b9),
    // 33: reagents (`Body`'s bloodstream and stomach, what bottles and
    // syringes hold, `reagents.ron`, items' `medicine`, the medicine
    // commands).
    (33, 0x354e956177a7bacd),
    // 34: wound care and medkits (items' `wound_care`, `starts_with`,
    // medicine `ticks`), `Treating`, the `Treat` command with its target
    // part, and `self_treat_permille`.
    (34, 0x36b9024a31114c2e),
    // 35: treating others (`Treat`'s `patient`) and the health analyzer
    // (items' `scans`).
    (35, 0x4cf8afa293437302),
    // 36: the subfloor layer: cables are laid under tiles (`laid` on
    // levels, `subfloor.ron` in the defs, the `Lay` and `TakeUp` site
    // actions) instead of being `Cable` tiles.
    (36, 0xe2c8bb5c2ace4600),
    // 37: pulling (the `Pull` command, the `Pulling` component) and the
    // routines' `medbay` spot.
    (37, 0x34ed3316ccf5d549),
    // 38: lying down (the `Rest` command, the `Lying` component), the
    // medbay's tile kinds (`OperatingTable` to `BodyScanner`, 21 to 25) and
    // their structures, the `Scan` tile use, the medical bed's healing and
    // the crawl in `medical.ron`.
    (38, 0x56bf2a3e9ee69d4a),
    // 39: blood bags and IV drips (items' `blood_bag`, `medical.ron`'s
    // `iv`, the `HangIv` and `HookIv` commands, the `BloodLeft` and
    // `IvLine` components).
    (39, 0x55340ff37dd5b7b5),
    // 40: the sleeper (`medical.ron`'s `sleeper`, the `SleeperInject`
    // command).
    (40, 0x1954a271dd92cc55),
    // 41: surgery (`surgery.ron`, items' `organ`, the body's `missing`
    // organs, the `Operate` command, the `Operation` and `OrganDamage`
    // components).
    (41, 0x18d2330125a4a30d),
    // 42: light colours (`light_color` on tile, decoration and fixture
    // definitions; drawing only).
    (42, 0x53a705ca61141d20),
    // 43: reagent colours (`color` on reagent definitions: the tint of
    // medicine labels; drawing only).
    (43, 0xbcf840d66cc37709),
    (44, 0xc474260b25f1a632),
    (45, 0x6a9352ecd28c6ee7),
    (46, 0x4050fe8b9451f8a7),
    // 47: guns and ammunition (`gun` and `clip` on item definitions, the
    // `Rounds` and `GunLoad` components, the load, unload and reload
    // commands).
    (47, 0x302712728a98d131),
    // 48: how guns handle and are held (`handling.ron`, `handling` on gun
    // definitions, the `Stance` component, the wield command).
    (48, 0x87c0f16e8ff8441a),
    // 49: firing (`shot_ticks` and `shot` on gun definitions, `stops_shots`
    // on tiles and decorations, `hitbox.ron`, the `Projectile` component,
    // the fire command).
    (49, 0x9493833d588e3903),
    // 50: the recharger (`recharge_ticks` on tile definitions, tile kind
    // `Recharger`, 26, and its structure, 33).
    (50, 0xa0d698f36429121b),
    // 51: materials (`materials.ron`, `tile_materials` on levels, the
    // `BuildMaterial` site action); a site saves its action by name, not
    // as a number.
    (51, 0x780f4530d432f12a),
    // 52: tiles and materials carry their glass, frame colour and damage art.
    (52, 0xebb7_d9e6_ed84_d849),
    // 53: wrecks (`tile_wrecks` on levels, tile kinds 27 and 28, `wreck`,
    // `salvage`, `cross_ticks` and `path_cost` in the definitions).
    (53, 0x1f90_0e82_4298_217c),
    // 54: `sharp`, `melee` and `thrown` on item definitions.
    (54, 0x84fc_c63d_664e_38e6),
    // 55: the `Repair` site action and `repair.ron`.
    (55, 0xe907_2173_16c8_21c0),
    // 56: each queued command names its actor (commands per actor).
    (56, 0xf8cc_4b7a_1382_6131),
    // 57: orders (`OrderQueue`) and the wait after them (`GraceWait`).
    (57, 0xdab9_9e44_f73d_2e41),
    // 58: whose each grid is (`owner` on grid records, `GridOwner`) and
    // claims on item stacks (`ReservedFor`).
    (58, 0xc4f7_c07b_428e_69d9),
    // 59: blueprints (`Blueprint`: a job planned on a tile, waiting for
    // its materials).
    (59, 0xa2d7_7222_f5e1_316c),
    // 60: jobs (`JobAssignment`: the job someone took off the board, and
    // how far they are).
    (60, 0x2346_ccd6_953e_7fbc),
    // 61: reactor fuel (`ReactorFuel`, the decorations' `fuel`, the
    // `Refuel` command and order).
    (61, 0xa2e3_3852_fdbb_6de7),
    // 62: the gases (oxygen, nitrogen, carbon dioxide in every mix), what
    // the air still has to do (`atmos_pending`), life support on tile
    // definitions, breathing out in `medical.ron`, tile kinds `Scrubber`
    // (29) and `OxygenGenerator` (30) and their structures.
    (62, 0x130c_05ef_8e1f_af81),
    // 63: sides (`Allegiance` on people), the combat AI's aim
    // (`handling.ron` `ai`) and the raider character (`Who::Hostile`).
    (63, 0x8eae_a08b_e7eb_98ce),
    // 64: fire (`ItemCondition`, `Burning` on items, the items' `burns`
    // and `explodes`, `fire.ron`).
    (64, 0xd843_47f8_ed53_f8b3),
    // 65: grid names (`GridRecord::name`) and each buildable kind's build
    // palette tab (`palette` on structures, subfloor and fixtures).
    (65, 0x4727_452a_4161_ecb2),
    // 66: stockpiles (`LevelRecord::stockpiles`, `stockpiles.ron`, the
    // `HaulToStockpile` job).
    (66, 0xc641_4365_d35c_668c),
    // 67: skills (`ComponentRecord::Skills`, `skills.ron`); site progress
    // counted to 4000.
    (67, 0xdea0_198c_c04c_51c3),
    // 68: battery banks (tile kind `Battery`, 31, and its structure, tile
    // definitions' `battery`, `LevelRecord::batteries`), when a reactor's
    // low fuel is told (`warn_below`), reactor faults (decorations' `fault`,
    // the `ReactorFault` component, the `RepairObject` site action).
    (68, 0xda88_d563_9194_0390),
    // 69: mining (tile kinds `Rock`, 32, and `MiningModule`, 33, and its
    // structure, tile definitions' `mining`, `ores` and `glow`,
    // `LevelRecord::mining`).
    (69, 0x71ed_6ad3_72f1_ac1d),
    // 70: sectors (`sectors.ron`, `GridRecord::sector`, `Projectile::sector`,
    // `PlayerCommand::Transit`), tile kinds `AsteroidRock` (32, was `Rock`)
    // and `OreVein` (34).
    (70, 0xe940_c074_d850_c341),
    // 71: laser turrets (tile kind `LaserTurret`, 35, and its structure, tile
    // definitions' `turret`, `LevelRecord::turrets`), `Projectile::weapon`
    // (was `gun`, an item id).
    (71, 0x11d0_d8c3_04fb_ee66),
    // 72: when the combat AI holds its fire (`handling.ron` `ai`:
    // `friend_gap` and on). A save of 71 still loads, with defaults.
    (72, 0x4b56_32de_5399_aabd),
    // 73: the activity log (`SimState::activity`) and whom a shot is meant
    // for (`Projectile::meant`). Saves of 71 and 72 still load, with an
    // empty log.
    (73, 0xe62e_614f_0dc4_c203),
    // 74: the gap a ship's drive needs (`SectorsDef::drive_gap`) in place of
    // each sector's middle and exit distance, now how far an arrival looks
    // for room (`SectorDef::arrival_reach`). Saves of 71 to 73 still load.
    (74, 0x280b_1de9_bda5_9905),
    // 75: `GridRecord::mining_on` and `PlayerCommand::SetMining`: a ship's
    // mining modules switched on and off at its helm. Saves of 71 to 74
    // still load, with them off.
    (75, 0x8c39_4008_9ce0_b68a),
    // 76: `PlayerCommand::PlaceTurned`, a `Heading` on blueprints and sites
    // (what they build faces that way), and all furniture and machines have
    // a front (`heading` in the tile definitions; an older save's are
    // brought up to date as it loads). Saves of 71 to 75 still load.
    (76, 0x8d8a_ae3b_2d4b_e5e5),
    // 77: what is worked by hand is used from its front only (`front_only` in
    // a definition's `heading`); an older save's are brought up to date, and
    // what faces a wall in an older save is turned to an open side
    // as it loads. Saves of 71 to 76 still load.
    (77, 0x1ef6_6fca_35a6_51bd),
    // 78: `front_only` became `used_from` (storage is used from all sides,
    // lockers from all but the back), and lockers hold things; an older
    // save's definitions are brought up to date and its lockers get their
    // containers as it loads. Saves of 71 to 77 still load.
    (78, 0x2889_8180_668d_5a25),
    // 79: refineries (tile kind `Refinery`, 36, and its structure,
    // `refining.ron`, `LevelRecord::refining`, the `Refine` command and
    // order, the `RefineOre` job, `Work::Refine`). Only this format is read
    // from here on: saves of 78 and older no longer load.
    (79, 0x5565_8f15_e38d_af26),
    // 80: the crew role `Assistant` (2) and its routine, outfit and profile.
    (80, 0x3025_fabd_0d74_a4b4),
    // 81: `Practice` (43), what people learn towards their next levels.
    (81, 0x53b9_1baa_0c96_0fb3),
    // 82: fabricators (tile kind `Fabricator`, 37, and its structure,
    // `fabricator.ron`, `LevelRecord::fabricators`, the `Fabricate` command,
    // order and job, `Work::Fabricate`) and iron ore.
    (82, 0x989a_fd21_b9d8_92a1),
    // 83: the system map (`SimState::system_map`), and `sectors.ron` made
    // over for it.
    (83, 0x1e9c_21b0_8ab9_761f),
    // 84: hull sensors (tile kinds `Telescope`, 38, `PassiveRadar`, 39,
    // `ActiveRadar`, 40, and `SensorConsole`, 41, and their structures,
    // `sensors.ron`, `LevelRecord::radars`, a site's `scan_part` and
    // `hostile_exposure`, the `ManSensors` command, order and job,
    // `Work::Sensors`).
    (84, 0x0332_9298_74f9_d25c),
    // 85: floor paint (`paint.ron`, `LevelRecord::tile_paint`).
    (85, 0x7a81_2cdd_d29b_bd1d),
    // 86: pellets (`GunDef::pellets`, `pellet_spread`), guns that charge
    // themselves (`GunFeed::Own`).
    (86, 0xf3242ccf42c5d286),
    // 87: reactors burn by load (`FuelDef::idle_pct`).
    (87, 0x4a8ceaef02e2d508),
    // 88: objects can be built (`BuildObject` sites, `palette` on decorations), `tank_fill` on tiles, `tab` on fabricator recipes
    (88, 0xa9d7caadb3bb97e1),
    // 89: `laid` is two bytes a tile; two more cable layers (`Cable2`, `Cable3`)
    (89, 0x0e4a78db1cf44bfe),
    // 90: `color` on subfloor kinds
    (90, 0x53ec844f30b41571),
    // 91: gas in pipes: tile kinds `GasPump`, 42, `PipeValve`, 43, and
    // `GasTank`, 44, and their structures, `SubfloorKind::Pipe1` to `Pipe5`,
    // `GridRecord::pipes`, `LevelRecord::fittings`, `pipes.ron`
    (91, 0xcb8990e0e5e8c5df),
    // 92: tile kinds `AirVent`, 45, `AirIntake`, 46, `GasFilter`, 47, and
    // `AirSupply`, 48, and their structures, `Fitting::gas`, `movers` in
    // `pipes.ron`
    (92, 0x01aa51e9c42dfd5b),
    // 93: `behind` and `ahead` in `pipes.ron`; the demo's air
    // pipes, vents, intakes and air supplies
    (93, 0x9cf5c2a8ad196aad),
    // 94: signal wires: tile kinds `SignalButton`, 49, `SignalSwitch`, 50, and
    // `SignalSensor`, 51, their structures, `SubfloorKind::Wire1` to `Wire3`,
    // `Use::Press`, `LevelRecord::wired`, `signals.ron`
    (94, 0x01cda47a41dd2e5b),
    // 95: logic boxes: tile kind `LogicBox`, 52, its structure, `Wired::second` and
    // `more`, nine more `Op`s
    (95, 0xfc51d60f73f80a51),
    // 96: water in pipes: tile kinds `WaterMelter`, 53, and `WaterTank`, 54, their
    // structures, `PipeNet::water`, `LevelRecord::melters`, `water` in
    // `pipes.ron`, the `Stock` command, order and job, `Sense::Water`
    (96, 0xd9880251cb530615),
    // 97: hunger: `Body::hunger` and `starved`, `food` in `items.ron`, `hunger` in
    // `medical.ron`, the `Eat` job, `Condition::weak`
    (97, 0xf76e304281a16959),
    // 98: crops in hydroponics trays (`crops.ron`, `LevelRecord::trays`,
    // items 118 to 125, trays draw power, the `Farm` command, order and
    // job, `Skill::Farming`, `Work::Farm`).
    (98, 0xc6a26cbd8f01bfb8),
    // 99: a stove in the galley, kept meals, and what a good meal still does (Body.boost)
    (99, 0x24aad2f530d93bd8),
    // 100: a sixth crew member, the medic; jobs to treat, carry to bed and lie down
    (100, 0x49a12f814ad13785),
    // 101: the crew's surgery numbers in surgery.ron; operations as timed work
    (101, 0xf314b353ee783d96),
    // 102: fires on tiles (TileFire); how fire spreads and starts in fire.ron, burns in tiles.ron
    (102, 0x4093fc69552c2014),
    // 103: fire extinguishers: JobKind::FightFire, PlayerCommand::Spray, extinguisher in fire.ron
    (103, 0xf2f66f9af3f4e4a6),
    // 104: 104: the alarm (SimState::alarm), who took up arms (UnderArms, JobKind::Arm), orders to attack and hold; alarm in handling.ron
    (104, 0x02b1da658ff08582),
    // 105: 105: raider ships: SimState::raids, threats.ron
    (105, 0x06fb927895324994),
    // 106: 106: raids that rob or kill and leave again, what is brewing and what is on its way, items' worth, and grid ids never used twice
    (106, 0x83b4f581b09d5bf6),
    // 107: 107: air vents that make up for missing oxygen (`MoverDef::oxygen_pa`)
    (107, 0xa6a37117bbfe9e4d),
    // 108: 108: outposts held by raiders until cleared (`SectorSite::cleared`, `ThreatsDef::outpost`)
    (108, 0xad046a17f3d31f79),
    // 109: 109: people waiting at distress beacons (`SectorsDef::survivors`)
    (109, 0x646ee9867bcc882e),
    // 110: 110: sites turning up during a game (`SiteKindDef::turns_up`, `open`)
    (110, 0xb05e7a495328b9c7),
    // 111: 111: traders and credits (`SimState::trade`, `trade.ron`)
    (111, 0x019f9e9c12279c71),
    // 112: 112: crew work outside in suits (Outing, spacewalk.ron)
    (112, 0x86a72f65d2f96dfa),
    // 113: 113: engines (tile kind `Engine`, 56, flight.ron)
    (113, 0xad2f025b1f9e5c1e),
    // 114: 114: a grid says whether it is a ship not launched yet; ship frame tiles
    (114, 0x47bcb6c4ba24529c),
    // 115: 115: `palette` gives way to `DecorationDef::buildable` (`build_menu.ron` is not saved)
    (115, 0x65fa5e8c8302802e),
    // 116: taking things off the fallen (`Looting`, the `Loot` command and
    // order, `strip_ticks` on slots).
    (116, 0x32ad21892ae78dc9),
    // 117: mood (`ComponentRecord::Mood`, `mood.ron`).
    (117, 0xbb08c2a16ad5ce33),
    // 118: breakdowns and talking people down (`Mood`, `mood.ron`
    // `breakdown`, the `TalkDown` command).
    (118, 0x8e8e0746a3a298bc),
    // 119: where on its tile a loose item lies (`Spot`, the `Place` command).
    (119, 0x5e3a262c00702d79),
    // 120: things crew leave alone (`LeftAlone`), the `Bring` and `Use`
    // orders, and how many `Place` puts down.
    (120, 0x243d1c32a66e9e8f),
    // 121: people adrift (`Drifting`), pushing off, suit thrusters and
    // steering (`PushOff`, `ToggleSuitRcs`, `SteerDrift`, `spacewalk.ron`).
    (121, 0x22e1263dd65e6ad9),
    // 122: raiders who drift over in suits (`Raid::mode`, two stages,
    // `eva_board_percent` and `eva_standoff_tiles` in `threats.ron`).
    (122, 0x4bd09a79f84c1e11),
    // 123: things as good as what they are made of (`Item::variant`,
    // `SimState::item_variants`, `Fabricating::loaded` with variants,
    // `crafting.ron`).
    (123, 0x1dc618d2ed39880d),
    // 124: parts in machines and sites (`LevelRecord::installed_parts`,
    // `ComponentRecord::InstalledParts`, `PlayerCommand::Fit`,
    // `PawnOrder::Fit`), a shot's own damage and range (`Projectile`), what
    // parts do (`crafting.ron`'s `machines`), more `Stat`s.
    (124, 0xcc123ab2566dfa93),
    // 125: guns and gear by their parts and maker (`VariantRecord::sets`,
    // `GunLoad::clip`, `crafting.ron`'s `gear`), components asked for of one
    // material (`Fabricating::chosen`).
    (125, 0xa75d98d7ebec9833),
    // 126: components asked to be built in (`Blueprint::parts`).
    (126, 0xba1721f5bafbf88f),
    // 127: helmet visors (`ComponentRecord::VisorOpen`,
    // `PlayerCommand::ToggleHelmetSeal`), `face_travel_speed`.
    (127, 0x2cc71a89e47b5171),
    (128, 0x98ace62e0d35292a),
    (129, 0x6ff3389bdca42e72),
    // 130: what things are built of (`LevelRecord::tile_made`,
    // `ComponentRecord::MadeOf`), what was chosen for a blueprint
    // (`Blueprint::needs`, in place of `required` and `parts`),
    // `PlayerCommand::PlaceMade`.
    (130, 0xcb6dc2082a11ae90),
    // 131: changing a machine's parts (`SiteAction::Refit`, in place of
    // `PawnOrder::Fit`), the plan an order or a run is for (`Order::plan`,
    // `Run::plan`).
    (131, 0xf63505f33dc1c8f4),
    // 132: the hours people keep (`ComponentRecord::Schedule`, `day.ron`) in
    // place of `RoutineRecord::phase_ticks_left`.
    (132, 0x7778e9ac70f47e15),
    // 133: tiredness, sleep and bunks (`ComponentRecord::Rest`, `day.ron`
    // `rest`, three thoughts more, the `TakeBunk` command).
    (133, 0x8bfc0eaa3b735e88),
    // 134: fun (`ComponentRecord::Fun`, `day.ron` `fun`, two thoughts more,
    // the `Play` command), card tables and arcade cabinets.
    (134, 0x9c863d0114a7a464),
    // 135: traits, encounters with enemies and work left alone for them
    // (`Traits`, `Encounter`, `TurnedBack`), `morale.ron`, `traits.ron`,
    // `sounds.ron`.
    (135, 0xf31aa195c607ec93),
    // 136: the alert log (`SimState::alerts`), `alerts.ron`.
    (136, 0xd82d63b376c1ab9c),
    // 137: morgue trays, slabs, incinerators and ejection chutes (`Holder`,
    // `TileState::Working`), what is to become of bodies (`Remains`), things
    // flung into space (`Flung`, `Drifting::ejected`), `bodies.ron`.
    (137, 0xaa7fce71271f62ce),
    // 138: crew see to the dead (`JobKind::Body`, `JobKind::TakeOff`,
    // `PawnOrder::Body`, `Deed::Strip`), `PlayerCommand::ThrowOut`, the alert
    // of a full morgue.
    (138, 0x6b62bbd5f504365e),
    // 139: a body's organs and limbs in sockets (`Sockets`, `OrganPart`), in
    // place of its list of organs; what an item puts in (`OrganItemDef`) and
    // which shots sever; replacing a part and what is ordered done to
    // someone (`ComponentRecord::MedicalOrders`); a thought more.
    (139, 0xd5355c15e41efb30),
    // 140: breaking in: charges about to go off (`ComponentRecord::ArmedCharge`,
    // `PlayerCommand::PlantCharge`), `PawnOrder::Breach`, cutters, crafts
    // clamped on (`DockLink::clamped`, `Stage::Breaching`); hitting people
    // (`ComponentRecord::Swing`, `PlayerCommand::Strike`); how good the gear of
    // raiders and outposts is (`threats.ron`).
    (140, 0x2bac3a9d89beea06),
    // 141: micrometeoroids (`SimState::meteoroids`, `ThreatsDef::meteoroids`,
    // `AlertKind::Meteoroids`, `Weapon::Meteoroid`)
    (141, 0xb33eacc53c3fea39),
    // 142: `CharacterDef::badge`
    (142, 0xdc9128abad56d544),
    // 143: `SectorMap::bodies`, `SectorSite::by`, `SiteKind::Orbit`; in the
    // defs `SystemDef`, `TripDef`, `SiteKindDef::{elsewhere, in_belt}`,
    // `MenaceDef::far_percent`
    (143, 0xb406f0779cc6f7cc),
    // 144: ships on their way (`SectorMap::trips`)
    (144, 0xb5849b56da3ac7e5),
    // 145: aimed pings (`Radar::pinging`), `SectorSite::tons`; in the defs
    // `SensorDef`, `PingDef` and `SensorsDef` anew,
    // `SiteKindDef::silent_percent`, `DerelictDef::untouched`
    (145, 0xe10f067b181acbe0),
    // 146: in the defs, the thought `WokenEarly`.
    (146, 0xb13e43943359d63b),
    // 147: fuel rods in place of canisters, uranium and carbon rock; reactors
    // of 120 power that warn by the time left: `FuelDef::urgent_below` and
    // `warn_ticks`, `ItemText::note`.
    (147, 0x8dbf49d828d68299),
    // 148: veins of ore in asteroids and the rock marked to be mined
    // (`LevelRecord::veins`), `GridRecord::auto_mine` and `mined`, the
    // commands `SetAutoMine` and `MarkRock`, ore bins; `AsteroidsDef` anew,
    // without `MiningDef::yield_per_cycle`.
    (148, 0x7c6c914788cbc45e),
    // 149: the order `Fly`, to stand at a helm for the player.
    (149, 0x0e3469ef8a28dec1),
    // 150: walls and windows that fill part of their tile
    // (`LevelRecord::tile_shapes`), and building them (`SiteAction::Shaped`).
    (150, 0x378ee97a0d3e56bc),
    // 151: a station's picked name (`Grid::name`), what a wall screen shows
    // (`Fixture::shows`), emblems and words on floors (`Paint::art`) and how
    // many machines ran and stood without power (`MachineLog`).
    (151, 0x63be30b2f939de41),
    // 152: which station a routine is for (`RoutineDef::station`).
    (152, 0x0a8c9ef23330153a),
];

/// Check the save-format history against the current version and fingerprint.
///
/// Returns `Err` with a message that includes the current fingerprint and the
/// exact fix when the last entry does not equal `(SAVE_VERSION, current
/// fingerprint)`. Also rejects non-strictly-increasing versions and duplicate
/// fingerprints.
fn check_save_format_history(
    history: &[(u32, u64)],
    save_version: u32,
    current_fingerprint: u64,
) -> Result<(), String> {
    // Versions must strictly increase.
    for window in history.windows(2) {
        if window[0].0 >= window[1].0 {
            return Err(format!(
                "save format versions must strictly increase: {:?} >= {:?}",
                window[0].0, window[1].0
            ));
        }
    }
    // Fingerprints must all be different.
    let mut seen = std::collections::HashSet::new();
    for &(_, fp) in history {
        if !seen.insert(fp) {
            return Err(format!(
                "save format fingerprints must be unique: duplicate 0x{:016x}",
                fp
            ));
        }
    }
    // The last entry must equal (SAVE_VERSION, current fingerprint).
    let Some(&(last_version, last_fingerprint)) = history.last() else {
        return Err("save format history is empty".to_string());
    };
    if last_version != save_version || last_fingerprint != current_fingerprint {
        return Err(format!(
            "save format changed without bumping SAVE_VERSION: \
             current fingerprint is 0x{:016x} but history last entry is \
             ({}, 0x{:016x}). \
             Fix: bump SAVE_VERSION in launcher/save_system.rs and append \
             (new_version, 0x{:016x}) to SAVE_FORMAT_HISTORY",
            current_fingerprint, last_version, last_fingerprint, current_fingerprint
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `PlayerCommand` and `TileState` variant has an example in the
    /// fingerprint, so renaming or adding one changes it.
    #[test]
    fn every_variant_has_an_example() {
        assert_eq!(
            sample_commands()
                .iter()
                .map(variant_name)
                .collect::<Vec<_>>(),
            serde_variants::<PlayerCommand>(),
            "sample_commands needs one example of each PlayerCommand, in order"
        );
        assert_eq!(
            sample_tile_states()
                .iter()
                .map(variant_name)
                .collect::<Vec<_>>(),
            serde_variants::<TileState>(),
            "sample_tile_states needs one example of each TileState, in order"
        );
        let mut actions: Vec<_> = sample_site_actions().iter().map(variant_name).collect();
        actions.dedup();
        assert_eq!(
            actions,
            serde_variants::<SiteAction>(),
            "sample_site_actions needs one example of each SiteAction, in order"
        );
    }

    /// The pinned fingerprint must match the current code and SAVE_VERSION.
    #[test]
    fn save_format_history_pins_current_version() {
        let fp = save_format_fingerprint(&sample_state());
        check_save_format_history(SAVE_FORMAT_HISTORY, SAVE_VERSION, fp)
            .expect("history must pin the current version and fingerprint");
    }

    /// Changing a sample *value* (tick count) doesn't change the fingerprint.
    #[test]
    fn fingerprint_ignores_value_changes() {
        let a = sample_state();
        let mut b = sample_state();
        b.tick_count = 999; // only a value differs
        assert_eq!(
            structure_fingerprint(&a),
            structure_fingerprint(&b),
            "changing a value must not change the structure fingerprint"
        );
    }

    /// An extra field changes the structure fingerprint.
    #[test]
    fn fingerprint_changes_with_extra_field() {
        let base = structure_fingerprint(&sample_state());
        let ron_text = ron::ser::to_string(&sample_state()).unwrap();
        let mut value: ron::Value = ron::de::from_str(&ron_text).unwrap();
        if let ron::Value::Map(map) = &mut value {
            map.insert(
                ron::Value::String("extra_field".to_string()),
                ron::Value::Unit,
            );
        }
        let mut hash: u64 = FNV_OFFSET;
        hash_value(&mut hash, &value);
        assert_ne!(hash, base, "an extra field must change the fingerprint");
    }

    /// A renamed field changes the structure fingerprint.
    #[test]
    fn fingerprint_changes_with_renamed_field() {
        let base = structure_fingerprint(&sample_state());
        let ron_text = ron::ser::to_string(&sample_state()).unwrap();
        let mut value: ron::Value = ron::de::from_str(&ron_text).unwrap();
        if let ron::Value::Map(map) = &mut value {
            let key_to_rename = ron::Value::String("tick_count".to_string());
            if let Some(v) = map.remove(&key_to_rename) {
                map.insert(ron::Value::String("tick_count_renamed".to_string()), v);
            }
        }
        let mut hash: u64 = FNV_OFFSET;
        hash_value(&mut hash, &value);
        assert_ne!(hash, base, "a renamed field must change the fingerprint");
    }

    /// Two unedited copies have the same structure fingerprint.
    #[test]
    fn structure_fingerprint_is_same_for_two_copies() {
        let a = structure_fingerprint(&sample_state());
        let b = structure_fingerprint(&sample_state());
        assert_eq!(a, b, "two unedited copies must have the same fingerprint");
    }

    /// A different tile discriminant changes the encoding fingerprint.
    #[test]
    fn fingerprint_changes_with_tile_discriminant() {
        let floor_disc = tile_to_discriminant(TileKind::Floor);
        let wall_disc = tile_to_discriminant(TileKind::Wall);
        let mut table = default_encodings();
        if let Some(entry) = table
            .iter_mut()
            .find(|(label, value)| *label == b"tile_discriminant:" && *value == floor_disc)
        {
            entry.1 = wall_disc;
        }
        assert_ne!(
            encodings_fingerprint(&table),
            encodings_fingerprint(&default_encodings()),
            "a different tile discriminant must change the fingerprint"
        );
    }

    /// Renaming a command's variant or field, or a tile state's, changes
    /// the encoding fingerprint.
    #[test]
    fn fingerprint_changes_with_a_renamed_variant_or_field() {
        for (from, to) in [
            ("command Helm(", "command Pilot("),
            ("forward:", "thrust:"),
            ("tile_state Door(", "tile_state Hatch("),
            ("sealed:", "shut:"),
        ] {
            let mut table = default_encodings();
            let entry = table
                .iter_mut()
                .find(|(label, _)| String::from_utf8_lossy(label).contains(from))
                .unwrap_or_else(|| panic!("an entry holds {from}"));
            let renamed = String::from_utf8_lossy(entry.0).replace(from, to);
            entry.0 = renamed.into_bytes().leak();
            assert_ne!(
                encodings_fingerprint(&table),
                encodings_fingerprint(&default_encodings()),
                "renaming {from} to {to} must change the fingerprint"
            );
        }
    }

    /// Repeating the version with a new fingerprint fails the history check.
    #[test]
    fn check_rejects_repeated_version() {
        let a = save_format_fingerprint(&sample_state());
        let mut b = sample_state();
        b.grids[0].levels[0].tiles[0] = tile_to_discriminant(TileKind::Wall);
        let b_fp = save_format_fingerprint(&b);
        let history = [(5u32, a), (5u32, b_fp)];
        let err = check_save_format_history(&history, SAVE_VERSION, a).unwrap_err();
        assert!(
            err.contains("strictly increase"),
            "expected strictly-increase error, got: {err}"
        );
    }

    /// Out-of-order versions are rejected.
    #[test]
    fn check_rejects_out_of_order_versions() {
        let a = save_format_fingerprint(&sample_state());
        let history = [(5u32, a), (3u32, a)];
        let err = check_save_format_history(&history, SAVE_VERSION, a).unwrap_err();
        assert!(
            err.contains("strictly increase"),
            "expected strictly-increase error, got: {err}"
        );
    }

    /// Duplicate fingerprints are rejected.
    #[test]
    fn check_rejects_duplicate_fingerprints() {
        let a = save_format_fingerprint(&sample_state());
        let history = [(3u32, a), (5u32, a)];
        let err = check_save_format_history(&history, SAVE_VERSION, a).unwrap_err();
        assert!(
            err.contains("unique"),
            "expected uniqueness error, got: {err}"
        );
    }

    /// The failure message includes the current fingerprint and fix
    /// instructions.
    #[test]
    fn check_failure_message_includes_fingerprint_and_fix() {
        let current = save_format_fingerprint(&sample_state());
        // History whose last entry doesn't match the current version/fp.
        let history = [(4u32, 0)];
        let err = check_save_format_history(&history, SAVE_VERSION, current).unwrap_err();
        assert!(
            err.contains(&format!("0x{:016x}", current)),
            "message must include current fingerprint: {err}"
        );
        assert!(
            err.contains("launcher/save_system.rs"),
            "message must name save_system.rs: {err}"
        );
        assert!(
            err.contains("SAVE_FORMAT_HISTORY"),
            "message must name SAVE_FORMAT_HISTORY: {err}"
        );
        assert!(
            err.contains("bump SAVE_VERSION"),
            "message must say to bump SAVE_VERSION: {err}"
        );
    }
}
