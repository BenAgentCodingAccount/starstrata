//! Floor paint (`paint.ron`): the colours and patterns a floor plate can
//! be painted with. What a tile is painted is kept by its `TileMap`
//! ([`crate::game::world::Paint`]).

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::world::{is_letter, ArtPiece, FloorArt, Paint};

/// A paint colour's number (`id` in `paint.ron`), as saves store it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PaintColorId(pub u16);

/// A pattern's number (`id` in `paint.ron`), as saves store it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PaintPatternId(pub u16);

/// An emblem's number (`id` in `paint.ron`), as saves store it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EmblemId(pub u16);

/// A colour to paint with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaintColorDef {
    /// Its number.
    pub id: PaintColorId,
    /// Shown in the build menu.
    pub name: String,
    /// What the light grey pictures are multiplied by.
    pub color: (u8, u8, u8),
}

/// A pattern to paint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaintPatternDef {
    /// Its number.
    pub id: PaintPatternId,
    /// Shown in the build menu.
    pub name: String,
    /// Its picture's key, under `assets/sprites/`.
    pub sprite: String,
    /// Whether it looks different turned round, so has a picture for each
    /// heading.
    pub turns: bool,
}

/// A picture painted over several plates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmblemDef {
    /// Its number.
    pub id: EmblemId,
    /// Shown in the build menu.
    pub name: String,
    /// Its picture's key, under `assets/sprites/`: white, to be coloured.
    pub sprite: String,
    /// How many plates it is across and down.
    pub size: (u8, u8),
}

/// All of `paint.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaintDefs {
    /// The colours, in the build menu's order.
    pub colors: Vec<PaintColorDef>,
    /// The patterns, in the build menu's order.
    pub patterns: Vec<PaintPatternDef>,
    /// The emblems, in the build menu's order.
    pub emblems: Vec<EmblemDef>,
}

impl PaintDefs {
    /// The colour `id`, if defined.
    pub fn color(&self, id: PaintColorId) -> Option<&PaintColorDef> {
        self.colors.iter().find(|d| d.id == id)
    }

    /// The pattern `id`, if defined.
    pub fn pattern(&self, id: PaintPatternId) -> Option<&PaintPatternDef> {
        self.patterns.iter().find(|d| d.id == id)
    }

    /// The emblem `id`, if defined.
    pub fn emblem(&self, id: EmblemId) -> Option<&EmblemDef> {
        self.emblems.iter().find(|d| d.id == id)
    }

    /// Whether `art` is a piece of something there is, in a colour there is.
    fn knows_art(&self, art: FloorArt) -> bool {
        let piece = match art.piece {
            ArtPiece::Emblem { id, at } => self
                .emblem(id)
                .is_some_and(|d| at.0 < d.size.0 && at.1 < d.size.1),
            ArtPiece::Small(pair) => pair.into_iter().all(is_letter),
            ArtPiece::Large { letter, .. } => is_letter(letter),
        };
        piece && self.color(art.color).is_some()
    }

    /// Whether every colour, pattern and emblem `paint` names is defined.
    pub fn knows(&self, paint: Paint) -> bool {
        let marking = paint.marking;
        paint.floor.is_none_or(|c| self.color(c).is_some())
            && marking
                .is_none_or(|m| self.color(m.color).is_some() && self.pattern(m.pattern).is_some())
            && paint.art.is_none_or(|art| self.knows_art(art))
    }
}

impl Defs {
    /// Check `paint.ron`: each number used once in its list.
    pub(super) fn validate_paint(&self) -> Result<(), String> {
        let PaintDefs {
            colors,
            patterns,
            emblems,
        } = &self.paint;
        for (i, def) in emblems.iter().enumerate() {
            if emblems[..i].iter().any(|d| d.id == def.id) {
                return Err(format!("paint.ron: emblem id {} is used twice", def.id.0));
            }
            if !(1..=4).contains(&def.size.0) || !(1..=4).contains(&def.size.1) {
                return Err(format!("paint.ron: {} is over 4 tiles", def.name));
            }
        }
        for (i, def) in colors.iter().enumerate() {
            if colors[..i].iter().any(|d| d.id == def.id) {
                return Err(format!("paint.ron: colour id {} is used twice", def.id.0));
            }
        }
        for (i, def) in patterns.iter().enumerate() {
            if patterns[..i].iter().any(|d| d.id == def.id) {
                return Err(format!("paint.ron: pattern id {} is used twice", def.id.0));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::{Heading, Marking};

    #[test]
    fn an_id_used_twice_is_refused() {
        let mut defs = Defs::builtin().clone();
        assert!(defs.validate_paint().is_ok());
        defs.paint.patterns[1].id = defs.paint.patterns[0].id;
        assert!(defs.validate_paint().is_err());
        let mut defs = Defs::builtin().clone();
        defs.paint.colors[1].id = defs.paint.colors[0].id;
        assert!(defs.validate_paint().is_err());
    }

    #[test]
    fn paint_is_known_by_its_colours_and_its_pattern() {
        let defs = &Defs::builtin().paint;
        let paint = |floor, pattern, color| Paint {
            floor: Some(PaintColorId(floor)),
            marking: Some(Marking {
                pattern: PaintPatternId(pattern),
                turn: Heading::N,
                color: PaintColorId(color),
            }),
            art: None,
        };
        assert!(defs.knows(Paint::default()));
        assert!(defs.knows(paint(1, 1, 1)));
        assert!(!defs.knows(paint(999, 1, 1)));
        assert!(!defs.knows(paint(1, 999, 1)));
        assert!(!defs.knows(paint(1, 1, 999)));
        let art = |piece| Paint {
            art: Some(FloorArt {
                piece,
                turn: Heading::E,
                color: PaintColorId(1),
            }),
            ..Paint::default()
        };
        let emblem = |at| ArtPiece::Emblem {
            id: defs.emblems[0].id,
            at,
        };
        assert!(defs.knows(art(emblem((0, 0)))) && !defs.knows(art(emblem((4, 0)))));
        assert!(defs.knows(art(ArtPiece::Small(*b"A "))));
        assert!(!defs.knows(art(ArtPiece::Small(*b"a~"))));
    }
}
