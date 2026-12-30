//! What wall screens show ([`Shows`]) as plain words, numbers and lines,
//! read from the world when asked: a [`Face`] each, which viewports lay out.
//! Also how the player's side is doing, which status strips light up by.

use crate::game::clock::ShipTime;
use crate::game::defs::{EmblemId, PictureId};
use crate::game::engine::GameEngine;
use crate::game::grid::GridId;
use crate::game::machine_log::{self, Machines};
use crate::game::view::Condition;
use crate::game::world::{FixtureAt, Position, Shows};

/// How well something stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PartialOrd, Ord)]
pub enum Tone {
    /// Neither good nor bad.
    #[default]
    Plain,
    Good,
    Warn,
    Bad,
}

/// A line of a [`Face`]: what it is about, and how it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceLine {
    pub label: String,
    pub value: String,
    pub tone: Tone,
}

impl FaceLine {
    fn new(label: impl Into<String>, value: impl Into<String>, tone: Tone) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            tone,
        }
    }
}

/// Something counted over time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series {
    pub name: String,
    pub tone: Tone,
    /// Oldest first.
    pub values: Vec<u16>,
}

/// Lines over time, with an entry every [`machine_log::EVERY`] ticks up to
/// the tick `ends`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Graph {
    pub series: Vec<Series>,
    /// How many entries an hour on the ship's clock is.
    pub hour: u16,
    pub ends: u64,
}

/// What stands on a screen, from the top down. What there is no room for a
/// viewport leaves out from the end.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Face {
    /// What it is about.
    pub title: String,
    /// The one thing to be read from afar.
    pub big: String,
    pub tone: Tone,
    /// How full something is, in thousandths.
    pub bar: Option<u16>,
    pub lines: Vec<FaceLine>,
    pub graph: Option<Graph>,
    /// An emblem, and the colour it is in.
    pub emblem: Option<(EmblemId, (u8, u8, u8))>,
    pub picture: Option<PictureId>,
}

