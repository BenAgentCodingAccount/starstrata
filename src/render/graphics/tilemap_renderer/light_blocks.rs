// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Which tiles block light, as the simulation decides it
//! ([`crate::game::lighting::kind_blocks_light`]): smooth lighting keeps a
//! room's light from blending across its walls.

use crate::game::lighting::kind_blocks_light;
use crate::game::world::TileKind;
use crate::game::Defs;
use crate::render::snapshot::RenderSnapshot;

use super::TilemapRenderer;

/// Whether each tile kind blocks light, indexed by `TileKind as usize`.
#[derive(Debug, Clone)]
pub(super) struct LightBlocks([bool; TileKind::ALL.len()]);

impl LightBlocks {
    /// The table from `defs`.
    pub(super) fn of(defs: &Defs) -> Self {
        Self(TileKind::ALL.map(|kind| defs.tile(kind).blocks_light))
    }
}

impl TilemapRenderer {
    /// Whether tile `idx` (row-major) of `snapshot` blocks light: its kind
    /// does and it is not open. A tile not in the snapshot blocks, and so
    /// does a roof, all of one piece: no wall under it shows through.
    pub fn blocks_light(&self, snapshot: &RenderSnapshot, idx: usize) -> bool {
        let Some(&kind) = snapshot.tiles.get(idx) else {
            return true;
        };
        if snapshot.roof_at(idx) {
            return true;
        }
        let state = snapshot.tile_states.get(idx).copied().flatten();
        kind_blocks_light(self.light_blocks.0[kind as usize], state)
    }
}
