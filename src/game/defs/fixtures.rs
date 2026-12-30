//! Wall fixture definitions (`fixtures.ron`): what each kind hangs on,
//! draws, gives off and costs (`crate::game::world::fixtures`).

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::lighting::Light;
use crate::game::world::{FixtureKind, TileKind};

/// One fixture kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixtureDef {
    /// Which fixture.
    pub kind: FixtureKind,
    /// Shown in menus and tooltips.
    pub name: String,
    /// The wall kinds it hangs on.
    pub mounts_on: Vec<TileKind>,
    /// Power taken while switched on. Default 0.
    #[serde(default)]
    pub power_draw: u32,
    /// Light given off while powered and on, up to [`Light::MAX_LIGHT`].
    /// Default 0.
    #[serde(default)]
    pub light: u8,
    /// The colour its light is drawn in. Default white.
    #[serde(default)]
    pub light_color: super::LightColor,
    /// `(item id, count)` to build it, refunded when it comes down.
    #[serde(default)]
    pub cost: Vec<(u16, u16)>,
    /// Whether it is a screen: it shows what it is told to
    /// ([`crate::game::world::Shows`]).
    #[serde(default)]
    pub screen: bool,
    /// Whether it lights up by how the station is doing (a status strip).
    #[serde(default)]
    pub status: bool,
    /// Its picture: a path under `assets/sprites/` without the extension.
    /// Only viewports read it. Default: none.
    #[serde(default)]
    pub sprite: String,
}

impl FixtureDef {
    /// Whether it does something with power, and so can be switched off.
    pub fn is_powered(&self) -> bool {
        self.power_draw > 0
    }
}

impl Defs {
    /// Whether there is a fixture of `kind`.
    pub fn has_fixture(&self, kind: FixtureKind) -> bool {
        self.fixtures.iter().any(|d| d.kind == kind)
    }

    /// The definition of fixture kind `kind`.
    pub fn fixture(&self, kind: FixtureKind) -> &FixtureDef {
        self.fixtures
            .iter()
            .find(|d| d.kind == kind)
            .expect("what hangs is of a defined kind")
    }

    /// Check `fixtures.ron`: each kind once, each hanging on something,
    /// light in range, costs naming known items.
    pub(super) fn validate_fixtures(&self) -> Result<(), String> {
        for def in &self.fixtures {
            if self.fixtures.iter().filter(|d| d.kind == def.kind).count() > 1 {
                return Err(format!("fixtures.ron: kind {} is there twice", def.kind.0));
            }
        }
        if !self
            .fixtures
            .iter()
            .any(|d| d.kind == FixtureKind::WALL_LIGHT)
        {
            return Err("fixtures.ron: kind 1, the wall light, is missing".into());
        }
        for def in &self.fixtures {
            if def.mounts_on.is_empty() {
                return Err(format!("fixtures.ron: {} hangs on nothing", def.name));
            }
            if def.light > Light::MAX_LIGHT {
                return Err(format!(
                    "fixtures.ron: {} has light {}, over {}",
                    def.name,
                    def.light,
                    Light::MAX_LIGHT
                ));
            }
            if let Some((id, _)) = def.cost.iter().find(|(id, _)| self.item(*id).is_none()) {
                return Err(format!(
                    "fixtures.ron: {} costs item id {id}, which items.ron does not define",
                    def.name
                ));
            }
        }
        Ok(())
    }
}
