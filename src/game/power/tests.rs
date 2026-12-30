//! Unit tests for power networks.

use super::*;
use crate::game::world::TileMap;

/// The power on `map`, of reactors of 20.
fn weak_status(map: &TileMap, decorations: &[(Position, u16)]) -> PowerStatus {
    status_with(&crate::game::test_support::weak_defs(), map, decorations)
}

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
        let _ = map.lay(x, 6, SubfloorKind::Cable);
    }
    let _ = map.set_tile(5, 7, TileKind::Machine);
    let _ = map.set_tile(7, 7, TileKind::Machine);
    let decorations = vec![(Position::primary(5, 5), 1)];
    let status = weak_status(&map, &decorations);
    assert_eq!(status.networks.len(), 1);
    assert_eq!(status.networks[0].supply, 20);
    assert_eq!(status.networks[0].demand, 16);
    assert_eq!(status.networks[0].machines, 2);
    assert_eq!(status.networks[0].powered_machines, 2);
    assert_eq!(status.powered, vec![(5, 7), (7, 7)]);
}

/// Two layers laid along the same tiles are two networks, and a machine or
/// a reactor beside both takes to the lower one only.
#[test]
fn cable_layers_on_the_same_tiles_stay_apart() {
    let mut map = make_map();
    for x in 1..=7 {
        map.lay(x, 6, SubfloorKind::Cable2).unwrap();
        map.lay(x, 6, SubfloorKind::Cable3).unwrap();
    }
    map.lay(1, 6, SubfloorKind::Cable).unwrap();
    map.set_tile(1, 7, TileKind::Machine).unwrap();
    map.set_tile(7, 7, TileKind::Machine).unwrap();
    let status = weak_status(&map, &[(Position::primary(5, 5), 1)]);
    assert_eq!(status.networks.len(), 3);
    assert_eq!(status.powered, [(7, 7)], "the other is on layer 1");
    let supplies: Vec<u32> = status.networks.iter().map(|n| n.supply).collect();
    assert_eq!(supplies, [0, 20, 0], "layer 2 only");
}

/// A machine by a higher layer alone uses that one, and cables of two
/// layers side by side do not join.
#[test]
fn any_layer_powers_a_machine_but_layers_do_not_meet() {
    for (far, powered) in [(SubfloorKind::Cable3, true), (SubfloorKind::Cable2, false)] {
        let mut map = make_map();
        for x in 2..=7 {
            let kind = if x < 5 { SubfloorKind::Cable3 } else { far };
            map.lay(x, 6, kind).unwrap();
        }
        map.set_tile(7, 7, TileKind::Machine).unwrap();
        let status = weak_status(&map, &[(Position::primary(2, 5), 1)]);
        assert_eq!(!status.powered.is_empty(), powered, "{far:?}");
    }
}

#[test]
fn three_machines_first_two_powered() {
    let mut map = make_map();
    let _ = map.set_tile(5, 5, TileKind::Floor);
    for x in 5..=7 {
        let _ = map.lay(x, 6, SubfloorKind::Cable);
    }
    let _ = map.set_tile(5, 7, TileKind::Machine);
    let _ = map.set_tile(6, 7, TileKind::Machine);
    let _ = map.set_tile(7, 7, TileKind::Machine);
    let decorations = vec![(Position::primary(5, 5), 1)];
    let status = weak_status(&map, &decorations);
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
        let _ = map.lay(x, 6, SubfloorKind::Cable);
    }
    let _ = map.set_tile(0, 7, TileKind::Machine);
    let decorations = vec![(Position::primary(5, 5), 1)];
    let status = weak_status(&map, &decorations);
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
        let _ = map.lay(x, 6, SubfloorKind::Cable);
    }
    let _ = map.set_tile(5, 7, TileKind::Machine);
    // separate network with a machine
    for x in 0..=1 {
        let _ = map.lay(x, 6, SubfloorKind::Cable);
    }
    let _ = map.set_tile(0, 7, TileKind::Machine);
    let decorations = vec![(Position::primary(5, 5), 1)];
    let status = weak_status(&map, &decorations);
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
        let _ = map.lay(x, 6, SubfloorKind::Cable);
    }
    for y in 6..=8 {
        let _ = map.lay(6, y, SubfloorKind::Cable);
    }
    let _ = map.set_tile(6, 6, TileKind::Machine);
    let _ = map.set_tile(6, 8, TileKind::Machine);
    let decorations = vec![(Position::primary(5, 5), 1)];
    let status = weak_status(&map, &decorations);
    assert_eq!(status.networks.len(), 1);
    assert_eq!(status.networks[0].machines, 2);
}

