//! Power simulation: reactors power machines through connected cables.
//! Cables are laid on the subfloor (`SubfloorKind::Cable` in a tile's
//! [`TileMap::laid`] set), under whatever tile stands over them, so a
//! cable runs under a floor plate as well as across bare subfloor.
//!
//! There are three cable layers, each its own network even where they lie
//! on the same tiles. A machine, reactor, battery, riser or dock port joins
//! the lowest layer beside it; the others only pass it by.
//!
//! Pure simulation logic: no rendering, no delta time. Operates on discrete
//! Tick steps. `PowerStatus` is a non-saved ECS resource rebuilt every tick.

use crate::game::world::{
    wall_of, FixtureKind, Heading, Position, SubfloorKind, TileKind, TileMap, TileState,
};

pub mod battery;
pub mod fault;
pub mod fuel;
mod tiles;

pub use tiles::TileNetworks;

use crate::game::defs::{BatteryDef, Stat, StatOverrides};
use crate::game::grid::Grids;
use battery::Banks;

// Power numbers (each machine's and lamp's draw, each reactor's output)
// come from the game's definitions (`crate::game::defs`) and per-instance
// overrides: the power system passes them in.

/// A power source (a reactor) on one level: its anchor tile, its footprint
/// size (see [`crate::game::objects`]) and its output. A cable beside any
/// tile of its footprint takes its power.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Producer {
    /// The tile it stands on (its footprint's bottom-left).
    pub at: Position,
    /// Its footprint `(w, h)`: right of and up from `at`.
    pub size: (u8, u8),
    /// The power it puts out.
    pub output: u32,
}

impl Producer {
    /// A one-tile producer.
    pub fn single(at: Position, output: u32) -> Self {
        Producer {
            at,
            size: (1, 1),
            output,
        }
    }

    /// Every `(x, y)` of its footprint, row by row from `at` up.
    pub fn tiles(&self) -> impl Iterator<Item = (u16, u16)> + '_ {
        let (w, h) = (u16::from(self.size.0.max(1)), u16::from(self.size.1.max(1)));
        (0..h)
            .filter_map(move |dy| self.at.y.checked_sub(dy))
            .flat_map(move |y| (0..w).filter_map(move |dx| Some((self.at.x.checked_add(dx)?, y))))
    }
}

/// One side of the grid: (dy, dx).
const NEIGHBORS: [(i16, i16); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];

/// A power network: the set of cable tiles reachable from one another through
/// 4-side adjacency, plus the machines/producers touching them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NetworkPower {
    /// Which of all networks it is: the same on every level and grid it
    /// reaches, and another's never. Good for one tick.
    pub group: usize,
    /// Sum of the power output of connected producers.
    pub supply: u32,
    /// `MACHINE_DRAW × (number of connected machines that are on)`.
    pub demand: u32,
    /// Total connected machines, on or off. Lamps are consumers but not
    /// machines, as in `powered_machines`.
    pub machines: u16,
    /// Connected machines that are on and receiving power this tick.
    pub powered_machines: u16,
    /// What its batteries hold after this tick ([`battery`]).
    pub stored: u32,
    /// The most its batteries hold; 0 with none.
    pub storage: u32,
    /// What its batteries could give in the next tick.
    pub ready: u32,
    /// What its batteries took this tick, or below 0 what they gave.
    pub flow: i64,
}

impl NetworkPower {
    /// How much of its supply is drawn, in thousandths (0 to 1000): 0 when
    /// it supplies nothing, 1000 while its batteries make up the rest.
    pub fn load_permille(&self) -> u16 {
        self.load_with(0)
    }

    /// [`Self::load_permille`], with what its batteries fill up on counted
    /// too: how hard its reactors work.
    pub fn strain_permille(&self) -> u16 {
        self.load_with(self.flow.max(0) as u64)
    }

    fn load_with(&self, more: u64) -> u16 {
        if self.supply == 0 && self.flow >= 0 {
            return 0;
        }
        ((u64::from(self.demand) + more) * 1000 / u64::from(self.supply.max(1))).min(1000) as u16
    }
}

