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
    /// The build palette's tab it is listed under.
    pub palette: super::PaletteTab,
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
    /// Its picture: a path under `assets/sprites/` without the extension.
    /// Only viewports read it. Default: none.
    #[serde(default)]
    pub sprite: String,
}

impl Defs {
    /// The definition of fixture kind `kind`.
    pub fn fixture(&self, kind: FixtureKind) -> &FixtureDef {
        self.fixtures
            .iter()
            .find(|d| d.kind == kind)
            .expect("validated definitions cover every fixture kind")
    }

    /// Check `fixtures.ron`: one entry per kind, each hanging on something,
    /// light in range, costs naming known items.
    pub(super) fn validate_fixtures(&self) -> Result<(), String> {
        for kind in FixtureKind::ALL {
            let n = self.fixtures.iter().filter(|d| d.kind == kind).count();
            if n != 1 {
                return Err(format!(
                    "fixtures.ron: {kind:?} has {n} entries, needs exactly 1"
                ));
            }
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
