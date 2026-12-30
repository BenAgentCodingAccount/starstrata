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
//! - `carried.rs`: the light people carry, laid over the rest;
//! - `system.rs`: [`LightState`], which recomputes a grid when its inputs
//!   change.
//!
//! See AGENTS.md Rule #1 and Rule #2.

mod carried;
mod compute;
pub mod hue;
mod system;

pub use compute::{compute_levels_light, compute_light_map, glowing, LevelLight, PLAYER_LIGHT};
pub use system::{light_system, LightState};

use std::sync::Arc;

use crate::game::defs::{Defs, LightColor};
use crate::game::world::{TileMap, TileState};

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

/// A resource holding one [`Light`] per tile, row-major, and the sources
/// it spread from.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LightMap {
    width: u16,
    height: u16,
    /// One `Light` per tile, row-major (`y * width + x`). Shared, so a
    /// viewport that keeps it sees at once whether it was worked out again.
    lights: Arc<Vec<Light>>,
    /// The sources on this level, in the order they were found.
    sources: Vec<LightSource>,
    /// The colour of each tile's light, row-major ([`hue::hues`]); empty
    /// when every source is white.
    hues: Arc<Vec<[u8; 3]>>,
}

/// One light source on a level: where it is, how bright, and the colour
/// its kind's light is drawn in (from the defs; only viewports read it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightSource {
    /// Column.
    pub x: u16,
    /// Row.
    pub y: u16,
    /// Its light level.
    pub level: u8,
    /// The colour its light is drawn in.
    pub color: LightColor,
}

impl LightMap {
    /// Build an all-dark light map for the given dimensions.
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            lights: vec![Light::dimmed(); usize::from(width) * usize::from(height)].into(),
            sources: Vec::new(),
            hues: Arc::default(),
        }
    }

    /// A map with every tile at `level`, for tests.
    #[cfg(test)]
    pub fn filled(width: u16, height: u16, level: u8) -> Self {
        let mut map = Self::new(width, height);
        Arc::make_mut(&mut map.lights).fill(Light { level });
        map
    }

    /// The light at `(x, y)`. Out of bounds is dark.
    pub fn light(&self, x: u16, y: u16) -> Light {
        if !self.in_bounds(x, y) {
            return Light::dimmed();
        }
        self.lights[self.index(x, y)]
    }

    /// The light of every tile, row-major.
    pub fn cells(&self) -> &Arc<Vec<Light>> {
        &self.lights
    }

    /// The sources the light spread from.
    pub fn sources(&self) -> &[LightSource] {
        &self.sources
    }

    /// The colour of each tile's light, row-major, for viewports to draw
    /// it in ([`hue::hues`]); empty when it is all white.
    pub fn hues(&self) -> &Arc<Vec<[u8; 3]>> {
        &self.hues
    }

    /// A light map of `width` × `height` from row-major levels, spread from
    /// `sources`, with each tile's hue.
    fn from_levels(
        width: u16,
        height: u16,
        levels: &[u8],
        sources: Vec<LightSource>,
        hues: Vec<[u8; 3]>,
    ) -> Self {
        Self {
            width,
            height,
            lights: Arc::new(levels.iter().map(|&level| Light { level }).collect()),
            sources,
            hues: Arc::new(hues),
        }
    }

    /// The level on every tile, row-major.
    fn levels(&self) -> impl Iterator<Item = u8> + '_ {
        self.lights.iter().map(|l| l.level)
    }

    fn in_bounds(&self, x: u16, y: u16) -> bool {
        x < self.width && y < self.height
    }

    fn index(&self, x: u16, y: u16) -> usize {
        usize::from(y) * usize::from(self.width) + usize::from(x)
    }
}

/// Whether a tile blocks light: its kind has `blocks_light` in `defs`
/// (`tiles.ron`: a wall, a door, an airlock), and it is not open (an open
/// door, an unsealed airlock lets light through).
///
/// Nor does one that fills only part of its square: light goes round what
/// is solid there, through the sides it leaves open ([`TileMap::gap`]).
///
/// Out of bounds counts as blocking so a flood fill never leaves the map.
pub fn blocks_light(defs: &Defs, tile_map: &TileMap, x: u16, y: u16) -> bool {
    let Some(kind) = tile_map.tile(x, y) else {
        return true;
    };
    kind_blocks_light(defs.tile(kind).blocks_light, tile_map.state(x, y))
        && tile_map.shape(x, y).is_none()
}

/// Whether a tile whose kind blocks light or not (`kind_blocks`, from its
/// definition) blocks it in `state`: an open door or an unsealed airlock
/// lets light through. Viewports use it to draw light as the simulation
/// spreads it.
pub fn kind_blocks_light(kind_blocks: bool, state: Option<TileState>) -> bool {
    let open = matches!(
        state,
        Some(TileState::Door { open: true } | TileState::Airlock { sealed: false })
    );
    kind_blocks && !open
}