/// The network of the tile `at`, if it is on one.
pub fn network_at(grids: &Grids, at: Position) -> Option<&NetworkPower> {
    let power = &grids.get(at.grid)?.level(at.z)?.power;
    power.networks.get(power.tiles.network_of(at.x, at.y)?)
}

/// Per-tick power result: rebuilt every tick, not saved or hashed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PowerStatus {
    /// Networks sorted by their smallest (y, x) cable tile.
    pub networks: Vec<NetworkPower>,
    /// Machine tiles that have power this tick.
    pub powered: Vec<(u16, u16)>,
    /// Wall fixtures that have power this tick, by where they hang
    /// (`crate::game::world::FixtureAt`), sorted.
    pub powered_fixtures: Vec<(u16, u16, Heading)>,
    /// The network of each tile that has one, numbered as in `networks`.
    /// Found with the networks and shared with the power system's cache,
    /// so ticks that change no network only clone a pointer.
    pub tiles: std::sync::Arc<TileNetworks>,
}

impl PowerStatus {
    /// Note a powered consumer: a tile, or a fixture when `wall` is set.
    fn record(&mut self, x: u16, y: u16, wall: Option<Heading>) {
        match wall {
            Some(wall) => self.powered_fixtures.push((x, y, wall)),
            None => self.powered.push((x, y)),
        }
    }

    /// Sort the powered lists, for binary searches and stable results.
    fn sort(&mut self) {
        self.powered.sort();
        self.powered_fixtures.sort();
    }

    /// Whether the fixture hanging at `(x, y, wall)` has power.
    pub fn fixture_powered(&self, x: u16, y: u16, wall: Heading) -> bool {
        self.powered_fixtures.binary_search(&(x, y, wall)).is_ok()
    }

    pub fn new() -> Self {
        Self {
            networks: Vec::new(),
            powered: Vec::new(),
            powered_fixtures: Vec::new(),
            tiles: Default::default(),
        }
    }
}

/// A cable: its tile and its layer.
type Cable = (u16, u16, u8);

/// The tiles beside `(x, y)`, on the map or past its far edges.
fn beside((x, y): (u16, u16)) -> impl Iterator<Item = (u16, u16)> {
    NEIGHBORS
        .into_iter()
        .filter_map(move |(dy, dx)| Some((x.checked_add_signed(dx)?, y.checked_add_signed(dy)?)))
}

/// Of `(layer, network)` pairs, the networks of the lowest layer, each once.
fn lowest(all: impl Iterator<Item = (u8, usize)>) -> Vec<usize> {
    let mut found: Vec<usize> = Vec::new();
    let mut lowest = u8::MAX;
    for (layer, net) in all {
        if layer < lowest {
            lowest = layer;
            found.clear();
        }
        if layer == lowest && !found.contains(&net) {
            found.push(net);
        }
    }
    found
}

/// The cables of a level in networks: those of one layer that reach each
/// other side by side.
struct CableNets {
    /// The network of each cable.
    net_of: std::collections::HashMap<Cable, usize>,
    /// Each network's cables; none is empty.
    nets: Vec<Vec<Cable>>,
}

impl CableNets {
    /// The networks of `cells`, in order of each one's first cable there.
    fn of(cells: &[Cable]) -> Self {
        let mut unseen: std::collections::HashSet<Cable> = cells.iter().copied().collect();
        let mut net_of = std::collections::HashMap::with_capacity(cells.len());
        let mut nets = Vec::new();
        for &cell in cells {
            if !unseen.remove(&cell) {
                continue;
            }
            let mut net = vec![cell];
            let mut done = 0;
            while let Some(&(x, y, layer)) = net.get(done) {
                done += 1;
                net_of.insert((x, y, layer), nets.len());
                let near = beside((x, y)).map(|(x, y)| (x, y, layer));
                net.extend(near.filter(|c| unseen.remove(c)));
            }
            nets.push(net);
        }
        Self { net_of, nets }
    }

    /// The networks with a cable on any of `tiles`, of the lowest layer
    /// there is one of: what a machine there takes power from. Cables of
    /// the other layers only pass it by.
    fn first_layer(&self, tiles: impl Iterator<Item = (u16, u16)>) -> Vec<usize> {
        let layers = SubfloorKind::ALL.into_iter();
        let layers: Vec<u8> = layers.filter_map(SubfloorKind::power_layer).collect();
        lowest(tiles.flat_map(|(x, y)| {
            let nets = layers.iter();
            nets.filter_map(move |&layer| Some((layer, *self.net_of.get(&(x, y, layer))?)))
                .collect::<Vec<_>>()
        }))
    }
}

