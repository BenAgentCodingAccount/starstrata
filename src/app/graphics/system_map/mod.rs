//! The system map as a screen, over the game going on behind it. Opened
//! from a helm (`helm`) it can send that ship to the site chosen; opened
//! from anywhere else (M, the bar's button, a sensor console) it shows the
//! same and pings, but flies nothing.

use std::cell::{Ref, RefCell};
use std::time::Instant;

use starstrata::game::sector::SectorId;
use starstrata::game::view::SystemMapView;
use starstrata::game::world::PlayerCommand;
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::{
    first_choice, next_choice, system_map_elements, system_map_hit, MapHit, MapIcons, UiElement,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::possession::DOUBLE_CLICK;
use super::screens::{Cx, Outcome, Screen};
use super::tick_cache::TickCache;

pub(super) struct SystemMapScreen {
    helm: bool,
    icons: MapIcons,
    chosen: SectorId,
    cursor: Option<(i32, i32)>,
    /// The site clicked last, and when: a second click soon after engages.
    clicked: Option<(SectorId, Instant)>,
    /// What it shows, found once a tick.
    view: RefCell<TickCache<Option<SystemMapView>>>,
}

impl SystemMapScreen {
    /// The map; with `helm`, for the ship at whose helm the player is.
    pub fn open(engine: &GameEngine, helm: bool) -> Self {
        Self {
            helm,
            icons: MapIcons::of(engine.defs()),
            chosen: first_choice(&engine.system_map_view(helm)),
            cursor: None,
            clicked: None,
            view: RefCell::default(),
        }
    }

    fn view(&self, engine: &GameEngine) -> Ref<'_, SystemMapView> {
        let find = || Some(engine.system_map_view(self.helm));
        self.view.borrow_mut().refresh(engine.tick_count(), 1, find);
        Ref::map(self.view.borrow(), |v| {
            v.get().as_ref().expect("just found")
        })
    }

    fn hit_at(&self, (x, y): (f32, f32), engine: &GameEngine, win: (u32, u32)) -> MapHit {
        let at = (x as i32, y as i32);
        system_map_hit(&self.view(engine), win, self.chosen, at)
    }

    /// What a key does.
    fn key(&self, input: StarstrataInput, engine: &GameEngine) -> MapHit {
        use StarstrataInput as I;
        let next = |forward| MapHit::Site(next_choice(&self.view(engine), self.chosen, forward));
        match input {
            // M again closes it.
            I::Back | I::Interact | I::ItemMenu => MapHit::Close,
            I::Down | I::Right => next(true),
            I::Up | I::Left => next(false),
            I::Confirm => MapHit::Engage(self.chosen),
            _ => MapHit::Panel,
        }
    }

    /// Engage the drive for `to`, or say why not. Whether it was told to.
    fn engage(&self, to: SectorId, cx: &mut Cx) -> bool {
        match self.view(cx.engine).site(to).and_then(|s| s.drive) {
            Some(Ok(())) => {
                cx.engine.enqueue(PlayerCommand::Transit { to });
                return true;
            }
            Some(Err(why)) => cx.ui.say(why),
            None => {}
        }
        false
    }
}

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

impl Screen for SystemMapScreen {
    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        let view = self.view(engine);
        system_map_elements(&view, &self.icons, win(backend), self.chosen, self.cursor)
    }

    fn selected(&mut self) -> Option<&mut usize> {
        None
    }

    fn hit(&self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) -> MenuHit {
        match self.hit_at(at, engine, win(backend)) {
            MapHit::Outside => MenuHit::Outside,
            MapHit::Close => MenuHit::Close,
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
        let hit = match click {
            Some(at) => self.hit_at(at, cx.engine, win(cx.backend)),
            None => self.key(input, cx.engine),
        };
        match hit {
            MapHit::Outside | MapHit::Close => return Outcome::Close,
            MapHit::Panel => {}
            MapHit::Site(id) => {
                let now = Instant::now();
                let last = self.clicked.replace((id, now)).filter(|_| click.is_some());
                let twice = last
                    .is_some_and(|(was, at)| was == id && now.duration_since(at) <= DOUBLE_CLICK);
                self.chosen = id;
                if twice && self.engage(id, cx) {
                    return Outcome::Close;
                }
            }
            MapHit::Ping => {
                let radar = self.view(cx.engine).ping.check;
                if let Err(why) = radar.and_then(|at| cx.engine.ping(at)) {
                    cx.ui.say(why);
                }
                self.view.borrow_mut().forget();
            }
            MapHit::Engage(to) => {
                if self.engage(to, cx) {
                    return Outcome::Close;
                }
            }
        }
        Outcome::Stay
    }

    fn releases_held_on_close(&self) -> bool {
        true
    }

    /// One opened at a helm closes once the player is no longer there.
    fn stale(&self, engine: &GameEngine) -> bool {
        self.helm && engine.piloting().is_none()
    }
}

#[cfg(test)]
mod tests;
