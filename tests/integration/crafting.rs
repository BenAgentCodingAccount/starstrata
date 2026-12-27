//! Crafting from end to end, through the engine's public side alone:
//! components of different materials by different hands, guns made of them,
//! machines built with them and taken down again, and saves of it all.

use bevy_ecs::entity::Entity;
use starstrata::game::atmosphere::Atmosphere;
use starstrata::game::blueprint::designate::rect_tiles;
use starstrata::game::blueprint::Blueprint;
use starstrata::game::construction::{ConstructionSite, Structure};
use starstrata::game::crafting::parts::{machine_at, parts_of};
use starstrata::game::crafting::{
    make, variant_of, InstalledPart, InstalledParts, ItemVariants, VariantId, Ware,
};
use starstrata::game::defs::{combined, CraftStat, Stat, StatOverrides, PLAIN, SKILL_COUNT};
use starstrata::game::equipment::carried::item_mass_g;
use starstrata::game::equipment::stock::pile_up_made;
use starstrata::game::equipment::Equipment;
use starstrata::game::fabricator::Pick;
use starstrata::game::grid::GridOwner;
use starstrata::game::guns::ammo::{clip_holds, gun_holds};
use starstrata::game::jobs::JobAssignment;
use starstrata::game::power::battery;
use starstrata::game::skills::Skills;
use starstrata::game::world::{
    Heading, Item, MoveSpeed, OpenedDoor, Path, Position, StepCooldown, SubfloorKind, TileKind,
    TileMap,
};
use starstrata::game::{read, Crew, GameEngine, SiteAction};

const STEEL: u16 = 4;
const COPPER: u16 = 148;
const TITANIUM: u16 = 99;
const FLUX: u16 = 101;
const PLASTIC: u16 = 117;

const BOARD: u16 = 140;
const CAPACITOR: u16 = 141;
const MANIPULATOR: u16 = 142;
const SCANNER: u16 = 143;
const EMITTER: u16 = 144;
const BIN: u16 = 145;
const CHASSIS: u16 = 146;

const CELL: u16 = 89;
const RIFLE: u16 = 106;
const SHOTGUN: u16 = 108;

/// A walled room of the player's, 14 by 14 and full of air, with a cable
/// along its middle and three able people in it.
fn room() -> GameEngine {
    let mut map = TileMap::filled(14, 14, TileKind::Floor);
    for i in 0..14 {
        for (x, y) in [(i, 0), (i, 13), (0, i), (13, i)] {
            map.set_tile(x, y, TileKind::Wall).unwrap();
        }
    }
    for x in 1..13 {
        map.lay(x, 6, SubfloorKind::Cable).unwrap();
    }
    let mut engine = GameEngine::new(map);
    engine.grids_mut().primary_mut().owner = GridOwner::Player;
    let level = engine.base_level_mut();
    level.atmos = Atmosphere::new_filled(&level.tile_map);
    for x in [4, 6, 8] {
        engine.spawn_with_id((
            Position::primary(x, 11),
            Crew,
            Path(Vec::new()),
            MoveSpeed { ticks_per_step: 3 },
            StepCooldown(0),
            OpenedDoor(Vec::new()),
            Heading::S,
            Skills([10; SKILL_COUNT]),
            Equipment::default(),
        ));
    }
    engine
}

/// The variant `kind` is, made of `from` by someone at `level`: each slot of
/// the next, the last for any that are left.
fn made(engine: &mut GameEngine, kind: u16, from: &[InstalledPart], level: u8) -> InstalledPart {
    let slots = engine
        .defs()
        .fabricator
        .makes(kind)
        .expect("made")
        .slots
        .len();
    let last = from[from.len() - 1];
    let from = from.iter().copied().chain(std::iter::repeat(last));
    let from: Vec<Ware> = (from.take(slots))
        .map(|part| Ware {
            item: part.item,
            variant: part.variant,
        })
        .collect();
    let variant = make(&mut engine.ecs, kind, &from, level);
    assert!(variant.is_some(), "{kind} is as good as it is made");
    InstalledPart {
        item: kind,
        variant,
    }
}

/// Just some of `item`.
fn plain(item: u16) -> InstalledPart {
    InstalledPart {
        item,
        variant: None,
    }
}

fn put(engine: &mut GameEngine, (x, y): (u16, u16), what: InstalledPart, count: u16) {
    let on = Position::primary(x, y);
    pile_up_made(&mut engine.ecs, on, (what.item, what.variant), count);
}

/// Every stack of exactly `what`: how many are in each.
fn stacks(engine: &GameEngine, what: InstalledPart) -> Vec<u16> {
    let items = read::with::<Item>(&engine.ecs).map(|(_, i)| i);
    items
        .filter(|i| (i.item_type_id, i.variant) == (what.item, what.variant))
        .map(|i| i.stack_count)
        .collect()
}

