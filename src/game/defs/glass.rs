//! How a tile's glass, frame and damage are drawn (`tiles.ron`,
//! `materials.ron`). Only viewports read these.

use serde::{Deserialize, Serialize};

/// The glass of a window: its picture multiplied by `color` and drawn over
/// the frame, letting through what is behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlassDef {
    /// Its colour.
    pub color: (u8, u8, u8),
    /// How much it hides what is behind it: 0 nothing, 255 everything.
    pub opacity: u8,
}

/// Which set of pictures shows a tile's damage, laid over its own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DamageArt {
    /// Its damage does not show.
    #[default]
    None,
    /// Cracks in a window's panes.
    Glass,
    /// Dents, gouges and torn plating (walls and doors).
    Structure,
    /// Buckled panels and cut wires (machines, furniture).
    Machine,
}
