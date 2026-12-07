//! Power simulation: reactors power machines through connected cables.
//!
//! Pure simulation logic: no rendering, no delta time. Operates on discrete
//! Tick steps. `PowerStatus` is a non-saved ECS resource rebuilt every tick.

use crate::game::world::{Position, TileKind, TileMap, TileState};

// Power numbers (each machine's and lamp's draw, each reactor's output)
// come from the game's definitions (`crate::game::defs`) and per-instance
// overrides: the power system passes them in.

/// One side of the grid: (dy, dx).
const NEIGHBORS: [(i16, i16); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];

/// A power network: the set of cable tiles reachable from one another through
/// 4-side adjacency, plus the machines/producers touching them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkPower {
    /// Sum of the power output of connected producers.
    pub supply: u32,
    /// `MACHINE_DRAW × (number of connected machines that are on)`.
    pub demand: u32,
    /// Total connected machines, on or off.
    pub machines: u16,
    /// Connected machines that are on and receiving power this tick.
    pub powered_machines: u16,
}

/// Per-tick power result: rebuilt every tick, not saved or hashed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PowerStatus {
    /// Networks sorted by their smallest (y, x) cable tile.
    pub networks: Vec<NetworkPower>,
    /// Machine tiles that have power this tick.
    pub powered: Vec<(u16, u16)>,
}

impl PowerStatus {
    pub fn new() -> Self {
        Self {
            networks: Vec::new(),
            powered: Vec::new(),
        }
    }
}

