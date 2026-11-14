//! Power simulation: reactors power machines through connected cables.
//!
//! Pure simulation logic: no rendering, no delta time. Operates on discrete
//! Tick steps. `PowerStatus` is a non-saved ECS resource rebuilt every tick.

use crate::game::world::{Position, TileKind, TileMap, TileState};
use bevy_ecs::system::Resource;

/// Power output of a decoration (e.g., a reactor) by its kind.
pub fn decoration_power_output(kind: u16) -> u32 {
    match kind {
        1 => 20, // reactor
        _ => 0,
    }
}

/// Power drawn by each machine that is on, per tick.
pub const MACHINE_DRAW: u32 = 8;

/// Power drawn by each lamp, per tick.
pub const LAMP_DRAW: u32 = 2;

/// One side of the grid: (dy, dx).
const NEIGHBORS: [(i16, i16); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];

/// A power network: the set of cable tiles reachable from one another through
/// 4-side adjacency, plus the machines/producers touching them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkPower {
    /// Sum of `decoration_power_output` over connected producers.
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

/// `Resource` marker so `PowerStatus` can live in the ECS world.
impl Resource for PowerStatus {}

/// Computes `PowerStatus` for the given tile map.
///
/// A machine tile, or a producer's `Position` tile, is connected to a network
/// when one of its 4 side neighbors is a cable of that network. A machine or
/// producer touching more than one cable network bridges them into one.
pub fn compute_power_status(tile_map: &TileMap, decorations: &[(Position, u16)]) -> PowerStatus {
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

    /// A powered load: a machine (when on) or a lamp (always on), each drawing
    /// its own amount per tick. Connected to a network via an adjacent cable.
    struct Consumer {
        x: u16,
        y: u16,
        draw: u32,
        on: bool,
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
            draw: MACHINE_DRAW,
            on,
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
            draw: LAMP_DRAW,
            on: true, // a lamp is always on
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
    let mut producer_touched: Vec<Vec<usize>> = vec![Vec::new(); decorations.len()];
    for (pi, (pos, _kind)) in decorations.iter().enumerate() {
        let mut touched: Vec<usize> = Vec::new();
        for (dy, dx) in NEIGHBORS {
            let nx = pos.0 as i32 + dx as i32;
            let ny = pos.1 as i32 + dy as i32;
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

    // Compute a sort key per merged network: smallest (y, x) among all its cables.
    let mut merged: Vec<(u16, u16, Vec<usize>)> = Vec::new(); // (sort_y, sort_x, net ids)
    for (_root, net_ids) in root_to_net {
        let mut min_y = u16::MAX;
        let mut min_x = u16::MAX;
        for &nid in &net_ids {
            for &(cx, cy) in &networks[nid] {
                if cy < min_y || (cy == min_y && cx < min_x) {
                    min_y = cy;
                    min_x = cx;
                }
            }
        }
        merged.push((min_y, min_x, net_ids));
    }
    merged.sort_by_key(|(y, x, _)| (*y, *x));

    // --- Compute per-network power ---
    let mut networks_out: Vec<NetworkPower> = Vec::new();
    let mut powered_set: std::collections::BTreeSet<(u16, u16)> = std::collections::BTreeSet::new();

    for (_sort_y, _sort_x, net_ids) in merged {
        let mut cable_cells_net: Vec<(u16, u16)> = Vec::new();
        for &nid in &net_ids {
            cable_cells_net.extend_from_slice(&networks[nid]);
        }

        // Consumers connected to this merged network: those touching any of its nets.
        let mut connected_consumers: Vec<(usize, u16, u16, u32, bool)> = Vec::new(); // (ci, x, y, draw, on)
        for (ci, touched) in consumer_touched.iter().enumerate() {
            let touches = net_ids.iter().any(|nid| touched.contains(nid));
            if touches {
                let c = &consumers[ci];
                connected_consumers.push((ci, c.x, c.y, c.draw, c.on));
            }
        }

        // Supply: sum of decoration_power_output over connected producers.
        let mut supply: u32 = 0;
        for (pi, touched) in producer_touched.iter().enumerate() {
            let touches = net_ids.iter().any(|nid| touched.contains(nid));
            if touches {
                supply += decoration_power_output(decorations[pi].1);
            }
        }

        // Consumers on, sorted by (y, x). Lamps and machines are shed together.
        let mut on_consumers: Vec<(u16, u16, u32)> = connected_consumers
            .iter()
            .filter(|(_, _, _, _, on)| *on)
            .map(|(_, x, y, draw, _)| (*y, *x, *draw))
            .collect();
        on_consumers.sort();

        let demand: u32 = on_consumers.iter().map(|(_, _, draw)| draw).sum();
        let machines_count = connected_consumers.len() as u16;

        // Allocate power: each on consumer gets power while running total <= supply,
        // in (y, x) order, each with its own draw.
        let mut running: u32 = 0;
        let mut powered_machines: u16 = 0;
        for (y, x, draw) in &on_consumers {
            if running + draw <= supply {
                running += draw;
                if *draw == MACHINE_DRAW {
                    powered_machines += 1;
                }
                powered_set.insert((*x, *y));
            }
        }

        networks_out.push(NetworkPower {
            supply,
            demand,
            machines: machines_count,
            powered_machines,
        });
    }

    let mut powered: Vec<(u16, u16)> = powered_set.into_iter().collect();
    powered.sort();

    PowerStatus {
        networks: networks_out,
        powered,
    }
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
        let decorations = vec![(Position(5, 5), 1)];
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
        let decorations = vec![(Position(5, 5), 1)];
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
        let decorations = vec![(Position(5, 5), 1)];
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
        let decorations = vec![(Position(5, 5), 1)];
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
        let decorations = vec![(Position(5, 5), 1)];
        let status = compute_power_status(&map, &decorations);
        assert_eq!(status.networks.len(), 1);
        assert_eq!(status.networks[0].machines, 2);
    }

    #[test]
    fn diagonal_cable_does_not_connect() {
        let mut map = make_map();
        let _ = map.set_tile(5, 5, TileKind::Floor);
        let _ = map.set_tile(6, 6, TileKind::Cable); // diagonal to reactor
        let decorations = vec![(Position(5, 5), 1)];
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
        let decorations = vec![(Position(5, 5), 1)];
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
        let decorations = vec![(Position(5, 5), 1)];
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
        let decorations = vec![(Position(5, 5), 1)];
        let status = compute_power_status(&map, &decorations);
        // on machines in (y,x) order: (7,6),(7,7); supply 20 powers both
        assert_eq!(status.powered, vec![(6, 7), (7, 7)]);
        assert_eq!(status.networks[0].demand, 16);
    }

    #[test]
    fn decoration_power_output_reactor() {
        assert_eq!(decoration_power_output(1), 20);
        assert_eq!(decoration_power_output(2), 0);
        assert_eq!(decoration_power_output(0), 0);
    }

    #[test]
    fn machine_draw_constant() {
        assert_eq!(MACHINE_DRAW, 8);
    }

    #[test]
    fn lamp_draw_constant() {
        assert_eq!(LAMP_DRAW, 2);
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
        let decorations = vec![(Position(5, 5), 1)];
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
}
