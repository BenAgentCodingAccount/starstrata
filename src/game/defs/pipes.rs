//! Pipes, tanks and pumps in numbers (`pipes.ron`, [`crate::game::pipes`]).

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::atmosphere::Gas;
use crate::game::world::TileKind;

/// `pipes.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PipesDef {
    /// Of one tile of pipe, in thousandths of a tile of air.
    pub pipe_volume: u32,
    /// Of a gas tank.
    pub tank_volume: u32,
    /// The most anything can be set to.
    pub most_kpa: u32,
    /// How far its buttons set it.
    pub step_kpa: u32,
    /// What moves gas while it has power.
    pub movers: Vec<MoverDef>,
    /// Water ([`crate::game::pipes::water`]).
    pub water: WaterDef,
}

/// Water in pipes, in millilitres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaterDef {
    /// The pipe layer it is kept in by habit.
    pub pipe: u8,
    /// What a tile of pipe takes, and a water tank.
    pub pipe_ml: u32,
    pub tank_ml: u32,
    /// The item kind melted, and what one makes.
    pub ice: u16,
    pub ice_ml: u32,
    /// The most ice in a melter, as the water it makes.
    pub melter_ml: u32,
    /// What a melter melts in a tick.
    pub melt_per_tick: u32,
}

/// One kind of thing that moves gas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoverDef {
    pub kind: TileKind,
    /// The most gas it moves in a tick.
    pub per_tick: u32,
    /// What it fills to as it is built.
    pub kpa: u32,
    /// The one gas it moves as it is built; `None` for all of them.
    #[serde(default)]
    pub gas: Option<Gas>,
    /// The pipe layer it joins behind it when there is one of it and none is
    /// chosen.
    #[serde(default)]
    pub behind: Option<u8>,
    /// And ahead.
    #[serde(default)]
    pub ahead: Option<u8>,
    /// The most air it makes in a tick.
    #[serde(default)]
    pub makes: u32,
    /// Whether it turns carbon dioxide into oxygen.
    #[serde(default)]
    pub cleans: bool,
    /// Into a room short of this much oxygen, in pascals, it moves that alone
    /// too, whatever the pressure. Only an air vent moving every gas.
    #[serde(default)]
    pub oxygen_pa: u32,
}

impl PipesDef {
    /// How `kind` moves gas, if it does.
    pub fn mover(&self, kind: TileKind) -> Option<&MoverDef> {
        self.movers.iter().find(|m| m.kind == kind)
    }
}

impl Defs {
    /// `pipes.ron`: everything holds and moves something.
    pub(super) fn validate_pipes(&self) -> Result<(), String> {
        let def = &self.pipes;
        let some = [def.pipe_volume, def.tank_volume, def.step_kpa];
        let known = |l: Option<u8>| l.is_none_or(|l| crate::game::pipes::LAYERS.contains(&l));
        let layers = |m: &MoverDef| known(m.behind) && known(m.ahead);
        let fits = |m: &MoverDef| m.per_tick > 0 && m.kpa <= def.most_kpa && layers(m);
        let kinds = crate::game::pipes::MOVERS;
        let all = kinds.into_iter().all(|k| def.mover(k).is_some_and(fits));
        let w = &def.water;
        let wet = [w.pipe_ml, w.tank_ml, w.ice_ml, w.melt_per_tick];
        let ice = self.item(w.ice).is_some() && w.melter_ml >= w.ice_ml;
        if wet.contains(&0) || !ice || !known(Some(w.pipe)) {
            return Err("pipes.ron: water amounts above 0, a known ice and pipe".into());
        }
        if some.contains(&0) || !all || def.movers.len() != kinds.len() {
            return Err(
                "pipes.ron: volumes and steps above 0, each mover once, its kpa within most_kpa"
                    .into(),
            );
        }
        Ok(())
    }
}
