//! A machine as its own console shows it: a reactor, a battery bank, a
//! refinery, what keeps the air good, what works on pipes, a sleeper or a
//! body scanner.

use crate::game::atmosphere::Gas;
use crate::game::defs::StatOverrides;
use crate::game::engine::GameEngine;
use crate::game::equipment::carried::active_stack;
use crate::game::front::Access;
use crate::game::look::{network_at, LookNetwork};
use crate::game::medical::{lying_on, Reagent};
use crate::game::objects::object_at;
use crate::game::power::fault::ReactorFault;
use crate::game::power::fuel::{self, burn_permille, fuel_of, lasts};
use crate::game::power::{battery, draw_of, output_of};
use crate::game::refining;
use crate::game::workplace::level_of;
use crate::game::world::{Heading, PersistId, Position, TileKind};

use super::pipes::{fitting, EndView, GasView, WaterView};
use super::ScanView;

/// A reactor's fuel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FuelView {
    pub left: u32,
    pub most: u32,
    /// How long it lasts at this rate, in ticks; `None` when it burns none.
    pub lasts: Option<u32>,
    pub low: bool,
}

/// Whoever lies in a medical machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Patient {
    /// Their `PersistId`.
    pub id: u64,
    pub name: String,
    pub scan: ScanView,
}

/// What a machine is and how it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MachineIs {
    Reactor {
        output: u32,
        fuel: Option<FuelView>,
        faulty: bool,
    },
    Battery {
        charge: u32,
        capacity: u32,
        /// What its network's batteries took last tick, or below 0 gave.
        flow: i64,
    },
    Refinery {
        /// The ore in it, how many and how far along in percent.
        load: Option<(String, u16, u32)>,
        works: bool,
    },
    /// A scrubber or an oxygen generator, and the air on its tile.
    Air {
        pressure_pa: u64,
        oxygen_pa: u64,
        carbon_dioxide_pa: u64,
        /// In hundredths of a kelvin.
        temperature_ck: u32,
    },
    /// Something on signal wires.
    Wired(super::signals::WiredView),
    /// What moves gas: where from and to, and what it fills to.
    Mover {
        /// Its kind: a pump, a filter, a vent, an intake or an air supply.
        kind: TileKind,
        from: EndView,
        to: EndView,
        /// The one gas it moves; `None` for all.
        gas: Option<Gas>,
        kpa: u32,
        most_kpa: u32,
        step_kpa: u32,
    },
    /// A valve between two runs of pipe.
    Valve { from: EndView, to: EndView },
    /// A water tank, and the pipe it is in with as [`EndView::next`].
    WaterTank {
        water: WaterView,
        next: Option<Option<u8>>,
    },
    /// An ice melter: the ice in it as water, of the `most` it takes, and
    /// what it fills.
    Melter {
        water: WaterView,
        ice: u32,
        most: u32,
    },
    Tank {
        gas: GasView,
        /// The pipe it is joined to.
        joins: Option<String>,
        /// As [`EndView::next`].
        next: Option<Option<u8>>,
        most_kpa: u32,
    },
    /// A ship's helm.
    Helm(super::helm::HelmPost),
    /// A morgue tray, an incinerator or an ejection chute.
    Holder(super::HolderView),
    /// A hydroponics tray.
    Tray(super::farming::TrayView),
    Bed {
        patient: Option<Patient>,
        /// What it injects, with each one's name: a sleeper.
        gives: Vec<(Reagent, String)>,
    },
}

/// A machine and what it runs on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineView {
    pub name: String,
    pub is: MachineIs,
    /// Whether it is switched on; `None` for what has no switch.
    pub switch: Option<bool>,
    /// What it draws; 0 for what draws nothing.
    pub draw: u32,
    pub powered: bool,
    pub network: Option<LookNetwork>,
    /// What is fitted into it, for one with sockets.
    pub parts: Option<super::PartsView>,
}

