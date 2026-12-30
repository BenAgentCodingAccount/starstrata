//! Every `sprite` key in `assets/defs/*.ron` names a PNG under
//! `assets/sprites/`: the key plus `.png`, or plus `_s.png` for a kind
//! drawn per heading. Tiles are checked as the renderer loads them: each
//! state's key (`tiles/door_open`), skipping the optional ones.

use std::path::{Path, PathBuf};

use starstrata::game::Defs;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

/// The defs as the files on disk have them.
fn defs() -> Defs {
    Defs::load_dir(&root().join("defs")).expect("defs load")
}

/// Whether `key` names a picture: `<key>.png` or `<key>_s.png`.
fn resolves(key: &str) -> bool {
    let sprites = root().join("sprites");
    ["", "_s"]
        .iter()
        .any(|suffix| sprites.join(format!("{key}{suffix}.png")).is_file())
}

/// Every non-empty key of items, decorations, characters and tiles.
fn def_keys(defs: &Defs) -> Vec<(String, &str)> {
    let mut keys = Vec::new();
    keys.extend(
        defs.items
            .iter()
            .map(|d| (d.name.clone(), d.sprite.as_str())),
    );
    keys.extend(
        defs.decorations
            .iter()
            .map(|d| (d.name.clone(), d.sprite.as_str())),
    );
    keys.extend(
        defs.fixtures
            .iter()
            .map(|d| (d.name.clone(), d.sprite.as_str())),
    );
    keys.extend(
        defs.characters
            .iter()
            .map(|d| (format!("{:?} {:?}", d.who, d.role), d.sprite.as_str())),
    );
    keys.extend(
        defs.tiles
            .iter()
            .map(|d| (d.name.clone(), d.sprite.as_str())),
    );
    keys.retain(|(_, key)| !key.is_empty());
    keys
}

#[test]
fn every_entity_sprite_key_resolves_to_a_png() {
    let defs = defs();
    let keys = def_keys(&defs);
    assert!(keys.len() > 10, "the defs name sprites: {keys:?}");
    let missing: Vec<_> = keys
        .iter()
        // A tile's key is a base its states add to; tiles are checked below.
        .filter(|(_, key)| !key.starts_with("tiles/") && !resolves(key))
        .collect();
    assert!(missing.is_empty(), "sprite keys with no PNG: {missing:?}");
    assert!(resolves(
        starstrata::render::sprite_registry::GENERIC_ITEM_KEY
    ));
}

#[cfg(feature = "graphics")]
#[test]
fn every_tile_sprite_key_resolves_to_a_png() {
    use starstrata::render::graphics::tilemap_renderer::TileVisual;
    let defs = defs();
    let missing: Vec<_> = TileVisual::ALL
        .into_iter()
        .filter(|v| !v.optional())
        .filter_map(|v| v.sprite_key(&defs).map(|key| (v, key)))
        .filter(|(_, key)| !resolves(key))
        .collect();
    assert!(
        missing.is_empty(),
        "tile sprite keys with no PNG: {missing:?}"
    );
}

/// Every kind laid on the subfloor has all 16 of its side-mask images.
#[cfg(feature = "graphics")]
#[test]
fn every_subfloor_kind_has_its_sixteen_images() {
    use starstrata::render::graphics::tilemap_renderer::mask_file_name;
    let defs = defs();
    let mut missing = Vec::new();
    for def in &defs.subfloor {
        assert!(!def.sprite.is_empty(), "{} names no picture", def.name);
        let name = def.sprite.rsplit('/').next().unwrap_or(&def.sprite);
        for mask in 0..16 {
            let file = mask_file_name(name, mask);
            let key = format!("{}/{}", def.sprite, file.trim_end_matches(".png"));
            if !resolves(&key) {
                missing.push(key);
            }
        }
    }
    assert!(missing.is_empty(), "subfloor images missing: {missing:?}");
}

/// Every worn and held picture an item names is there for each heading,
/// hand and, for a gun, both hands; and so is every effect of a shot.
#[test]
fn every_gear_and_effect_picture_is_there() {
    use starstrata::render::sprite_registry::{Effect, MapIcon, SpriteRegistry, SpriteShape};
    let defs = defs();
    let mut missing = Vec::new();
    let mut gear = 0;
    let items = defs.items.iter();
    let named: Vec<&str> = items
        .flat_map(|d| [d.worn_sprite.as_str(), d.held_sprite.as_str()])
        .filter(|key| !key.is_empty())
        .collect();
    for e in SpriteRegistry::new(&defs).entries() {
        if e.shape != SpriteShape::Character || !named.contains(&e.key) {
            continue;
        }
        gear += 1;
        for heading in ["s", "n", "e"] {
            let file = format!("{}{}_{heading}.png", e.key, e.suffix);
            if !root().join("sprites").join(&file).is_file() {
                missing.push(file);
            }
        }
    }
    assert!(gear > 0, "some items are drawn on their wearer");
    missing.extend(
        Effect::ALL
            .iter()
            .filter(|e| !resolves(e.key()))
            .map(|e| e.key().to_string()),
    );
    let icons = MapIcon::ALL.iter().map(|i| i.key());
    missing.extend(icons.filter(|k| !resolves(k)).map(str::to_string));
    assert!(missing.is_empty(), "pictures missing: {missing:?}");
}

/// A painted plate and every pattern has its picture, one for each
/// heading if it turns.
#[test]
fn every_paint_picture_is_there() {
    let defs = defs();
    let mut files = vec!["tiles/paint/plate".to_string()];
    for d in &defs.paint.patterns {
        match d.turns {
            true => files.extend(["n", "e", "s", "w"].map(|h| format!("{}_{h}", d.sprite))),
            false => files.push(d.sprite.clone()),
        }
    }
    files.retain(|f| !root().join("sprites").join(format!("{f}.png")).is_file());
    assert!(files.is_empty(), "pictures missing: {files:?}");
}

/// The glass, every damage picture and every crop's is there.
#[test]
fn every_tile_coat_picture_is_there() {
    use starstrata::render::sprite_registry::SpriteRegistry;
    let defs = defs();
    let coats: Vec<String> = SpriteRegistry::new(&defs)
        .entries()
        .iter()
        .filter(|e| !e.ghost)
        .map(|e| format!("{}{}", e.key, e.suffix))
        .filter(|key| key.starts_with("tiles/") && !key.starts_with("tiles/paint/"))
        // Checked beside their own code (`sprite_registry/shaped.rs`).
        .filter(|key| !key.starts_with("tiles/shaped/"))
        .collect();
    // And a seedling, a dead plant and two stages of each crop; four grains
    // of ore, 16 pictures each, and what glints; and the emblems.
    let emblems = defs.paint.emblems.len();
    assert_eq!(
        coats.len(),
        11 + 2 + 2 * defs.crops.crops.len() + 65 + emblems
    );
    let missing: Vec<_> = coats.iter().filter(|key| !resolves(key)).collect();
    assert!(missing.is_empty(), "pictures missing: {missing:?}");
}
