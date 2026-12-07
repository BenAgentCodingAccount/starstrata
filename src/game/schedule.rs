//! The tick schedule: the `TickSystem` trait, per-system run conditions and
//! the fixed system order every engine runs (`default_schedule`).
//!
//! Registration order is part of determinism: changing it changes results.

use std::collections::VecDeque;

use bevy_ecs::world::World;

use crate::game::atmosphere::ATMOS_TICK_INTERVAL;
use crate::game::grid::Grids;
use crate::game::lighting::LightSystem;
use crate::game::systems::{
    AtmosphereSystem, BoardSystem, CancelSiteSystem, CrewMoveSystem, CrewPlanSystem, DockSystem,
    FaceSystem, FallSystem, FlightSystem, InteractSystem, ItemSystem, MovementSystem,
    PlaceSiteSystem, PowerSystem, WorkSystem,
};
use crate::game::world::PlayerCommand;

/// Condition under which a system runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RunCondition {
    /// Run every tick (default).
    #[default]
    EveryTick,
    /// Run every N ticks.
    FixedInterval(u64),
    /// Run only when explicitly triggered (reserved for future).
    EventDriven,
}

/// Configuration for a registered system.
#[derive(Debug, Clone)]
pub struct SystemConfig {
    /// When the system should run.
    pub run_condition: RunCondition,
    /// If true, system may be executed in parallel with other
    /// `parallelizable=true` systems in the same phase.
    /// Phase 1: always false (single-threaded).
    pub parallelizable: bool,
    /// Optional phase name for grouping parallel systems.
    /// Systems with the same phase name and `parallelizable=true`
    /// may be batched together in the future.
    pub phase: Option<String>,
}

impl Default for SystemConfig {
    fn default() -> Self {
        Self {
            run_condition: RunCondition::EveryTick,
            parallelizable: false,
            phase: None,
        }
    }
}

/// A trait for tick systems to implement, allowing registration in a fixed order.
/// Systems receive mutable access to the ECS world and the tile map, and the
/// current tick count for deterministic behavior.
pub trait TickSystem: Send + Sync {
    /// Run the system for one tick.
    ///
    /// # Arguments
    /// * `world` - Mutable ECS world with components.
    /// * `grids` - Every grid (station or ship): tiles and per-grid state.
    ///   A system that works on tiles loops over the grids, or uses the grid
    ///   of the entity it acts for.
    /// * `tick` - Current tick count (for `RunCondition::FixedInterval`).
    /// * `input_buffer` - Mutable reference to the input command queue.
    ///   Systems that consume input should pop from this.
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    );
}

/// Internal registry entry for a registered system.
struct RegisteredSystem {
    #[allow(dead_code)]
    name: String,
    system: Box<dyn TickSystem>,
    config: SystemConfig,
}

/// System phase: sequential or parallel batch.
enum SystemPhase {
    /// Systems run sequentially in order.
    Sequential(Vec<RegisteredSystem>),
    /// Systems run in parallel (future); for now run sequentially but flagged.
    Parallel(Vec<RegisteredSystem>),
}

impl SystemPhase {
    fn systems(&self) -> &[RegisteredSystem] {
        match self {
            SystemPhase::Sequential(v) | SystemPhase::Parallel(v) => v,
        }
    }
}

/// Fixed-order system schedule with dynamic registration and per-system config.
/// Systems are executed in registration order within each phase.
/// Phase 1: all systems sequential; parallel execution reserved for Phase 2+.
pub struct SystemSchedule {
    phases: Vec<SystemPhase>,
}

impl SystemSchedule {
    /// Create a new empty schedule.
    pub fn new() -> Self {
        Self { phases: vec![] }
    }

    /// Register a system with the given name and config.
    ///
    /// Systems run in registration order. A system joins the last phase when
    /// it is of the same kind (sequential, or parallel with the same phase
    /// name), else starts a new phase: never an earlier phase, which would
    /// run it ahead of systems registered before it. Returns the system's
    /// index in the whole schedule.
    pub fn register(
        &mut self,
        name: impl Into<String>,
        system: Box<dyn TickSystem>,
        config: SystemConfig,
    ) -> usize {
        let index = self.phases.iter().map(|p| p.systems().len()).sum();
        let parallel = config
            .parallelizable
            .then(|| config.phase.clone())
            .flatten();
        let registered = RegisteredSystem {
            name: name.into(),
            system,
            config,
        };
        match (self.phases.last_mut(), parallel) {
            (Some(SystemPhase::Sequential(v)), None) => v.push(registered),
            (Some(SystemPhase::Parallel(v)), Some(phase))
                if v.first().and_then(|r| r.config.phase.as_deref()) == Some(phase.as_str()) =>
            {
                v.push(registered)
            }
            (_, None) => self.phases.push(SystemPhase::Sequential(vec![registered])),
            (_, Some(_)) => self.phases.push(SystemPhase::Parallel(vec![registered])),
        }
        index
    }