/// It saves and loads the same, and goes on the same from there.
fn saves_and_goes_on(engine: &mut GameEngine) {
    let state = engine.sim_state();
    let mut loaded = GameEngine::from_sim_state(&state).expect("loads");
    assert_eq!(loaded.sim_state(), state);
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
    for _ in 0..50 {
        loaded.tick();
        engine.tick();
    }
    assert_eq!(loaded.canonical_hash(), engine.canonical_hash());
}

#[test]
fn material_and_skill_make_different_components_and_the_same_ones_stack() {
    let mut engine = room();
    let mut all: Vec<InstalledPart> = Vec::new();
    for material in [STEEL, TITANIUM, FLUX] {
        for level in [2, 9] {
            let part = made(&mut engine, CHASSIS, &[plain(material)], level);
            assert!(!all.contains(&part), "{material} at {level}");
            // Made the same again, it is the very same.
            let again = made(&mut engine, CHASSIS, &[plain(material)], level);
            assert_eq!(part, again);
            all.push(part);
        }
    }
    // All on one tile, one of each and then one more of each.
    for &part in all.iter().chain(&all) {
        put(&mut engine, (5, 9), part, 1);
    }
    for &part in &all {
        assert_eq!(stacks(&engine, part), [2]);
    }
    let stat = |part: InstalledPart, stat| {
        let item = Item {
            variant: part.variant,
            ..engine.defs().new_item(part.item, 1)
        };
        variant_of(&engine.ecs, item).unwrap().stat(stat).unwrap()
    };
    let of = |s| -> Vec<u16> { all.iter().map(|&part| stat(part, s)).collect() };
    let light = of(CraftStat::Lightness);
    let sturdy = of(CraftStat::Integrity);
    assert!(light[2] > light[0] && light[4] > light[2], "{light:?}");
    for pair in sturdy.chunks(2).chain(light.chunks(2)) {
        assert!(pair[1] > pair[0], "a better hand shows: {pair:?}");
    }
    saves_and_goes_on(&mut engine);
}

/// Where `action` can be planned: in the open if it can, else by a wall.
fn a_place_for(engine: &GameEngine, action: SiteAction) -> Position {
    let within = |a: (u16, u16), b: (u16, u16)| {
        rect_tiles(Position::primary(a.0, a.1), Position::primary(b.0, b.1))
    };
    let fits = |&at: &Position| {
        let plan = engine.plan_line(at, at, action, None);
        plan.iter().all(|p| p.can_be_built() && !p.front_blocked)
    };
    let mut tiles = within((5, 3), (9, 5))
        .into_iter()
        .chain(within((5, 1), (12, 5)));
    tiles.find(fits).expect("it goes somewhere")
}

/// What is overridden of the machine at `at`.
fn stats_at(engine: &GameEngine, at: Position) -> StatOverrides {
    let tile = engine.base_level().tile_override(at.x, at.y);
    let object = || {
        let mut all = read::with::<StatOverrides>(&engine.ecs);
        let here = all.find(|(e, _)| e.get::<Position>() == Some(&at));
        here.map(|(_, s)| s.clone())
    };
    tile.cloned().or_else(object).unwrap_or_default()
}

fn fitted(engine: &GameEngine, at: Position) -> Option<InstalledParts> {
    let (machine, _) = machine_at(&engine.ecs, engine.grids(), at)?;
    parts_of(&engine.ecs, engine.grids(), machine).cloned()
}

/// Whoever has nothing to do and stands where something is planned goes
/// elsewhere, as anyone with a routine soon would.
fn make_way(engine: &mut GameEngine) {
    let planned: Vec<Position> = read::with::<Blueprint>(&engine.ecs)
        .filter_map(|(e, _)| e.get::<Position>().copied())
        .collect();
    let idle = read::with::<Crew>(&engine.ecs).filter(|(e, _)| {
        let on = e.get::<Position>().is_some_and(|at| planned.contains(at));
        on && !e.contains::<JobAssignment>()
    });
    let idle: Vec<Entity> = idle.map(|(e, _)| e.id()).collect();
    for who in idle {
        engine.ecs.entity_mut(who).insert(Position::primary(11, 11));
    }
}

fn until(engine: &mut GameEngine, what: &str, done: impl Fn(&GameEngine) -> bool) {
    for _ in 0..6000 {
        if done(engine) {
            return;
        }
        make_way(engine);
        engine.tick();
    }
    panic!("not in 10 minutes: {what}");
}