/// Find the power networks of one grid: cables flood-filled into networks,
/// networks bridged by a consumer or producer touching more than one merged,
/// and each network's producers and consumers.
///
/// `producers` are the grid's power sources with their output; `draw_of`
/// gives the draw of the machine or lamp at `(x, y)` of kind `kind`.
pub fn grid_networks(
    tile_map: &TileMap,
    producers: &[(Position, u32)],
    draw_of: impl Fn(u16, u16, TileKind) -> u32,
) -> GridNetworks {
    let width = tile_map.width();
    let height = tile_map.height();

    // --- Single pass: collect cable, machine, and lamp tiles ---
    let mut cable_cells: Vec<(u16, u16)> = Vec::new();
    let mut machine_cells: Vec<(u16, u16, bool)> = Vec::new(); // (x, y, on)
    let mut lamp_cells: Vec<(u16, u16)> = Vec::new();
    let (tiles, states) = tile_map.cells();
    for y in 0..height {
        let row = y as usize * width as usize;
        for x in 0..width {
            let idx = row + x as usize;
            match tiles[idx] {
                TileKind::Cable => cable_cells.push((x, y)),
                TileKind::Machine => {
                    let on = match states[idx] {
                        Some(TileState::Machine { on }) => on,
                        _ => true, // a machine with no state counts as on
                    };
                    machine_cells.push((x, y, on));
                }
                TileKind::Lamp => lamp_cells.push((x, y)),
                _ => {}
            }
        }
    }

    // Map each cable cell to its index for O(1) neighbor lookups.
    let mut cable_index: std::collections::HashMap<(u16, u16), usize> =
        std::collections::HashMap::with_capacity(cable_cells.len());
    for (i, &c) in cable_cells.iter().enumerate() {
        cable_index.insert(c, i);
    }

    // Flood-fill cables into networks.
    let mut cable_net: Vec<Option<usize>> = vec![None; cable_cells.len()];
    let mut networks: Vec<Vec<(u16, u16)>> = Vec::new();

    for (i, cell) in cable_cells.iter().enumerate() {
        if cable_net[i].is_some() {
            continue;
        }
        let net_id = networks.len();
        networks.push(Vec::new());
        let mut stack: Vec<(u16, u16)> = vec![*cell];
        cable_net[i] = Some(net_id);
        while let Some((cx, cy)) = stack.pop() {
            networks[net_id].push((cx, cy));
            for (dy, dx) in NEIGHBORS {
                let nx = cx as i32 + dx as i32;
                let ny = cy as i32 + dy as i32;
                let (nx, ny) = match (u16::try_from(nx).ok(), u16::try_from(ny).ok()) {
                    (Some(nx), Some(ny)) => (nx, ny),
                    _ => continue,
                };
                let Some(&j) = cable_index.get(&(nx, ny)) else {
                    continue;
                };
                if cable_net[j].is_some() {
                    continue;
                }
                cable_net[j] = Some(net_id);
                stack.push((nx, ny));
            }
        }
    }

    // --- Determine which networks each consumer (machine or lamp) touches ---
    // For each consumer, find adjacent cable nets. Merge all touched nets.
    let num_nets = networks.len();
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

    // Which cable networks a cell touches, via its 4 side neighbours.
    fn touched_nets(
        tile_map: &TileMap,
        cable_index: &std::collections::HashMap<(u16, u16), usize>,
        cable_net: &[Option<usize>],
        x: u16,
        y: u16,
    ) -> Vec<usize> {
        let mut touched: Vec<usize> = Vec::new();
        for (dy, dx) in NEIGHBORS {
            let nx = x as i32 + dx as i32;
            let ny = y as i32 + dy as i32;
            let (nx, ny) = match (u16::try_from(nx).ok(), u16::try_from(ny).ok()) {
                (Some(nx), Some(ny)) => (nx, ny),
                _ => continue,
            };
            if !tile_map.in_bounds(nx, ny) {
                continue;
            }
            if tile_map.tile(nx, ny) != Some(TileKind::Cable) {
                continue;
            }
            let Some(&j) = cable_index.get(&(nx, ny)) else {
                continue;
            };
            let net = cable_net[j].expect("cable cell has a network");
            if !touched.contains(&net) {
                touched.push(net);
            }
        }
        touched
    }

    // Build the consumer list and each consumer's touched nets. Machines and
    // lamps that are not next to any cable are not connected to a network.
    let mut consumers: Vec<Consumer> = Vec::new();
    let mut consumer_touched: Vec<Vec<usize>> = Vec::new();
    for (mx, my, on) in machine_cells {
        let touched = touched_nets(tile_map, &cable_index, &cable_net, mx, my);
        if touched.is_empty() {
            continue;
        }
        consumers.push(Consumer {
            x: mx,
            y: my,
            draw: draw_of(mx, my, TileKind::Machine),
            on,
            machine: true,
        });
        consumer_touched.push(touched);
    }
    for (lx, ly) in lamp_cells {
        let touched = touched_nets(tile_map, &cable_index, &cable_net, lx, ly);
        if touched.is_empty() {
            continue;
        }
        consumers.push(Consumer {
            x: lx,
            y: ly,
            draw: draw_of(lx, ly, TileKind::Lamp),
            on: true, // a lamp is always on
            machine: false,
        });
        consumer_touched.push(touched);
    }

    // Merge all nets touched by the same consumer into one network.
    for touched in &consumer_touched {
        for &n in touched {
            for &m in touched {
                union(&mut parent, n, m);
            }
        }
    }

    // Producers (reactors) positions
    let mut producer_touched: Vec<Vec<usize>> = vec![Vec::new(); producers.len()];
    for (pi, (pos, _output)) in producers.iter().enumerate() {
        let mut touched: Vec<usize> = Vec::new();
        for (dy, dx) in NEIGHBORS {
            let nx = pos.x as i32 + dx as i32;
            let ny = pos.y as i32 + dy as i32;
            let (nx, ny) = match (u16::try_from(nx).ok(), u16::try_from(ny).ok()) {
                (Some(nx), Some(ny)) => (nx, ny),
                _ => continue,
            };
            if !tile_map.in_bounds(nx, ny) {
                continue;
            }
            if tile_map.tile(nx, ny) != Some(TileKind::Cable) {
                continue;
            }
            let Some(&j) = cable_index.get(&(nx, ny)) else {
                continue;
            };
            let net = cable_net[j].expect("cable cell has a network");
            if !touched.contains(&net) {
                touched.push(net);
            }
        }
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
        let mut cables: Vec<(u16, u16)> = Vec::new();
        for &nid in &net_ids {
            cables.extend_from_slice(&networks[nid]);
        }
        cables.sort_by_key(|&(x, y)| (y, x));

        let mut members: Vec<Consumer> = consumer_touched
            .iter()
            .enumerate()
            .filter(|(_, touched)| net_ids.iter().any(|nid| touched.contains(nid)))
            .map(|(ci, _)| consumers[ci])
            .collect();
        members.sort_by_key(|c| (c.y, c.x));

        let supply = producer_touched
            .iter()
            .enumerate()
            .filter(|(_, touched)| net_ids.iter().any(|nid| touched.contains(nid)))
            .map(|(pi, _)| producers[pi].1)
            .sum();

        nets.push(Network {
            cables,
            supply,
            consumers: members,
        });
    }
    nets.sort_by_key(|n| n.cables.first().map(|&(x, y)| (y, x)));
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
}

