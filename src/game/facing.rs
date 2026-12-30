//! Which way a building faces: what turns at all, how a planned one sits by
//! itself, and whether it can stand the way it was turned (R while
//! building). A plan's heading is the `Heading` component of its blueprint,
//! then of its site.
//!
//! What hangs on the outside of a hull (a mining module, a turret on Space)
//! faces away from it, and turns only to where there is hull behind it.
//! Everything else faces any way.

use crate::game::construction::SiteAction;
use crate::game::defs::Defs;
use crate::game::heading::Heading;
use crate::game::world::{TileKind, TileMap};

/// The tile kind `action` builds, if it builds one.
pub fn builds(defs: &Defs, action: SiteAction) -> Option<TileKind> {
    match action.plain() {
        SiteAction::Build(structure) => Some(defs.structure(structure).becomes),
        SiteAction::BuildMaterial(id) => defs.material(id).map(|m| m.of),
        _ => None,
    }
}

/// Whether what `action` builds has a front, so that it can be turned.
pub fn turns(defs: &Defs, action: SiteAction) -> bool {
    builds(defs, action).is_some_and(|kind| defs.tile(kind).heading.has_heading())
}

/// The ways a `kind` built on the tile `(x, y)` of `map`, as it is now,
/// could hang on a hull; `None` when it would not hang there but stand.
fn hangs(defs: &Defs, map: &TileMap, (x, y): (u16, u16), kind: TileKind) -> Option<Vec<Heading>> {
    let fits: fn(&Defs, &TileMap, (u16, u16), Heading) -> bool = match kind {
        kind if kind.hangs_on_hull() => crate::game::mining::hangs,
        TileKind::LaserTurret if map.tile(x, y) == Some(TileKind::Space) => {
            crate::game::turrets::hangs
        }
        _ => return None,
    };
    let all = Heading::ALL.into_iter();
    Some(all.filter(|&h| fits(defs, map, (x, y), h)).collect())
}

/// The way `action` planned on the tile `at` of `map` faces: the way it was
/// `turned`, else away from the first hull it can hang on, else south.
/// `None` when it has no front.
pub fn planned_facing(
    defs: &Defs,
    map: &TileMap,
    at: (u16, u16),
    action: SiteAction,
    turned: Option<Heading>,
) -> Option<Heading> {
    let kind = builds(defs, action).filter(|_| turns(defs, action))?;
    let by_itself = || hangs(defs, map, at, kind).and_then(|ways| ways.first().copied());
    Some(turned.or_else(by_itself).unwrap_or_default())
}

/// The next way R turns something that `shown` faces now and faces
/// `by_itself` untouched: a quarter clockwise, and `None` (by itself again)
/// once it is back there.
pub fn next(shown: Heading, by_itself: Heading) -> Option<Heading> {
    Some(shown.turned(1)).filter(|&h| h != by_itself)
}

/// Whether what `action` builds on the tile `at` of `map` would hang on a
/// hull there rather than stand.
pub fn hangs_at(defs: &Defs, map: &TileMap, at: (u16, u16), action: SiteAction) -> bool {
    builds(defs, action).is_some_and(|kind| hangs(defs, map, at, kind).is_some())
}

/// Whether what `action` builds can stand on the tile `at` of `map` facing
/// `facing`: what hangs on a hull needs it behind.
pub fn can_face(
    defs: &Defs,
    map: &TileMap,
    at: (u16, u16),
    action: SiteAction,
    facing: Heading,
) -> bool {
    builds(defs, action)
        .and_then(|kind| hangs(defs, map, at, kind))
        .is_none_or(|ways| ways.contains(&facing))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::construction::Structure;

    /// Space with a hull corner: walls west of and north of (2, 2), each
    /// with floor behind it.
    fn corner() -> TileMap {
        let mut map = TileMap::filled(5, 5, TileKind::Space);
        for (x, y, kind) in [
            (1, 2, TileKind::Wall),
            (0, 2, TileKind::Floor),
            (2, 1, TileKind::Wall),
            (2, 0, TileKind::Floor),
        ] {
            map.set_tile(x, y, kind).unwrap();
        }
        map
    }

    #[test]
    fn a_module_snaps_to_a_wall_and_turns_only_to_another() {
        let (defs, map) = (Defs::builtin(), corner());
        for structure in [
            Structure::MiningModule,
            Structure::Engine,
            Structure::LaserTurret,
            Structure::Telescope,
        ] {
            let action = SiteAction::Build(structure);
            let facing = |turned| planned_facing(defs, &map, (2, 2), action, turned);
            assert_eq!(facing(None), Some(Heading::S), "{structure:?}");
            assert_eq!(facing(Some(Heading::W)), Some(Heading::W));
            let can = |h| can_face(defs, &map, (2, 2), action, h);
            let ways: Vec<Heading> = Heading::ALL.into_iter().filter(|&h| can(h)).collect();
            assert_eq!(ways, [Heading::S, Heading::E], "{structure:?}");
        }
    }

    #[test]
    fn four_turns_bring_it_back_to_itself() {
        let mut turned = None;
        let ways: Vec<Option<Heading>> = (0..4)
            .map(|_| {
                turned = next(turned.unwrap_or(Heading::E), Heading::E);
                turned
            })
            .collect();
        assert_eq!(
            ways,
            [Some(Heading::S), Some(Heading::W), Some(Heading::N), None]
        );
    }

    #[test]
    fn furniture_faces_any_way_and_a_wall_none() {
        let defs = Defs::builtin();
        let map = TileMap::filled(3, 3, TileKind::Floor);
        let bunk = SiteAction::Build(Structure::Bunk);
        assert_eq!(
            planned_facing(defs, &map, (1, 1), bunk, None),
            Some(Heading::S)
        );
        assert!(Heading::ALL
            .into_iter()
            .all(|h| can_face(defs, &map, (1, 1), bunk, h)));
        for still in [Structure::Wall, Structure::Door, Structure::CableRiser] {
            let action = SiteAction::Build(still);
            assert_eq!(
                planned_facing(defs, &map, (1, 1), action, Some(Heading::E)),
                None
            );
        }
    }

    /// Everything that stands on a floor turns but what joins up with its
    /// neighbours or goes through the floor.
    #[test]
    fn all_furniture_and_machines_turn() {
        let defs = Defs::builtin();
        let still: Vec<Structure> = Structure::ALL
            .into_iter()
            .filter(|&s| !turns(defs, SiteAction::Build(s)))
            .collect();
        use Structure as S;
        assert_eq!(
            still,
            [
                S::Subfloor,
                S::Floor,
                S::Wall,
                S::Door,
                S::Airlock,
                S::Ladder,
                S::CableRiser,
                S::Window,
                S::SignalButton,
                S::SignalSwitch,
                S::SignalSensor,
                S::ShipFrame,
                S::CardTable,
                S::OreBin,
            ]
        );
    }
}
