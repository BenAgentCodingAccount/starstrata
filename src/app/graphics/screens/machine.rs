//! A machine's console as a screen ([`starstrata::render::ui::console::machine`]):
//! its buttons switch the machine or have a sleeper inject whoever lies in
//! it, with the number keys too. The game goes on behind it, and it closes
//! with the machine gone, or a patient's walked away from.

use starstrata::game::view::{MachineIs, MachineView};
use starstrata::game::world::{PlayerCommand, Position};
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::mouse::{apply_choice, MenuChoice};
use starstrata::render::ui::console::machine::{
    machine_elements, machine_hit, machine_key, MachineAct, MachineHit,
};
use starstrata::render::ui::UiElement;
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{Cx, MaterialScreen, Outcome, Screen};
use crate::app::graphics::click::apply_click;
use crate::app::graphics::flying;
use crate::app::graphics::glue::player_at;

/// The console of the machine at `at`, or of the `rule` it goes by its
/// signal wire with.
pub(in crate::app::graphics) struct MachineScreen {
    at: Position,
    rule: bool,
    cursor: Option<(i32, i32)>,
}

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

/// Whether the possessed person stands where they can use what is at `at`.
fn in_reach(engine: &GameEngine, at: Position) -> bool {
    let Some(p) = engine.player_position() else {
        return false;
    };
    let near =
        (p.grid, p.z) == (at.grid, at.z) && p.x.abs_diff(at.x) <= 1 && p.y.abs_diff(at.y) <= 1;
    let look = engine.look_at(at.x, at.y).filter(|_| near);
    look.is_some_and(|l| l.access.reaches((at.x, at.y), (p.x, p.y)))
}

fn is_bed(view: &MachineView) -> bool {
    matches!(view.is, MachineIs::Bed { .. })
}

/// Whether it is only ever worked by hand.
fn by_hand(view: &MachineView) -> bool {
    is_bed(view) || matches!(view.is, MachineIs::Holder(_))
}

/// Whether its buttons can be pressed: by hand, or, with nobody possessed,
/// from afar, but for those only worked by hand.
fn at_hand(engine: &GameEngine, at: Position, view: &MachineView) -> bool {
    match engine.player() {
        Some(_) => in_reach(engine, at),
        None => !by_hand(view),
    }
}

impl MachineScreen {
    /// The console of the player's machine at `at`, if it has one. A
    /// patient is only read from beside them, by someone possessed.
    pub fn open(engine: &GameEngine, at: Position) -> Option<Self> {
        let view = engine.machine_view(at)?;
        let read = engine.player().is_none() || !is_bed(&view) || in_reach(engine, at);
        read.then_some(Self {
            at,
            rule: false,
            cursor: None,
        })
    }

    /// The window of the rule what is at `at` goes by its wire with.
    pub fn open_rule(engine: &GameEngine, at: Position) -> Option<Self> {
        engine.wire_rule(at)?;
        Some(Self {
            at,
            rule: true,
            cursor: None,
        })
    }

    fn view(&self, engine: &GameEngine) -> Option<MachineView> {
        match self.rule {
            true => engine.wire_rule(self.at),
            false => engine.machine_view(self.at),
        }
    }

