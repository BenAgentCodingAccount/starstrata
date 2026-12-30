//! What the build window lists (`build_menu.ron`): its categories, their
//! groups, and what each thing in them is for. The simulation does not read
//! it; it is here so that everything that can be built is checked to be in
//! it.

use serde::{Deserialize, Serialize};

use super::{Defs, MaterialId};
use crate::game::construction::{SiteAction, Structure};
use crate::game::world::{FixtureKind, Heading, SubfloorKind};

/// A category.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildCategory {
    pub name: String,
    pub groups: Vec<BuildGroup>,
}

/// Things that do one job, under a heading.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildGroup {
    pub name: String,
    pub things: Vec<BuildThing>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildThing {
    pub what: Buildable,
    /// What it is for, in a sentence or two.
    pub about: String,
    /// Where it goes, when the kinds it is built on don't say it.
    #[serde(default)]
    pub goes_on: Option<String>,
    /// Other makes of it, chosen on its card: colours, stronger glass.
    #[serde(default)]
    pub also: Vec<BuildThing>,
}

impl BuildThing {
    /// It, then its other makes.
    pub fn makes(&self) -> impl Iterator<Item = &BuildThing> {
        std::iter::once(self).chain(&self.also)
    }
}

/// Something that can be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Buildable {
    Structure(Structure),
    /// A structure of a material of its own.
    Material(MaterialId),
    /// Laid on subfloor.
    Laid(SubfloorKind),
    /// Hung on a wall.
    Fixture(FixtureKind),
    /// A decoration kind.
    Object(u16),
}

pub(super) fn builtin() -> Vec<BuildCategory> {
    Defs::builtin().build_menu.clone()
}

impl Buildable {
    /// What builds it (a fixture, on the north side of its wall).
    pub fn action(self) -> SiteAction {
        match self {
            Buildable::Structure(s) => SiteAction::Build(s),
            Buildable::Material(m) => SiteAction::BuildMaterial(m),
            Buildable::Laid(kind) => SiteAction::Lay(kind),
            Buildable::Fixture(kind) => SiteAction::Mount {
                kind,
                side: Heading::N,
            },
            Buildable::Object(kind) => SiteAction::BuildObject(kind),
        }
    }

    /// Whether `action` builds one of it.
    pub fn is_built_by(self, action: SiteAction) -> bool {
        match (self, action) {
            (Buildable::Fixture(a), SiteAction::Mount { kind, .. }) => a == kind,
            _ => self.action() == action.plain(),
        }
    }
}

impl Defs {
    /// Everything that can be built.
    fn buildables(&self) -> impl Iterator<Item = Buildable> + '_ {
        let structures = self.structures.iter();
        let objects = self.decorations.iter().filter(|d| d.buildable);
        structures
            .map(|d| Buildable::Structure(d.structure))
            .chain(self.materials.iter().map(|d| Buildable::Material(d.id)))
            .chain(self.subfloor.iter().map(|d| Buildable::Laid(d.kind)))
            .chain(self.fixtures.iter().map(|d| Buildable::Fixture(d.kind)))
            .chain(objects.map(|d| Buildable::Object(d.kind)))
    }

    /// Everything that can be built is listed once, with what it is for, and
    /// nothing else is.
    pub(super) fn validate_build_menu(&self) -> Result<(), String> {
        let groups = self.build_menu.iter().flat_map(|c| &c.groups);
        let things = groups.flat_map(|g| &g.things);
        let things: Vec<&BuildThing> = things.flat_map(BuildThing::makes).collect();
        for what in self.buildables() {
            let n = things.iter().filter(|t| t.what == what).count();
            if n != 1 {
                return Err(format!("build_menu.ron: {what:?} is listed {n} times"));
            }
        }
        if things.len() != self.buildables().count() {
            return Err("build_menu.ron: lists what can't be built".into());
        }
        match things.iter().find(|t| t.about.is_empty()) {
            Some(t) => Err(format!("build_menu.ron: {:?} says nothing", t.what)),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_missing_or_listed_twice_is_refused() {
        let mut defs = Defs::builtin().clone();
        defs.validate_build_menu().unwrap();
        let thing = defs.build_menu[0].groups[0].things.pop().unwrap();
        assert!(defs.validate_build_menu().is_err());
        let things = &mut defs.build_menu[1].groups[0].things;
        things.extend([thing.clone(), thing]);
        assert!(defs.validate_build_menu().is_err());
    }
}