/// Find the power networks of one grid: cables flood-filled into networks,
/// networks bridged by a consumer or producer touching more than one merged,
/// and each network's producers and consumers.
///
/// `producers` are the grid's power sources with their output; `draw_of`
/// gives the draw of the machine or lamp at `(x, y)` of kind `kind`, and
/// `fixture_draw` the draw of a wall fixture of a kind. A wall fixture
/// joins the networks of the cables beside its wall or the tile in front,
/// or lying on that tile; a mining module, or a turret outside, also joins
/// those in or beside the hull tile it is fixed to.
pub fn grid_networks(
    tile_map: &TileMap,
    producers: &[Producer],
    draw_of: impl Fn(u16, u16, TileKind) -> u32,
    fixture_draw: impl Fn(FixtureKind) -> u32,
) -> GridNetworks {
    let width = tile_map.width();
    let height = tile_map.height();

    // --- Single pass: collect cable, machine, and lamp tiles ---
    let mut cable_cells: Vec<Cable> = Vec::new();
    let mut machine_cells: Vec<(u16, u16, TileKind, bool)> = Vec::new(); // (x, y, kind, on)
    let mut lamp_cells: Vec<(u16, u16)> = Vec::new();
    let mut battery_cells: Vec<(u16, u16)> = Vec::new();
    let (tiles, states) = tile_map.cells();
    let laid = tile_map.laid_cells();
    for y in 0..height {
        let row = y as usize * width as usize;
        for x in 0..width {
            let idx = row + x as usize;
            if !laid[idx].is_empty() {
                let layers = laid[idx].kinds().filter_map(SubfloorKind::power_layer);
                cable_cells.extend(layers.map(|layer| (x, y, layer)));
            }
            match tiles[idx] {
                kind if kind.is_machine() => {
                    let on = match states[idx] {
                        Some(TileState::Machine { on }) => on,
                        _ => true, // a machine with no state counts as on
                    };
                    machine_cells.push((x, y, kind, on));
                }
                TileKind::Lamp => lamp_cells.push((x, y)),
                TileKind::Battery => battery_cells.push((x, y)),
                _ => {}
            }
        }
    }

    let cables = CableNets::of(&cable_cells);

    // --- Determine which networks each consumer (machine or lamp) touches ---
    // For each consumer, find adjacent cable nets. Merge all touched nets.
    let num_nets = cables.nets.len();
    // union-find over networks (for merging when a consumer bridges multiple)
    let mut parent: Vec<usize> = (0..num_nets).collect();
    fn find(parent: &mut [usize], mut x: usize) -> usize {
        while parent[x] != x {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        x
    }
    fn union(parent: &mut [usize], a: usize, b: usize) {
        let ra = find(parent, a);
        let rb = find(parent, b);
        if ra != rb {
            parent[rb] = ra;
        }
    }

    // Build the consumer list and each consumer's touched nets. Machines and
    // lamps that are not next to any cable are not connected to a network.
    let mut consumers: Vec<Consumer> = Vec::new();
    let mut consumer_touched: Vec<Vec<usize>> = Vec::new();
    for (mx, my, kind, on) in machine_cells {
        // Outside the hull it is fixed to, its power comes through that.
        let hull = crate::game::construction::hangs_outside(tile_map, mx, my)
            .then(|| crate::game::mining::hull_behind(tile_map, (mx, my)))
            .flatten();
        let through = hull.into_iter().flat_map(|at| beside(at).chain([at]));
        let touched = cables.first_layer(beside((mx, my)).chain(through));
        if touched.is_empty() {
            continue;
        }
        consumers.push(Consumer {
            x: mx,
            y: my,
            draw: draw_of(mx, my, kind),
            on,
            machine: true,
            wall: None,
        });
        consumer_touched.push(touched);
    }
    for (lx, ly) in lamp_cells {
        let touched = cables.first_layer(beside((lx, ly)));
        if touched.is_empty() {
            continue;
        }
        consumers.push(Consumer {
            x: lx,
            y: ly,
            draw: draw_of(lx, ly, TileKind::Lamp),
            on: true, // a lamp is always on
            machine: false,
            wall: None,
        });
        consumer_touched.push(touched);
    }
    for (&at, fixture) in tile_map.fixtures() {
        let (fx, fy, wall) = at;
        let behind = wall_of(at).into_iter().flat_map(beside);
        let touched = cables.first_layer(beside((fx, fy)).chain(behind).chain([(fx, fy)]));
        if touched.is_empty() {
            continue;
        }
        consumers.push(Consumer {
            x: fx,
            y: fy,
            draw: fixture_draw(fixture.kind),
            on: fixture.on,
            machine: false,
            wall: Some(wall),
        });
        consumer_touched.push(touched);
    }

    // Batteries join what they touch as machines do.
    let batteries: Vec<((u16, u16), Vec<usize>)> = battery_cells
        .into_iter()
        .map(|(x, y)| {
            let touched = cables.first_layer(beside((x, y)));
            ((x, y), touched)
        })
        .collect();

    // Merge all nets touched by the same consumer or battery into one
    // network.
    let battery_touched = batteries.iter().map(|(_, touched)| touched);
    for touched in consumer_touched.iter().chain(battery_touched) {
        for &n in touched {
            for &m in touched {
                union(&mut parent, n, m);
            }
        }
    }

    // Producers (reactors) positions
    let mut producer_touched: Vec<Vec<usize>> = vec![Vec::new(); producers.len()];
    for (pi, producer) in producers.iter().enumerate() {
        let touched = cables.first_layer(producer.tiles().flat_map(beside));
        for &n in &touched {
            for &m in &touched {
                union(&mut parent, n, m);
            }
        }
        producer_touched[pi] = touched;
    }

    // Group networks by their union-find root.
    let mut root_to_net: std::collections::BTreeMap<usize, Vec<usize>> =
        std::collections::BTreeMap::new();
    for net_id in 0..num_nets {
        let root = find(&mut parent, net_id);
        root_to_net.entry(root).or_default().push(net_id);
    }

    // One `Network` per merged group, in order of its smallest (y, x) cable.
    let mut nets: Vec<Network> = Vec::new();
    for (_root, net_ids) in root_to_net {
        // What joins two of them does so on one layer.
        let layer = cables.nets[net_ids[0]][0].2;
        let mut on: Vec<(u16, u16)> = Vec::new();
        for &nid in &net_ids {
            on.extend(cables.nets[nid].iter().map(|&(x, y, _)| (x, y)));
        }
        on.sort_by_key(|&(x, y)| (y, x));

        let mut members: Vec<Consumer> = consumer_touched
            .iter()
            .enumerate()
            .filter(|(_, touched)| net_ids.iter().any(|nid| touched.contains(nid)))
            .map(|(ci, _)| consumers[ci])
            .collect();
        // Engines first, so that a ship short of power can still fly.
        let is_engine = |c: &Consumer| tile_map.tile(c.x, c.y) == Some(TileKind::Engine);
        members.sort_by_key(|c| (!is_engine(c), c.y, c.x, c.wall));

        let supply = producer_touched
            .iter()
            .enumerate()
            .filter(|(_, touched)| net_ids.iter().any(|nid| touched.contains(nid)))
            .map(|(pi, _)| producers[pi].output)
            .sum();

        nets.push(Network {
            layer,
            cables: on,
            supply,
            consumers: members,
            batteries: batteries
                .iter()
                .filter(|(_, touched)| net_ids.iter().any(|nid| touched.contains(nid)))
                .map(|&(at, _)| at)
                .collect(),
        });
    }
    nets.sort_by_key(|n| (n.cables.first().map(|&(x, y)| (y, x)), n.layer));
    GridNetworks { nets }
}

/// A powered load: a machine (when on) or a lamp (always on), each drawing
/// its own amount per tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Consumer {
    /// Tile column.
    pub x: u16,
    /// Tile row.
    pub y: u16,
    /// Power drawn per tick when on.
    pub draw: u32,
    /// Whether it is on.
    pub on: bool,
    /// A machine (counted in `powered_machines` when powered), not a lamp.
    pub machine: bool,
    /// For a wall fixture, the side of its tile its wall is on; `None` for
    /// a tile (a machine or a lamp).
    pub wall: Option<Heading>,
}

