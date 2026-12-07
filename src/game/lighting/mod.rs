//! Lighting simulation: per-tile light levels, powered lamps, and light
//! spreading tile by tile, blocked like air, and between levels through
//! floors that let light pass (`docs/design/z-levels.md`, *Air, light and
//! power*).
//!
//! Pure simulation logic: no rendering, no delta time. Light is *derived*:
//! recomputed when something changes, never saved or hashed.
//!
//! - this file: [`Light`], [`LightMap`] and what blocks light;
//! - `compute.rs`: the sources and how their light spreads;
//! - `system.rs`: [`LightSystem`], which recomputes a grid when its inputs
//!   change.
//!
//! See AGENTS.md Rule #1 and Rule #2.

mod compute;
mod system;

pub use compute::{compute_levels_light, compute_light_map, LevelLight, REACTOR_KIND};
pub use system::LightSystem;

use crate::game::world::{TileKind, TileMap, TileState};

/// A light level.
///
/// Kept as a struct (not a bare `u8`) so colour can be added later without
/// changing callers. Nothing outside this module does arithmetic on `level`
/// directly; use [`Light::max`], [`Light::dimmed`] and [`Light::is_dark`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Light {
    pub level: u8,
}

impl Light {
    /// Maximum light level.
    pub const MAX_LIGHT: u8 = 15;

    /// Full brightness.
    pub fn max() -> Self {
        Self {
            level: Self::MAX_LIGHT,
        }
    }

    /// No light (fully dark).
    pub fn dimmed() -> Self {
        Self { level: 0 }
    }

    /// True when this tile receives no light.
    pub fn is_dark(&self) -> bool {
        self.level == 0
    }
}

/// A resource holding one [`Light`] per tile, row-major.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LightMap {
    width: u16,
    height: u16,
    /// One `Light` per tile, row-major (`y * width + x`).
    lights: Vec<Light>,
}

impl LightMap {
    /// Build an all-dark light map for the given dimensions.
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            lights: vec![Light::dimmed(); usize::from(width) * usize::from(height)],
        }
    }

    /// The light at `(x, y)`. Out of bounds is dark.
    pub fn light(&self, x: u16, y: u16) -> Light {
        if !self.in_bounds(x, y) {
            return Light::dimmed();
        }
        self.lights[self.index(x, y)]
    }

    /// A light map of `width` × `height` from row-major levels.
    fn from_levels(width: u16, height: u16, levels: Vec<u8>) -> Self {
        Self {
            width,
            height,
            lights: levels.into_iter().map(|level| Light { level }).collect(),
        }
    }

    fn in_bounds(&self, x: u16, y: u16) -> bool {
        x < self.width && y < self.height
    }

    fn index(&self, x: u16, y: u16) -> usize {
        usize::from(y) * usize::from(self.width) + usize::from(x)
    }
}

/// Whether a tile blocks light.
///
/// True for Wall, a closed Door and a sealed Airlock.
/// False for Space (light crosses a vacuum) and everything else.
///
/// Out of bounds counts as blocking so a flood fill never leaves the map.
pub fn blocks_light(tile_map: &TileMap, x: u16, y: u16) -> bool {
    if !tile_map.in_bounds(x, y) {
        return true;
    }
    match tile_map.tile(x, y) {
        Some(TileKind::Wall) => true,
        Some(TileKind::Door) => {
            matches!(tile_map.state(x, y), Some(TileState::Door { open: false }))
        }
        Some(TileKind::Airlock) => matches!(
            tile_map.state(x, y),
            Some(TileState::Airlock { sealed: true })
        ),
        _ => false,
    }
}
