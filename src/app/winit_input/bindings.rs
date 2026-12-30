//! The window's key bindings as data: which input each key gives (Shift
//! turns a walk or turn key into a pan, in `keys.rs`), and the controls
//! list the escape menu's Help page shows, built from the same table so it
//! can't drift from the keys.

use starstrata::render::input::FreeKey;
use starstrata::render::StarstrataInput;
use winit::keyboard::KeyCode;

/// Every key and the input it gives, without Shift. Help lists them in
/// this order.
pub(crate) const BINDINGS: &[(KeyCode, StarstrataInput)] = {
    use KeyCode as K;
    use StarstrataInput as I;
    &[
        (K::KeyW, I::Up),
        (K::KeyA, I::Left),
        (K::KeyS, I::Down),
        (K::KeyD, I::Right),
        (K::ArrowUp, I::FaceUp),
        (K::ArrowDown, I::FaceDown),
        (K::ArrowLeft, I::FaceLeft),
        (K::ArrowRight, I::FaceRight),
        (K::Space, I::TogglePause),
        (K::Tab, I::TogglePossession),
        (K::PageUp, I::ClimbUp),
        (K::PageDown, I::ClimbDown),
        (K::KeyR, I::Rest),
        (K::KeyE, I::Interact),
        (K::KeyG, I::PickUp),
        (K::KeyB, I::Build),
        (K::KeyI, I::ToggleInventory),
        (K::KeyK, I::ToggleSkills),
        (K::Comma, I::ToggleProduction),
        (K::KeyL, I::ToggleActivityLog),
        (K::KeyX, I::SwapHands),
        (K::KeyZ, I::Wield),
        (K::KeyF, I::Reload),
        (K::KeyM, I::ItemMenu),
        (K::Digit1, I::SlotKey(0)),
        (K::Digit2, I::SlotKey(1)),
        (K::Digit3, I::SlotKey(2)),
        (K::Digit4, I::SlotKey(3)),
        (K::Digit5, I::SlotKey(4)),
        (K::Digit6, I::SlotKey(5)),
        (K::Digit7, I::SlotKey(6)),
        (K::Digit8, I::SlotKey(7)),
        (K::Digit9, I::SlotKey(8)),
        (K::Digit0, I::SlotKey(9)),
        (K::Enter, I::Confirm),
        (K::Escape, I::Back),
        (K::Equal, I::ZoomIn),
        (K::Minus, I::ZoomOut),
        (K::F1, I::ToggleDebugMenu),
        (K::F2, I::ToggleSubfloorView),
        (K::F3, I::ToggleDebugOverlay),
        (K::F4, I::TogglePathDebug),
        (K::F5, I::CycleAtmosOverlay),
        (K::F6, I::ToggleLighting),
        (K::F7, I::DebugBoardNextGrid),
        (K::KeyT, I::ToggleInternals),
        (K::KeyY, I::ToggleSuitRcs),
        (K::KeyP, I::ToggleVisor),
        (K::F8, I::DebugHurt),
        (K::F9, I::DebugHeal),
        (K::F10, I::DebugSpawnRaiders),
        (K::F11, I::ToggleFullScreen),
        (K::Insert, I::DebugStartFire),
        (K::F12, I::DebugRaidShip),
        (K::KeyV, I::Free(FreeKey::Deconstruct)),
        (K::KeyC, I::Free(FreeKey::Cancel)),
        (K::KeyQ, I::Free(FreeKey::Another)),
        (K::KeyO, I::Free(FreeKey::Everyone)),
        (K::KeyH, I::Free(FreeKey::ToSelected)),
        (K::KeyN, I::Free(FreeKey::NextAlert)),
        (K::KeyU, I::Free(FreeKey::Alarm)),
        (K::KeyJ, I::Free(FreeKey::Trade)),
        (K::BracketLeft, I::LookAtGrid { forward: false }),
        (K::BracketRight, I::LookAtGrid { forward: true }),
    ]
};

/// The input `code` gives without Shift.
pub(crate) fn bound(code: KeyCode) -> Option<StarstrataInput> {
    BINDINGS
        .iter()
        .find(|(key, _)| *key == code)
        .map(|(_, input)| *input)
}

/// Groups of the controls list, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Time,
    Moving,
    Actions,
    Menus,
    Camera,
    Command,
    Debug,
}

const GROUPS: [(Group, &str); 7] = [
    (Group::Time, "Time"),
    (Group::Moving, "Moving"),
    (Group::Actions, "Actions"),
    (Group::Menus, "Menus"),
    (Group::Camera, "Camera"),
    (Group::Command, "Free camera"),
    (Group::Debug, "Debug"),
];