/// One power network of a grid, before power is shared out: its cables,
/// what feeds it and what it feeds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    /// The cable layer it runs on (1 to 3).
    pub layer: u8,
    /// Cable tiles, in (y, x) order.
    pub cables: Vec<(u16, u16)>,
    /// Sum of the connected producers' output.
    pub supply: u32,
    /// Connected machines and lamps: the engines, then the others, each in
    /// (y, x) order.
    pub consumers: Vec<Consumer>,
    /// Connected battery tiles, in (y, x) order.
    pub batteries: Vec<(u16, u16)>,
}

/// A grid's power networks, in order of each one's smallest (y, x) cable.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GridNetworks {
    /// The networks.
    pub nets: Vec<Network>,
}

impl GridNetworks {
    /// Every network a connector at tile `(x, y)` joins: each one with a
    /// cable on one of its four sides, of the lowest layer there is one of,
    /// in network order. A connector beside two networks joins both, as a
    /// machine bridging them does.
    pub fn touching(&self, x: u16, y: u16) -> Vec<usize> {
        let near = |(cx, cy): (u16, u16)| cx.abs_diff(x) + cy.abs_diff(y) == 1;
        let beside = self.nets.iter().enumerate();
        let beside = beside.filter(|(_, n)| n.cables.iter().any(|&c| near(c)));
        lowest(beside.map(|(i, n)| (n.layer, i)))
    }
}