    /// Every system's name, in run order.
    #[cfg(test)]
    fn names(&self) -> impl Iterator<Item = &str> {
        self.phases
            .iter()
            .flat_map(|p| p.systems())
            .map(|s| s.name.as_str())
    }

    /// Execute all systems in order, respecting run conditions.
    pub fn run_all(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        for phase in &mut self.phases {
            match phase {
                SystemPhase::Sequential(systems) => {
                    for sys in systems {
                        if Self::should_run(sys, tick) {
                            sys.system.run(world, grids, tick, input_buffer);
                        }
                    }
                }
                SystemPhase::Parallel(systems) => {
                    // Phase 1: run sequentially but flagged for future parallelism
                    for sys in systems {
                        if Self::should_run(sys, tick) {
                            sys.system.run(world, grids, tick, input_buffer);
                        }
                    }
                }
            }
        }
    }

    /// Whether a system runs on `tick` (the tick count before this tick).
    ///
    /// `FixedInterval(n)` runs on the n-th tick, the 2n-th and so on:
    /// whenever `tick + 1` is a multiple of `n`. It is read from the tick
    /// count alone, never from a counter of its own, so a loaded game keeps
    /// the same rhythm as one that never stopped (the tick count is saved).
    /// `n` of 0 runs every tick.
    fn should_run(sys: &RegisteredSystem, tick: u64) -> bool {
        match sys.config.run_condition {
            RunCondition::EveryTick => true,
            RunCondition::FixedInterval(n) => (tick + 1).is_multiple_of(n.max(1)),
            RunCondition::EventDriven => false, // Reserved for future
        }
    }
}

impl Default for SystemSchedule {
    fn default() -> Self {
        Self::new()
    }
}

