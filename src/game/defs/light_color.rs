//! The colour a kind's light is drawn in.

use serde::{Deserialize, Serialize};

/// The colour of the light a kind gives off, as `(r, g, b)`. Only
/// viewports use it: the simulation spreads light by level alone
/// (`crate::game::lighting`), so a colour never changes what anyone can
/// see or do. Default white.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LightColor(pub u8, pub u8, pub u8);

impl LightColor {
    /// Plain white light.
    pub const WHITE: LightColor = LightColor(255, 255, 255);
}

impl Default for LightColor {
    fn default() -> Self {
        Self::WHITE
    }
}