/// One power network of a grid, before power is shared out: its cables,
/// what feeds it and what it feeds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    /// Cable tiles, in (y, x) order.
    pub cables: Vec<(u16, u16)>,
    /// Sum of the connected producers' output.
    pub supply: u32,
    /// Connected machines and lamps, in (y, x) order.
    pub consumers: Vec<Consumer>,
}

/// A grid's power networks, in order of each one's smallest (y, x) cable.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GridNetworks {
    /// The networks.
    pub nets: Vec<Network>,
}

impl GridNetworks {
    /// Every network a connector at tile `(x, y)` joins: each one with a
    /// cable on one of its four sides, in network order. A connector beside
    /// two networks joins both, as a machine bridging them does.
    pub fn touching(&self, x: u16, y: u16) -> Vec<usize> {
        let near = |(cx, cy): (u16, u16)| cx.abs_diff(x) + cy.abs_diff(y) == 1;
        self.nets
            .iter()
            .enumerate()
            .filter(|(_, n)| n.cables.iter().any(|&c| near(c)))
            .map(|(i, _)| i)
            .collect()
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

/// Share power out over one group of networks joined together: supply is
/// pooled, and the consumers that are on get power in order (grid, then
/// y, then x) while the running total fits the supply.
///
/// Returns the group's totals and every powered consumer as
/// `(part index, x, y)`.
fn allocate(parts: &[&Network]) -> (NetworkPower, Vec<(usize, u16, u16)>) {
    let supply: u32 = parts.iter().map(|n| n.supply).sum();
    let mut running: u32 = 0;
    let mut demand: u32 = 0;
    let mut machines: u16 = 0;
    let mut powered_machines: u16 = 0;
    let mut powered = Vec::new();
    for (part, net) in parts.iter().enumerate() {
        machines += net.consumers.len() as u16;
        for c in net.consumers.iter().filter(|c| c.on) {
            demand += c.draw;
            if running + c.draw <= supply {
                running += c.draw;
                if c.machine {
                    powered_machines += 1;
                }
                powered.push((part, c.x, c.y));
            }
        }
    }
    (
        NetworkPower {
            supply,
            demand,
            machines,
            powered_machines,
        },
        powered,
    )
}

/// The power status of one grid on its own.
pub fn status_of(networks: &GridNetworks) -> PowerStatus {
    let mut status = PowerStatus::new();
    for net in &networks.nets {
        let (totals, powered) = allocate(&[net]);
        status.networks.push(totals);
        status
            .powered
            .extend(powered.into_iter().map(|(_, x, y)| (x, y)));
    }
    status.powered.sort();
    status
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
    let defs = crate::game::defs::Defs::builtin();
    let producers: Vec<(Position, u32)> = decorations
        .iter()
        .map(|(p, kind)| (*p, defs.power_output(*kind)))
        .collect();
    status_of(&grid_networks(tile_map, &producers, |_, _, kind| {
        defs.tile(kind).power_draw
    }))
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

/// Power for several grids whose networks may be joined across docks.
///
/// `grids` lists each grid's networks; `joins` pairs networks
/// `(grid index, network index)` that a dock connects. Joined networks pool
/// their supply and share it in grid order, then (y, x). Each grid's status
/// lists its own networks in order, a joined one with the whole group's
/// totals.
pub fn share_across(grids: &[&GridNetworks], joins: &[(NetRef, NetRef)]) -> Vec<PowerStatus> {
    // Union-find over every (grid, network).
    let mut ids: Vec<(usize, usize)> = Vec::new();
    for (g, nets) in grids.iter().enumerate() {
        ids.extend((0..nets.nets.len()).map(|n| (g, n)));
    }
    let index = |key: (usize, usize)| ids.iter().position(|&k| k == key);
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

    let mut out: Vec<PowerStatus> = grids.iter().map(|_| PowerStatus::new()).collect();
    // Allocate each group once; remember its totals for every member.
    let mut group_totals: std::collections::BTreeMap<usize, NetworkPower> =
        std::collections::BTreeMap::new();
    for i in 0..ids.len() {
        let root = find(&mut parent, i);
        if group_totals.contains_key(&root) {
            continue;
        }
        let members: Vec<usize> = (0..ids.len())
            .filter(|&j| find(&mut parent, j) == root)
            .collect();
        let parts: Vec<&Network> = members
            .iter()
            .map(|&j| &grids[ids[j].0].nets[ids[j].1])
            .collect();
        let (totals, powered) = allocate(&parts);
        for (part, x, y) in powered {
            out[ids[members[part]].0].powered.push((x, y));
        }
        group_totals.insert(root, totals);
    }
    for (i, &(g, _)) in ids.iter().enumerate() {
        let root = find(&mut parent, i);
        out[g].networks.push(group_totals[&root].clone());
    }
    for status in &mut out {
        status.powered.sort();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::TileMap;

    fn make_map() -> TileMap {
        TileMap::filled(10, 10, TileKind::Floor)
    }

    #[test]
    fn reactor_and_cable_powers_two_machines() {
        let mut map = make_map();
        // reactor at (5,5) is a decoration; cable line from (5,6) to (5,8)
        // machines at (5,9) and (5,10)? out of bounds. Use smaller.
        let _ = map.set_tile(5, 5, TileKind::Floor); // reactor position tile
        for x in 5..=7 {
            let _ = map.set_tile(x, 6, TileKind::Cable);
        }
        let _ = map.set_tile(5, 7, TileKind::Machine);
        let _ = map.set_tile(7, 7, TileKind::Machine);
        let decorations = vec![(Position::primary(5, 5), 1)];
        let status = compute_power_status(&map, &decorations);
        assert_eq!(status.networks.len(), 1);
        assert_eq!(status.networks[0].supply, 20);
        assert_eq!(status.networks[0].demand, 16);
        assert_eq!(status.networks[0].machines, 2);
        assert_eq!(status.networks[0].powered_machines, 2);
        assert_eq!(status.powered, vec![(5, 7), (7, 7)]);
    }

    #[test]
    fn three_machines_first_two_powered() {
        let mut map = make_map();
        let _ = map.set_tile(5, 5, TileKind::Floor);
        for x in 5..=7 {
            let _ = map.set_tile(x, 6, TileKind::Cable);
        }
        let _ = map.set_tile(5, 7, TileKind::Machine);
        let _ = map.set_tile(6, 7, TileKind::Machine);
        let _ = map.set_tile(7, 7, TileKind::Machine);
        let decorations = vec![(Position::primary(5, 5), 1)];
        let status = compute_power_status(&map, &decorations);
        assert_eq!(status.networks[0].supply, 20);
        assert_eq!(status.networks[0].demand, 24);
        // (y,x) order: (7,5),(7,6),(7,7); first two powered
        assert_eq!(status.powered, vec![(5, 7), (6, 7)]);
        assert_eq!(status.networks[0].powered_machines, 2);
    }

    #[test]
    fn machine_not_connected_to_reactor_is_unpowered() {
        let mut map = make_map();
        let _ = map.set_tile(5, 5, TileKind::Floor);
        // cable network separate from reactor
        for x in 0..=2 {
            let _ = map.set_tile(x, 6, TileKind::Cable);
        }
        let _ = map.set_tile(0, 7, TileKind::Machine);
        let decorations = vec![(Position::primary(5, 5), 1)];
        let status = compute_power_status(&map, &decorations);
        // Only the cable network exists (the isolated reactor forms none);
        // supply 0, machine unpowered.
        assert_eq!(status.networks.len(), 1);
        let net0 = &status.networks[0];
        assert_eq!(net0.supply, 0);
        assert_eq!(net0.powered_machines, 0);
        assert!(status.powered.is_empty());
    }

    #[test]
    fn two_networks_only_reactor_network_powered() {
        let mut map = make_map();
        // reactor network
        let _ = map.set_tile(5, 5, TileKind::Floor);
        for x in 5..=6 {
            let _ = map.set_tile(x, 6, TileKind::Cable);
        }
        let _ = map.set_tile(5, 7, TileKind::Machine);
        // separate network with a machine
        for x in 0..=1 {
            let _ = map.set_tile(x, 6, TileKind::Cable);
        }
        let _ = map.set_tile(0, 7, TileKind::Machine);
        let decorations = vec![(Position::primary(5, 5), 1)];
        let status = compute_power_status(&map, &decorations);
        assert_eq!(status.networks.len(), 2);
        let powered_net = status
            .networks
            .iter()
            .find(|n| n.supply == 20)
            .expect("reactor network");
        assert_eq!(powered_net.powered_machines, 1);
        assert_eq!(status.powered, vec![(5, 7)]);
    }

    #[test]
    fn machine_touching_two_cable_lines_merges_networks() {
        let mut map = make_map();
        let _ = map.set_tile(5, 5, TileKind::Floor);
        // horizontal cable at y=6 x=4..6, vertical at x=6 y=6..8; machine at (6,6) bridges
        for x in 4..=6 {
            let _ = map.set_tile(x, 6, TileKind::Cable);
        }
        for y in 6..=8 {
            let _ = map.set_tile(6, y, TileKind::Cable);
        }
        let _ = map.set_tile(6, 6, TileKind::Machine);
        let _ = map.set_tile(6, 8, TileKind::Machine);
        let decorations = vec![(Position::primary(5, 5), 1)];
        let status = compute_power_status(&map, &decorations);
        assert_eq!(status.networks.len(), 1);
        assert_eq!(status.networks[0].machines, 2);
    }

    #[test]
    fn diagonal_cable_does_not_connect() {
        let mut map = make_map();
        let _ = map.set_tile(5, 5, TileKind::Floor);
        let _ = map.set_tile(6, 6, TileKind::Cable); // diagonal to reactor
        let decorations = vec![(Position::primary(5, 5), 1)];
        let status = compute_power_status(&map, &decorations);
        assert_eq!(status.networks.len(), 1);
        assert_eq!(status.networks[0].supply, 0);
        assert!(status.powered.is_empty());
    }

    #[test]
    fn machine_with_no_state_is_on() {
        let mut map = make_map();
        let _ = map.set_tile(5, 5, TileKind::Floor);
        for x in 5..=5 {
            let _ = map.set_tile(x, 6, TileKind::Cable);
        }
        let _ = map.set_tile(5, 7, TileKind::Machine);
        // no state set -> counts as on
        let decorations = vec![(Position::primary(5, 5), 1)];
        let status = compute_power_status(&map, &decorations);
        assert_eq!(status.powered, vec![(5, 7)]);
        assert_eq!(status.networks[0].demand, 8);
    }

    #[test]
    fn machine_off_is_unpowered_and_not_in_demand() {
        let mut map = make_map();
        let _ = map.set_tile(5, 5, TileKind::Floor);
        for x in 5..=5 {
            let _ = map.set_tile(x, 6, TileKind::Cable);
        }
        let _ = map.set_tile(5, 7, TileKind::Machine);
        let _ = map.set_state(5, 7, TileState::Machine { on: false });
        let decorations = vec![(Position::primary(5, 5), 1)];
        let status = compute_power_status(&map, &decorations);
        assert!(status.powered.is_empty());
        assert_eq!(status.networks[0].demand, 0);
        assert_eq!(status.networks[0].machines, 1);
    }

    #[test]
    fn switching_off_first_machine_powers_third() {
        let mut map = make_map();
        let _ = map.set_tile(5, 5, TileKind::Floor);
        for x in 5..=7 {
            let _ = map.set_tile(x, 6, TileKind::Cable);
        }
        let _ = map.set_tile(5, 7, TileKind::Machine);
        let _ = map.set_tile(6, 7, TileKind::Machine);
        let _ = map.set_tile(7, 7, TileKind::Machine);
        // switch off first machine (5,7)
        let _ = map.set_state(5, 7, TileState::Machine { on: false });
        let decorations = vec![(Position::primary(5, 5), 1)];
        let status = compute_power_status(&map, &decorations);
        // on machines in (y,x) order: (7,6),(7,7); supply 20 powers both
        assert_eq!(status.powered, vec![(6, 7), (7, 7)]);
        assert_eq!(status.networks[0].demand, 16);
    }

    #[test]
    fn draws_and_outputs_come_from_the_definitions() {
        let mut map = TileMap::filled(8, 3, TileKind::Floor);
        for x in 1..=5 {
            let _ = map.set_tile(x, 1, TileKind::Cable);
        }
        let _ = map.set_tile(2, 0, TileKind::Machine);
        let _ = map.set_tile(3, 0, TileKind::Lamp);
        let producers = [(Position::primary(1, 0), 7)];
        let status = status_of(&grid_networks(&map, &producers, |x, _, kind| match kind {
            TileKind::Machine => 5,
            _ => u32::from(x), // the lamp at x = 3 draws 3
        }));
        assert_eq!(status.networks[0].supply, 7);
        assert_eq!(status.networks[0].demand, 8);
        assert_eq!(status.networks[0].machines, 2);
        assert_eq!(
            status.networks[0].powered_machines, 1,
            "lamps are not machines"
        );
    }

    #[test]
    fn nine_lamps_and_one_machine_shed_in_yx_order() {
        let mut map = TileMap::filled(20, 20, TileKind::Floor);
        let _ = map.set_tile(5, 5, TileKind::Floor); // reactor position tile
                                                     // Cable line at y = 6 from x = 5 to x = 14.
        for x in 5..=14 {
            let _ = map.set_tile(x, 6, TileKind::Cable);
        }
        // Nine lamps at (5..=13, 7), all adjacent to the cable.
        for x in 5..=13 {
            let _ = map.set_tile(x, 7, TileKind::Lamp);
        }
        // One machine at (14, 7) - last in (y, x) order, so it is shed first.
        let _ = map.set_tile(14, 7, TileKind::Machine);
        let decorations = vec![(Position::primary(5, 5), 1)];
        let status = compute_power_status(&map, &decorations);
        assert_eq!(status.networks.len(), 1);
        assert_eq!(status.networks[0].supply, 20);
        // 9 lamps x 2 + 1 machine x 8 = 26.
        assert_eq!(status.networks[0].demand, 26);
        assert_eq!(status.networks[0].machines, 10);
        // All 9 lamps powered (running 18 <= 20), machine shed (18 + 8 > 20).
        let expected: Vec<(u16, u16)> = (5..=13).map(|x| (x, 7)).collect();
        assert_eq!(status.powered, expected);
        assert_eq!(status.networks[0].powered_machines, 0);
    }

    #[test]
    fn join_all_pairs_every_network_on_both_sides() {
        assert_eq!(
            join_all((0, &[1, 2]), (1, &[3])),
            vec![((0, 1), (0, 2)), ((0, 1), (1, 3))]
        );
        assert!(join_all((0, &[]), (1, &[3])).is_empty());
        assert!(join_all((0, &[1, 2]), (1, &[])).is_empty());
    }
}