#[test]
fn diagonal_cable_does_not_connect() {
    let mut map = make_map();
    let _ = map.set_tile(5, 5, TileKind::Floor);
    // Diagonal to the reactor's footprint, (5..=6, 4..=5): below-left of
    // its anchor.
    let _ = map.lay(4, 6, SubfloorKind::Cable);
    let decorations = vec![(Position::primary(5, 5), 1)];
    let status = weak_status(&map, &decorations);
    assert_eq!(status.networks.len(), 1);
    assert_eq!(status.networks[0].supply, 0);
    assert!(status.powered.is_empty());
}

#[test]
fn machine_with_no_state_is_on() {
    let mut map = make_map();
    let _ = map.set_tile(5, 5, TileKind::Floor);
    for x in 5..=5 {
        let _ = map.lay(x, 6, SubfloorKind::Cable);
    }
    let _ = map.set_tile(5, 7, TileKind::Machine);
    // no state set -> counts as on
    let decorations = vec![(Position::primary(5, 5), 1)];
    let status = weak_status(&map, &decorations);
    assert_eq!(status.powered, vec![(5, 7)]);
    assert_eq!(status.networks[0].demand, 8);
}

#[test]
fn machine_off_is_unpowered_and_not_in_demand() {
    let mut map = make_map();
    let _ = map.set_tile(5, 5, TileKind::Floor);
    for x in 5..=5 {
        let _ = map.lay(x, 6, SubfloorKind::Cable);
    }
    let _ = map.set_tile(5, 7, TileKind::Machine);
    let _ = map.set_state(5, 7, TileState::Machine { on: false });
    let decorations = vec![(Position::primary(5, 5), 1)];
    let status = weak_status(&map, &decorations);
    assert!(status.powered.is_empty());
    assert_eq!(status.networks[0].demand, 0);
    assert_eq!(status.networks[0].machines, 1);
}

#[test]
fn switching_off_first_machine_powers_third() {
    let mut map = make_map();
    let _ = map.set_tile(5, 5, TileKind::Floor);
    for x in 5..=7 {
        let _ = map.lay(x, 6, SubfloorKind::Cable);
    }
    let _ = map.set_tile(5, 7, TileKind::Machine);
    let _ = map.set_tile(6, 7, TileKind::Machine);
    let _ = map.set_tile(7, 7, TileKind::Machine);
    // switch off first machine (5,7)
    let _ = map.set_state(5, 7, TileState::Machine { on: false });
    let decorations = vec![(Position::primary(5, 5), 1)];
    let status = weak_status(&map, &decorations);
    // on machines in (y,x) order: (7,6),(7,7); supply 20 powers both
    assert_eq!(status.powered, vec![(6, 7), (7, 7)]);
    assert_eq!(status.networks[0].demand, 16);
}

