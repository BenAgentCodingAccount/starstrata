//! Unit tests for the definitions.

use super::*;

#[test]
fn builtin_files_parse_and_hold_todays_numbers() {
    let defs = Defs::builtin();
    assert_eq!(defs.item_name(4), "Steel Sheet");
    assert_eq!(defs.item(2).map(|d| d.max_stack), Some(10));
    assert_eq!(defs.item(1).map(|d| d.default_use), Some(Use::PickUp));
    assert_eq!(defs.structure_cost(Structure::Airlock), &[(4, 2), (6, 1)]);
    assert_eq!(defs.structure_name(Structure::Helm), "Helm");
    assert_eq!(defs.tile(TileKind::Machine).power_draw, 8);
    assert_eq!(defs.tile(TileKind::Lamp).power_draw, 2);
    assert_eq!(defs.tile(TileKind::Door).default_use, Use::Toggle);
    assert_eq!(defs.tile(TileKind::Helm).default_use, Use::Pilot);
    assert_eq!(defs.tile(TileKind::Wall).default_use, Use::Nothing);
    assert_eq!(defs.power_output(1), 20);
    assert_eq!(defs.power_output(99), 0);
    assert_eq!(defs.item_name(9999), "Unknown");
}

#[test]
fn the_files_on_disk_match_the_builtin_copy() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/defs");
    assert_eq!(&Defs::load_dir(&dir).expect("files load"), Defs::builtin());
}

/// Parse the built-in files with `items` in place of `items.ron`, and
/// `tiles` (unless empty) in place of `tiles.ron`.
fn parse_with(items: &str, tiles: &str) -> Result<Defs, String> {
    Defs::parse(|name| {
        Ok(match name {
            "items.ron" => items,
            "tiles.ron" if !tiles.is_empty() => tiles,
            _ => BUILTIN.iter().find(|(file, _)| *file == name).unwrap().1,
        }
        .to_string())
    })
}

#[test]
fn bad_files_say_what_is_wrong() {
    let items = BUILTIN[0].1;
    let twice = items.replace("(id: 2,", "(id: 1,");
    assert!(parse_with(&twice, "")
        .unwrap_err()
        .contains("item id 1 is used twice"));
    let no_sheets: String = (items.lines())
        .filter(|line| !line.trim_start().starts_with("(id: 4, "))
        .map(|line| format!("{line}\n"))
        .collect();
    assert!(parse_with(&no_sheets, "")
        .unwrap_err()
        .contains("costs item id 4"));
    let no_helm: String = (BUILTIN[2].1.lines())
        .filter(|line| !line.trim_start().starts_with("(kind: Helm,"))
        .map(|line| format!("{line}\n"))
        .collect();
    assert!(parse_with(items, &no_helm)
        .unwrap_err()
        .contains("Helm has 0 entries"));
    assert!(parse_with("[(id: 1,", "")
        .unwrap_err()
        .starts_with("items.ron:"));
    let no_food: String = BUILTIN
        .iter()
        .find(|(file, _)| *file == "stockpiles.ron")
        .unwrap()
        .1
        .lines()
        .filter(|line| !line.trim_start().starts_with("(filter: Food,"))
        .map(|line| format!("{line}\n"))
        .collect();
    let parsed = Defs::parse(|name| {
        Ok(match name {
            "stockpiles.ron" => no_food.clone(),
            _ => BUILTIN
                .iter()
                .find(|(f, _)| *f == name)
                .unwrap()
                .1
                .to_string(),
        })
    });
    assert!(parsed.unwrap_err().contains("Food has 0 entries"));
}

#[test]
fn a_stockpile_takes_what_has_its_tags() {
    let defs = Defs::builtin();
    let takes = |f, kind| defs.stockpile_takes(f, kind);
    assert!(takes(StockpileFilter::Materials, 4), "steel");
    assert!(!takes(StockpileFilter::Materials, 2), "a ration");
    assert!(takes(StockpileFilter::Food, 2));
    assert!(takes(StockpileFilter::Fuel, 95), "a fuel canister");
    assert!(takes(StockpileFilter::All, 1) && takes(StockpileFilter::All, 999));
    assert!(!takes(StockpileFilter::Weapons, 999), "an unknown kind");
}

