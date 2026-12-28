//! Things flung into space ([`crate::game::remains::flung`]): each drawn as
//! a grid of the one tile it fills, beneath every grid, smaller and dimmer
//! the further it has gone, with the frozen breath it left the chute in
//! glinting round it.

use super::{render_things, Dab, GridLayer, RenderSnapshot};
use crate::game::grid::{GridTransform, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::game::remains::flung::Flung;
use crate::game::trig::{cos_q30, sin_q30, ONE_Q30};
use crate::game::{GameEngine, GridId};
use crate::render::snapshot::build::STARLIGHT;

/// How many crystals of frozen air go with it, and the ticks they take to
/// spread out and fade.
const CRYSTALS: u64 = 14;
const FADE_TICKS: u32 = 120;

/// Something flung, posed for drawing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlungLayer {
    pub layer: GridLayer,
    /// Its size, in thousandths of its real one.
    pub size: u32,
    /// How it flies, for posing between ticks.
    flung: Flung,
    sinks_to: u8,
}

impl FlungLayer {
    /// Pose it `t` (0 to 65536) of the way through the tick, as seen from a
    /// grid at `view`.
    pub(super) fn pose(&mut self, t: u32, view: &GridTransform) {
        let (at, size) = self.flung.pose(t, self.sinks_to);
        self.layer.pose = at.relative_to(view);
        self.layer.sprite_up = self.layer.pose.angle;
        self.layer.tile_up = self.layer.pose.angle;
        self.size = size;
    }
}

/// Everything flung in the sector in view, by `PersistId`, not posed yet.
pub(super) fn flung_layers(engine: &GameEngine) -> Vec<FlungLayer> {
    let sinks_to = engine.defs().bodies.sinks_to;
    let layer = |(id, flung, thing): (u64, Flung, _)| {
        let mut snapshot = RenderSnapshot::open_space(render_things(engine, vec![thing]));
        // Out of the light of the station as it sinks.
        let dimmer = u32::from(STARLIGHT) * flung.permille() / 1800;
        snapshot.light = vec![STARLIGHT - dimmer as u8].into();
        snapshot.marks = crystals(id, flung.flown);
        FlungLayer {
            layer: GridLayer {
                pose: GridTransform::IDENTITY,
                snapshot: snapshot.into(),
                sprite_up: 0,
                id: GridId(0),
                tile_up: 0,
                tile_fade: None,
            },
            size: 1000,
            flung,
            sinks_to,
        }
    };
    engine.flung_in_view().into_iter().map(layer).collect()
}

/// The frozen air round what was flung `flown` ticks ago: a cloud that
/// spreads and fades.
fn crystals(id: u64, flown: u32) -> Vec<Dab> {
    if flown >= FADE_TICKS {
        return Vec::new();
    }
    let (flown, whole) = (i64::from(flown), i64::from(FADE_TICKS));
    let alpha = 220 * (whole - flown) / whole;
    let one = |n: u64| {
        let mix = (id ^ n.wrapping_mul(0x9E37_79B9)).wrapping_mul(0x2545_F491_4F6C_DD1D);
        let angle = (mix >> 32) as u16;
        let share = 40 + (mix >> 50) as i64 % 60;
        let far = (TILE / 4 + 2 * TILE * flown / whole) * share / 100;
        let part = |v: i32| far * i64::from(v) / i64::from(ONE_Q30);
        let size = TILE * (3 + (mix >> 60) as i64 % 4) / 64;
        Dab {
            at: (
                TILE / 2 + part(cos_q30(angle)),
                TILE / 2 + part(sin_q30(angle)),
            ),
            size: (size, size),
            angle: angle.wrapping_mul(3),
            picture: None,
            color: (205, 235, 255, alpha as u8),
            glow: n.is_multiple_of(3),
        }
    };
    (0..CRYSTALS).map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frozen_air_spreads_and_is_gone() {
        let reach = |flown| {
            let far = |d: &Dab| (d.at.0 - TILE / 2).abs().max((d.at.1 - TILE / 2).abs());
            crystals(7, flown).iter().map(far).max()
        };
        assert!(reach(0).unwrap() < TILE / 2);
        assert!(reach(FADE_TICKS - 1).unwrap() > TILE);
        assert_eq!(reach(FADE_TICKS), None);
    }
}
