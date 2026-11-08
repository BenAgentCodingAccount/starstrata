//! Sprite generator: creates deterministic 16x16 RGBA PNG sprites.
//!
//! Run with: `cargo run --example gen_sprites --features graphics -- <output_dir>`
//!
//! Generates five sprites:
//! - sprites/entities/player.png: cyan humanoid silhouette
//! - sprites/entities/crew.png: orange humanoid silhouette
//! - sprites/entities/item.png: yellow crate with outline
//! - sprites/tiles/wall.png: solid dark with lighter top edge
//! - sprites/tiles/floor.png: solid light with subtle grid

#![cfg(feature = "graphics")]

use image::{codecs::png::PngEncoder, ImageBuffer, ImageEncoder, Rgba};
use std::env;
use std::fs;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

const WIDTH: u32 = 16;
const HEIGHT: u32 = 16;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() != 2 {
        eprintln!("Usage: cargo run --example gen_sprites --features graphics -- <output_dir>");
        std::process::exit(1);
    }

    let output_dir = Path::new(&args[1]);

    // Create directories
    fs::create_dir_all(output_dir.join("sprites/entities")).unwrap();
    fs::create_dir_all(output_dir.join("sprites/tiles")).unwrap();

    // Generate all sprites
    generate_player(output_dir.join("sprites/entities/player.png"));
    generate_crew(output_dir.join("sprites/entities/crew.png"));
    generate_item(output_dir.join("sprites/entities/item.png"));
    generate_wall(output_dir.join("sprites/tiles/wall.png"));
    generate_floor(output_dir.join("sprites/tiles/floor.png"));

    println!("Generated 5 sprites in {}", output_dir.display());
}

/// Cyan humanoid silhouette: head plus body
fn generate_player(path: impl AsRef<Path>) {
    let mut img =
        ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(WIDTH, HEIGHT, |_, _| Rgba([0, 0, 0, 0]));

    // Colors
    let cyan = [0x33, 0xE0, 0xFF, 0xFF];

    // Head: 6x6 circle-ish at top center (rows 1-6, cols 5-10)
    for y in 1..=6 {
        for x in 5..=10 {
            let dx = x as i32 - 7;
            let dy = y as i32 - 3;
            if dx * dx + dy * dy <= 12 {
                img.put_pixel(x, y, Rgba(cyan));
            }
        }
    }

    // Body: 8x8 rectangle below head (rows 7-14, cols 4-11)
    for y in 7..=14 {
        for x in 4..=11 {
            img.put_pixel(x, y, Rgba(cyan));
        }
    }

    // Deterministic PNG encoding: no timestamps, no metadata
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(img.as_raw(), WIDTH, HEIGHT, image::ExtendedColorType::Rgba8)
        .unwrap();
}

/// Orange humanoid silhouette: same shape as player, different color
fn generate_crew(path: impl AsRef<Path>) {
    let mut img =
        ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(WIDTH, HEIGHT, |_, _| Rgba([0, 0, 0, 0]));

    let orange = [0xFF, 0x99, 0x33, 0xFF];

    // Head
    for y in 1..=6 {
        for x in 5..=10 {
            let dx = x as i32 - 7;
            let dy = y as i32 - 3;
            if dx * dx + dy * dy <= 12 {
                img.put_pixel(x, y, Rgba(orange));
            }
        }
    }

    // Body
    for y in 7..=14 {
        for x in 4..=11 {
            img.put_pixel(x, y, Rgba(orange));
        }
    }

    // Deterministic PNG encoding: no timestamps, no metadata
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(img.as_raw(), WIDTH, HEIGHT, image::ExtendedColorType::Rgba8)
        .unwrap();
}

/// Yellow crate: 8x8 centered with darker outline
fn generate_item(path: impl AsRef<Path>) {
    let mut img =
        ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(WIDTH, HEIGHT, |_, _| Rgba([0, 0, 0, 0]));

    let yellow = [0xFF, 0xD2, 0x3F, 0xFF];
    let dark_yellow = [0xCC, 0x99, 0x00, 0xFF];

    // Crate is 8x8 centered at (4,4) to (11,11)
    for y in 4..=11 {
        for x in 4..=11 {
            let on_edge = x == 4 || x == 11 || y == 4 || y == 11;
            let color = if on_edge { dark_yellow } else { yellow };
            img.put_pixel(x, y, Rgba(color));
        }
    }

    // Deterministic PNG encoding: no timestamps, no metadata
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(img.as_raw(), WIDTH, HEIGHT, image::ExtendedColorType::Rgba8)
        .unwrap();
}

/// Wall tile: solid dark with lighter 1px top edge
fn generate_wall(path: impl AsRef<Path>) {
    let mut img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(WIDTH, HEIGHT, |_, _| {
        Rgba([0x28, 0x28, 0x3C, 0xFF])
    });

    let dark = [0x28, 0x28, 0x3C, 0xFF];
    let lighter = [0x3C, 0x3C, 0x50, 0xFF];

    // Solid fill
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            img.put_pixel(x, y, Rgba(dark));
        }
    }

    // Lighter top edge (row 0)
    for x in 0..WIDTH {
        img.put_pixel(x, 0, Rgba(lighter));
    }

    // Deterministic PNG encoding: no timestamps, no metadata
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(img.as_raw(), WIDTH, HEIGHT, image::ExtendedColorType::Rgba8)
        .unwrap();
}

/// Floor tile: solid light with subtle grid line
fn generate_floor(path: impl AsRef<Path>) {
    let mut img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(WIDTH, HEIGHT, |_, _| {
        Rgba([0xDC, 0xD7, 0xC8, 0xFF])
    });

    let base = [0xDC, 0xD7, 0xC8, 0xFF];
    let grid = [0xC8, 0xC3, 0xB4, 0xFF];

    // Solid fill
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            img.put_pixel(x, y, Rgba(base));
        }
    }

    // Subtle grid: every 4 pixels
    for y in (0..HEIGHT).step_by(4) {
        for x in 0..WIDTH {
            img.put_pixel(x, y, Rgba(grid));
        }
    }
    for x in (0..WIDTH).step_by(4) {
        for y in 0..HEIGHT {
            img.put_pixel(x, y, Rgba(grid));
        }
    }

    // Deterministic PNG encoding: no timestamps, no metadata
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(img.as_raw(), WIDTH, HEIGHT, image::ExtendedColorType::Rgba8)
        .unwrap();
}
