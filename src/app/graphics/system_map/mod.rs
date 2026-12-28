//! The system map as a screen, over the game going on behind it. Opened
//! from a helm (`helm`) it can send that ship to the site chosen; opened
//! from anywhere else (M, the bar's button, a sensor console) it shows the
//! same and pings, but flies nothing. The wheel zooms where the mouse is, a
//! drag moves the plot, and a double click on a body goes to it. While a
//! ping is aimed its cone follows the mouse, the wheel makes it narrower or
//! wider, and a click sends it; keys do the same.

use std::cell::{Cell, Ref, RefCell};
use std::time::{Duration, Instant};

use starstrata::game::sector::{BodyId, SectorId};
use starstrata::game::sensors::PingAim;
use starstrata::game::view::SystemMapView;
use starstrata::game::world::PlayerCommand;
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::{
    aim_at, first_aim, first_choice, map_plot, map_target, next_choice, system_map_elements,
    system_map_hit, wider, MapCamera, MapHit, MapIcons, MapPick, UiElement,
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
    /// The ping being aimed.
    aim: Option<PingAim>,
    /// How wide the last one was, for the next.
    width: Option<u16>,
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
            aim: None,
            width: None,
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
        system_map_hit(&view, win, (&camera, self.chosen, self.aim), at)
    }

    /// What a key does.
    fn key(&self, input: StarstrataInput, engine: &GameEngine, win: (u32, u32)) -> MapHit {
        use StarstrataInput as I;
        let view = self.view(engine);
        let camera = self.glide(&view, win).to;
        if self.aim.is_some() {
            match input {
                I::Back => return MapHit::Aim,
                I::Confirm => return MapHit::Ping,
                _ => {}
            }
        }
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

    /// Start aiming at what the mouse is over, or stop.
    fn toggle_aim(&mut self, engine: &GameEngine, win: (u32, u32)) {
        if let Some(aim) = self.aim.take() {
            self.width = Some(aim.width);
            return;
        }
        // Its button is off then, and the strip says why.
        if self.view(engine).ping.check.is_err() {
            return;
        }
        let first = first_aim(&self.view(engine));
        let width = self.width.unwrap_or(first.width);
        self.aim = Some(PingAim { width, ..first });
        self.follow(engine, win);
    }

    /// Turn the ping being aimed to where the mouse is on the plot.
    fn follow(&mut self, engine: &GameEngine, win: (u32, u32)) {
        let plot = map_plot(win);
        let over = self.cursor.filter(|&(x, y)| plot.contains(x, y));
        if let (Some(aim), Some(at)) = (self.aim, over) {
            let view = self.view(engine);
            let camera = self.glide(&view, win).now();
            let aim = aim_at(&view, plot, &camera, aim, at);
            drop(view);
            self.aim = Some(aim);
        }
    }

    /// What a key does to the ping being aimed; whether it did.
    fn turn(&mut self, input: StarstrataInput, engine: &GameEngine) -> bool {
        use StarstrataInput as I;
        /// Five degrees.
        const STEP: u16 = 910;
        let Some(aim) = self.aim else {
            return false;
        };
        let turned = |angle| PingAim { angle, ..aim };
        let aim = match input {
            I::Left => turned(aim.angle.wrapping_sub(STEP)),
            I::Right => turned(aim.angle.wrapping_add(STEP)),
            I::Up => wider(&self.view(engine), aim, -1),
            I::Down => wider(&self.view(engine), aim, 1),
            _ => return false,
        };
        self.aim = Some(aim);
        true
    }

    /// Send the ping the way it is aimed, or say why not.
    fn send_ping(&mut self, cx: &mut Cx) {
        let Some(aim) = self.aim.take() else {
            return;
        };
        self.width = Some(aim.width);
        let radar = self.view(cx.engine).ping.check;
        if let Err(why) = radar.and_then(|at| cx.engine.ping(at, aim)) {
            cx.ui.say(why);
        }
        self.view.borrow_mut().forget();
    }

    /// Aiming a ping at pixel `at`.
    #[cfg(test)]
    pub fn aim_toward(&mut self, at: (i32, i32), engine: &GameEngine, backend: &mut RenderBackend) {
        self.cursor = Some(at);
        self.toggle_aim(engine, win(backend));
        let at = (at.0 as f32, at.1 as f32);
        self.wheel(2, at, engine, backend);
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
        let looks = (&camera, self.chosen, self.aim);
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

    fn point(&mut self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) {
        self.cursor = Some((at.0 as i32, at.1 as i32));
        self.grab = None;
        self.follow(engine, win(backend));
    }

    fn drag(&mut self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) {
        let at = (at.0 as i32, at.1 as i32);
        self.cursor = Some(at);
        let win = win(backend);
        if self.aim.is_some() {
            self.follow(engine, win);
            return;
        }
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
        if !map_plot(win).contains(at.0, at.1) {
            return;
        }
        if let Some(aim) = self.aim {
            // Up is narrower, and farther.
            let aim = wider(&self.view(engine), aim, -notches);
            self.aim = Some(aim);
        } else {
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
        if click.is_none() && self.turn(input, cx.engine) {
            return Outcome::Stay;
        }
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
            MapHit::Aim => self.toggle_aim(cx.engine, win),
            MapHit::Ping => {
                // Where the click was, if the mouse got there unseen.
                if let Some((x, y)) = click {
                    self.cursor = Some((x as i32, y as i32));
                    self.follow(cx.engine, win);
                }
                self.send_ping(cx);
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