#[test]
fn builtin_files_hold_the_rules_that_were_in_code() {
    let defs = Defs::builtin();
    let tile = |k| defs.tile(k);
    assert_eq!(
        (tile(TileKind::Lamp).light, tile(TileKind::Machine).light),
        (15, 6)
    );
    assert_eq!(defs.decoration_light(1), 10);
    assert!(defs.decoration_blocks_building(1));
    let opaque: Vec<_> = TileKind::ALL
        .into_iter()
        .filter(|&k| tile(k).blocks_light)
        .collect();
    let hull = [
        TileKind::Wall,
        TileKind::Door,
        TileKind::Airlock,
        TileKind::EjectionChute,
    ];
    assert_eq!(opaque, hull);
    let unwalkable: Vec<_> = TileKind::ALL
        .into_iter()
        .filter(|&k| !tile(k).walkable)
        .collect();
    assert_eq!(
        unwalkable,
        [
            TileKind::Wall,
            TileKind::Space,
            TileKind::Open,
            TileKind::Window,
            TileKind::AsteroidRock,
            TileKind::RareOreVein,
            TileKind::MiningModule,
            TileKind::LaserTurret,
            TileKind::Refinery,
            TileKind::Fabricator,
            TileKind::Telescope,
            TileKind::PassiveRadar,
            TileKind::ActiveRadar,
            TileKind::SensorConsole,
            TileKind::GasTank,
            TileKind::AirSupply,
            TileKind::WaterMelter,
            TileKind::WaterTank,
            TileKind::Stove,
            TileKind::Engine,
            TileKind::ShipFrame,
            TileKind::Arcade,
            TileKind::MorgueDrawers,
            TileKind::Incinerator,
            TileKind::EjectionChute,
        ]
    );
    assert_eq!(
        defs.structure(Structure::Subfloor).builds_on,
        [TileKind::Ground, TileKind::Space, TileKind::Open]
    );
    assert_eq!(
        defs.structure_becoming(TileKind::Ladder),
        Some(Structure::Ladder)
    );
    assert_eq!(defs.structure_becoming(TileKind::Ground), None);
    assert_eq!(defs.routines.len(), 6);
    assert_eq!(
        defs.routine(2).map(|r| (r.work.x, r.work.y)),
        Some((104, 101))
    );
}

#[test]
fn bad_rules_are_refused() {
    let mut defs = Defs::builtin().clone();
    defs.tiles[0].light = 16;
    assert!(defs.validate().unwrap_err().contains("over 15"));
    let mut defs = Defs::builtin().clone();
    defs.structures[1].becomes = defs.structures[0].becomes;
    assert!(defs
        .validate()
        .unwrap_err()
        .contains("more than one structure becomes"));
    let mut defs = Defs::builtin().clone();
    defs.structures[0].builds_on.clear();
    assert!(defs.validate().unwrap_err().contains("builds on nothing"));
}

#[test]
fn editing_a_rule_changes_the_game() {
    use crate::game::power::PowerStatus;
    use crate::game::world::{Position, TileMap};
    let mut defs = Defs::builtin().clone();
    let map = TileMap::filled(9, 9, TileKind::Floor);
    let reactor = [(Position::primary(4, 4), 1)];
    let lit = |defs: &Defs| {
        crate::game::lighting::compute_light_map(defs, &map, &PowerStatus::new(), &reactor, None)
            .light(6, 4)
            .level
    };
    assert_eq!(lit(&defs), 8, "two tiles from a reactor of 10");
    defs.tiles
        .iter_mut()
        .find(|d| d.kind == TileKind::Floor)
        .unwrap()
        .blocks_light = true;
    assert_eq!(lit(&defs), 0, "floors now stop light");
    defs.tiles
        .iter_mut()
        .find(|d| d.kind == TileKind::Floor)
        .unwrap()
        .walkable = false;
    assert!(!crate::game::pathfinding::crew_can_enter(&defs, &map, 4, 4));
}

#[test]
fn overrides_win_over_definitions() {
    let mut o = StatOverrides::default();
    assert_eq!(StatOverrides::u32_or(Some(&o), Stat::PowerOutput, 20), 20);
    assert_eq!(StatOverrides::u32_or(None, Stat::PowerOutput, 20), 20);
    o.set(Stat::PowerOutput, 50);
    assert_eq!(StatOverrides::u32_or(Some(&o), Stat::PowerOutput, 20), 50);
    assert_eq!(StatOverrides::u32_or(Some(&o), Stat::PowerDraw, 8), 8);
    o.set(Stat::PowerOutput, -3);
    assert_eq!(StatOverrides::u32_or(Some(&o), Stat::PowerOutput, 20), 0);
}
