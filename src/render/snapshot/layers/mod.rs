//! A character's sprite layers: the body and its gear, bottom to top, as
//! `layers.ron` orders them for the way it faces
//! ([`Defs::layer_order`]). Built with each snapshot from
//! [`Thing::gear`](crate::game::view::Thing), so equipping shows on the
//! next frame. Sprite ids are resolved here, once per character per
//! snapshot, so renderers only look ids up; nothing is formatted.
//!
//! Each layer maps to a sprite:
//!
//! - `Body`: the character's own sprite (as without layers);
//! - `Hair`: none yet (no hair data; see [`hair_sprite`]);
//! - `Slot(s)`: the item in `s`: its held picture for that hand in a hand,
//!   its worn picture elsewhere ([`SpriteRegistry::gear`]). A gun held in
//!   both hands has its own picture, and seen from behind it is held out
//!   in front of the body: under every other layer.
//!
//! A layer with no sprite is left out. A sprite whose file failed to load
//! is skipped by the renderer, so with no gear art the list draws exactly
//! the body, as before.

use crate::game::defs::Layer;
use crate::game::equipment::EquipSlot;
use crate::game::view::{Gear, Limbs};
use crate::game::world::Heading;
use crate::game::Defs;
use crate::render::sprite_registry::SpriteRegistry;

use super::SpriteId;

/// The most layers a character has: the body, its limbs, hair and every
/// slot.
pub const MAX_LAYERS: usize = EquipSlot::ALL.len() + 6;

/// A character's sprites, bottom to top, in a fixed array (no
/// allocation). Empty for things drawn as their one sprite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpriteLayers {
    ids: [SpriteId; MAX_LAYERS],
    len: u8,
}

impl SpriteLayers {
    /// No layers: the thing is drawn as its one sprite.
    pub const NONE: SpriteLayers = SpriteLayers {
        ids: [0; MAX_LAYERS],
        len: 0,
    };

    /// Add `id` on top (ignored past [`MAX_LAYERS`]).
    pub fn push(&mut self, id: SpriteId) {
        if let Some(slot) = self.ids.get_mut(usize::from(self.len)) {
            *slot = id;
            self.len += 1;
        }
    }

    /// The sprites, bottom to top.
    pub fn as_slice(&self) -> &[SpriteId] {
        &self.ids[..usize::from(self.len)]
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl Default for SpriteLayers {
    fn default() -> Self {
        Self::NONE
    }
}

/// The hair sprite of a character: none until characters have hair data.
/// The hook for it: return the hair's sprite id here (from a hair def or
/// component read through the view), and it draws in its `layers.ron`
/// place.
fn hair_sprite() -> Option<SpriteId> {
    None
}

/// `layers.ron`'s order for each heading, read from the defs once per
/// snapshot (by [`Heading::quarter_turns`]).
#[derive(Debug, Clone)]
pub struct LayerOrders {
    by_heading: [Vec<Layer>; 4],
}

impl LayerOrders {
    /// The orders of `defs`.
    pub fn new(defs: &Defs) -> Self {
        LayerOrders {
            by_heading: [0u8, 1, 2, 3].map(|t| defs.layer_order(Heading::from_quarter_turns(t))),
        }
    }

    /// The sprites of a character drawn as `body`, facing `heading`, with
    /// `gear`.
    pub fn layers(
        &self,
        sprites: &SpriteRegistry,
        body: SpriteId,
        heading: Heading,
        gear: &Gear,
    ) -> SpriteLayers {
        let mut out = SpriteLayers::NONE;
        let wielded = gear.wielded().and_then(|slot| {
            let id = sprites.wielded_gear(gear.get(slot)?)?;
            Some((slot, id))
        });
        let behind = heading == Heading::N;
        if let (true, Some((_, id))) = (behind, wielded) {
            out.push(id);
        }
        for &layer in &self.by_heading[usize::from(heading.quarter_turns() % 4)] {
            let id = match layer {
                Layer::Body => match gear.limbs() {
                    None => Some(body),
                    Some(limbs) => {
                        trunk_and_limbs(sprites, body, heading, limbs, &mut out);
                        None
                    }
                },
                Layer::Hair => hair_sprite(),
                Layer::Slot(slot) if wielded.is_some_and(|(held, _)| held == slot) => {
                    wielded.filter(|_| !behind).map(|(_, id)| id)
                }
                Layer::Slot(slot) => gear.get(slot).and_then(|kind| sprites.gear(kind, slot)),
            };
            if let Some(id) = id {
                out.push(id);
            }
        }
        out
    }
}

/// The body drawn as `body` with just these `limbs`: legs, trunk, arms.
/// Seen from the west side a picture is the east's mirrored, so there the
/// left limb is the near one.
fn trunk_and_limbs(
    sprites: &SpriteRegistry,
    body: SpriteId,
    heading: Heading,
    [left_arm, right_arm, left_leg, right_leg]: Limbs,
    out: &mut SpriteLayers,
) {
    let swap = heading == Heading::W;
    let pair = |left: Option<u16>, right: Option<u16>| {
        let (far, near) = if swap { (right, left) } else { (left, right) };
        let id = |kind: Option<u16>, right| kind.and_then(|k| sprites.limb(k, right));
        [id(far, false), id(near, true)]
    };
    let legs = pair(left_leg, right_leg).into_iter().flatten();
    let arms = pair(left_arm, right_arm).into_iter().flatten();
    let trunk = sprites.trunk(body).unwrap_or(body);
    legs.chain([trunk]).chain(arms).for_each(|id| out.push(id));
}

#[cfg(test)]
mod tests;
