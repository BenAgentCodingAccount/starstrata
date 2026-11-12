//! Sprite generator: creates deterministic PNG sprites.
//!
//! These are programmer placeholders. The real art in `assets/sprites/` comes
//! from the sprite pack (see `docs/sprites.md`): never write this generator's
//! output into `assets/`.
//!
//! Run with: `cargo run --example gen_sprites --features graphics -- <output_dir>`
//!
//! Generates eighteen sprites:
//! - sprites/entities/player.png: cyan humanoid silhouette, 16x24
//! - sprites/entities/crew.png: orange humanoid silhouette, 16x24
//! - sprites/entities/crew_engineer.png: blue humanoid silhouette, 16x24
//! - sprites/entities/crew_quartermaster.png: orange-brown humanoid silhouette, 16x24
//! - sprites/entities/item.png: yellow crate with outline, 16x16
//! - sprites/entities/items/wrench.png: grey diagonal bar, 16x16
//! - sprites/entities/items/ration.png: green box, 16x16
//! - sprites/entities/items/battery.png: yellow cell with terminal, 16x16
//! - sprites/entities/reactor.png: 32x32 dark casing with glowing cyan core
//! - sprites/tiles/wall.png: solid dark with lighter top edge, 16x16
//! - sprites/tiles/floor.png: solid light with subtle grid, 16x16
//! - sprites/tiles/door_closed.png: solid brown, 16x16
//! - sprites/tiles/door_open.png: solid light tan, 16x16
//! - sprites/tiles/airlock_sealed.png: solid red, 16x16
//! - sprites/tiles/airlock_open.png: solid light red, 16x16
//! - sprites/tiles/machine.png: solid blue with a box shape, 16x16
//! - sprites/tiles/storage.png: solid brown with shelf lines, 16x16
//! - sprites/tiles/cable.png: solid yellow with a yellow strip, 16x16

#![cfg(feature = "graphics")]

use image::{codecs::png::PngEncoder, ImageBuffer, ImageEncoder, Rgba};
use std::env;
use std::fs;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

const PLAYER_WIDTH: u32 = 16;
const PLAYER_HEIGHT: u32 = 24;
const CREW_WIDTH: u32 = 16;
const CREW_HEIGHT: u32 = 24;
const TILE_WIDTH: u32 = 16;
const TILE_HEIGHT: u32 = 16;
const REACTOR_WIDTH: u32 = 32;
const REACTOR_HEIGHT: u32 = 32;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() != 2 {
        eprintln!("Usage: cargo run --example gen_sprites --features graphics -- <output_dir>");
        std::process::exit(1);
    }

    let output_dir = Path::new(&args[1]);

    // Create directories
    fs::create_dir_all(output_dir.join("sprites/entities")).unwrap();
    fs::create_dir_all(output_dir.join("sprites/entities/items")).unwrap();
    fs::create_dir_all(output_dir.join("sprites/tiles")).unwrap();

    // Generate all sprites
    generate_player(output_dir.join("sprites/entities/player.png"));
    generate_crew(output_dir.join("sprites/entities/crew.png"));
    generate_crew_engineer(output_dir.join("sprites/entities/crew_engineer.png"));
    generate_crew_quartermaster(output_dir.join("sprites/entities/crew_quartermaster.png"));
    generate_item(output_dir.join("sprites/entities/item.png"));
    generate_wrench(output_dir.join("sprites/entities/items/wrench.png"));
    generate_ration(output_dir.join("sprites/entities/items/ration.png"));
    generate_battery(output_dir.join("sprites/entities/items/battery.png"));
    generate_wall(output_dir.join("sprites/tiles/wall.png"));
    generate_floor(output_dir.join("sprites/tiles/floor.png"));
    generate_door_closed(output_dir.join("sprites/tiles/door_closed.png"));
    generate_door_open(output_dir.join("sprites/tiles/door_open.png"));
    generate_airlock_sealed(output_dir.join("sprites/tiles/airlock_sealed.png"));
    generate_airlock_open(output_dir.join("sprites/tiles/airlock_open.png"));
    generate_machine(output_dir.join("sprites/tiles/machine.png"));
    generate_storage(output_dir.join("sprites/tiles/storage.png"));
    generate_cable(output_dir.join("sprites/tiles/cable.png"));
    generate_reactor(output_dir.join("sprites/entities/reactor.png"));

    println!("Generated 18 sprites in {}", output_dir.display());
}

