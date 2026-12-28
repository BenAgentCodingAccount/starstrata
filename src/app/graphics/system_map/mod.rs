//! The system map as a screen, over the game going on behind it. Opened
//! from a helm (`helm`) it can send that ship to the site chosen; opened
//! from anywhere else (M, the bar's button, a sensor console) it shows the
//! same and pings, but flies nothing. The wheel zooms where the mouse is, a
//! drag moves the plot, and a double click on a body goes to it.

use std::cell::{Cell, Ref, RefCell};
use std::time::{Duration, Instant};

use starstrata::game::sector::{BodyId, SectorId};
use starstrata::game::view::SystemMapView;
use starstrata::game::world::PlayerCommand;
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::{
    first_choice, map_plot, map_target, next_choice, system_map_elements, system_map_hit,
    MapCamera, MapHit, MapIcons, MapPick, UiElement,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::possession::DOUBLE_CLICK;
use super::screens::{Cx, Outcome, Screen};
use super::tick_cache::TickCache;

/// How long the camera takes to where it is sent.
const GLIDE: Duration = Duration::from_millis(260);

/// The camera on its way.
#[derive(Clone, Copy)]
struct Glide {
    from: MapCamera,
    to: MapCamera,
    since: Instant,
}

impl Glide {
    fn still(at: MapCamera) -> Self {
        Self {
            from: at,
            to: at,
            since: Instant::now(),
        }
    }

    fn now(&self) -> MapCamera {
        let gone = self.since.elapsed().as_secs_f64() / GLIDE.as_secs_f64();
        if gone >= 1.0 || self.from.is_at(&self.to) {
            return self.to;
        }
        self.from.toward(self.to, (1.0 - gone).powi(3))
    }

    fn moves(&self) -> bool {
        !self.from.is_at(&self.to) && self.since.elapsed() < GLIDE
    }
}

pub(super) struct SystemMapScreen {
    helm: bool,
    icons: MapIcons,
    chosen: MapPick,
    cursor: Option<(i32, i32)>,
    /// What was clicked last, and when: a second click soon after engages
    /// the drive for a site, and shows a body closer.
    clicked: Option<(MapPick, Instant)>,
    /// Where the camera is; set when the size of the window is known.
    camera: Cell<Option<Glide>>,
    /// The pixel the plot is held at while it is dragged.
    grab: Option<(i32, i32)>,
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
            camera: Cell::new(None),
            grab: None,
            view: RefCell::default(),
        }
    }

    /// The camera; at first where the ship is.
    fn glide(&self, view: &SystemMapView, win: (u32, u32)) -> Glide {
        let glide = self
            .camera
            .get()
            .unwrap_or_else(|| Glide::still(MapCamera::ship(view, map_plot(win))));
        self.camera.set(Some(glide));
        glide
    }

    /// Send the camera to `to`, smoothly.
    fn send(&self, view: &SystemMapView, win: (u32, u32), to: MapCamera) {
        let from = self.glide(view, win).now();
        let since = Instant::now();
        self.camera.set(Some(Glide { from, to, since }));
    }

    /// Closer by `notches`, about pixel `at`.
    fn zoom(&self, view: &SystemMapView, win: (u32, u32), notches: i32, at: (i32, i32)) {
        let to = self.glide(view, win).to;
        self.send(view, win, to.zoomed(view, map_plot(win), notches, at));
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
        let view = self.view(engine);
        let camera = self.glide(&view, win).now();
        system_map_hit(&view, win, (&camera, self.chosen), at)
    }

    /// What a key does.
    fn key(&self, input: StarstrataInput, engine: &GameEngine, win: (u32, u32)) -> MapHit {
        use StarstrataInput as I;
        let view = self.view(engine);
        let camera = self.glide(&view, win).to;
        let next = |forward| MapHit::Pick(next_choice(&view, win, (&camera, self.chosen), forward));
        match input {
            // M again closes it.
            I::Back | I::Interact | I::ItemMenu => MapHit::Close,
            I::Down | I::Right => next(true),
            I::Up | I::Left => next(false),
            I::Confirm => match map_target(&view, self.chosen) {
                Some(site) => MapHit::Engage(site.id),
                None => MapHit::Panel,
            },
            I::ZoomIn => MapHit::Zoom { closer: true },
            I::ZoomOut => MapHit::Zoom { closer: false },
            _ => MapHit::Panel,
        }
    }

    /// Opened looking at body `id`, chosen.
    #[cfg(test)]
    pub fn look_at(&mut self, id: BodyId, engine: &GameEngine, backend: &RenderBackend) {
        self.chosen = MapPick::Body(id);
        let to = MapCamera::on(&self.view(engine), map_plot(win(backend)), id);
        self.camera.set(Some(Glide::still(to)));
    }

    /// Show body `id` and what is round it.
    fn go(&self, id: BodyId, engine: &GameEngine, win: (u32, u32)) {
        let view = self.view(engine);
        self.send(&view, win, MapCamera::on(&view, map_plot(win), id));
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
        let win = win(backend);
        let camera = self.glide(&view, win).now();
        let looks = (&camera, self.chosen);
        system_map_elements(&view, &self.icons, win, looks, self.cursor)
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
        self.grab = None;
    }

    fn drag(&mut self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) {
        let at = (at.0 as i32, at.1 as i32);
        self.cursor = Some(at);
        let win = win(backend);
        let held = map_plot(win).contains(at.0, at.1).then_some(at);
        let Some(from) = self.grab.or(held) else {
            return;
        };
        let view = self.view(engine);
        let by = (at.0 - from.0, at.1 - from.1);
        let to = self.glide(&view, win).now();
        let to = to.dragged(&view, map_plot(win), by);
        self.camera.set(Some(Glide::still(to)));
        drop(view);
        self.grab = Some(at);
    }

    fn takes_wheel(&self) -> bool {
        true
    }

    fn wheel(
        &mut self,
        notches: i32,
        at: (f32, f32),
        engine: &GameEngine,
        backend: &mut RenderBackend,
    ) {
        let (win, at) = (win(backend), (at.0 as i32, at.1 as i32));
        if map_plot(win).contains(at.0, at.1) {
            self.zoom(&self.view(engine), win, notches, at);
        }
    }

    fn blocks_held_zoom(&self) -> bool {
        true
    }

    fn animating(&self) -> bool {
        self.camera.get().is_some_and(|g| g.moves())
    }

    fn handle(
        &mut self,
        input: StarstrataInput,
        click: Option<(f32, f32)>,
        cx: &mut Cx,
    ) -> Outcome {
        let win = win(cx.backend);
        let hit = match click {
            Some(at) => self.hit_at(at, cx.engine, win),
            None => self.key(input, cx.engine, win),
        };
        let held = matches!(hit, MapHit::Plot | MapHit::Pick(_));
        self.grab = click.filter(|_| held).map(|(x, y)| (x as i32, y as i32));
        match hit {
            MapHit::Outside | MapHit::Close => return Outcome::Close,
            MapHit::Panel | MapHit::Plot => {}
            MapHit::Pick(pick) => {
                let now = Instant::now();
                let last = self.clicked.replace((pick, now));
                let twice = last
                    .filter(|_| click.is_some())
                    .is_some_and(|(was, at)| was == pick && now.duration_since(at) <= DOUBLE_CLICK);
                self.chosen = pick;
                match pick {
                    _ if !twice => {}
                    MapPick::Site(id) => {
                        if self.engage(id, cx) {
                            return Outcome::Close;
                        }
                    }
                    MapPick::Body(id) => self.go(id, cx.engine, win),
                }
            }
            MapHit::Ship => {
                let view = self.view(cx.engine);
                self.send(&view, win, MapCamera::ship(&view, map_plot(win)));
            }
            MapHit::Go(id) => self.go(id, cx.engine, win),
            MapHit::Zoom { closer } => {
                let notches = if closer { 2 } else { -2 };
                let (x, y) = map_plot(win).centre();
                self.zoom(&self.view(cx.engine), win, notches, (x, y));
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