    fn act(&self, does: MachineAct, cx: &mut Cx) {
        if let MachineAct::Set(set) = does {
            return cx.engine.set_fitting(self.at, set);
        }
        if let MachineAct::Wire(set) = does {
            return cx.engine.set_wired(self.at, set);
        }
        match does {
            MachineAct::Sow(crop) => return cx.engine.sow(self.at, crop),
            MachineAct::SowBeside => return cx.engine.sow_beside(self.at),
            MachineAct::TakeControls if cx.engine.player().is_none() => {
                return flying::take(self.at, &[], cx.engine, cx.ui);
            }
            MachineAct::CallOff => return flying::hand_back(cx.engine, cx.ui),
            MachineAct::BurnAll { strip } => {
                let n = cx.engine.burn_strangers(strip);
                let bodies = if n == 1 { "body" } else { "bodies" };
                return cx.ui.say(format!("Crew will burn {n} {bodies}"));
            }
            _ => {}
        }
        let Some(player) = player_at(cx.engine) else {
            match does {
                MachineAct::Switch(on) => cx.engine.switch_machine(self.at, on),
                MachineAct::Parts => {
                    let screen = MaterialScreen::refit(cx.engine, self.at, None);
                    cx.ui.screens.open(screen);
                }
                _ => {}
            }
            return;
        };
        if let MachineAct::Holder(act) = does {
            let command = PlayerCommand::Holder { at: self.at, act };
            return cx.engine.enqueue(command);
        }
        let choice = match does {
            MachineAct::Switch(_)
            | MachineAct::Set(_)
            | MachineAct::Wire(_)
            | MachineAct::Sow(_)
            | MachineAct::Holder(_)
            | MachineAct::BurnAll { .. }
            | MachineAct::TakeControls
            | MachineAct::CallOff
            | MachineAct::SowBeside => MenuChoice::Use,
            MachineAct::Farm => MenuChoice::Site(PlayerCommand::Farm),
            MachineAct::Parts => MenuChoice::Parts,
            MachineAct::Inject(reagent) => MenuChoice::SleeperInject(reagent),
        };
        if let Some(look) = cx.engine.look_at(self.at.x, self.at.y) {
            let effect = apply_choice(&choice, &look, player);
            apply_click(effect, cx.engine, (look.x, look.y), cx.ui);
        }
    }
}

impl Screen for MachineScreen {
    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        let view = self.view(engine);
        view.map_or(Vec::new(), |view| {
            let near = at_hand(engine, self.at, &view);
            machine_elements(&view, near, win(backend), self.cursor)
        })
    }

    fn selected(&mut self) -> Option<&mut usize> {
        None
    }

    fn hit(&self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) -> MenuHit {
        let Some(view) = self.view(engine) else {
            return MenuHit::Outside;
        };
        let near = at_hand(engine, self.at, &view);
        match machine_hit(&view, near, win(backend), (at.0 as i32, at.1 as i32)) {
            MachineHit::Outside => MenuHit::Outside,
            MachineHit::Close => MenuHit::Close,
            _ => MenuHit::Panel,
        }
    }

    fn point(&mut self, at: (f32, f32), _: &GameEngine, _: &mut RenderBackend) {
        self.cursor = Some((at.0 as i32, at.1 as i32));
    }

    fn handle(
        &mut self,
        input: StarstrataInput,
        click: Option<(f32, f32)>,
        cx: &mut Cx,
    ) -> Outcome {
        use StarstrataInput as I;
        let Some(view) = self.view(cx.engine) else {
            return Outcome::Close;
        };
        let near = at_hand(cx.engine, self.at, &view);
        let does = match (click, input) {
            (Some(at), _) => {
                let at = (at.0 as i32, at.1 as i32);
                match machine_hit(&view, near, win(cx.backend), at) {
                    MachineHit::Outside | MachineHit::Close => return Outcome::Close,
                    MachineHit::Panel => None,
                    MachineHit::Act(does) => Some(does),
                }
            }
            (None, I::Back | I::Interact) => return Outcome::Close,
            (None, I::Confirm) => machine_key(&view, near, 0),
            (None, I::SlotKey(n)) => machine_key(&view, near, usize::from(n)),
            _ => None,
        };
        match does {
            Some(does) => {
                self.act(does, cx);
                // Another window takes its place.
                match does {
                    MachineAct::Parts | MachineAct::TakeControls => Outcome::Close,
                    _ => Outcome::Stay,
                }
            }
            None => Outcome::Stay,
        }
    }

    fn releases_held_on_close(&self) -> bool {
        true
    }

    fn stale(&self, engine: &GameEngine) -> bool {
        match self.rule {
            true => self.view(engine).is_none(),
            false => Self::open(engine, self.at).is_none(),
        }
    }
}
