//! Character definitions: the player and crew, by role. They hold only
//! what a viewport needs to draw them; their behaviour lives in code and
//! in `routines.ron`.

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::heading::HeadingDef;
use crate::game::routine::CrewRole;

/// Which kind of character a [`CharacterDef`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Who {
    /// The player.
    Player,
    /// A crew member (of the def's `role`, or with none).
    Crew,
    /// Someone of another side than the player's: a raider.
    Hostile,
}

/// One kind of character: the player, plain crew, or crew of one role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterDef {
    /// Player or crew.
    pub who: Who,
    /// The crew role it is for; `None` for the player and for crew
    /// without a role (or of a role with no entry of its own).
    #[serde(default)]
    pub role: Option<CrewRole>,
    /// Whether it turns, and how it is drawn per heading.
    #[serde(default)]
    pub heading: HeadingDef,
    /// Its picture: a path under `assets/sprites/` without the extension
    /// or heading suffix (`"entities/crew_engineer"`). Default: none.
    #[serde(default)]
    pub sprite: String,
    /// The item whose picture stands for the role on the crew's cards.
    #[serde(default)]
    pub badge: Option<u16>,
}

impl Defs {
    /// The entry for `who` with `role`, falling back to the role-less
    /// entry when that role has none.
    pub fn character(&self, who: Who, role: Option<CrewRole>) -> Option<&CharacterDef> {
        let exact = |r: Option<CrewRole>| {
            self.characters
                .iter()
                .find(move |d| d.who == who && d.role == r)
        };
        exact(role).or_else(|| exact(None))
    }

    /// Check `characters.ron`: no two entries for the same character.
    pub(super) fn validate_characters(&self) -> Result<(), String> {
        for (i, def) in self.characters.iter().enumerate() {
            let twice = self.characters[..i]
                .iter()
                .any(|d| d.who == def.who && d.role == def.role);
            if def.badge.is_some_and(|b| self.item(b).is_none()) {
                return Err(format!("characters.ron: {:?} has no such badge", def.role));
            }
            if twice {
                return Err(format!(
                    "characters.ron: {:?} {:?} has more than one entry",
                    def.who, def.role
                ));
            }
        }
        Ok(())
    }
}
