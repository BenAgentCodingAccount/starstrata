//! Sprite layer order (`layers.ron`): how a character's body and gear stack
//! when drawn, bottom to top, with per-heading changes. The order is
//! /tg/station's. Only viewports draw; the simulation just holds the data.

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::equipment::EquipSlot;
use crate::game::heading::Heading;

/// One drawn layer of a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layer {
    /// The character's own sprite.
    Body,
    /// Hair (no art yet; drawn when there is).
    Hair,
    /// What is in a slot.
    Slot(EquipSlot),
}

/// Changes to the base order when facing one way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeadingLayers {
    /// The heading it applies to.
    pub heading: Heading,
    /// `(layer, above)`: move `layer` to just above `above`, in order.
    /// Default: none.
    #[serde(default)]
    pub raise: Vec<(Layer, Layer)>,
    /// Swap the left and right hands' places. Default false.
    #[serde(default)]
    pub swap_hands: bool,
}

/// The whole layer table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayersDef {
    /// Draw order, bottom to top, facing south.
    pub base: Vec<Layer>,
    /// Changes per heading; a heading with no entry uses `base`.
    #[serde(default)]
    pub headings: Vec<HeadingLayers>,
}

impl Defs {
    /// The draw order, bottom to top, for a character facing `heading`.
    pub fn layer_order(&self, heading: Heading) -> Vec<Layer> {
        let mut order = self.layers.base.clone();
        let Some(over) = self.layers.headings.iter().find(|h| h.heading == heading) else {
            return order;
        };
        for &(layer, above) in &over.raise {
            if let Some(from) = order.iter().position(|&l| l == layer) {
                order.remove(from);
                let to = order
                    .iter()
                    .position(|&l| l == above)
                    .map_or(order.len(), |i| i + 1);
                order.insert(to, layer);
            }
        }
        if over.swap_hands {
            let at = |s| order.iter().position(|&l| l == Layer::Slot(s));
            if let (Some(l), Some(r)) = (at(EquipSlot::LeftHand), at(EquipSlot::RightHand)) {
                order.swap(l, r);
            }
        }
        order
    }

    /// Check `layers.ron`: the base order names the body and every drawn
    /// slot exactly once and no slot that is not drawn; overrides name
    /// layers of the base order, one entry per heading.
    pub(super) fn validate_layers(&self) -> Result<(), String> {
        let base = &self.layers.base;
        let count = |layer: Layer| base.iter().filter(|&&l| l == layer).count();
        for layer in [Layer::Body, Layer::Hair] {
            if count(layer) != 1 {
                return Err(format!(
                    "layers.ron: {layer:?} must be in base exactly once"
                ));
            }
        }
        for def in &self.slots {
            let want = usize::from(def.drawn);
            let n = count(Layer::Slot(def.slot));
            if n != want {
                return Err(format!(
                    "layers.ron: {:?} is in base {n} times, needs {want} (drawn: {})",
                    def.slot, def.drawn
                ));
            }
        }
        for (i, h) in self.layers.headings.iter().enumerate() {
            if self.layers.headings[..i]
                .iter()
                .any(|o| o.heading == h.heading)
            {
                return Err(format!("layers.ron: {:?} has two entries", h.heading));
            }
            if let Some((l, a)) = h
                .raise
                .iter()
                .find(|(l, a)| count(*l) == 0 || count(*a) == 0)
            {
                return Err(format!(
                    "layers.ron: {:?} raises {l:?} above {a:?}, not both in base",
                    h.heading
                ));
            }
        }
        Ok(())
    }
}