/// Crew build the machine `action` builds of the best `kinds` there are,
/// each lying about once well made and once badly, nearer to where it goes.
/// Then what it is, and the parts that ought to be in it.
fn build(action: SiteAction, kinds: &[u16]) -> (GameEngine, Position, Vec<InstalledPart>) {
    let mut engine = room();
    let cost = action.cost(engine.defs()).into_owned();
    for (i, (item, count)) in (0..).zip(cost) {
        put(&mut engine, (3 + i, 9), plain(item), count);
    }
    let mut good = Vec::new();
    for (i, &kind) in (0..).zip(kinds) {
        // A capacitor's plates come first, the others' crystal or arms.
        let from = match kind {
            CAPACITOR => [plain(COPPER), plain(FLUX)],
            BOARD => [plain(COPPER), plain(PLASTIC)],
            SCANNER | EMITTER => [plain(FLUX), plain(COPPER)],
            _ => [plain(TITANIUM), plain(COPPER)],
        };
        let bad = made(&mut engine, kind, &[plain(94)], 0);
        put(&mut engine, (3 + i, 8), bad, 1);
        let best = made(&mut engine, kind, &from, 10);
        put(&mut engine, (3 + i, 12), best, 1);
        good.push(best);
    }
    good.sort_unstable();
    let at = a_place_for(&engine, action);
    // The best there are, unless told otherwise.
    let picks = engine.build_picks(at, action);
    assert_eq!(engine.place_line(at, at, action, None, &picks), 1);
    saves_and_goes_on(&mut engine);
    let up = |e: &GameEngine| {
        let sites = read::with::<ConstructionSite>(&e.ecs).count();
        let plans = read::with::<Blueprint>(&e.ecs).count();
        sites + plans == 0
    };
    let what = format!("{} built", action.label(engine.defs()));
    until(&mut engine, &what, up);
    (engine, at, good)
}

#[test]
fn machines_are_built_with_the_best_parts_work_by_them_and_give_them_back() {
    let machines: [(SiteAction, &[u16], &[Stat]); 4] = [
        (
            SiteAction::Build(Structure::Refinery),
            &[MANIPULATOR, BOARD, BIN],
            &[Stat::SpeedMult, Stat::PowerDrawMult, Stat::WasteOutputMult],
        ),
        (
            SiteAction::Build(Structure::Battery),
            &[CAPACITOR],
            &[
                Stat::BatteryCapacity,
                Stat::BatteryChargeRate,
                Stat::BatteryDischargeRate,
            ],
        ),
        (
            SiteAction::Build(Structure::LaserTurret),
            &[EMITTER, SCANNER, BOARD],
            &[
                Stat::Damage,
                Stat::SpreadMult,
                Stat::Range,
                Stat::PowerDrawMult,
            ],
        ),
        (
            SiteAction::BuildObject(1),
            &[CAPACITOR, BOARD, CHASSIS],
            &[
                Stat::PowerOutputMult,
                Stat::FuelBurnMult,
                Stat::FaultChanceMult,
                Stat::WasteOutputMult,
            ],
        ),
    ];
    for (action, kinds, changes) in machines {
        let (mut engine, at, parts) = build(action, kinds);
        let what = action.label(engine.defs());
        assert_eq!(
            fitted(&engine, at),
            Some(InstalledParts(parts.clone())),
            "{what}"
        );
        // What is kept is what the formulas say, and all that they should.
        let stats = stats_at(&engine, at);
        let (_, def) = machine_at(&engine.ecs, engine.grids(), at).unwrap();
        let says = combined(&def.effects, |effect| {
            let part = parts.iter().find(|p| p.item == effect.part)?;
            let variants = engine.ecs.resource::<ItemVariants>();
            variants.get(part.variant?)?.stat(effect.from)
        });
        assert_eq!(stats.0, says, "{what}");
        for &stat in changes {
            let by = StatOverrides::mult(Some(&stats), stat);
            let less_is_better = matches!(
                stat,
                Stat::PowerDrawMult
                    | Stat::WasteOutputMult
                    | Stat::SpreadMult
                    | Stat::FuelBurnMult
                    | Stat::FaultChanceMult
            );
            assert_eq!(by < PLAIN, less_is_better, "{what}: {stat:?} {by}");
            assert_ne!(by, PLAIN, "{what}: {stat:?}");
        }
        if action == SiteAction::Build(Structure::Battery) {
            let plain = engine.defs().battery();
            let own = battery::of_tile(engine.base_level(), plain, (at.x, at.y));
            assert!(own.capacity > plain.capacity);
            assert!(own.max_charge_rate > plain.max_charge_rate);
            assert!(own.max_discharge_rate > plain.max_discharge_rate);
        }
        saves_and_goes_on(&mut engine);
        assert_eq!(stats_at(&engine, at), stats, "{what}: not worked out again");
        for &part in &parts {
            assert!(stacks(&engine, part).is_empty(), "{what}: it is in there");
        }

        engine.deconstruct_rect(at, at);
        let back = |e: &GameEngine| parts.iter().all(|&p| stacks(e, p) == [1]);
        until(&mut engine, "taken down", back);
        assert_eq!(stats_at(&engine, at), StatOverrides::default(), "{what}");
        saves_and_goes_on(&mut engine);
    }
}