impl GameEngine {
    /// The player's machine at `at`, if it has a console.
    pub fn machine_view(&self, at: Position) -> Option<MachineView> {
        self.grids().get(at.grid).filter(|g| g.owner.is_player())?;
        let level = level_of(self.grids(), at)?;
        let defs = self.defs();
        let (x, y) = at.xy();
        let kind = level.tile_map.tile(x, y)?;
        let network = network_at(level, x, y);
        let made = self.reactor_at(at);
        let (name, is) = match (made, kind) {
            (Some(reactor), _) => reactor,
            (None, TileKind::Battery) => {
                let is = MachineIs::Battery {
                    charge: level.batteries.get(&(x, y)).copied().unwrap_or(0),
                    capacity: battery::of_tile(level, defs.battery(), (x, y)).capacity,
                    flow: network.map_or(0, |n| level.power.networks[n.index].flow),
                };
                (defs.tile(kind).name.clone(), is)
            }
            (None, TileKind::Refinery) => {
                let status = refining::status(self.grids(), defs, at)?;
                let load = match status {
                    refining::Status::Empty => None,
                    refining::Status::Loaded {
                        ore, count, pct, ..
                    } => Some((defs.item_name(ore).to_string(), count, pct)),
                };
                let works = refining::runs(level, (x, y));
                (
                    defs.tile(kind).name.clone(),
                    MachineIs::Refinery { load, works },
                )
            }
            (None, TileKind::Scrubber | TileKind::OxygenGenerator) => {
                let mix = level.atmos.mix(x, y);
                let is = MachineIs::Air {
                    pressure_pa: mix.pressure_pa(),
                    oxygen_pa: mix.partial_pa(Gas::O2),
                    carbon_dioxide_pa: mix.partial_pa(Gas::CO2),
                    temperature_ck: mix.temperature,
                };
                (defs.tile(kind).name.clone(), is)
            }
            (None, kind) if crate::game::pipes::is_fitting(kind) => {
                let grid = self.grids().get(at.grid)?;
                let is = fitting(defs, grid, at.z, (x, y))?;
                (defs.tile(kind).name.clone(), is)
            }
            (None, TileKind::WaterMelter) => {
                let grid = self.grids().get(at.grid)?;
                let is = super::pipes::melter(defs, grid, at.z, (x, y))?;
                (defs.tile(TileKind::WaterMelter).name.clone(), is)
            }
            (None, kind) if crate::game::signals::SENDERS.contains(&kind) => {
                let view = super::signals::wired(self, at)?;
                (defs.tile(kind).name.clone(), MachineIs::Wired(view))
            }
            (None, kind) if crate::game::remains::holder::Kind::of(kind).is_some() => {
                let is = MachineIs::Holder(self.holder_view(at)?);
                (defs.tile(kind).name.clone(), is)
            }
            (None, TileKind::Helm) => {
                let is = MachineIs::Helm(self.helm_post(at)?);
                (defs.tile(kind).name.clone(), is)
            }
            (None, TileKind::Hydroponics) => {
                let is = MachineIs::Tray(super::farming::tray(
                    defs,
                    level,
                    (x, y),
                    self.player().is_some(),
                ));
                (defs.tile(kind).name.clone(), is)
            }
            (None, TileKind::Sleeper | TileKind::BodyScanner) => {
                let sleeper = &defs.medical.sleeper.reagents;
                let gives = sleeper.iter().filter(|_| kind == TileKind::Sleeper);
                let gives = gives.map(|&r| (r, defs.reagent(r).name.clone()));
                let is = MachineIs::Bed {
                    patient: self.patient_at(at),
                    gives: gives.collect(),
                };
                (defs.tile(kind).name.clone(), is)
            }
            _ => return None,
        };
        let its = level.tile_override(x, y);
        let draw = draw_of(its, defs.tile(kind).power_draw);
        Some(MachineView {
            name,
            is,
            switch: self.switch_at(at),
            draw,
            powered: level.power.powered.binary_search(&(x, y)).is_ok(),
            network,
            parts: self.parts_view(at),
        })
    }

    /// The machine with a console the possessed person faces, when E there
    /// has nothing to put in or to work at: its console opens instead.
    pub fn faced_idle_machine(&self) -> Option<Position> {
        let who = self.player()?;
        let here = *self.ecs.get::<Position>(who)?;
        let (x, y) = here.faced(*self.ecs.get::<Heading>(who)?)?;
        let at = here.with_xy(x, y);
        self.machine_view(at)?;
        let level = level_of(self.grids(), at)?;
        let kind = level.tile_map.tile(x, y)?;
        // A helm is taken there and then.
        if kind == TileKind::Helm {
            return None;
        }
        let access = Access::of(self.defs(), kind, level.tile_map.heading(x, y));
        let hand = active_stack(&self.ecs, who);
        let fuels = |i| object_at(&self.ecs, at).map_or(0, |o| fuel::takes(&self.ecs, o.entity, i));
        let loads = |i| refining::takes(&self.ecs, self.grids(), at, i);
        let puts_in = hand.is_some_and(|i| fuels(i) > 0 || loads(i) > 0);
        let site = crate::game::workplace::has_site(&self.ecs, at);
        let chore = crate::game::farming::chore_at(self.defs(), self.grids(), at);
        let busy = puts_in || refining::is_ready(self.grids(), at) || chore.is_some() || site;
        (access.reaches((x, y), here.xy()) && !busy).then_some(at)
    }

