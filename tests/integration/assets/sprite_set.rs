//! The committed sprite set meets the style guide (`docs/design/art.md`):
//! every file is there at its exact size, alpha is 0 or 255 only, tiles are
//! opaque except overlays, subfloor things (cables) are transparent over the
//! subfloor, and pieces that join (cables, pipes, walls, rock) meet at the
//! tile edges.

#![cfg(feature = "graphics")]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use image::RgbaImage;
use starstrata::game::Defs;
use starstrata::render::graphics::native::TILE_PX;

/// One tile, in pixels.
const TILE: u32 = TILE_PX;

/// Plain tiles (one image each).
const TILES: &[&str] = &[
    "floor",
    "subfloor",
    "ground",
    "space",
    "pipe",
    "site",
    "ladder_up",
    "ladder_down",
    "ladder_both",
    "cable_riser",
    "mining_module_s",
    "mining_module_n",
    "mining_module_e",
    "ship_frame",
    "engine_s",
    "engine_n",
    "engine_e",
    "machine_broken",
    "signal_button",
    "card_table",
    "ore_bin",
    "signal_switch",
    "signal_switch_on",
    "signal_sensor",
    "laser_turret_base_s",
    "damage/structure_light",
    "damage/structure_medium",
    "damage/structure_heavy",
    "damage/machine_light",
    "damage/machine_medium",
    "damage/machine_heavy",
];

/// What grows in trays.
const CROPS: &[&str] = &[
    "potato",
    "wheat",
    "tomato",
    "carrot",
    "cabbage",
    "soybean",
    "chilli",
    "strawberry",
];

/// The grains of ore laid over rock, one picture for each mask of sides.
const GRAINS: &[&str] = &["nuggets", "streaks", "crystals", "flakes"];

/// Tiles that join their neighbours: one image alone, and in a folder of
/// its name one for each mask of sides it runs on to.
const JOINED_TILES: &[&str] = &[
    "wall",
    "window",
    "window_broken",
    "door_closed",
    "door_open",
    "airlock_sealed",
    "airlock_open",
    "rock",
    "roof",
    "roof_window",
    "roof_door",
    "roof_airlock",
];

/// What is laid over a window, seen from the front (`_s`) and, in a wall
/// going north and south, from the side (`_e`).
const PANES: &[&str] = &[
    "window_glass",
    "window_broken_glass",
    "damage/glass_light",
    "damage/glass_medium",
    "damage/glass_heavy",
];

/// Floor paint that looks the same however it is turned.
const PAINT: &[&str] = &["plate", "checker", "box"];

/// Floor paint with a picture for each heading, west too.
const TURNED_PAINT: &[&str] = &[
    "border",
    "corner",
    "wide",
    "line",
    "turn",
    "hazard",
    "half",
    "quarter",
    "three_quarters",
    "arrow",
];

/// Tiles that may be transparent: overlays, and what hangs in space.
const OVERLAY_TILES: &[&str] = &[
    "site",
    "window",
    "window_glass_s",
    "window_glass_e",
    "window_broken",
    "window_broken_glass",
    "mining_module_s",
    "mining_module_n",
    "mining_module_e",
    "engine_s",
    "engine_n",
    "engine_e",
    "ship_frame",
    "telescope_s",
    "telescope_n",
    "telescope_e",
    "passive_radar_s",
    "passive_radar_n",
    "passive_radar_e",
    "active_radar_s",
    "active_radar_n",
    "active_radar_e",
];

/// The folder of the open-space ledge overlays, one per mask of floor
/// edges (every mask but `none`). They are transparent except the ledge.
const OPEN_EDGE_DIR: &str = "tiles/open_edge";