/// Cyan humanoid silhouette: head plus body (16x24)
fn generate_player(path: impl AsRef<Path>) {
    let mut img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(PLAYER_WIDTH, PLAYER_HEIGHT, |_, _| {
        Rgba([0, 0, 0, 0])
    });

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

    // Body: 16x10 rectangle below head (rows 7-22, cols 4-11)
    for y in 7..=22 {
        for x in 4..=11 {
            img.put_pixel(x, y, Rgba(cyan));
        }
    }

    // Deterministic PNG encoding: no timestamps, no metadata
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(
            img.as_raw(),
            PLAYER_WIDTH,
            PLAYER_HEIGHT,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
}

/// Orange humanoid silhouette: same shape as player, different color (16x24)
fn generate_crew(path: impl AsRef<Path>) {
    let mut img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(CREW_WIDTH, CREW_HEIGHT, |_, _| {
        Rgba([0, 0, 0, 0])
    });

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

    // Body: 16x10 rectangle below head (rows 7-22, cols 4-11)
    for y in 7..=22 {
        for x in 4..=11 {
            img.put_pixel(x, y, Rgba(orange));
        }
    }

    // Deterministic PNG encoding: no timestamps, no metadata
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(
            img.as_raw(),
            CREW_WIDTH,
            CREW_HEIGHT,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
}

/// Yellow crate: 8x8 centered with darker outline
fn generate_item(path: impl AsRef<Path>) {
    let mut img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(TILE_WIDTH, TILE_HEIGHT, |_, _| {
        Rgba([0, 0, 0, 0])
    });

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
        .write_image(
            img.as_raw(),
            TILE_WIDTH,
            TILE_HEIGHT,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
}

/// Reactor: 32x32 dark casing with glowing cyan core
fn generate_reactor(path: impl AsRef<Path>) {
    let mut img =
        ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(REACTOR_WIDTH, REACTOR_HEIGHT, |_, _| {
            Rgba([0, 0, 0, 0])
        });

    let dark_casing = [0x1A, 0x1A, 0x2E, 0xFF];
    let cyan_core = [0x33, 0xE0, 0xFF, 0xFF];
    let bright_cyan = [0x00, 0xFF, 0xFF, 0xFF];

    // Dark casing fill
    for y in 0..REACTOR_HEIGHT {
        for x in 0..REACTOR_WIDTH {
            img.put_pixel(x, y, Rgba(dark_casing));
        }
    }

    // Glowing cyan core: 8x8 square at center (12,12) to (19,19)
    for y in 12..=19 {
        for x in 12..=19 {
            img.put_pixel(x, y, Rgba(cyan_core));
        }
    }

    // Brighter inner core: 4x4 at center (14,14) to (17,17)
    for y in 14..=17 {
        for x in 14..=17 {
            img.put_pixel(x, y, Rgba(bright_cyan));
        }
    }

    // Thin cyan border around the core (1 pixel thick)
    // Top/bottom
    for x in 11..=20 {
        img.put_pixel(x, 11, Rgba(cyan_core));
        img.put_pixel(x, 20, Rgba(cyan_core));
    }
    // Left/right
    for y in 11..=20 {
        img.put_pixel(11, y, Rgba(cyan_core));
        img.put_pixel(20, y, Rgba(cyan_core));
    }

    // Deterministic PNG encoding: no timestamps, no metadata
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(
            img.as_raw(),
            REACTOR_WIDTH,
            REACTOR_HEIGHT,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
}

/// Wall tile: solid dark with lighter 1px top edge
fn generate_wall(path: impl AsRef<Path>) {
    let mut img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(TILE_WIDTH, TILE_HEIGHT, |_, _| {
        Rgba([0x28, 0x28, 0x3C, 0xFF])
    });

    let dark = [0x28, 0x28, 0x3C, 0xFF];
    let lighter = [0x3C, 0x3C, 0x50, 0xFF];

    // Solid fill
    for y in 0..TILE_HEIGHT {
        for x in 0..TILE_WIDTH {
            img.put_pixel(x, y, Rgba(dark));
        }
    }

    // Lighter top edge (row 0)
    for x in 0..TILE_WIDTH {
        img.put_pixel(x, 0, Rgba(lighter));
    }

    // Deterministic PNG encoding: no timestamps, no metadata
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(
            img.as_raw(),
            TILE_WIDTH,
            TILE_HEIGHT,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
}

/// Floor tile: solid light with subtle grid line
fn generate_floor(path: impl AsRef<Path>) {
    let mut img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(TILE_WIDTH, TILE_HEIGHT, |_, _| {
        Rgba([0xDC, 0xD7, 0xC8, 0xFF])
    });

    let base = [0xDC, 0xD7, 0xC8, 0xFF];
    let grid = [0xC8, 0xC3, 0xB4, 0xFF];

    // Solid fill
    for y in 0..TILE_HEIGHT {
        for x in 0..TILE_WIDTH {
            img.put_pixel(x, y, Rgba(base));
        }
    }

    // Subtle grid: every 4 pixels
    for y in (0..TILE_HEIGHT).step_by(4) {
        for x in 0..TILE_WIDTH {
            img.put_pixel(x, y, Rgba(grid));
        }
    }
    for x in (0..TILE_WIDTH).step_by(4) {
        for y in 0..TILE_HEIGHT {
            img.put_pixel(x, y, Rgba(grid));
        }
    }

    // Deterministic PNG encoding: no timestamps, no metadata
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(
            img.as_raw(),
            TILE_WIDTH,
            TILE_HEIGHT,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
}
/// Door closed: solid brown (16x16)
fn generate_door_closed(path: impl AsRef<Path>) {
    let img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(TILE_WIDTH, TILE_HEIGHT, |_, _| {
        Rgba([0xB5, 0x65, 0x1D, 0xFF])
    });
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(
            img.as_raw(),
            TILE_WIDTH,
            TILE_HEIGHT,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
}

/// Door open: solid light tan (16x16)
fn generate_door_open(path: impl AsRef<Path>) {
    let img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(TILE_WIDTH, TILE_HEIGHT, |_, _| {
        Rgba([0xE8, 0xC9, 0xA0, 0xFF])
    });
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(
            img.as_raw(),
            TILE_WIDTH,
            TILE_HEIGHT,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
}

/// Airlock sealed: solid red (16x16)
fn generate_airlock_sealed(path: impl AsRef<Path>) {
    let img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(TILE_WIDTH, TILE_HEIGHT, |_, _| {
        Rgba([0xC0, 0x39, 0x2B, 0xFF])
    });
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(
            img.as_raw(),
            TILE_WIDTH,
            TILE_HEIGHT,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
}

/// Airlock open: solid light red (16x16)
fn generate_airlock_open(path: impl AsRef<Path>) {
    let img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(TILE_WIDTH, TILE_HEIGHT, |_, _| {
        Rgba([0xF1, 0x94, 0x8A, 0xFF])
    });
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(
            img.as_raw(),
            TILE_WIDTH,
            TILE_HEIGHT,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
}

/// Machine: solid blue with a darker box shape (16x16)
fn generate_machine(path: impl AsRef<Path>) {
    let mut img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(TILE_WIDTH, TILE_HEIGHT, |_, _| {
        Rgba([0x2E, 0x86, 0xC1, 0xFF])
    });
    let box_color = [0x1F, 0x5C, 0x8A, 0xFF];
    // Box outline one pixel in from the edges.
    for x in 2..=13 {
        img.put_pixel(x, 2, Rgba(box_color));
        img.put_pixel(x, 13, Rgba(box_color));
    }
    for y in 2..=13 {
        img.put_pixel(2, y, Rgba(box_color));
        img.put_pixel(13, y, Rgba(box_color));
    }
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(
            img.as_raw(),
            TILE_WIDTH,
            TILE_HEIGHT,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
}

/// Storage: solid brown with shelf lines (16x16)
fn generate_storage(path: impl AsRef<Path>) {
    let mut img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(TILE_WIDTH, TILE_HEIGHT, |_, _| {
        Rgba([0x7D, 0x66, 0x08, 0xFF])
    });
    let shelf = [0x5C, 0x4A, 0x06, 0xFF];
    // Horizontal shelf lines every 4 rows.
    for y in (0..TILE_HEIGHT).step_by(4) {
        for x in 0..TILE_WIDTH {
            img.put_pixel(x, y, Rgba(shelf));
        }
    }
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(
            img.as_raw(),
            TILE_WIDTH,
            TILE_HEIGHT,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
}

/// Cable: solid yellow with a darker yellow horizontal strip (16x16)
fn generate_cable(path: impl AsRef<Path>) {
    let mut img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(TILE_WIDTH, TILE_HEIGHT, |_, _| {
        Rgba([0xF1, 0xC4, 0x0F, 0xFF])
    });
    let strip = [0xD4, 0xA8, 0x0C, 0xFF];
    // Horizontal strip through the middle.
    for x in 0..TILE_WIDTH {
        img.put_pixel(x, 7, Rgba(strip));
        img.put_pixel(x, 8, Rgba(strip));
    }
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(
            img.as_raw(),
            TILE_WIDTH,
            TILE_HEIGHT,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
}

/// Wrench: grey diagonal bar on transparent background (16x16)
fn generate_wrench(path: impl AsRef<Path>) {
    let mut img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(TILE_WIDTH, TILE_HEIGHT, |_, _| {
        Rgba([0, 0, 0, 0])
    });
    let grey = [0x95, 0xA5, 0xA6, 0xFF];
    // Diagonal bar from top-right to bottom-left.
    for i in 0..16 {
        let x = i;
        let y = 15 - i;
        img.put_pixel(x, y, Rgba(grey));
        if x + 1 < 16 {
            img.put_pixel(x + 1, y, Rgba(grey));
        }
    }
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(
            img.as_raw(),
            TILE_WIDTH,
            TILE_HEIGHT,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
}

/// Ration: green box on transparent background (16x16)
fn generate_ration(path: impl AsRef<Path>) {
    let mut img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(TILE_WIDTH, TILE_HEIGHT, |_, _| {
        Rgba([0, 0, 0, 0])
    });
    let green = [0x7D, 0xCE, 0x00, 0xFF];
    let dark_green = [0x5B, 0x9A, 0x00, 0xFF];
    // Box is 10x10 centered at (3,3) to (12,12).
    for y in 3..=12 {
        for x in 3..=12 {
            let on_edge = x == 3 || x == 12 || y == 3 || y == 12;
            img.put_pixel(x, y, Rgba(if on_edge { dark_green } else { green }));
        }
    }
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(
            img.as_raw(),
            TILE_WIDTH,
            TILE_HEIGHT,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
}

/// Battery: yellow cell with a darker terminal on top (16x16)
fn generate_battery(path: impl AsRef<Path>) {
    let mut img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(TILE_WIDTH, TILE_HEIGHT, |_, _| {
        Rgba([0, 0, 0, 0])
    });
    let yellow = [0xF1, 0xC4, 0x0F, 0xFF];
    let dark_yellow = [0xD4, 0xA8, 0x0C, 0xFF];
    // Cell body: 12x12 centered at (2,2) to (13,13).
    for y in 2..=13 {
        for x in 2..=13 {
            img.put_pixel(x, y, Rgba(yellow));
        }
    }
    // Terminal: darker horizontal bar at top center.
    for x in 6..=9 {
        img.put_pixel(x, 1, Rgba(dark_yellow));
        img.put_pixel(x, 2, Rgba(dark_yellow));
    }
    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(
            img.as_raw(),
            TILE_WIDTH,
            TILE_HEIGHT,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
}

/// Crew engineer: blue silhouette (16x24)
fn generate_crew_engineer(path: impl AsRef<Path>) {
    generate_crew_colored(path, [0x33, 0x99, 0xFF, 0xFF]);
}

/// Crew quartermaster: orange-brown silhouette (16x24)
fn generate_crew_quartermaster(path: impl AsRef<Path>) {
    generate_crew_colored(path, [0xD3, 0x84, 0x2E, 0xFF]);
}

/// Shared humanoid silhouette: head plus body (16x24)
fn generate_crew_colored(path: impl AsRef<Path>, color: [u8; 4]) {
    let mut img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_fn(CREW_WIDTH, CREW_HEIGHT, |_, _| {
        Rgba([0, 0, 0, 0])
    });

    // Head: 6x6 circle-ish at top center (rows 1-6, cols 5-10)
    for y in 1..=6 {
        for x in 5..=10 {
            let dx = x as i32 - 7;
            let dy = y as i32 - 3;
            if dx * dx + dy * dy <= 12 {
                img.put_pixel(x, y, Rgba(color));
            }
        }
    }

    // Body: 16x10 rectangle below head (rows 7-22, cols 4-11)
    for y in 7..=22 {
        for x in 4..=11 {
            img.put_pixel(x, y, Rgba(color));
        }
    }

    let file = File::create(path).unwrap();
    let writer = BufWriter::new(file);
    let encoder = PngEncoder::new(writer);
    encoder
        .write_image(
            img.as_raw(),
            CREW_WIDTH,
            CREW_HEIGHT,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
}