#[test]
fn a_part_of_one_material_is_waited_for_and_no_other_taken() {
    let mut engine = room();
    let action = SiteAction::Build(Structure::Battery);
    for (i, (item, count)) in (0..).zip(action.cost(engine.defs()).into_owned()) {
        put(&mut engine, (3 + i, 9), plain(item), count);
    }
    let flux = made(&mut engine, CAPACITOR, &[plain(FLUX)], 9);
    let copper = made(&mut engine, CAPACITOR, &[plain(COPPER)], 1);
    put(&mut engine, (3, 8), flux, 1);
    let at = a_place_for(&engine, action);
    let mut picks = engine.build_picks(at, action);
    let part = engine.build_slots(action).iter().position(|s| s.part);
    picks[part.unwrap()] = Pick::This(Ware {
        item: copper.item,
        variant: copper.variant,
    });
    assert_eq!(engine.place_line(at, at, action, None, &picks), 1);
    let kind = |e: &GameEngine| e.tile_map().tile(at.x, at.y);
    (0..1500).for_each(|_| engine.tick());
    assert_eq!(kind(&engine), Some(TileKind::Floor), "it waits");
    assert_eq!(stacks(&engine, flux), [1]);
    put(&mut engine, (5, 8), copper, 1);
    until(&mut engine, "built", |e| kind(e) == Some(TileKind::Battery));
    let parts = InstalledParts(vec![copper]);
    assert_eq!(fitted(&engine, at), Some(parts));
}

/// An item of `made` in the world.
fn thing(engine: &mut GameEngine, made: InstalledPart) -> Entity {
    let item = Item {
        variant: made.variant,
        ..engine.defs().new_item(made.item, 1)
    };
    engine.spawn_with_id((Position::primary(9, 9), item))
}

/// What one with this variant multiplies `stat` by.
fn mult(engine: &GameEngine, variant: Option<VariantId>, stat: Stat) -> u32 {
    starstrata::game::crafting::gear::variant_mult(&engine.ecs, variant, stat)
}

#[test]
fn guns_of_one_kind_differ_by_their_parts_and_maker() {
    let mut engine = room();
    let mut gun = |kind: u16, parts: &[u16], material: u16, level: u8| {
        let parts: Vec<InstalledPart> = (parts.iter())
            .map(|&part| made(&mut engine, part, &[plain(material)], level))
            .collect();
        made(&mut engine, kind, &parts, level)
    };
    let rifle = [CHASSIS, MANIPULATOR, SCANNER];
    let (poor, fine) = (
        gun(RIFLE, &rifle, STEEL, 1),
        gun(RIFLE, &rifle, TITANIUM, 10),
    );
    let tube = [CHASSIS, MANIPULATOR, BIN];
    let shotguns = [
        gun(SHOTGUN, &tube, STEEL, 1),
        gun(SHOTGUN, &tube, TITANIUM, 10),
    ];
    let cells = [
        gun(CELL, &[CAPACITOR], STEEL, 1),
        gun(CELL, &[CAPACITOR], FLUX, 10),
    ];

    assert_ne!(poor.variant, fine.variant);
    let by = |stat| {
        let of = |gun: InstalledPart| mult(&engine, gun.variant, stat);
        (of(poor), of(fine))
    };
    let (damage, spread, mass) = (by(Stat::Damage), by(Stat::SpreadMult), by(Stat::Mass));
    assert!(damage.1 > damage.0, "{damage:?}");
    assert!(spread.1 < spread.0, "{spread:?}");
    assert!(mass.1 < mass.0, "{mass:?}");
    // And so each is in someone's hands.
    let (heavy, light) = (thing(&mut engine, poor), thing(&mut engine, fine));
    assert!(item_mass_g(&engine.ecs, light) < item_mass_g(&engine.ecs, heavy));
    let holds = shotguns.map(|g| {
        let gun = thing(&mut engine, g);
        gun_holds(&engine.ecs, gun).unwrap()
    });
    assert!(holds[1] > holds[0], "{holds:?}");
    let holds = cells.map(|c| {
        let cell = thing(&mut engine, c);
        clip_holds(&engine.ecs, cell).unwrap()
    });
    assert!(holds[1] > holds[0], "{holds:?}");
    // A plain one is just what the definitions say.
    assert_eq!(mult(&engine, None, Stat::Damage), PLAIN);
    saves_and_goes_on(&mut engine);
}