/// Joins for two connectors that link (a docked port pair, a riser pair):
/// every network beside the first, `(grid a, a_nets)`, with every network
/// beside the second, as `share_across` pairs. Nothing when either side
/// touches no network.
pub fn join_all(a: (usize, &[usize]), b: (usize, &[usize])) -> Vec<(NetRef, NetRef)> {
    let (Some(&first), true) = (a.1.first(), !b.1.is_empty()) else {
        return Vec::new();
    };
    let first = (a.0, first);
    a.1[1..]
        .iter()
        .map(|&n| (first, (a.0, n)))
        .chain(b.1.iter().map(|&n| (first, (b.0, n))))
        .collect()
}

/// A consumer that got power: `(part index, x, y, wall)`, `wall` for a
/// fixture (see [`Consumer`]).
type PoweredConsumer = (usize, u16, u16, Option<Heading>);

/// Share power out over one group of networks joined together: supply is
/// pooled, with what the group's batteries can give, and the consumers that
/// are on get power in order (grid, the engines first, then y, then x) while the running total
/// fits it. `charges` is what each battery holds.
///
/// Returns the group's totals, every powered consumer and what each battery
/// holds afterwards ([`battery::settle`]).
fn allocate(
    parts: &[&Network],
    banks: &[(BatteryDef, u32)],
) -> (NetworkPower, Vec<PoweredConsumer>, Vec<u32>) {
    let supply: u32 = parts.iter().map(|n| n.supply).sum();
    let ready: u32 = banks.iter().map(|&(d, c)| battery::can_give(d, c)).sum();
    let budget = supply.saturating_add(ready);
    let mut running: u32 = 0;
    let mut demand: u32 = 0;
    let mut machines: u16 = 0;
    let mut powered_machines: u16 = 0;
    let mut powered = Vec::new();
    for (part, net) in parts.iter().enumerate() {
        machines += net.consumers.iter().filter(|c| c.machine).count() as u16;
        for c in net.consumers.iter().filter(|c| c.on) {
            demand += c.draw;
            if running + c.draw <= budget {
                running += c.draw;
                if c.machine {
                    powered_machines += 1;
                }
                powered.push((part, c.x, c.y, c.wall));
            }
        }
    }
    let after = battery::settle(banks, supply, demand, running);
    let before: u64 = banks.iter().map(|&(_, c)| u64::from(c)).sum();
    let stored: u64 = after.iter().map(|&c| u64::from(c)).sum();
    let holds: u64 = banks.iter().map(|&(d, _)| u64::from(d.capacity)).sum();
    let left = banks.iter().zip(&after);
    let whole = |n: u64| u32::try_from(n).unwrap_or(u32::MAX);
    let totals = NetworkPower {
        group: 0,
        supply,
        demand,
        machines,
        powered_machines,
        stored: whole(stored),
        storage: whole(holds),
        ready: left.map(|(&(d, _), &c)| battery::can_give(d, c)).sum(),
        flow: stored as i64 - before as i64,
    };
    (totals, powered, after)
}

