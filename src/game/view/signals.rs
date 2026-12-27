//! Something on signal wires as its window shows it.

use super::console::{MachineIs, MachineView};
use crate::game::engine::GameEngine;
use crate::game::signals::{numbers, obeys, wire_of, wires_for, Sense, Way, Wired, SENDERS};
use crate::game::world::{Position, TileKind};

/// A layer of wire: its number, name and what it carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireView {
    pub layer: u8,
    pub name: String,
    pub value: i32,
}

/// How something on signal wires is set and what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WiredView {
    pub kind: TileKind,
    pub set: Wired,
    /// The layers it could use, by layer.
    pub wires: Vec<WireView>,
    /// Which of those it uses.
    pub uses: Option<usize>,
    /// The layers a logic box can send on, and which it does.
    pub out: Vec<WireView>,
    pub out_uses: Option<usize>,
    /// The two numbers a logic box has now.
    pub numbers: Option<(i32, i32)>,
    /// What a sensor can read, in the order its button goes through them.
    pub senses: &'static [Sense],
    /// The largest number it can be set to.
    pub most: i32,
}

/// What is on signal wires at `at`.
pub(super) fn wired(engine: &GameEngine, at: Position) -> Option<WiredView> {
    let grid = engine.grids().get(at.grid)?;
    let level = grid.level(at.z)?;
    let map = &level.tile_map;
    let kind = map.tile(at.x, at.y)?;
    let set = Wired::at(level, at.xy());
    let boxed = kind == TileKind::LogicBox;
    let (way, chosen) = match SENDERS.contains(&kind) && !boxed {
        true => (Way::Out, set.sends),
        false => (Way::In, set.reads),
    };
    let on = |way, chosen| {
        let wires = wires_for(map, at.xy(), kind, way);
        let uses = wire_of(map, at.xy(), (kind, way), chosen);
        let uses = uses.and_then(|(layer, _)| wires.iter().position(|w| w.0 == layer));
        (wires, uses)
    };
    let (wires, uses) = on(way, chosen);
    let (out, out_uses) = match boxed {
        true => on(Way::Out, set.sends),
        false => (Vec::new(), None),
    };
    let laid = crate::game::world::SubfloorKind::ALL;
    let view = |(layer, on): (u8, (u16, u16))| {
        let kind = laid.into_iter().find(|k| k.signal_layer() == Some(layer))?;
        Some(WireView {
            layer,
            name: engine.defs().subfloor(kind).name.clone(),
            value: grid.signals.on(at.z, on, layer).unwrap_or(0),
        })
    };
    Some(WiredView {
        kind,
        set,
        wires: wires.into_iter().filter_map(view).collect(),
        uses,
        out: out.into_iter().filter_map(view).collect(),
        out_uses,
        numbers: boxed.then(|| numbers(grid, level, at.z, at.xy(), &set)),
        senses: &Sense::ALL,
        most: engine.defs().signals.most,
    })
}

impl GameEngine {
    /// The rule the player's door, light or machine at `at` goes by its
    /// signal wire with, if a wire runs under it.
    pub fn wire_rule(&self, at: Position) -> Option<MachineView> {
        let grid = self.grids().get(at.grid).filter(|g| g.owner.is_player())?;
        let level = grid.level(at.z)?;
        if !obeys(self.defs(), &level.tile_map, at.xy()) {
            return None;
        }
        let view = wired(self, at).filter(|v| !v.wires.is_empty())?;
        Some(MachineView {
            name: self.defs().tile(view.kind).name.clone(),
            is: MachineIs::Wired(view),
            switch: None,
            draw: 0,
            powered: true,
            network: None,
            parts: None,
        })
    }
}