/// Tiles drawn per heading (`_s`, `_n`, `_e`).
const HEADING_TILES: &[&str] = &[
    "helm",
    "machine",
    "machine_off",
    "locker",
    "bunk",
    "medical_bed",
    "sleeper",
    "body_scanner",
    "recharger",
    "mining_module",
    "engine",
    "laser_turret",
    "refinery",
    "refinery_off",
    "fabricator",
    "fabricator_off",
    "telescope",
    "passive_radar",
    "active_radar",
    "sensor_console",
    "sensor_console_off",
    "storage",
    "lamp",
    "table",
    "hydroponics",
    "vent",
    "oxygen_generator",
    "battery",
    "gas_pump",
    "logic_box",
    "gas_filter",
    "air_vent",
    "air_intake",
    "air_supply",
    "pipe_valve",
    "gas_tank",
    "water_melter",
    "water_tank",
    "stove",
    "arcade",
    "morgue_drawers",
    "morgue_drawers_on",
    "morgue_slab",
    "incinerator",
    "incinerator_on",
    "ejection_chute",
    "ejection_chute_on",
    "operating_table",
    "iv_stand",
    "stairs",
    "ramp",
];

/// Characters, drawn per heading at 1×1.5 tiles.
const CHARACTERS: &[&str] = &[
    "player",
    "crew",
    "crew_engineer",
    "crew_quartermaster",
    "crew_assistant",
    "crew_medic",
    "cyborg",
    "cyborg_utility",
    "cyborg_drone",
    "raider",
];

/// What shots do to things, and flames (`entities/effects/`), one tile.
const EFFECTS: &[&str] = &[
    "bullet_hole",
    "scorch",
    "blood_spatter",
    "sparks",
    "dust_puff",
    "flame_0",
    "flame_1",
    "flame_2",
    "flame_3",
    "flame_4",
    "flame_5",
    "laser_turret_head",
];

/// The system map's icons (`map/`).
const MAP: &[&str] = &[
    "home",
    "asteroid_field",
    "derelict",
    "distress_beacon",
    "hostile_outpost",
    "ship",
];

/// Wall fixtures (`entities/fixtures/`), drawn per heading, one tile,
/// transparent but for the fixture hugging its wall's edge.
const FIXTURES: &[&str] = &[
    "wall_light",
    "wall_light_off",
    "screen",
    "screen_off",
    "status",
    "status_alert",
    "status_alarm",
    "status_off",
    "conduit",
    "notices",
    "pipes",
    "pipes_valve",
    "vent",
    "sign_cargo",
    "sign_command",
    "sign_docking",
    "sign_engineering",
    "sign_galley",
    "sign_hydroponics",
    "sign_maintenance",
    "sign_medical",
    "sign_quarters",
    "sign_security",
];

/// Those of them who can lose a limb: they are also drawn as a trunk
/// (`<character>_trunk`), which their limbs are laid on.
const TRUNKS: &[&str] = &[
    "player",
    "crew",
    "crew_engineer",
    "crew_quartermaster",
    "crew_assistant",
    "crew_medic",
    "raider",
];

/// The drawn headings; west is the mirrored east.
const HEADINGS: &[&str] = &["s", "n", "e"];

/// The folder of each mask-joined piece set: subfloor things (drawn
/// transparent over the bare subfloor) and pipes (opaque tiles).
const PIECE_DIRS: &[(&str, &str)] = &[
    ("pipe_blue", "subfloor/pipe_blue"),
    ("pipe_green", "subfloor/pipe_green"),
    ("pipe_grey", "subfloor/pipe_grey"),
    ("pipe_orange", "subfloor/pipe_orange"),
    ("pipe_purple", "subfloor/pipe_purple"),
    ("cable", "subfloor/cable"),
    ("cable2", "subfloor/cable2"),
    ("cable3", "subfloor/cable3"),
    ("wire_pink", "subfloor/wire_pink"),
    ("wire_teal", "subfloor/wire_teal"),
    ("wire_lime", "subfloor/wire_lime"),
    ("pipe", "tiles/pipe"),
];

/// Connection masks of cables and pipes, named by the edges they reach.
const MASKS: &[&str] = &[
    "none", "n", "e", "s", "w", "ns", "ew", "ne", "es", "sw", "nw", "nes", "esw", "nsw", "new",
    "nesw",
];

