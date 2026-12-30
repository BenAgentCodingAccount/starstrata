//! A wall screen seen large ([`starstrata::render::ui::wall_screen`]): its
//! graph is zoomed with the wheel and moved by dragging, and what it shows
//! is picked from a list, with nobody possessed or from beside it.

use starstrata::game::world::{Heading, Position, Shows};
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::holo::Shown;
use starstrata::render::ui::wall_screen::{
    wall_screen_elements, wall_screen_hit, GraphView, WallScreenHit, WallScreenSheet,
};
use starstrata::render::ui::UiElement;
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{Cx, Outcome, Screen};

/// The screen that hangs over `on` on its `wall`.
pub(in crate::app::graphics) struct WallScreen {
    on: Position,
    wall: Heading,
    view: GraphView,
    cursor: Option<(i32, i32)>,
    /// Where the graph was taken hold of, and how it was seen then.
    held: Option<(usize, GraphView)>,
}

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

impl WallScreen {
    /// The screen on the wall `at`, or over it.
    pub fn open(engine: &GameEngine, at: Position) -> Option<Self> {
        let (on, wall) = engine.screens_at(at).into_iter().next()?;
        Some(Self::of(on, wall))
    }

    /// The one the possessed person stands before.
    pub fn ahead(engine: &GameEngine) -> Option<Self> {
        let (at, facing) = (engine.player_position()?, engine.player_facing()?);
        let there = engine.player_adrift().is_none() && engine.screen(at, facing).is_some();
        there.then(|| Self::of(at, facing))
    }

    fn of(on: Position, wall: Heading) -> Self {
        Self {
            on,
            wall,
            view: GraphView::default(),
            cursor: None,
            held: None,
        }
    }

    /// Why nobody can change it now.
    fn fixed(&self, engine: &GameEngine) -> Option<&'static str> {
        let grid = engine.grids().get(self.on.grid);
        if !grid.is_some_and(|g| g.owner.is_player()) {
            return Some("Not yours to change");
        }
        engine.player()?;
        let near = |p: Position| {
            let joined = engine.screens_joined(self.on, self.wall);
            let beside = |s: &Position| p.x.abs_diff(s.x) <= 1 && p.y.abs_diff(s.y) <= 1;
            (p.grid, p.z) == (self.on.grid, self.on.z) && joined.iter().any(beside)
        };
        let beside = engine.player_position().is_some_and(near);
        (!beside).then_some("Go up to it to change it")
    }

    /// Have `f` look at what the window shows; `None` with the screen gone.
    fn with_sheet<T>(
        &self,
        engine: &GameEngine,
        f: impl FnOnce(&WallScreenSheet, &[Shows]) -> T,
    ) -> Option<T> {
        let (shows, powered) = engine.screen(self.on, self.wall)?;
        let face = || Shown::new(engine.defs(), engine.face(self.on.grid, shows));
        let shown = powered.then(face);
        let all = engine.defs().displays.all_shows();
        let choices = all.iter().map(|&s| (engine.shows_name(s), s == shows));
        let sheet = WallScreenSheet {
            title: "Screen",
            shown: shown.as_ref(),
            choices: &choices.collect::<Vec<_>>(),
            fixed: self.fixed(engine),
            view: self.view,
        };
        Some(f(&sheet, &all))
    }

    fn hit_at(&self, at: (f32, f32), engine: &GameEngine, win: (u32, u32)) -> WallScreenHit {
        let at = (at.0 as i32, at.1 as i32);
        let hit = self.with_sheet(engine, |s, _| wall_screen_hit(s, win, at));
        hit.unwrap_or(WallScreenHit::Outside)
    }

    /// How many entries its graph has.
    fn length(&self, engine: &GameEngine) -> usize {
        let long = self.with_sheet(engine, |s, _| {
            let graph = s.shown?.face.graph.as_ref()?;
            graph.series.iter().map(|s| s.values.len()).max()
        });
        long.flatten().unwrap_or(0)
    }

    fn zoom(&mut self, notches: i32, at: usize, engine: &GameEngine) {
        self.view = self.view.zoomed(self.length(engine), notches, at);
    }

    /// A quarter of what is seen towards the newest, or the oldest.
    fn step(&mut self, by: i32, engine: &GameEngine) {
        let len = self.length(engine);
        let (first, last) = self.view.span(len);
        let quarter = ((last - first) / 4).max(1) as i32;
        self.view = self.view.moved(len, by * quarter);
    }
}