/// The power status of one grid on its own, any batteries left out.
pub fn status_of(networks: &GridNetworks) -> PowerStatus {
    let mut status = PowerStatus::new();
    for net in &networks.nets {
        let (totals, powered, _) = allocate(&[net], &[]);
        status.networks.push(totals);
        for (_, x, y, wall) in powered {
            status.record(x, y, wall);
        }
    }
    status.sort();
    status
}

/// What something draws that by its definition draws `base`, with `its` own
/// stats.
pub fn draw_of(its: Option<&StatOverrides>, base: u32) -> u32 {
    let base = StatOverrides::u32_or(its, Stat::PowerDraw, base);
    StatOverrides::scaled(its, Stat::PowerDrawMult, base)
}

/// What something puts out that by its definition puts out `base`, with
/// `its` own stats.
pub fn output_of(its: Option<&StatOverrides>, base: u32) -> u32 {
    let base = StatOverrides::u32_or(its, Stat::PowerOutput, base);
    StatOverrides::scaled(its, Stat::PowerOutputMult, base)
}

/// The layers of the kinds of cable ([`SubfloorKind`]).
const CABLE_LAYERS: [u8; 3] = [1, 2, 3];

/// The network of the producer of `kind` at `at`, running or not: one that puts
/// out nothing is on none by [`network_at`], so the cables beside it tell.
pub fn network_of_producer<'a>(
    defs: &crate::game::defs::Defs,
    grids: &'a Grids,
    kind: u16,
    at: Position,
) -> Option<&'a NetworkPower> {
    if let Some(network) = network_at(grids, at) {
        return Some(network);
    }
    let power = &grids.get(at.grid)?.level(at.z)?.power;
    let tiles = crate::game::objects::footprint(defs, kind, at).into_iter();
    let beside = tiles.flat_map(|p| Heading::ALL.map(|h| p.faced(h)));
    let network = beside.flatten().find_map(|(x, y)| {
        CABLE_LAYERS
            .iter()
            .find_map(|&layer| power.tiles.cable_network(x, y, layer))
    });
    power.networks.get(network?)
}

/// Computes `PowerStatus` for the given tile map.
///
/// A machine tile, or a producer's `Position` tile, is connected to a network
/// when one of its 4 side neighbors is a cable of that network. A machine or
/// producer touching more than one cable network bridges them into one.
///
/// Uses the built-in definitions and no overrides: for tests and tools. The
/// power system uses the game's own definitions and overrides.
pub fn compute_power_status(tile_map: &TileMap, decorations: &[(Position, u16)]) -> PowerStatus {
    status_with(crate::game::defs::Defs::builtin(), tile_map, decorations)
}

/// [`compute_power_status`] by `defs`.
fn status_with(
    defs: &crate::game::defs::Defs,
    tile_map: &TileMap,
    decorations: &[(Position, u16)],
) -> PowerStatus {
    let producers: Vec<Producer> = decorations
        .iter()
        .map(|(p, kind)| Producer {
            at: *p,
            size: crate::game::objects::size(defs, *kind),
            output: defs.power_output(*kind),
        })
        .collect();
    status_of(&grid_networks(
        tile_map,
        &producers,
        |_, _, kind| defs.tile(kind).power_draw,
        |kind| defs.fixture(kind).power_draw,
    ))
}

/// Every cable riser on `tile_map`, row-major.
pub fn risers(tile_map: &TileMap) -> Vec<(u16, u16)> {
    let width = usize::from(tile_map.width());
    let (tiles, _) = tile_map.cells();
    tiles
        .iter()
        .enumerate()
        .filter(|(_, kind)| **kind == TileKind::CableRiser)
        .map(|(i, _)| ((i % width) as u16, (i / width) as u16))
        .collect()
}