/// Rows (or columns) a cable or pipe arm may fill where it meets an edge:
/// any lane but the outermost pixels, which lie along the next tile.
const ARM_BAND: std::ops::RangeInclusive<u32> = 2..=TILE - 3;

/// The number of item pictures in `entities/items/`, medicine label masks
/// (`<item>_label.png`) included.
const ITEM_COUNT: usize = 175;

fn sprite_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/sprites")
}

fn open(rel: &str) -> RgbaImage {
    let path = sprite_dir().join(rel);
    image::open(&path)
        .unwrap_or_else(|e| panic!("{rel} must load: {e}"))
        .to_rgba8()
}

/// Whether `rel` is at the size all art is drawn at. The game would enlarge
/// a coarser picture, but none of ours should need it.
fn assert_size(rel: &str, native: (u32, u32)) {
    assert_eq!(open(rel).dimensions(), native, "{rel} size");
}

/// What the item kinds name as worn and held pictures (each hand's, and for
/// a gun both hands'), without the heading.
fn gear() -> BTreeSet<String> {
    let defs = Defs::load_dir(&sprite_dir().join("../defs")).expect("defs load");
    let mut gear = BTreeSet::new();
    for item in &defs.items {
        let sides: &[&str] = match &item.organ {
            Some(_) => &["_l", "_r"],
            None => &[""],
        };
        if !item.worn_sprite.is_empty() {
            gear.extend(sides.iter().map(|s| format!("{}{s}", item.worn_sprite)));
        }
        if !item.held_sprite.is_empty() {
            let hands = ["_l", "_r", "_w"].into_iter();
            let hands = hands.filter(|&h| h != "_w" || item.gun.is_some());
            gear.extend(hands.map(|h| format!("{}{h}", item.held_sprite)));
        }
    }
    gear
}

/// Every expected file (relative path) with its size in pixels, except
/// the items, which are checked by count.
fn expected() -> Vec<(String, (u32, u32))> {
    let mut files = Vec::new();
    for t in TILES {
        files.push((format!("tiles/{t}.png"), (TILE, TILE)));
    }
    let stages = CROPS
        .iter()
        .flat_map(|c| [format!("{c}_young"), format!("{c}_ripe")]);
    let both = ["sprout", "dead"].map(str::to_string);
    for t in both.into_iter().chain(stages) {
        files.push((format!("tiles/crops/{t}.png"), (TILE, TILE)));
    }
    for t in JOINED_TILES {
        files.push((format!("tiles/{t}.png"), (TILE, TILE)));
        for m in MASKS {
            files.push((format!("tiles/{t}/{t}_{m}.png"), (TILE, TILE)));
        }
    }
    for g in GRAINS {
        for m in MASKS {
            files.push((format!("tiles/veins/{g}_{m}.png"), (TILE, TILE)));
        }
    }
    files.push(("tiles/veins/glint.png".into(), (TILE, TILE)));
    for p in PANES {
        files.extend(["s", "e"].map(|h| (format!("tiles/{p}_{h}.png"), (TILE, TILE))));
    }
    for p in PAINT {
        files.push((format!("tiles/paint/{p}.png"), (TILE, TILE)));
    }
    for p in TURNED_PAINT {
        files.extend(
            ["n", "e", "s", "w"].map(|h| (format!("tiles/paint/{p}_{h}.png"), (TILE, TILE))),
        );
    }
    // The letters: 23 across, two rows of them two tiles high.
    files.push(("tiles/paint/letters.png".into(), (23 * TILE, 4 * TILE)));
    for (kind, dir) in PIECE_DIRS {
        for m in MASKS {
            files.push((format!("{dir}/{kind}_{m}.png"), (TILE, TILE)));
        }
    }
    for m in MASKS.iter().filter(|m| **m != "none") {
        files.push((format!("{OPEN_EDGE_DIR}/open_edge_{m}.png"), (TILE, TILE)));
    }
    for t in HEADING_TILES {
        for h in HEADINGS {
            files.push((format!("tiles/{t}_{h}.png"), (TILE, TILE)));
        }
    }
    let characters = CHARACTERS.iter().map(|c| format!("entities/{c}"));
    let trunks = TRUNKS.iter().map(|c| format!("entities/{c}_trunk"));
    for c in characters.chain(trunks).chain(gear()) {
        for h in HEADINGS {
            files.push((format!("{c}_{h}.png"), (TILE, TILE * 3 / 2)));
        }
    }
    for e in EFFECTS {
        files.push((format!("entities/effects/{e}.png"), (TILE, TILE)));
    }
    files.extend(MAP.iter().map(|m| (format!("map/{m}.png"), (TILE, TILE))));
    for f in FIXTURES {
        for h in HEADINGS {
            files.push((format!("entities/fixtures/{f}_{h}.png"), (TILE, TILE)));
        }
    }
    let defs = starstrata::game::Defs::builtin();
    // What stands about: as large as it is in the game.
    files.extend(defs.decorations.iter().map(|d| {
        let size = (u32::from(d.size.0) * TILE, u32::from(d.size.1) * TILE);
        (format!("{}.png", d.sprite), size)
    }));
    files.extend(defs.paint.emblems.iter().map(|e| {
        let size = (u32::from(e.size.0) * TILE, u32::from(e.size.1) * TILE);
        (format!("{}.png", e.sprite), size)
    }));
    let pictures = defs.displays.pictures.iter();
    files.extend(pictures.map(|p| (format!("{}.png", p.sprite), (2 * TILE, TILE))));
    let entries = starstrata::render::sprite_registry::SpriteRegistry::new(defs).entries();
    let shaped = entries
        .iter()
        .filter(|e| e.key.starts_with("tiles/shaped/"));
    files.extend(shaped.map(|e| (e.file(), (TILE, TILE * 3 / 2))));
    files.push(("entities/item.png".into(), (TILE, TILE)));
    files
}

