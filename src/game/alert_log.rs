//! What has gone wrong on the player's side, each trouble as a [`Case`] with a
//! beginning and an end (`docs/design/alerts.md`). `GameEngine::tick` looks
//! for alerts ([`crate::game::view::Alert`]) every [`EVERY`] ticks, after the
//! systems, and [`AlertLog::note`]s what it finds. Saved, so the history
//! outlives a load. No rule reads it; dismissing is the window's.

use std::collections::VecDeque;

use bevy_ecs::system::Resource;
use serde::{Deserialize, Serialize};

use crate::game::defs::AlertKind;
use crate::game::view::Alert;
use crate::game::world::Position;

/// How often alerts are looked for, in ticks.
pub const EVERY: u64 = 10;
/// How long nothing may be seen of a trouble before it is over, in ticks: air
/// that goes to and fro over the line is one trouble.
const LINGERS: u64 = 50;
/// How many ended cases are kept.
const KEPT: usize = 300;
/// How near two places are that are the same trouble, in tiles.
pub(crate) const NEAR: u16 = 8;

/// One trouble.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Case {
    /// Counted from the game's first.
    pub number: u64,
    pub kind: AlertKind,
    /// Who or what it is about, by name.
    pub what: String,
    /// The person or thing, by `PersistId`; `None` for a place.
    pub who: Option<u64>,
    /// Where it is now, or was last.
    pub at: Position,
    /// The tick it began, was last so, and ended.
    pub began: u64,
    pub seen: u64,
    pub ended: Option<u64>,
}

impl Case {
    fn is_of(&self, alert: &Alert) -> bool {
        self.kind == alert.kind
            && self.who == alert.who
            && (self.who.is_some() || is_near(self.at, alert.at))
    }
}

/// Whether two places are near enough to be the same trouble.
pub(crate) fn is_near(a: Position, b: Position) -> bool {
    (a.grid, a.z) == (b.grid, b.z) && a.x.abs_diff(b.x).max(a.y.abs_diff(b.y)) <= NEAR
}

/// What goes wrong now, and what did.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertLog {
    /// What goes on, oldest first.
    pub open: Vec<Case>,
    /// What is over, the latest to end last.
    pub past: VecDeque<Case>,
    /// How many there ever were.
    pub count: u64,
}

impl AlertLog {
    /// Tick `now`, `found` is all that is wrong.
    pub(crate) fn note(&mut self, now: u64, found: Vec<Alert>) {
        for alert in found {
            // One case for each: two fires that were near apart stay two.
            let fresh = |c: &&mut Case| c.seen < now || c.began == now;
            let known = self.open.iter_mut().filter(fresh);
            if let Some(case) = { known }.find(|c| c.is_of(&alert)) {
                (case.at, case.what, case.seen) = (alert.at, alert.what, now);
                continue;
            }
            self.open.push(Case {
                number: self.count,
                kind: alert.kind,
                what: alert.what,
                who: alert.who,
                at: alert.at,
                began: now,
                seen: now,
                ended: None,
            });
            self.count += 1;
        }
        let over = |c: &Case| now >= c.seen + LINGERS;
        for case in self.open.iter().filter(|c| over(c)) {
            if self.past.len() == KEPT {
                self.past.pop_front();
            }
            self.past.push_back(Case {
                ended: Some(case.seen),
                ..case.clone()
            });
        }
        self.open.retain(|c| !over(c));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alert(kind: AlertKind, x: u16, who: Option<u64>) -> Alert {
        Alert {
            kind,
            at: Position::primary(x, 5),
            who,
            what: "Station".to_string(),
        }
    }

    #[test]
    fn a_trouble_is_one_case_while_it_moves_and_ends_once_gone_a_while() {
        let mut log = AlertLog::default();
        log.note(10, vec![alert(AlertKind::Fire, 5, None)]);
        log.note(20, vec![alert(AlertKind::Fire, 9, None)]);
        assert_eq!((log.open.len(), log.open[0].at.x), (1, 9));
        // Another room, and another kind.
        let more = vec![
            alert(AlertKind::Fire, 9, None),
            alert(AlertKind::Fire, 40, None),
            alert(AlertKind::Vacuum, 9, None),
        ];
        log.note(30, more);
        assert_eq!(log.open.len(), 3);
        log.note(40, vec![]);
        assert_eq!(log.open.len(), 3, "it may flicker");
        log.note(80, vec![alert(AlertKind::Fire, 40, None)]);
        assert_eq!(log.open.len(), 1);
        assert_eq!(log.past.len(), 2);
        assert!(log.past.iter().all(|c| c.ended == Some(30)));
        log.note(90, vec![alert(AlertKind::Fire, 9, None)]);
        assert_eq!(log.open.last().unwrap().number, 3, "a new one");
    }

    #[test]
    fn a_person_s_trouble_goes_with_them_and_not_with_who_is_beside_them() {
        let mut log = AlertLog::default();
        let down = |x, who| alert(AlertKind::CrewDown, x, Some(who));
        log.note(10, vec![down(5, 1), down(6, 2)]);
        assert_eq!(log.open.len(), 2);
        log.note(20, vec![down(60, 1), down(6, 2)]);
        assert_eq!((log.open.len(), log.open[0].at.x), (2, 60));
    }
}