#[test]
fn draws_and_outputs_come_from_the_definitions() {
    let mut map = TileMap::filled(8, 3, TileKind::Floor);
    for x in 1..=5 {
        let _ = map.lay(x, 1, SubfloorKind::Cable);
    }
    let _ = map.set_tile(2, 0, TileKind::Machine);
    let _ = map.set_tile(3, 0, TileKind::Lamp);
    let producers = [Producer::single(Position::primary(1, 0), 7)];
    let status = status_of(&grid_networks(
        &map,
        &producers,
        |x, _, kind| match kind {
            TileKind::Machine => 5,
            _ => u32::from(x), // the lamp at x = 3 draws 3
        },
        |_| 0,
    ));
    assert_eq!(status.networks[0].supply, 7);
    assert_eq!(status.networks[0].demand, 8);
    assert_eq!(status.networks[0].machines, 1, "lamps are not machines");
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
        let _ = map.lay(x, 6, SubfloorKind::Cable);
    }
    // Nine lamps at (5..=13, 7), all adjacent to the cable.
    for x in 5..=13 {
        let _ = map.set_tile(x, 7, TileKind::Lamp);
    }
    // One machine at (14, 7) - last in (y, x) order, so it is shed first.
    let _ = map.set_tile(14, 7, TileKind::Machine);
    let decorations = vec![(Position::primary(5, 5), 1)];
    let status = weak_status(&map, &decorations);
    assert_eq!(status.networks.len(), 1);
    assert_eq!(status.networks[0].supply, 20);
    // 9 lamps x 2 + 1 machine x 8 = 26.
    assert_eq!(status.networks[0].demand, 26);
    assert_eq!(status.networks[0].machines, 1, "lamps are not machines");
    // All 9 lamps powered (running 18 <= 20), machine shed (18 + 8 > 20).
    let expected: Vec<(u16, u16)> = (5..=13).map(|x| (x, 7)).collect();
    assert_eq!(status.powered, expected);
    assert_eq!(status.networks[0].powered_machines, 0);
}

#[test]
fn machines_counts_only_machines_not_lamps() {
    let mut map = make_map();
    for x in 5..=8 {
        let _ = map.lay(x, 6, SubfloorKind::Cable);
    }
    let _ = map.set_tile(5, 7, TileKind::Lamp);
    let _ = map.set_tile(6, 7, TileKind::Lamp);
    let _ = map.set_tile(7, 7, TileKind::Machine);
    let decorations = vec![(Position::primary(5, 5), 1)];
    let net = &weak_status(&map, &decorations).networks[0];
    assert_eq!(net.machines, 1);
    assert_eq!(net.powered_machines, 1, "both counts leave the lamps out");

    // A network of lamps alone has no machines.
    let _ = map.set_tile(7, 7, TileKind::Lamp);
    let net = &weak_status(&map, &decorations).networks[0];
    assert_eq!((net.machines, net.powered_machines), (0, 0));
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

/// A network with one cable at `(x, 0)`, `supply`, and lamps at `(x, 1)`
/// drawing `draws`.
fn net(x: u16, supply: u32, draws: &[u32]) -> Network {
    Network {
        layer: 1,
        batteries: Vec::new(),
        cables: vec![(x, 0)],
        supply,
        consumers: draws
            .iter()
            .enumerate()
            .map(|(i, &draw)| Consumer {
                x: x + i as u16,
                y: 1,
                draw,
                on: true,
                machine: false,
                wall: None,
            })
            .collect(),
    }
}

#[test]
fn share_across_pools_joined_networks_along_a_chain_of_grids() {
    // Grid 0: an unjoined network, then one joined to grid 1's, which is
    // joined to grid 2's. Only grid 2 has supply.
    let g0 = GridNetworks {
        nets: vec![net(0, 7, &[3]), net(5, 0, &[4])],
    };
    let g1 = GridNetworks {
        nets: vec![net(0, 0, &[4])],
    };
    let g2 = GridNetworks {
        nets: vec![net(0, 10, &[])],
    };
    let joins = [
        ((0, 1), (1, 0)),
        ((1, 0), (2, 0)),
        // A network that does not exist joins nothing.
        ((1, 5), (2, 0)),
        ((7, 0), (0, 0)),
    ];
    let none = Banks {
        def: BatteryDef::default(),
        own: &[],
        charges: &[],
    };
    let out = share_across(&[&g0, &g1, &g2], &joins, &none).statuses;
    assert_eq!(out.len(), 3);
    assert_eq!(out[0].networks[0].supply, 7, "the unjoined network");
    assert_eq!(out[0].networks[0].demand, 3);
    let pooled = &out[0].networks[1];
    assert_eq!((pooled.supply, pooled.demand), (10, 8));
    assert_eq!(&out[1].networks[0], pooled);
    assert_eq!(&out[2].networks[0], pooled);
    // 10 covers both lamps: grid 0's at (5, 1) and grid 1's at (0, 1).
    assert_eq!(out[0].powered, vec![(0, 1), (5, 1)]);
    assert_eq!(out[1].powered, vec![(0, 1)]);
    assert!(out[2].powered.is_empty());
}