fn items() -> Vec<String> {
    let dir = sprite_dir().join("entities/items");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .expect("entities/items exists")
        .map(|e| {
            format!(
                "entities/items/{}",
                e.unwrap().file_name().to_string_lossy()
            )
        })
        .collect();
    names.sort();
    names
}

fn all_files(dir: &Path, rel: &str, out: &mut BTreeSet<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        if entry.file_type().unwrap().is_dir() {
            all_files(&entry.path(), &rel, out);
        } else {
            out.insert(rel);
        }
    }
}

#[test]
fn every_sprite_is_there_at_its_size_and_nothing_else() {
    let mut want: BTreeSet<String> = BTreeSet::new();
    for (rel, size) in expected() {
        assert_size(&rel, size);
        want.insert(rel);
    }
    let items = items();
    assert_eq!(items.len(), ITEM_COUNT, "item pictures: {items:?}");
    for rel in &items {
        assert_size(rel, (TILE, TILE));
        want.insert(rel.clone());
    }
    let mut have = BTreeSet::new();
    all_files(&sprite_dir(), "", &mut have);
    // A glow mask, `<sprite>_glow.png`, may sit beside any sprite in the
    // spec, at its size.
    for rel in &have {
        if let Some(base) = rel.strip_suffix("_glow.png") {
            let sprite = format!("{base}.png");
            if want.contains(&sprite) {
                assert_eq!(
                    open(rel).dimensions(),
                    open(&sprite).dimensions(),
                    "{rel} size"
                );
                want.insert(rel.clone());
            }
        }
    }
    let extra: Vec<_> = have.difference(&want).collect();
    assert!(extra.is_empty(), "files not in the spec: {extra:?}");
}