    /// The object at `at` that makes power, if one does: its name and how
    /// it stands.
    fn reactor_at(&self, at: Position) -> Option<(String, MachineIs)> {
        let object = object_at(&self.ecs, at)?;
        let (defs, who) = (self.defs(), object.entity);
        let its = self.ecs.get::<StatOverrides>(who);
        let output = output_of(its, defs.power_output(object.kind));
        if output == 0 {
            return None;
        }
        let fuel = fuel_of(&self.ecs, who).map(|(left, def)| FuelView {
            left,
            most: def.capacity,
            lasts: lasts(left, &def, burn_permille(self.grids(), at, &def), its),
            low: left < def.urgent_below,
        });
        let is = MachineIs::Reactor {
            output,
            fuel,
            faulty: self.ecs.get::<ReactorFault>(who).is_some(),
        };
        let name = defs.decoration(object.kind)?.name.clone();
        Some((name, is))
    }

    /// Whoever lies at `at`.
    fn patient_at(&self, at: Position) -> Option<Patient> {
        let who = lying_on(&self.ecs, at)?;
        Some(Patient {
            id: self.ecs.get::<PersistId>(who)?.0,
            name: self.person_name(who),
            scan: self.scan_of(who)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::demo_scene::{STATION_FABRICATOR, STATION_REACTOR};

    fn view(engine: &GameEngine, (x, y): (u16, u16)) -> Option<MachineView> {
        engine.machine_view(Position::primary(x, y))
    }

    #[test]
    fn a_reactor_says_how_long_its_fuel_lasts() {
        let mut engine = GameEngine::new_demo_scene();
        for _ in 0..3 {
            engine.tick();
        }
        let (x, y) = STATION_REACTOR;
        let seen = view(&engine, (x, y)).expect("a console");
        let MachineIs::Reactor {
            output,
            fuel: Some(fuel),
            faulty,
        } = seen.is
        else {
            panic!("{seen:?}");
        };
        assert!(output > 0 && !faulty && !fuel.low);
        assert!(fuel.lasts > Some(fuel.left), "less than a unit a tick");
        assert!(fuel.left < fuel.most, "it burns");
        // All its tiles are it.
        let other = view(&engine, (x + 1, y - 1)).expect("the same one");
        assert_eq!(other.name, seen.name);
    }

    #[test]
    fn only_machines_with_something_to_say_have_one() {
        let engine = GameEngine::new_demo_scene();
        assert_eq!(view(&engine, STATION_FABRICATOR), None, "its own window");
        assert_eq!(view(&engine, (76, 90)), None, "a floor");
    }

    #[test]
    fn e_opens_a_console_only_with_nothing_else_to_do() {
        let mut engine = GameEngine::new_demo_scene();
        let (x, y) = STATION_REACTOR;
        let at = Position::primary(x, y);
        let who = engine.player().unwrap();
        let front = at.with_xy(x, y + 1);
        engine.ecs.entity_mut(who).insert((front, Heading::S));
        assert_eq!(engine.faced_idle_machine(), None, "faces away");
        engine.ecs.entity_mut(who).insert(Heading::N);
        assert_eq!(engine.faced_idle_machine(), Some(at));
        // With a refinery there, its ore is worked at first.
        let object = object_at(&engine.ecs, at).unwrap().entity;
        engine.ecs.despawn(object);
        let grid = engine.grids_mut().get_mut(at.grid).unwrap();
        let level = grid.level_mut(0).unwrap();
        level.tile_map.set_tile(x, y, TileKind::Refinery).unwrap();
        // Wired to the run north of it.
        let cable = crate::game::world::SubfloorKind::Cable;
        level.tile_map.lay(x, y - 1, cable).unwrap();
        assert_eq!(engine.faced_idle_machine(), Some(at), "empty");
        let load = refining::Refining {
            ore: 105,
            variant: None,
            count: 1,
            done: 0,
        };
        let grid = engine.grids_mut().get_mut(at.grid).unwrap();
        grid.level_mut(0).unwrap().refining.insert((x, y), load);
        for _ in 0..2 {
            engine.tick();
        }
        assert_eq!(engine.faced_idle_machine(), None, "work to do");
    }

    #[test]
    fn a_sleeper_shows_who_lies_in_it() {
        let mut engine = GameEngine::new_demo_scene();
        let at = Position::primary(76, 90);
        let grid = engine.grids_mut().get_mut(at.grid).unwrap();
        let map = &mut grid.level_mut(0).unwrap().tile_map;
        map.set_tile(76, 90, TileKind::Sleeper).unwrap();
        let patient = |e: &GameEngine| match e.machine_view(at).unwrap().is {
            MachineIs::Bed { patient, gives } => (patient.map(|p| p.name), gives.len()),
            other => panic!("{other:?}"),
        };
        let stock = engine.defs().medical.sleeper.reagents.len();
        assert_eq!(patient(&engine), (None, stock));
        let who = engine.player().unwrap();
        let lying = crate::game::medical::Lying;
        engine.ecs.entity_mut(who).insert((at, lying));
        assert_eq!(patient(&engine), (Some(engine.person_name(who)), stock));
    }
}