/// Controls that are not a single key, listed after a group's keys.
fn extras(group: Group) -> &'static [&'static str] {
    match group {
        Group::Time => &["Speed 1x, 2x, 3x: 1 2 3 (with no menu open)"],
        Group::Actions => &["Use (near tiles): left click", "Actions menu: right click"],
        Group::Menus => &[
            "Pick a row: click, its number, or hover and Enter",
            "Move the selection: mouse wheel",
            "Quit at once: Alt+F4 or the window's close button",
        ],
        Group::Camera => &[
            "Zoom: mouse wheel",
            "Pan (free camera): WASD, arrows, middle drag",
            "Change level (free camera): climb keys",
            "What the resource list shows (free camera): R",
            "Next shape of a wall in hand: F",
            "Turn what is in hand: R",
        ],
        Group::Command => &[
            "Select: click, or drag a box",
            "Add to the selection: Shift + click or box",
            "Send the selected there: right click the floor",
            "Attack an enemy: right click them (the armed go)",
            "Other orders: right click a thing, Alt + right click",
            "Order it after the last: Shift + right click",
            "Possess someone: double click",
            "Open a machine's console: click it",
        ],
        Group::Moving | Group::Debug => &[],
    }
}

/// What an input does, for the controls list.
fn describe(input: StarstrataInput) -> Option<(Group, &'static str)> {
    use StarstrataInput as I;
    Some(match input {
        I::Up | I::Down | I::Left | I::Right => (Group::Moving, "Walk"),
        I::FaceUp | I::FaceDown | I::FaceLeft | I::FaceRight => (Group::Moving, "Turn"),
        I::TogglePossession => (Group::Camera, "Free camera / possess again"),
        I::TogglePause => (Group::Time, "Pause / go on"),
        I::ClimbUp => (Group::Moving, "Climb up"),
        I::ClimbDown => (Group::Moving, "Climb down"),
        I::Rest => (Group::Moving, "Lie down / get up"),
        I::Interact => (Group::Actions, "Use what you face"),
        I::PickUp => (Group::Actions, "Pick up"),
        I::Build => (Group::Actions, "Build"),
        I::ToggleInventory => (Group::Actions, "Inventory"),
        I::ToggleSkills => (Group::Actions, "Crew panel: skills, mood, health"),
        I::ToggleProduction => (Group::Menus, "Production machines"),
        I::ToggleActivityLog => (Group::Menus, "Activity log"),
        I::SlotKey(_) => (Group::Actions, "Inventory at a slot"),
        I::SwapHands => (Group::Actions, "Swap hands"),
        I::Wield => (Group::Actions, "Hold the gun in both hands, or one"),
        I::Reload => (Group::Actions, "Reload the gun in hand"),
        I::ItemMenu => (Group::Menus, "System map"),
        I::Confirm => (Group::Menus, "Pick"),
        I::Back => (Group::Menus, "Close a screen, else the escape menu"),
        I::ToggleFullScreen => (Group::Camera, "Full screen, or a window"),
        I::ZoomIn => (Group::Camera, "Zoom in"),
        I::ZoomOut => (Group::Camera, "Zoom out"),
        I::ToggleSubfloorView => (Group::Camera, "Subfloor view (cables under the floor)"),
        I::ToggleDebugMenu => (Group::Debug, "Debug menu: all of these, to click"),
        I::ToggleDebugOverlay => (Group::Debug, "Debug overlay"),
        I::TogglePathDebug => (Group::Debug, "Crew paths"),
        I::CycleAtmosOverlay => (Group::Debug, "Atmosphere overlay"),
        I::ToggleLighting => (Group::Debug, "Lighting"),
        I::DebugBoardNextGrid => (Group::Debug, "Board the next grid"),
        I::ToggleInternals => (Group::Actions, "Internals (breathe from your tank)"),
        I::ToggleVisor => (Group::Actions, "Suit helmet's visor: shut or open"),
        I::ToggleSuitRcs => (
            Group::Moving,
            "Suit thrusters, adrift (WASD and the arrows then steer)",
        ),
        I::DebugHurt => (Group::Debug, "Hurt yourself"),
        I::DebugHeal => (Group::Debug, "Heal yourself"),
        I::DebugSpawnRaiders => (Group::Debug, "Bring in armed raiders"),
        I::DebugRaidShip => (Group::Debug, "Send a raider ship"),
        I::DebugStartFire => (Group::Debug, "Set a box alight ahead"),
        I::Free(FreeKey::Deconstruct) => (Group::Command, "Mass deconstruct: drag a box"),
        I::Free(FreeKey::Cancel) => (Group::Command, "Cancel plans: drag a box"),
        I::Free(FreeKey::Another) => (
            Group::Actions,
            "Drop what is in hand (free camera: build another)",
        ),
        I::Free(FreeKey::Everyone) => (Group::Command, "Select all of the crew"),
        I::Free(FreeKey::ToSelected) => (Group::Command, "Look at who is selected"),
        I::Free(FreeKey::NextAlert) => (Group::Command, "Look at the next alert"),
        I::Free(FreeKey::Trade) => (Group::Menus, "Trade with a trader docked"),
        I::Free(FreeKey::Alarm) => (Group::Actions, "Raise the alarm, or call it off"),
        I::LookAtGrid { forward: false } => {
            (Group::Camera, "Look at the grid before (free camera)")
        }
        I::LookAtGrid { forward: true } => (Group::Camera, "Look at the next grid (free camera)"),
        _ => return None,
    })
}

