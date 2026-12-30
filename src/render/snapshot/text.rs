//! Text views of a snapshot for the terminal renderer.

use std::collections::HashSet;

use super::*;

/// Convert a [`RenderSnapshot`] into a `Vec<Vec<char>>` grid for terminal
/// rendering.
///
/// Tile glyphs:
/// - `TileKind::Wall` → `'#'`
/// - `TileKind::Floor` → `'.'`
/// - `TileKind::Door` → `'+'` (closed) or `'/'` (open)
/// - `TileKind::Airlock` → `'A'` (sealed) or `'a'` (unsealed)
/// - `TileKind::Machine` → `'M'` when powered, `'m'` when unpowered
///   (see [`PowerView::unpowered_machines`])
/// - `TileKind::Storage` → `'S'`
/// - A cable that shows (laid on bare subfloor, under a site, or with the
///   subfloor view on: [`LaidView::shown_at`]) → `'='`, over its tile
///
/// - `'@'` is placed at the player position (clamped into bounds).
/// - Entities are drawn as their glyph ([`RenderEntity::glyph`]: `'@'`,
///   `'c'`, `'!'`, or an object's initial).
/// - Zero width or height returns `vec![]`.
pub fn snapshot_to_grid(snapshot: &RenderSnapshot) -> Vec<Vec<char>> {
    if snapshot.width == 0 || snapshot.height == 0 {
        return vec![];
    }

    let width = snapshot.width as usize;
    let height = snapshot.height as usize;

    let mut grid: Vec<Vec<char>> = (0..height).map(|_| vec!['.'; width]).collect();

    // Set of unpowered machine (x, y) coords, built once per grid.
    let unpowered_machines: HashSet<(u16, u16)> =
        snapshot.power.unpowered_machines.iter().copied().collect();

    // Site tiles render as `%` in the terminal, under entities which draw on
    // top (players, crew, items).
    let site_tiles: HashSet<(u16, u16)> = snapshot.sites.iter().map(|s| (s.x, s.y)).collect();

    // Fill all tile kinds with their glyphs
    for (y, row) in grid.iter_mut().enumerate().take(height) {
        for (x, cell) in row.iter_mut().enumerate().take(width) {
            let tile_idx = y * width + x;
            if tile_idx < snapshot.tiles.len() {
                let state = snapshot.tile_states.get(tile_idx).and_then(|s| *s);
                *cell = match snapshot.tiles[tile_idx] {
                    TileKind::Wall => '#',
                    TileKind::Ground => ',',
                    TileKind::Space => ' ',
                    TileKind::Subfloor => ':',
                    TileKind::Floor => '.',
                    TileKind::Door => match state {
                        Some(TileState::Door { open: true }) => '/',
                        _ => '+', // closed or no state
                    },
                    TileKind::Airlock => match state {
                        Some(TileState::Airlock { sealed: false }) => 'a',
                        _ => 'A', // sealed or no state
                    },
                    TileKind::Machine => {
                        if unpowered_machines.contains(&(x as u16, y as u16)) {
                            'm'
                        } else {
                            'M'
                        }
                    }
                    TileKind::Storage => 'S',
                    TileKind::Lamp => 'L',
                    TileKind::Helm => 'H',
                    // A hole down to the level below.
                    TileKind::Open => '_',
                    TileKind::Stairs => '<',
                    TileKind::Ladder => 'h',
                    TileKind::CableRiser => 'R',
                    TileKind::Window => '"',
                    TileKind::Table => 'T',
                    TileKind::Bunk => 'b',
                    TileKind::Locker => 'k',
                    TileKind::Hydroponics => 'p',
                    TileKind::OperatingTable => 'X',
                    TileKind::MedicalBed => 'B',
                    TileKind::IvStand => 'i',
                    TileKind::Sleeper => 'Z',
                    TileKind::BodyScanner => 'Q',
                    TileKind::Recharger => 'C',
                    TileKind::Scrubber => 'V',
                    TileKind::OxygenGenerator => 'G',
                    TileKind::Battery => 'E',
                    TileKind::AsteroidRock => '%',
                    TileKind::OreVein => '$',
                    TileKind::MiningModule => 'D',
                    TileKind::LaserTurret => 'Y',
                    TileKind::Refinery => 'N',
                    TileKind::Fabricator => 'F',
                    TileKind::Telescope => 't',
                    TileKind::PassiveRadar => 'r',
                    TileKind::ActiveRadar => 'd',
                    TileKind::SensorConsole => 'U',
                    TileKind::GasPump => 'P',
                    TileKind::PipeValve => 'v',
                    TileKind::GasTank => 'O',
                    TileKind::AirVent => '1',
                    TileKind::AirIntake => '2',
                    TileKind::GasFilter => '3',
                    TileKind::AirSupply => '4',
                    TileKind::SignalButton => '5',
                    TileKind::SignalSwitch => '6',
                    TileKind::SignalSensor => '7',
                    TileKind::LogicBox => '8',
                    TileKind::WaterMelter => '9',
                    TileKind::WaterTank => 'w',
                    TileKind::Stove => 'e',
                    TileKind::Engine => 'J',
                    TileKind::ShipFrame => 'K',
                    TileKind::CardTable => 'c',
                    TileKind::Arcade => 'g',
                    TileKind::MorgueDrawers => 'm',
                    TileKind::MorgueSlab => 'y',
                    TileKind::Incinerator => 'n',
                    TileKind::EjectionChute => 'j',
                    TileKind::OreBin => 'u',
                    TileKind::BrokenWindow => '\'',
                    TileKind::BrokenMachine => 'w',
                };
                // A cable that shows (on bare subfloor) draws over its tile.
                if snapshot
                    .laid
                    .shown_at(tile_idx)
                    .kinds()
                    .any(|k| k.power_layer().is_some())
                {
                    *cell = '=';
                }
                if site_tiles.contains(&(x as u16, y as u16)) {
                    *cell = '%';
                }
            }
        }
    }

    // Place '@' at player position, clamped into bounds
    if let Some((px, py)) = snapshot.player_position {
        let cx = px.min(width as u32 - 1) as usize;
        let cy = py.min(height as u32 - 1) as usize;
        grid[cy][cx] = '@';
    }

    // Draw entities as their glyphs
    for entity in &snapshot.entities {
        let cx = entity.position.0.min(width as u32 - 1) as usize;
        let cy = entity.position.1.min(height as u32 - 1) as usize;
        let ch = entity.glyph;
        grid[cy][cx] = ch;
    }

    grid
}

/// Format inventory rows into terminal lines.
///
/// Returns a vector of strings: first "Inventory:", then one line per
/// occupied slot as `  [1] Ration x5` (slot is 1-based), or just
/// `  (empty)` if inventory is empty.
pub fn inventory_lines(snapshot: &RenderSnapshot) -> Vec<String> {
    let mut lines = vec!["Inventory:".to_string()];

    if snapshot.inventory.is_empty() {
        lines.push("  (empty)".to_string());
    } else {
        for row in &snapshot.inventory {
            lines.push(format!("  {}", row.label()));
        }
    }

    lines
}