#[test]
fn alpha_is_all_or_nothing_and_tiles_are_opaque() {
    let mut files: Vec<String> = expected().into_iter().map(|(rel, _)| rel).collect();
    files.extend(items());
    for rel in files {
        let img = open(&rel);
        let partial = img.pixels().find(|p| p[3] != 0 && p[3] != 255);
        assert!(partial.is_none(), "{rel} has partial alpha {partial:?}");
        let has_clear = img.pixels().any(|p| p[3] == 0);
        let overlay = OVERLAY_TILES
            .iter()
            .any(|t| rel == format!("tiles/{t}.png"))
            || PANES
                .iter()
                .any(|p| rel.starts_with(&format!("tiles/{p}_")))
            || rel.starts_with(OPEN_EDGE_DIR)
            || rel.starts_with("tiles/damage/")
            || rel.starts_with("tiles/crops/")
            || rel.starts_with("tiles/shaped/")
            || rel.starts_with("tiles/veins/")
            || rel.starts_with("tiles/paint/")
            || rel.starts_with("tiles/emblems/");
        if rel.starts_with("tiles/") && !overlay {
            assert!(!has_clear, "tile {rel} must be fully opaque");
        } else if rel.starts_with("entities/pictures/") {
            // It fills its screen.
        } else if rel.starts_with("entities/") || rel.starts_with("subfloor/") {
            assert!(has_clear, "{rel} needs a transparent background");
        }
    }
}

/// The pixels along one edge of `img`: `'n'`, `'e'`, `'s'` or `'w'`.
fn edge(img: &RgbaImage, side: char) -> Vec<[u8; 4]> {
    let (w, h) = img.dimensions();
    let at = |x: u32, y: u32| img.get_pixel(x, y).0;
    match side {
        'n' => (0..w).map(|x| at(x, 0)).collect(),
        's' => (0..w).map(|x| at(x, h - 1)).collect(),
        'w' => (0..h).map(|y| at(0, y)).collect(),
        _ => (0..h).map(|y| at(w - 1, y)).collect(),
    }
}

/// The edges a mask reaches (`none` reaches none).
fn reaches(mask: &str, side: char) -> bool {
    mask != "none" && mask.contains(side)
}

#[test]
fn cable_and_pipe_pieces_join_at_the_edges() {
    for (kind, dir) in PIECE_DIRS {
        let piece = |m: &str| open(&format!("{dir}/{kind}_{m}.png"));
        let bare = piece("none");
        let mut arms = Vec::new();
        for side in ['n', 'e', 's', 'w'] {
            let floor_edge = edge(&bare, side);
            let arm_edge = edge(&piece(&side.to_string()), side);
            let band: Vec<u32> = (0..TILE)
                .filter(|&i| arm_edge[i as usize] != floor_edge[i as usize])
                .collect();
            assert!(!band.is_empty(), "{kind} {side} arm must reach the edge");
            assert!(
                band.iter().all(|i| ARM_BAND.contains(i)),
                "{kind} {side} arm {band:?} must stay in {ARM_BAND:?}"
            );
            for m in MASKS {
                let e = edge(&piece(m), side);
                if reaches(m, side) {
                    assert_eq!(e, arm_edge, "{kind}_{m} {side} arm differs");
                } else {
                    assert_eq!(e, floor_edge, "{kind}_{m} touches {side} without an arm");
                }
            }
            let arm: Vec<[u8; 4]> = band.iter().map(|&i| arm_edge[i as usize]).collect();
            arms.push((band, arm));
        }
        // An arm meets its neighbour's opposite arm pixel for pixel.
        assert_eq!(
            arms[0], arms[2],
            "{kind}: north and south arms must line up"
        );
        assert_eq!(arms[1], arms[3], "{kind}: east and west arms must line up");
    }
}

/// Every set of sides a wall, rock or roof runs on to looks its own way.
#[test]
fn walls_rock_and_roofs_differ_by_the_sides_they_join() {
    for t in ["wall", "rock", "roof"] {
        let pieces: BTreeSet<_> = MASKS
            .iter()
            .map(|m| open(&format!("tiles/{t}/{t}_{m}.png")).into_raw())
            .collect();
        assert_eq!(pieces.len(), MASKS.len(), "{t}");
    }
}