/// A key's name in the controls list; keys of one kind share a name, so a
/// line lists them once ("Arrows", "0-9").
fn key_name(code: KeyCode) -> String {
    use KeyCode as K;
    match code {
        K::ArrowUp | K::ArrowDown | K::ArrowLeft | K::ArrowRight => "Arrows".into(),
        K::Digit0
        | K::Digit1
        | K::Digit2
        | K::Digit3
        | K::Digit4
        | K::Digit5
        | K::Digit6
        | K::Digit7
        | K::Digit8
        | K::Digit9 => "0-9".into(),
        K::Period => ".".into(),
        K::Comma => ",".into(),
        K::BracketLeft => "[".into(),
        K::BracketRight => "]".into(),
        K::PageUp => "Page Up".into(),
        K::PageDown => "Page Down".into(),
        K::Equal => "=".into(),
        K::Minus => "-".into(),
        K::Escape => "Esc".into(),
        other => {
            let name = format!("{other:?}");
            name.strip_prefix("Key").unwrap_or(&name).to_string()
        }
    }
}

/// The controls list: each group's title ("Moving:"), then a line per
/// action, a tab between it and its keys.
pub(crate) fn help_lines() -> Vec<String> {
    let mut lines = Vec::new();
    for (group, title) in GROUPS {
        lines.push(format!("{title}:"));
        // (action, key names) in first-bound order.
        let mut actions: Vec<(&str, Vec<String>)> = Vec::new();
        for (code, input) in BINDINGS {
            let Some((g, action)) = describe(*input) else {
                continue;
            };
            if g != group {
                continue;
            }
            let name = key_name(*code);
            match actions.iter_mut().find(|(a, _)| *a == action) {
                Some((_, keys)) if !keys.contains(&name) => keys.push(name),
                Some(_) => {}
                None => actions.push((action, vec![name])),
            }
        }
        for (action, keys) in actions {
            lines.push(format!("{action}\t{}", keys.join(" ")));
        }
        lines.extend(
            extras(group)
                .iter()
                .map(|line| match line.split_once(": ") {
                    Some((action, how)) => format!("{action}\t{how}"),
                    None => line.to_string(),
                }),
        );
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bound_input_is_in_the_controls_list() {
        for (code, input) in BINDINGS {
            assert!(
                describe(*input).is_some(),
                "{code:?} gives {input:?}, not listed"
            );
        }
    }

    #[test]
    fn each_key_is_bound_once() {
        for (i, (code, _)) in BINDINGS.iter().enumerate() {
            assert!(
                BINDINGS[i + 1..].iter().all(|(other, _)| other != code),
                "{code:?} bound twice"
            );
        }
    }

    #[test]
    fn the_list_merges_keys_of_one_action() {
        let lines = help_lines();
        assert_eq!(lines[0], "Time:");
        assert!(lines.contains(&"Walk\tW A S D".to_string()));
        assert!(lines.contains(&"Turn\tArrows".to_string()));
        assert!(lines.contains(&"Pause / go on\tSpace".to_string()));
        assert!(lines.contains(&"Inventory at a slot\t0-9".to_string()));
        assert!(lines.contains(&"Close a screen, else the escape menu\tEsc".to_string()));
        assert!(lines.contains(&"Suit helmet's visor: shut or open\tP".to_string()));
    }
}