/// How many of `n` things there are, in words.
fn count(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

impl GameEngine {
    /// The name of what a screen can show, for lists.
    pub fn shows_name(&self, shows: Shows) -> String {
        let displays = &self.defs().displays;
        match shows {
            Shows::Name => "Station name".into(),
            Shows::Clock => "Clock".into(),
            Shows::Power => "Power".into(),
            Shows::Fuel => "Fuel".into(),
            Shows::Alerts => "Alerts".into(),
            Shows::Crew => "Crew".into(),
            Shows::Machines => "Machines over time".into(),
            Shows::Department(id) => displays
                .department(id)
                .map_or(String::new(), |d| d.name.clone()),
            Shows::Picture(id) => displays
                .picture(id)
                .map_or(String::new(), |p| format!("Picture: {}", p.name)),
        }
    }

    /// How the player's side is doing: badly while something deadly goes on.
    pub fn standing(&self) -> Tone {
        let open = self.alert_log().open.iter();
        let deadly = open.map(|c| self.defs().alert(c.kind).deadly).max();
        match deadly {
            None => Tone::Good,
            Some(false) => Tone::Warn,
            Some(true) => Tone::Bad,
        }
    }

    /// What a screen on `grid` that `shows` this says now.
    pub fn face(&self, grid: GridId, shows: Shows) -> Face {
        let displays = &self.defs().displays;
        match shows {
            Shows::Name => Face {
                big: self.grid_label(grid),
                ..Face::default()
            },
            Shows::Clock => {
                let ShipTime { day, hour, minute } = self.ship_time();
                Face {
                    title: format!("Day {day}"),
                    big: format!("{hour:02}:{minute:02}"),
                    ..Face::default()
                }
            }
            Shows::Power => self.power_face(grid),
            Shows::Fuel => self.fuel_face(grid),
            Shows::Alerts => self.alerts_face(),
            Shows::Crew => self.crew_face(grid),
            Shows::Machines => self.machines_face(grid),
            Shows::Department(id) => {
                let def = displays.department(id);
                def.map_or_else(Face::default, |d| Face {
                    big: d.name.clone(),
                    emblem: Some((d.emblem, d.color)),
                    ..Face::default()
                })
            }
            Shows::Picture(id) => Face {
                title: displays.picture(id).map_or("", |p| &p.name).to_string(),
                picture: Some(id),
                ..Face::default()
            },
        }
    }

    fn grid_label(&self, grid: GridId) -> String {
        let grid = self.grids().get(grid);
        grid.map_or(String::new(), |g| g.label())
    }

    fn power_face(&self, grid: GridId) -> Face {
        let levels = self.grids().get(grid).into_iter();
        let levels = levels.flat_map(|g| g.levels.iter());
        // Each network says the same on every level it reaches.
        let mut networks = std::collections::BTreeMap::new();
        for network in levels.flat_map(|(_, level)| &level.power.networks) {
            networks.insert(network.group, network);
        }
        let sum = |of: fn(&crate::game::power::NetworkPower) -> u64| -> u64 {
            networks.values().map(|n| of(n)).sum()
        };
        let (made, drawn) = (sum(|n| n.supply.into()), sum(|n| n.demand.into()));
        let (stored, holds) = (sum(|n| n.stored.into()), sum(|n| n.storage.into()));
        let load = (drawn * 1000).checked_div(made).unwrap_or(1000).min(1000) as u16;
        let tone = match (drawn > made, load) {
            _ if drawn == 0 => Tone::Plain,
            (true, _) if stored == 0 => Tone::Bad,
            (true, _) => Tone::Warn,
            (false, 900..) => Tone::Warn,
            _ => Tone::Good,
        };
        let mut lines = vec![
            FaceLine::new("Made", made.to_string(), Tone::Plain),
            FaceLine::new("Drawn", drawn.to_string(), tone),
        ];
        if let Some(full) = (stored * 100).checked_div(holds) {
            lines.push(FaceLine::new("Batteries", format!("{full}%"), Tone::Plain));
        }
        Face {
            title: "Power".into(),
            big: format!("{drawn} / {made}"),
            tone,
            bar: Some(if drawn == 0 { 0 } else { load }),
            lines,
            ..Face::default()
        }
    }

    fn fuel_face(&self, grid: GridId) -> Face {
        let mut tanks = self.fuel_tanks();
        tanks.retain(|t| self.is_tank_on(t, grid));
        tanks.sort_by_key(|t| t.ticks());
        let Some(least) = tanks.first() else {
            return Face {
                title: "Fuel".into(),
                big: "None burned".into(),
                ..Face::default()
            };
        };
        let tone = |low| if low { Tone::Bad } else { Tone::Good };
        let line = |t: &super::alerts::Tank| {
            let name = self.defs().item_name(t.item).to_string();
            FaceLine::new(name, t.how_long(), tone(t.is_low()))
        };
        Face {
            title: "Fuel".into(),
            big: least.how_long(),
            tone: tone(least.is_low()),
            bar: Some((least.left * 1000 / least.holds.max(1)).min(1000) as u16),
            lines: tanks.iter().map(line).collect(),
            ..Face::default()
        }
    }

    fn alerts_face(&self) -> Face {
        let defs = self.defs();
        let mut open: Vec<_> = self.alert_log().open.iter().collect();
        open.sort_by_key(|c| (defs.alert_rank(c.kind), c.number));
        let line = |c: &&crate::game::alert_log::Case| {
            let def = defs.alert(c.kind);
            let tone = if def.deadly { Tone::Bad } else { Tone::Warn };
            FaceLine::new(def.name.clone(), c.what.clone(), tone)
        };
        Face {
            title: "Alerts".into(),
            big: match open.len() {
                0 => "All clear".into(),
                n => count(n, "alert", "alerts"),
            },
            tone: self.standing(),
            lines: open.iter().map(line).collect(),
            ..Face::default()
        }
    }

    fn crew_face(&self, grid: GridId) -> Face {
        let mut aboard = self.roster();
        aboard.retain(|r| {
            let at = self.ecs.get::<Position>(r.who);
            at.is_some_and(|at| at.grid == grid)
        });
        let line = |r: &super::RosterEntry| {
            let (says, tone) = match r.condition {
                Condition::Well => ("Well", Tone::Good),
                Condition::Hurt => ("Hurt", Tone::Warn),
                Condition::Down => ("Down", Tone::Bad),
            };
            FaceLine::new(r.name.clone(), says, tone)
        };
        let lines: Vec<FaceLine> = aboard.iter().map(line).collect();
        Face {
            title: "Crew".into(),
            big: format!("{} aboard", lines.len()),
            tone: lines.iter().map(|l| l.tone).max().unwrap_or_default(),
            lines,
            ..Face::default()
        }
    }

    fn machines_face(&self, grid: GridId) -> Face {
        let Some(on) = self.grids().get(grid) else {
            return Face::default();
        };
        let log = &on.machine_log.0;
        let now = log.back().copied().unwrap_or_default();
        let series = |name: &str, tone, of: fn(&Machines) -> u16| Series {
            name: name.into(),
            tone,
            values: log.iter().map(of).collect(),
        };
        let tone = match now.without {
            0 => Tone::Good,
            _ => Tone::Bad,
        };
        let tick = self.tick_count();
        Face {
            title: "Machines".into(),
            big: format!("{} running", now.running),
            tone,
            lines: vec![
                FaceLine::new("Running", now.running.to_string(), Tone::Good),
                FaceLine::new("Without power", now.without.to_string(), tone),
            ],
            graph: Some(Graph {
                series: vec![
                    series("Running", Tone::Good, |m| m.running),
                    series("Without power", Tone::Bad, |m| m.without),
                ],
                hour: (u64::from(self.defs().day.hour_ticks) / machine_log::EVERY) as u16,
                ends: tick - tick % machine_log::EVERY,
            }),
            ..Face::default()
        }
    }

    /// The screen that hangs at `at` over `on`'s level, if it is one: what
    /// it shows, and whether it has power.
    pub fn screen(&self, on: Position, wall: crate::game::Heading) -> Option<(Shows, bool)> {
        let level = self.grids().get(on.grid)?.level(on.z)?;
        let fixture = level.tile_map.fixture((on.x, on.y, wall))?;
        let powered = fixture.on && level.power.fixture_powered(on.x, on.y, wall);
        let is_screen = self.defs().fixture(fixture.kind).screen;
        is_screen.then_some((fixture.shows, powered))
    }

    /// The screens over tile `at`, and, where it is a wall, those on it.
    pub fn screens_at(&self, at: Position) -> Vec<(Position, crate::game::Heading)> {
        let sides = crate::game::Heading::ALL.into_iter();
        let over = sides.clone().map(|wall| (at, wall));
        let on = sides.filter_map(|side| {
            let (x, y, wall): FixtureAt = crate::game::fixtures::on_side(at.x, at.y, side)?;
            Some((at.with_xy(x, y), wall))
        });
        over.chain(on)
            .filter(|&(p, wall)| self.screen(p, wall).is_some())
            .collect()
    }

    /// The screens that make one picture with the one at `on`: those beside
    /// it along its wall that show the same, from left to right as it is
    /// seen from the room, itself included.
    pub fn screens_joined(&self, on: Position, wall: crate::game::Heading) -> Vec<Position> {
        let Some((shows, powered)) = self.screen(on, wall) else {
            return Vec::new();
        };
        let (dx, dy) = wall.turned(1).offset();
        let step = |at: Position, by: i32| {
            let x = u16::try_from(i32::from(at.x) + by * i32::from(dx)).ok()?;
            let y = u16::try_from(i32::from(at.y) + by * i32::from(dy)).ok()?;
            let next = at.with_xy(x, y);
            (self.screen(next, wall) == Some((shows, powered))).then_some(next)
        };
        let back = std::iter::successors(step(on, -1), |&at| step(at, -1));
        let mut all: Vec<Position> = back.collect();
        all.reverse();
        all.push(on);
        all.extend(std::iter::successors(step(on, 1), |&at| step(at, 1)));
        all
    }

    /// Have the screen at `on`, and those joined with it, show `shows`.
    /// Returns how many changed: none for what is not there to show, or on
    /// somebody else's walls.
    pub fn set_screen(&mut self, on: Position, wall: crate::game::Heading, shows: Shows) -> usize {
        let is_ours = self
            .grids()
            .get(on.grid)
            .is_some_and(|g| g.owner.is_player());
        if !is_ours || !self.defs().displays.knows(shows) {
            return 0;
        }
        let joined = self.screens_joined(on, wall);
        let grid = self.grids_mut().get_mut(on.grid);
        let Some(level) = grid.and_then(|g| g.level_mut(on.z)) else {
            return 0;
        };
        let mut changed = 0;
        for at in joined {
            let at = (at.x, at.y, wall);
            let Some(mut fixture) = level.tile_map.fixture(at) else {
                continue;
            };
            if fixture.shows != shows {
                fixture.shows = shows;
                let _ = level.tile_map.set_fixture(at, Some(fixture));
                changed += 1;
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::{Fixture, FixtureKind, Heading, TileKind};

    const SCREEN: FixtureKind = FixtureKind(2);

    /// Three screens in a row on a wall going across, and a wall light.
    fn wall() -> (GameEngine, Position) {
        let mut engine = GameEngine::new_with_test_room();
        let map = engine.tile_map_mut();
        for x in 2..6 {
            map.set_tile(x, 3, TileKind::Wall).unwrap();
            let kind = match x {
                5 => FixtureKind::WALL_LIGHT,
                _ => SCREEN,
            };
            map.set_fixture((x, 4, Heading::N), Some(Fixture::new(kind)))
                .unwrap();
        }
        (engine, Position::primary(3, 4))
    }

    #[test]
    fn screens_side_by_side_that_show_the_same_are_one() {
        let (mut engine, at) = wall();
        let xs = |e: &GameEngine| -> Vec<u16> {
            let all = e.screens_joined(at, Heading::N);
            all.iter().map(|p| p.x).collect()
        };
        assert_eq!(xs(&engine), [2, 3, 4]);
        assert_eq!(engine.set_screen(at, Heading::N, Shows::Power), 3);
        let first = at.with_xy(2, 4);
        let map = engine.tile_map_mut();
        let mut clock = map.fixture((2, 4, Heading::N)).unwrap();
        clock.shows = Shows::Clock;
        map.set_fixture((2, 4, Heading::N), Some(clock)).unwrap();
        assert_eq!(xs(&engine), [3, 4]);
        assert_eq!(engine.screens_joined(first, Heading::N), [first]);
        // Found over the tile and on its wall, and no light is one.
        assert_eq!(engine.screens_at(at), [(at, Heading::N)]);
        assert_eq!(engine.screens_at(at.with_xy(3, 3)), [(at, Heading::N)]);
        assert!(engine.screens_at(at.with_xy(5, 4)).is_empty());
        let nothing = Shows::Department(crate::game::defs::DepartmentId(999));
        assert_eq!(engine.set_screen(at, Heading::N, nothing), 0);
    }

    #[test]
    fn everything_there_is_to_show_says_something() {
        let mut engine = GameEngine::new_demo_scene();
        for _ in 0..61 {
            engine.tick();
        }
        for shows in engine.defs().displays.all_shows() {
            let face = engine.face(GridId::PRIMARY, shows);
            assert!(!engine.shows_name(shows).is_empty());
            assert!(!face.big.is_empty() || face.picture.is_some(), "{shows:?}");
        }
        let power = engine.face(GridId::PRIMARY, Shows::Power);
        assert!(power.bar.is_some_and(|b| b > 0) && power.lines.len() >= 2);
        let graph = engine.face(GridId::PRIMARY, Shows::Machines).graph.unwrap();
        assert_eq!(graph.series.len(), 2);
        assert!(graph.series[0].values.iter().any(|&n| n > 0));
    }

    #[test]
    fn a_new_name_is_on_the_screens_at_once() {
        let mut engine = GameEngine::new_demo_scene();
        engine.grids_mut().primary_mut().name = "Port Verity".into();
        assert_eq!(engine.face(GridId::PRIMARY, Shows::Name).big, "Port Verity");
    }
}
