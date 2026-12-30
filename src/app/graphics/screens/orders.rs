//! The menu of orders as a screen: choosing a row gives the order to the
//! selected.

use bevy_ecs::entity::Entity;
use starstrata::game::pawn_orders::{closest_first, PawnOrder};
use starstrata::game::remains::Deed;
use starstrata::game::world::Position;
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::mouse::{OrderChoice, OrderEffect, OrderMenu, OrderRow};
use starstrata::render::ui::UiElement;
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{
    Cx, FabricatorScreen, MachineScreen, MaterialScreen, Outcome, Screen, TileScreen,
    UnderFloorScreen,
};
use crate::app::graphics::flying;
use crate::app::graphics::system_map::SystemMapScreen;

impl Screen for OrderMenu {
    fn elements(&self, _engine: &GameEngine, _backend: &mut RenderBackend) -> Vec<UiElement> {
        vec![self.element()]
    }

    fn underlay(&self) -> Option<UiElement> {
        self.outline()
    }

    fn selected(&mut self) -> Option<&mut usize> {
        Some(&mut self.menu.selected)
    }

    /// A click on a row picks it, a click outside closes it. With Shift the
    /// order goes after those they have.
    fn handle(
        &mut self,
        input: StarstrataInput,
        click: Option<(f32, f32)>,
        cx: &mut Cx,
    ) -> Outcome {
        let effect = match click {
            Some(at) => match self.hit(at, cx.engine, cx.backend) {
                MenuHit::Outside | MenuHit::Close => OrderEffect::Close,
                MenuHit::Panel => OrderEffect::None,
                MenuHit::Page(row) => {
                    self.menu.selected = row;
                    OrderEffect::None
                }
                MenuHit::Row(row) => self.choose(row),
            },
            None => OrderMenu::handle(self, input),
        };
        match effect {
            OrderEffect::None => Outcome::Stay,
            OrderEffect::Close => Outcome::Close,
            OrderEffect::Choose(OrderRow {
                choice: OrderChoice::Look(look),
                ..
            }) => {
                cx.ui.screens.push(look);
                Outcome::Close
            }
            OrderEffect::Choose(OrderRow {
                choice: OrderChoice::Fabricator,
                ..
            }) => {
                cx.ui
                    .screens
                    .open(FabricatorScreen::open(cx.engine, self.at, &cx.ui.last_made));
                Outcome::Close
            }
            OrderEffect::Choose(OrderRow {
                choice: OrderChoice::SystemMap,
                ..
            }) => {
                cx.ui.screens.push(SystemMapScreen::open(cx.engine, false));
                Outcome::Close
            }
            OrderEffect::Choose(OrderRow {
                choice: OrderChoice::Console,
                ..
            }) => {
                cx.ui.screens.open(MachineScreen::open(cx.engine, self.at));
                Outcome::Close
            }
            OrderEffect::Choose(OrderRow {
                choice: OrderChoice::Materials,
                ..
            }) => {
                let screen = MaterialScreen::change(cx.engine, self.at, click);
                cx.ui.screens.open(screen);
                Outcome::Close
            }
            OrderEffect::Choose(OrderRow {
                choice: OrderChoice::Parts,
                ..
            }) => {
                let screen = MaterialScreen::refit(cx.engine, self.at, click);
                cx.ui.screens.open(screen);
                Outcome::Close
            }
            OrderEffect::Choose(OrderRow {
                choice: OrderChoice::MedicalOrders(id),
                ..
            }) => {
                cx.ui.skills.show_surgery(id);
                Outcome::Close
            }
            OrderEffect::Choose(OrderRow {
                choice: OrderChoice::WireRule,
                ..
            }) => {
                let screen = MachineScreen::open_rule(cx.engine, self.at);
                cx.ui.screens.open(screen);
                Outcome::Close
            }
            OrderEffect::Choose(OrderRow {
                choice: OrderChoice::Things,
                ..
            }) => {
                let screen = TileScreen::open(cx.engine, self.at, cx.ui.picks.ids());
                cx.ui.screens.open(screen);
                Outcome::Close
            }
            OrderEffect::Choose(OrderRow {
                choice: OrderChoice::UnderFloor,
                ..
            }) => {
                let through = cx.ui.sees_under_floors();
                let screen = UnderFloorScreen::open(cx.engine, self.at, through);
                cx.ui.screens.open(screen);
                Outcome::Close
            }
            OrderEffect::Choose(OrderRow {
                choice: OrderChoice::MoveBodies(ids),
                ..
            }) => {
                cx.ui.build.stop();
                cx.ui.picks.carry(ids);
                Outcome::Close
            }
            OrderEffect::Choose(OrderRow {
                choice: OrderChoice::TakeControls,
                ..
            }) => {
                let selected = cx.ui.selection.people(cx.engine);
                flying::take(self.at, &selected, cx.engine, cx.ui);
                Outcome::Close
            }
            OrderEffect::Choose(row) => {
                let selected = cx.ui.selection.people(cx.engine);
                let append = cx.handler.modifiers.shift_key();
                if let Some(text) = give(cx.engine, &selected, self.at, &row, append) {
                    cx.ui.say(text);
                }
                Outcome::Close
            }
        }
    }