/// A network of one grid in [`share_across`]: `(grid index, network index)`.
pub type NetRef = (usize, usize);

/// What [`share_across`] works out.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Shared {
    /// Each grid's status.
    pub statuses: Vec<PowerStatus>,
    /// The batteries whose charge changes: `(grid index, tile, charge)`.
    pub charges: Vec<(usize, (u16, u16), u32)>,
}

/// Power for several grids whose networks may be joined across docks.
///
/// `grids` lists each grid's networks; `joins` pairs networks
/// `(grid index, network index)` that a dock connects. Joined networks pool
/// their supply and share it in grid order, then (y, x). Each grid's status
/// lists its own networks in order, a joined one with the whole group's
/// totals. `banks` is what the grids' batteries hold.
pub fn share_across(grids: &[&GridNetworks], joins: &[(NetRef, NetRef)], banks: &Banks) -> Shared {
    // Union-find over every (grid, network), numbered grid by grid: grid
    // `g`'s networks start at `starts[g]`.
    let mut ids: Vec<(usize, usize)> = Vec::new();
    let mut starts: Vec<usize> = Vec::with_capacity(grids.len());
    for (g, nets) in grids.iter().enumerate() {
        starts.push(ids.len());
        ids.extend((0..nets.nets.len()).map(|n| (g, n)));
    }
    let index = |(g, n): (usize, usize)| {
        let nets = grids.get(g)?;
        (n < nets.nets.len()).then(|| starts[g] + n)
    };
    let mut parent: Vec<usize> = (0..ids.len()).collect();
    fn find(parent: &mut [usize], mut x: usize) -> usize {
        while parent[x] != x {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        x
    }
    for &(a, b) in joins {
        if let (Some(a), Some(b)) = (index(a), index(b)) {
            let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
            if ra != rb {
                parent[ra.max(rb)] = ra.min(rb);
            }
        }
    }

    // Each group's members, in index order, by root (one pass).
    let roots: Vec<usize> = (0..ids.len()).map(|i| find(&mut parent, i)).collect();
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); ids.len()];
    for (i, &root) in roots.iter().enumerate() {
        members[root].push(i);
    }

    let mut charges = Vec::new();
    let mut out: Vec<PowerStatus> = grids.iter().map(|_| PowerStatus::new()).collect();
    // Allocate each group once, in order of its first member; remember its
    // totals for every member.
    let mut group_totals: Vec<Option<NetworkPower>> = vec![None; ids.len()];
    for &root in &roots {
        if group_totals[root].is_some() {
            continue;
        }
        let group = &members[root];
        let parts: Vec<&Network> = group
            .iter()
            .map(|&j| &grids[ids[j].0].nets[ids[j].1])
            .collect();
        // The group's batteries, `(grid, tile)`, and what each holds.
        let cells: Vec<(usize, (u16, u16))> = group
            .iter()
            .zip(&parts)
            .flat_map(|(&j, net)| net.batteries.iter().map(move |&at| (j, at)))
            .map(|(j, at)| (ids[j].0, at))
            .collect();
        let held: Vec<(BatteryDef, u32)> = cells
            .iter()
            .map(|&(g, at)| {
                let charge = banks.charges.get(g).and_then(|c| c.get(&at)).copied();
                (banks.def_of(g, at), charge.unwrap_or_default())
            })
            .collect();
        let (mut totals, powered, after) = allocate(&parts, &held);
        let before = held.iter().map(|(_, charge)| charge);
        let changed = cells.iter().zip(before.zip(&after));
        charges.extend(
            changed
                .filter(|(_, (was, now))| was != now)
                .map(|(&(g, at), (_, &now))| (g, at, now)),
        );
        for (part, x, y, wall) in powered {
            out[ids[group[part]].0].record(x, y, wall);
        }
        totals.group = root;
        group_totals[root] = Some(totals);
    }
    for (&(g, _), &root) in ids.iter().zip(&roots) {
        if let Some(totals) = &group_totals[root] {
            out[g].networks.push(totals.clone());
        }
    }
    for status in &mut out {
        status.sort();
    }
    Shared {
        statuses: out,
        charges,
    }
}

#[cfg(test)]
mod tests;
