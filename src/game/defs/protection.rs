//! What worn gear does for the body (`items.ron`'s `protection`):
//! sealing against vacuum, keeping out cold and heat, and letting its
//! wearer breathe from a tank (`docs/design/medical.md`, decisions 9 and 10).

use serde::{Deserialize, Serialize};

/// An item's protection while worn. The default protects from nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Protection {
    /// Part of a pressure seal: a worn head item and outer suit that both
    /// seal keep out vacuum.
    #[serde(default)]
    pub seals: bool,
    /// Percent of cold burn it keeps out; worn items add up, to 100.
    #[serde(default)]
    pub cold_pct: u8,
    /// Percent of heat burn it keeps out; worn items add up, to 100.
    #[serde(default)]
    pub heat_pct: u8,
    /// Worn on the face or head, it lets its wearer breathe from a tank
    /// (internals).
    #[serde(default)]
    pub breath_mask: bool,
}