impl Screen for WallScreen {
    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        let win = win(backend);
        let drawn = self.with_sheet(engine, |s, _| wall_screen_elements(s, win, self.cursor));
        drawn.unwrap_or_default()
    }

    fn selected(&mut self) -> Option<&mut usize> {
        None
    }

    fn hit(&self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) -> MenuHit {
        match self.hit_at(at, engine, win(backend)) {
            WallScreenHit::Outside => MenuHit::Outside,
            WallScreenHit::Close => MenuHit::Close,
            _ => MenuHit::Panel,
        }
    }

    fn point(&mut self, at: (f32, f32), _: &GameEngine, _: &mut RenderBackend) {
        self.cursor = Some((at.0 as i32, at.1 as i32));
        self.held = None;
    }

    fn drag(&mut self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) {
        self.cursor = Some((at.0 as i32, at.1 as i32));
        let WallScreenHit::Graph(to) = self.hit_at(at, engine, win(backend)) else {
            return;
        };
        let (from, was) = *self.held.get_or_insert((to, self.view));
        let len = self.length(engine);
        let (first, last) = was.span(len);
        let by = (from as i32 - to as i32) * (last - first) as i32 / 1000;
        self.view = was.moved(len, by);
    }

    fn handle(
        &mut self,
        input: StarstrataInput,
        click: Option<(f32, f32)>,
        cx: &mut Cx,
    ) -> Outcome {
        use StarstrataInput as I;
        const MIDDLE: usize = 500;
        let hit = match (click, input) {
            (Some(at), _) => self.hit_at(at, cx.engine, win(cx.backend)),
            (None, I::Back | I::Interact | I::Confirm) => WallScreenHit::Close,
            (None, I::Up | I::FaceUp | I::ZoomIn) => WallScreenHit::Nearer,
            (None, I::Down | I::FaceDown | I::ZoomOut) => WallScreenHit::Farther,
            (None, I::Left | I::FaceLeft) => {
                self.step(-1, cx.engine);
                WallScreenHit::Panel
            }
            (None, I::Right | I::FaceRight) => {
                self.step(1, cx.engine);
                WallScreenHit::Panel
            }
            _ => WallScreenHit::Panel,
        };
        match hit {
            WallScreenHit::Outside | WallScreenHit::Close => return Outcome::Close,
            WallScreenHit::Panel | WallScreenHit::Graph(_) => {}
            WallScreenHit::Nearer => self.zoom(2, MIDDLE, cx.engine),
            WallScreenHit::Farther => self.zoom(-2, MIDDLE, cx.engine),
            WallScreenHit::All => self.view = GraphView::default(),
            WallScreenHit::Choice(n) => {
                let shows = cx.engine.defs().displays.all_shows()[n];
                cx.engine.set_screen(self.on, self.wall, shows);
                self.view = GraphView::default();
            }
        }
        Outcome::Stay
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
        if let WallScreenHit::Graph(at) = self.hit_at(at, engine, win(backend)) {
            self.zoom(notches, at, engine);
        }
    }

    fn blocks_held_zoom(&self) -> bool {
        true
    }

    fn releases_held_on_close(&self) -> bool {
        true
    }

    fn stale(&self, engine: &GameEngine) -> bool {
        engine.screen(self.on, self.wall).is_none()
    }
}

#[cfg(test)]
mod tests;