    /// It is for the free camera.
    fn stale(&self, engine: &GameEngine) -> bool {
        !engine.is_camera_free()
    }
}

/// Give the order of `row` to the `selected`, and what to say about it: who
/// took it, or why nobody did.
fn give(
    engine: &mut GameEngine,
    selected: &[Entity],
    at: Position,
    row: &OrderRow,
    append: bool,
) -> Option<String> {
    match row.choice {
        OrderChoice::Bodies(ref ids, deed) => {
            Some(give_bodies(engine, selected, ids, deed, append, &row.label))
        }
        OrderChoice::MoveHere => {
            let went = engine.order_move(selected, at, append);
            (went == 0).then(|| NO_WAY.to_string())
        }
        OrderChoice::Order(order) => {
            let who = engine.order_closest(selected, order, append);
            Some(match who {
                Some(who) => format!("{}: {}", engine.person_name(who), row.label),
                None if closest_first(&engine.ecs, selected, at).is_empty() => NO_WAY.to_string(),
                None => refusal(order).to_string(),
            })
        }
        OrderChoice::Attack(foe) => {
            let went = engine.order_attack(selected, foe, append);
            (went == 0).then(|| NO_GUN.to_string())
        }
        OrderChoice::Hold => {
            let went = engine.order_hold(selected, at, append);
            (went == 0).then(|| NO_WAY.to_string())
        }
        OrderChoice::Arm(true) => {
            engine.order_arm(selected);
            Some("They go for guns and armour".to_string())
        }
        OrderChoice::Arm(false) => {
            engine.order_disarm(selected);
            Some("They put their arms away".to_string())
        }
        OrderChoice::CancelOrders => {
            for &who in selected {
                engine.clear_orders(who);
            }
            Some("Orders cancelled".to_string())
        }
        OrderChoice::GiveBunk(id) => {
            engine.give_bunk(at, id);
            Some(format!("{} sleeps here now", row.label))
        }
        OrderChoice::Switch(on) => {
            engine.switch_machine(at, on);
            None
        }
        OrderChoice::Page(_)
        | OrderChoice::Look(_)
        | OrderChoice::Fabricator
        | OrderChoice::TakeControls
        | OrderChoice::Console
        | OrderChoice::Things
        | OrderChoice::UnderFloor
        | OrderChoice::WireRule
        | OrderChoice::MedicalOrders(_)
        | OrderChoice::Materials
        | OrderChoice::Parts
        | OrderChoice::MoveBodies(_)
        | OrderChoice::SystemMap => None,
    }
}

/// Order `deed` for the bodies `ids`, and say who sees to it.
pub(in crate::app::graphics) fn give_bodies(
    engine: &mut GameEngine,
    selected: &[Entity],
    ids: &[u64],
    deed: Deed,
    append: bool,
    label: &str,
) -> String {
    let went = engine.order_bodies(selected, ids, deed, append);
    match went[..] {
        [who] if ids.len() == 1 => format!("{}: {label}", engine.person_name(who)),
        [] => {
            // Nobody of them can: it waits for someone who can.
            let why = no_body_work(deed);
            format!("{why}. Crew see to it once they can")
        }
        _ => format!("{} people: {label}", went.len()),
    }
}

pub(in crate::app::graphics) const NO_GUN: &str = "Nobody selected has a loaded gun in hand";
pub(in crate::app::graphics) const NO_WAY: &str = "Nobody selected can get there";

/// Why nobody can do `deed` with a body as things are.
fn no_body_work(deed: Deed) -> &'static str {
    match deed {
        Deed::Morgue => "Nobody can take them, or there is no morgue tray",
        Deed::Burn { .. } => "Nobody can, or no incinerator is free with power",
        Deed::Space { .. } => "Nobody can: no ejection chute is free, and nobody wears a suit",
        Deed::Move(_) => "Nobody can take them there",
        Deed::Strip => "Nobody can, or there is nothing left to take",
    }
}

