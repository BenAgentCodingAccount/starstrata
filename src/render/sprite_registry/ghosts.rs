//! The blueprint pictures of what can be built: the real thing's own
//! picture, which the loader cuts off its floor and tints
//! (`render/graphics/blueprint_tint.rs`). Their ids follow the coats':
//! every structure's in its defs' order, then each wall fixture's, then
//! each subfloor thing's, then each object's that can be built.

use super::{SpriteEntry, SpriteRegistry, SpriteShape};
use crate::game::construction::SiteAction;
use crate::game::defs::{DecorationDef, Defs};
use crate::game::heading::HeadingDef;
use crate::game::world::{SubfloorKind, TileKind};
use crate::render::snapshot::SpriteId;

/// What a kind with several states is planned as.
fn suffix(kind: TileKind) -> &'static str {
    match kind {
        TileKind::Door => "_closed",
        TileKind::Airlock => "_sealed",
        TileKind::Ladder => "_up",
        _ => "",
    }
}

const ONE: SpriteShape = SpriteShape::OneTile;

/// The objects that can be built, in their defs' order.
fn objects(defs: &Defs) -> impl Iterator<Item = &DecorationDef> {
    defs.decorations.iter().filter(|d| d.palette.is_some())
}

/// The straight piece of something laid, in its folder.
fn piece(kind: SubfloorKind) -> &'static str {
    match kind {
        SubfloorKind::Cable => "/cable_ew",
        SubfloorKind::Pipe1 => "/pipe_blue_ew",
        SubfloorKind::Pipe2 => "/pipe_green_ew",
        SubfloorKind::Pipe3 => "/pipe_grey_ew",
        SubfloorKind::Pipe4 => "/pipe_orange_ew",
        SubfloorKind::Pipe5 => "/pipe_purple_ew",
        SubfloorKind::Cable2 => "/cable2_ew",
        SubfloorKind::Cable3 => "/cable3_ew",
        SubfloorKind::Wire1 => "/wire_pink_ew",
        SubfloorKind::Wire2 => "/wire_teal_ew",
        SubfloorKind::Wire3 => "/wire_lime_ew",
    }
}

impl<'a> SpriteRegistry<'a> {
    /// The blueprint picture of what `action` builds, hangs or lays;
    /// `None` for what takes something down or mends it.
    pub fn ghost(&self, action: SiteAction) -> Option<SpriteId> {
        let defs = self.defs;
        let (structures, fixtures) = (defs.structures.len(), defs.fixtures.len());
        let i = match action {
            SiteAction::Build(s) => defs.structures.iter().position(|d| d.structure == s)?,
            SiteAction::BuildMaterial(id) => {
                let of = defs.material(id)?.of;
                defs.structures.iter().position(|d| d.becomes == of)?
            }
            SiteAction::Mount { kind, .. } => {
                structures + defs.fixtures.iter().position(|d| d.kind == kind)?
            }
            SiteAction::Lay(kind) => {
                structures + fixtures + defs.subfloor.iter().position(|d| d.kind == kind)?
            }
            SiteAction::BuildObject(kind) => {
                structures
                    + fixtures
                    + defs.subfloor.len()
                    + objects(defs).position(|d| d.kind == kind)?
            }
            _ => return None,
        };
        Some(self.first_ghost() + i as SpriteId)
    }

    pub(super) fn first_paint(&self) -> SpriteId {
        let defs = self.defs;
        let laid_and_hung = defs.fixtures.len() + defs.subfloor.len();
        let ghosts = defs.structures.len() + laid_and_hung + objects(defs).count();
        self.first_ghost() + ghosts as SpriteId
    }

    /// Push every blueprint picture's entry, in id order.
    pub(super) fn push_ghost_entries(&self, out: &mut Vec<SpriteEntry<'a>>) {
        let defs = self.defs;
        let structures = defs.structures.iter().map(|d| {
            let tile = defs.tile(d.becomes);
            (tile.sprite.as_str(), suffix(d.becomes), tile.heading, ONE)
        });
        let fixtures = defs.fixtures.iter();
        let hung = super::fixtures::FIXTURE_HEADING;
        let fixtures = fixtures.map(|d| (d.sprite.as_str(), "", hung, ONE));
        let laid = defs.subfloor.iter();
        let laid = laid.map(|d| (d.sprite.as_str(), piece(d.kind), HeadingDef::default(), ONE));
        let objects = objects(defs).map(|d| {
            let shape = SpriteShape::Footprint(d.size.0, d.size.1);
            (d.sprite.as_str(), "", d.heading, shape)
        });
        let all = structures.chain(fixtures).chain(laid).chain(objects);
        out.extend(
            all.zip(self.first_ghost()..)
                .map(|((key, suffix, heading, shape), id)| SpriteEntry {
                    id,
                    key,
                    suffix,
                    shape,
                    heading,
                    fallback: None,
                    label: None,
                    ghost: true,
                }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::construction::Structure;
    use crate::game::heading::Heading;
    use crate::game::Defs;

    #[test]
    fn everything_built_has_a_blueprint_picture_of_its_own() {
        let defs = Defs::builtin();
        let reg = SpriteRegistry::new(defs);
        let entries = reg.entries();
        let file = |action| {
            let id = reg.ghost(action).expect("a picture");
            let mut found = entries.iter().filter(|e| e.id == id);
            let entry = found.next().expect("an entry");
            assert!(found.next().is_none(), "{} shares its id", entry.key);
            assert!(entry.ghost);
            entry.file()
        };
        for s in Structure::ALL {
            file(SiteAction::Build(s));
        }
        assert_eq!(
            file(SiteAction::Build(Structure::Machine)),
            "tiles/machine.png"
        );
        assert_eq!(
            file(SiteAction::Build(Structure::Door)),
            "tiles/door_closed.png"
        );
        let light = SiteAction::Mount {
            kind: defs.fixtures[0].kind,
            side: Heading::N,
        };
        assert_eq!(file(light), format!("{}.png", defs.fixtures[0].sprite));
        assert_eq!(
            file(SiteAction::Lay(defs.subfloor[0].kind)),
            "subfloor/pipe_blue/pipe_blue_ew.png"
        );
        assert_eq!(
            file(SiteAction::BuildObject(1)),
            "entities/reactor.png",
            "at its own size"
        );
        assert_eq!(reg.ghost(SiteAction::Deconstruct), None);
    }
}