/// The fixed-order system schedule every engine runs.
pub(crate) fn default_schedule() -> SystemSchedule {
    let mut schedule = SystemSchedule::new();
    // Register systems in order: Face -> PlaceSite -> CancelSite -> Movement ->
    // Interact -> Board -> Dock -> Flight -> Work -> Power -> Atmosphere ->
    // Light -> Item -> CrewPlan -> CrewMove -> Fall. The order is part of
    // determinism.
    schedule.register("face", Box::new(FaceSystem), SystemConfig::default());
    schedule.register(
        "place_site",
        Box::new(PlaceSiteSystem),
        SystemConfig::default(),
    );
    schedule.register(
        "cancel_site",
        Box::new(CancelSiteSystem),
        SystemConfig::default(),
    );
    schedule.register(
        "movement",
        Box::new(MovementSystem),
        SystemConfig::default(),
    );
    schedule.register(
        "interact",
        Box::new(InteractSystem),
        SystemConfig::default(),
    );
    // Debug boarding (F7) runs right after movement, before work.
    schedule.register("board", Box::new(BoardSystem), SystemConfig::default());
    // Dock and Undock, then every docked grid's transform from its root.
    schedule.register("dock", Box::new(DockSystem), SystemConfig::default());
    // Helm controls and flight: moves flown grids, then rebuilds docked
    // transforms again.
    schedule.register("flight", Box::new(FlightSystem), SystemConfig::default());
    schedule.register("work", Box::new(WorkSystem), SystemConfig::default());
    schedule.register(
        "power",
        Box::new(PowerSystem::new()),
        SystemConfig::default(),
    );
    // Atmosphere runs after power, on a configurable interval (default every tick).
    schedule.register(
        "atmosphere",
        Box::new(AtmosphereSystem::new()),
        SystemConfig {
            run_condition: RunCondition::FixedInterval(ATMOS_TICK_INTERVAL),
            ..Default::default()
        },
    );
    // Lighting runs after power and atmosphere. It caches the derived
    // light map and recomputes only when its inputs change.
    schedule.register(
        "light",
        Box::new(LightSystem::new()),
        SystemConfig::default(),
    );
    schedule.register("item", Box::new(ItemSystem), SystemConfig::default());
    schedule.register(
        "crew_plan",
        Box::new(CrewPlanSystem),
        SystemConfig::default(),
    );
    schedule.register(
        "crew_move",
        Box::new(CrewMoveSystem),
        SystemConfig::default(),
    );
    // Falling runs last, so whatever ends the tick over a hole drops.
    schedule.register("fall", Box::new(FallSystem), SystemConfig::default());
    schedule
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::test_support::*;

    /// Records the ticks it runs on.
    struct Recorder(std::sync::Arc<std::sync::Mutex<Vec<u64>>>);

    impl TickSystem for Recorder {
        fn run(
            &mut self,
            _world: &mut World,
            _grids: &mut Grids,
            tick: u64,
            _input_buffer: &mut VecDeque<PlayerCommand>,
        ) {
            self.0.lock().unwrap().push(tick);
        }
    }

    /// The ticks in `ticks` a `FixedInterval(n)` system runs on, in a
    /// schedule made fresh at the first of them (as a load makes one).
    fn interval_runs(n: u64, ticks: std::ops::Range<u64>) -> Vec<u64> {
        let runs = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut schedule = SystemSchedule::new();
        schedule.register(
            "recorder",
            Box::new(Recorder(runs.clone())),
            SystemConfig {
                run_condition: RunCondition::FixedInterval(n),
                parallelizable: false,
                phase: None,
            },
        );
        let (mut world, mut grids, mut input) = (World::new(), Grids::new(), VecDeque::new());
        for tick in ticks {
            schedule.run_all(&mut world, &mut grids, tick, &mut input);
        }
        let ticks = runs.lock().unwrap().clone();
        ticks
    }

    #[test]
    fn a_parallel_system_never_runs_ahead_of_earlier_ones() {
        let parallel = || SystemConfig {
            parallelizable: true,
            phase: Some("p".into()),
            ..SystemConfig::default()
        };
        let mut schedule = SystemSchedule::new();
        let runs = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut add =
            |name: &str, config| schedule.register(name, Box::new(Recorder(runs.clone())), config);
        let indices = [
            add("a", SystemConfig::default()),
            add("b", parallel()),
            add("c", parallel()),
            add("d", SystemConfig::default()),
            add("e", parallel()),
        ];
        assert_eq!(indices, [0, 1, 2, 3, 4], "indices count the whole schedule");
        assert_eq!(
            schedule.names().collect::<Vec<_>>(),
            ["a", "b", "c", "d", "e"],
            "e joins no earlier phase"
        );
    }

    #[test]
    fn a_fixed_interval_runs_every_nth_tick() {
        assert_eq!(interval_runs(3, 0..9), vec![2, 5, 8]);
        assert_eq!(interval_runs(1, 0..3), vec![0, 1, 2]);
    }

    #[test]
    fn a_fixed_interval_keeps_its_rhythm_after_a_load() {
        // A schedule made at tick 4, as after loading a save from tick 4,
        // runs on the same ticks as one that never stopped.
        let continuous = interval_runs(3, 0..12);
        let reloaded = interval_runs(3, 4..12);
        let after: Vec<u64> = continuous.into_iter().filter(|&t| t >= 4).collect();
        assert_eq!(reloaded, after);
    }

    #[test]
    fn dynamic_system_registration() {
        let mut engine = GameEngine::new(TileMap::filled(10, 10, TileKind::Floor));

        struct CustomSystem;
        impl TickSystem for CustomSystem {
            fn run(
                &mut self,
                _world: &mut World,
                _grids: &mut Grids,
                _tick: u64,
                _input_buffer: &mut VecDeque<PlayerCommand>,
            ) {
            }
        }
        let idx = engine.register_system(
            "custom_test",
            Box::new(CustomSystem),
            SystemConfig::default(),
        );

        assert!(idx >= 4);

        engine.tick();
        assert_eq!(engine.tick_count(), 1);
    }

    #[test]
    fn fixed_interval_run_condition() {
        let mut engine = GameEngine::new(TileMap::filled(10, 10, TileKind::Floor));
        let player = setup_test_room(&mut engine.ecs);
        engine.set_player(player);

        struct CounterSystem;
        impl TickSystem for CounterSystem {
            fn run(
                &mut self,
                _world: &mut World,
                _grids: &mut Grids,
                _tick: u64,
                _input_buffer: &mut VecDeque<PlayerCommand>,
            ) {
            }
        }
        engine.register_system(
            "counter",
            Box::new(CounterSystem),
            SystemConfig {
                run_condition: RunCondition::FixedInterval(3),
                parallelizable: false,
                phase: None,
            },
        );

        for _ in 0..5 {
            engine.tick();
        }
        assert_eq!(engine.tick_count(), 5);
    }
}
