//! The system map's pictures: what is at a site, by its kind, and a ship.
//! They belong to no kind in the defs, so their keys are here. Their ids
//! follow the effects'.

use super::{Effect, SpriteEntry, SpriteRegistry, SpriteShape};
use crate::game::heading::HeadingDef;
use crate::game::sector::SiteKind;
use crate::render::snapshot::SpriteId;

/// A picture on the system map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapIcon {
    Home,
    AsteroidField,
    Derelict,
    DistressBeacon,
    HostileOutpost,
    Ship,
}

impl MapIcon {
    /// Every one, in id order.
    pub const ALL: [MapIcon; 6] = [
        MapIcon::Home,
        MapIcon::AsteroidField,
        MapIcon::Derelict,
        MapIcon::DistressBeacon,
        MapIcon::HostileOutpost,
        MapIcon::Ship,
    ];

    /// None for an orbit: the planet or moon is there to be seen.
    pub fn of(kind: SiteKind) -> Option<Self> {
        Some(match kind {
            SiteKind::Orbit => return None,
            SiteKind::Home => MapIcon::Home,
            SiteKind::AsteroidField => MapIcon::AsteroidField,
            SiteKind::Derelict => MapIcon::Derelict,
            SiteKind::DistressBeacon => MapIcon::DistressBeacon,
            SiteKind::HostileOutpost => MapIcon::HostileOutpost,
        })
    }

    /// Its picture under `assets/sprites/`, without the extension.
    pub fn key(self) -> &'static str {
        match self {
            MapIcon::Home => "map/home",
            MapIcon::AsteroidField => "map/asteroid_field",
            MapIcon::Derelict => "map/derelict",
            MapIcon::DistressBeacon => "map/distress_beacon",
            MapIcon::HostileOutpost => "map/hostile_outpost",
            MapIcon::Ship => "map/ship",
        }
    }
}

impl<'a> SpriteRegistry<'a> {
    /// The sprite of `icon`.
    pub fn map_icon(&self, icon: MapIcon) -> SpriteId {
        self.first_effect() + Effect::ALL.len() as SpriteId + icon as SpriteId
    }

    /// Push every map icon's entry, in id order.
    pub(super) fn push_map_icon_entries(&self, out: &mut Vec<SpriteEntry<'a>>) {
        out.extend(MapIcon::ALL.into_iter().map(|icon| SpriteEntry {
            id: self.map_icon(icon),
            key: icon.key(),
            suffix: "",
            shape: SpriteShape::OneTile,
            heading: HeadingDef::default(),
            fallback: None,
            label: None,
            ghost: false,
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Defs;

    #[test]
    fn each_icon_has_its_own_entry() {
        let reg = SpriteRegistry::new(Defs::builtin());
        let entries = reg.entries();
        for icon in MapIcon::ALL {
            let mut found = entries.iter().filter(|e| e.id == reg.map_icon(icon));
            assert_eq!(found.next().map(|e| e.key), Some(icon.key()));
            assert!(found.next().is_none(), "{icon:?} shares its id");
        }
    }
}
