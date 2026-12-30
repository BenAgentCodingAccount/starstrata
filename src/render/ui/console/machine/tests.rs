//! Tests of the machines' consoles: buttons where they are drawn, and what
//! is said of each machine.

use super::*;
use crate::game::demo_scene::STATION_REACTOR;
use crate::game::view::MachineIs;
use crate::game::world::Position;
use crate::game::GameEngine;

const WINS: [(u32, u32); 2] = [(1280, 720), (2176, 1224)];

fn machine(is: MachineIs, switch: Option<bool>) -> MachineView {
    MachineView {
        name: "Machine".to_string(),
        is,
        switch,
        draw: 6,
        powered: true,
        network: None,
        parts: None,
    }
}

fn sleeper(patient: bool) -> MachineView {
    let engine = GameEngine::new_demo_scene();
    let who = engine.player().unwrap();
    let patient = patient.then(|| crate::game::view::Patient {
        id: 1,
        name: "Mara Voss".to_string(),
        scan: engine.scan_of(who).unwrap(),
    });
    let stock = &engine.defs().medical.sleeper.reagents;
    let gives = stock.iter().map(|&r| (r, format!("{r:?}"))).collect();
    machine(MachineIs::Bed { patient, gives }, None)
}

fn says(view: &MachineView, words: &str) -> bool {
    let drawn = machine_elements(view, true, WINS[0], None);
    drawn.iter().any(|e| e.text() == Some(words))
}

#[test]
fn a_sleepers_buttons_inject_where_they_are_drawn() {
    let view = sleeper(true);
    let MachineIs::Bed { gives, .. } = &view.is else {
        unreachable!()
    };
    for win in WINS {
        let readout = Readout::of(&view, true);
        let parts = Parts::of(&Deck::new(win, None), win, &readout);
        assert_eq!(parts.keys.len(), gives.len());
        for (i, r) in parts.keys.iter().enumerate() {
            let does = MachineAct::Inject(gives[i].0);
            assert_eq!(
                machine_hit(&view, true, win, r.centre()),
                MachineHit::Act(does)
            );
            assert_eq!(machine_key(&view, true, i), Some(does));
            let far = machine_hit(&view, false, win, r.centre());
            assert_eq!(far, MachineHit::Panel, "out of reach");
        }
        assert_eq!(machine_hit(&view, true, win, (2, 2)), MachineHit::Outside);
    }
    assert!(says(&view, "Mara Voss"));
    assert_eq!(machine_key(&sleeper(false), true, 0), None, "nobody in it");
}

#[test]
fn a_refinery_says_what_it_does_and_is_switched() {
    let load = Some(("Titanium Ore".to_string(), 4, 35));
    let is = |works| MachineIs::Refinery {
        load: load.clone(),
        works,
    };
    let on = machine(is(true), Some(true));
    assert!(says(&on, "35%") && says(&on, "RUNNING") && says(&on, "4 Titanium Ore"));
    assert_eq!(machine_key(&on, true, 0), Some(MachineAct::Switch(false)));
    let off = machine(is(false), Some(false));
    assert!(says(&off, "SWITCHED OFF"));
    assert_eq!(machine_key(&off, true, 0), Some(MachineAct::Switch(true)));
}

#[test]
fn the_stations_reactor_reads_as_it_runs() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let (x, y) = STATION_REACTOR;
    let view = engine.machine_view(Position::primary(x, y)).unwrap();
    assert!(says(&view, "REACTOR") && says(&view, "FUEL") && says(&view, "LOAD"));
    assert!(says(&view, "LASTS"), "it lasts");
}

#[test]
fn a_helm_offers_its_controls_or_calls_off_who_is_coming() {
    let post = |coming: Option<&str>| {
        let post = crate::game::view::HelmPost {
            ship: "Shuttle".to_string(),
            docked_to: None,
            push_permille: 1000,
            manned: None,
            coming: coming.map(str::to_string),
        };
        machine(MachineIs::Helm(post), None)
    };
    let does = |view: &MachineView| machine_key(view, true, 0);
    assert_eq!(does(&post(None)), Some(MachineAct::TakeControls));
    let coming = post(Some("Mara Voss"));
    assert_eq!(does(&coming), Some(MachineAct::CallOff));
    assert!(says(&coming, "Mara Voss is on the way"));
}