/// Why nobody can do `order` as things are.
fn refusal(order: PawnOrder) -> &'static str {
    match order {
        PawnOrder::Build { .. } | PawnOrder::Repair(_) => "Nobody selected has the materials",
        PawnOrder::PickUp { .. } => "Nobody selected has room for it",
        PawnOrder::Drop { .. } | PawnOrder::Bring { .. } => "No room for it there",
        PawnOrder::Refuel { .. } | PawnOrder::Stock { .. } => "It takes no more of that",
        PawnOrder::Refine { .. } => "It is off, or has no ore",
        PawnOrder::Fabricate { .. } => "It takes more skill than they have",
        PawnOrder::Attack { .. } => NO_GUN,
        PawnOrder::Hold(_) => NO_WAY,
        PawnOrder::Breach { .. } => "It takes a breaching charge, or a cutter with a cell",
        PawnOrder::Loot { .. } => "There is nothing left to take",
        PawnOrder::Body { deed, .. } => no_body_work(deed),
        PawnOrder::Farm(_) => "It needs nothing now",
        PawnOrder::Fly(_) => "Nobody selected can take the helm",
        PawnOrder::ManSensors(_) => "There is nothing left to find",
        PawnOrder::Use { .. } => "It would do nothing for them now",
        PawnOrder::Move(_) | PawnOrder::Deconstruct(_) | PawnOrder::CancelSite(_) => {
            "That can't be done now"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use starstrata::game::pawn_orders::OrderQueue;

    /// The demo scene in the free camera, with everyone in view.
    fn scene() -> (GameEngine, Vec<Entity>) {
        let mut engine = GameEngine::new_demo_scene();
        engine.tick();
        engine.release_player();
        // Everyone of ours in view (not the derelict's raider).
        let everyone = engine.people_in_view().into_iter().map(|p| p.who);
        let everyone = everyone.filter(|&w| engine.can_command(w)).collect();
        (engine, everyone)
    }

    fn orders(engine: &GameEngine, who: Entity) -> usize {
        let queue = engine.ecs.get::<OrderQueue>(who);
        queue.map_or(0, |q| q.orders.len())
    }

    fn row(choice: OrderChoice) -> OrderRow {
        OrderRow {
            label: "Deconstruct".to_string(),
            able: true,
            choice,
        }
    }

    #[test]
    fn moving_is_for_everyone_and_shift_adds() {
        let (mut engine, everyone) = scene();
        let at = engine.person_position(id(&engine, everyone[0])).unwrap();
        let here = row(OrderChoice::MoveHere);
        assert_eq!(give(&mut engine, &everyone, at, &here, false), None);
        assert!(everyone.iter().all(|&w| orders(&engine, w) == 1));
        give(&mut engine, &everyone, at, &here, true);
        assert!(everyone.iter().all(|&w| orders(&engine, w) == 2));
        give(&mut engine, &everyone, at, &here, false);
        assert!(everyone.iter().all(|&w| orders(&engine, w) == 1));
    }

    #[test]
    fn a_job_is_for_one_and_says_who_or_why_not() {
        let (mut engine, everyone) = scene();
        let at = engine.person_position(id(&engine, everyone[0])).unwrap();
        let job = |order| row(OrderChoice::Order(order));
        let deconstruct = job(PawnOrder::Deconstruct(at));
        let said = give(&mut engine, &everyone, at, &deconstruct, false).unwrap();
        assert!(said.ends_with(": Deconstruct"), "{said}");
        let busy = everyone.iter().filter(|&&w| orders(&engine, w) > 0).count();
        assert_eq!(busy, 1);
        let gone = job(PawnOrder::PickUp {
            item: u64::MAX,
            from: at,
        });
        let said = give(&mut engine, &everyone, at, &gone, false).unwrap();
        assert_eq!(said, "Nobody selected has room for it");
        let nobody = give(&mut engine, &[], at, &deconstruct, false).unwrap();
        assert_eq!(nobody, NO_WAY);
    }

    #[test]
    fn cancel_orders_takes_back_everyones() {
        let (mut engine, everyone) = scene();
        let at = engine.person_position(id(&engine, everyone[0])).unwrap();
        give(
            &mut engine,
            &everyone,
            at,
            &row(OrderChoice::MoveHere),
            false,
        );
        let cancel = row(OrderChoice::CancelOrders);
        let said = give(&mut engine, &everyone, at, &cancel, false);
        assert_eq!(said.as_deref(), Some("Orders cancelled"));
        assert!(everyone.iter().all(|&w| orders(&engine, w) == 0));
    }

    fn id(engine: &GameEngine, who: Entity) -> u64 {
        engine
            .ecs
            .get::<starstrata::game::world::PersistId>(who)
            .unwrap()
            .0
    }
}
