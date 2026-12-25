//! Tests of the activity log's panel in the window: its key, its tabs, its
//! search box, scrolling and going to where something happened.

use super::*;
use starstrata::game::activity::{Entry, Tone};
use starstrata::game::world::Position;
use starstrata::render::terminal::TerminalRenderer;

const W: u32 = 1280;
const H: u32 = 720;

struct Window {
    engine: GameEngine,
    backend: RenderBackend,
    handler: WinitInputHandler,
    ui: UiState,
}

impl Window {
    /// The demo with nobody possessed, `n` entries in its log: every
    /// third one combat, the rest construction.
    fn new(n: u64) -> Self {
        let mut backend = RenderBackend::new(Box::new(TerminalRenderer::new()));
        backend.resize(W, H).unwrap();
        let mut engine = GameEngine::new_demo_scene();
        engine.release_player();
        let mut window = Self {
            engine,
            backend,
            handler: WinitInputHandler {
                window_size: (W, H),
                ..Default::default()
            },
            ui: UiState::default(),
        };
        for i in 0..n {
            window.write(i);
        }
        window
    }

    fn write(&mut self, i: u64) {
        let topic = match i % 3 {
            0 => Topic::Combat,
            _ => Topic::Construction,
        };
        let entry = Entry {
            tick: i,
            topic,
            tone: Tone::Plain,
            text: format!("Entry {i} of Many"),
            at: Some(Position::primary(12, 9)),
        };
        let mut log = self
            .engine
            .ecs
            .resource_mut::<starstrata::game::activity::ActivityLog>();
        log.entries.push_back(entry);
        log.written += 1;
        refresh(&self.engine, &mut self.ui);
    }

    fn give(&mut self, given: StarstrataInput) -> bool {
        let taken = key(given, &mut self.ui)
            || click(
                given,
                &mut self.engine,
                &mut self.backend,
                &self.handler,
                &mut self.ui,
            );
        refresh(&self.engine, &mut self.ui);
        taken
    }

    fn room(&self) -> Room {
        room(&self.engine, &self.backend, &self.ui)
    }

    /// Left-click the first pixel that is `hit`.
    fn click(&mut self, hit: LogHit) -> bool {
        let room = self.room();
        let r = activity_rect(self.ui.activity.open, room);
        let mut all = (r.y..r.bottom()).flat_map(|y| (r.x..r.right()).map(move |x| (x, y)));
        let view = self.ui.activity.view();
        let at = all.find(|&at| activity_hit(&view, room, at) == Some(hit));
        let (x, y) = at.unwrap_or_else(|| panic!("no {hit:?}"));
        self.give(StarstrataInput::MouseLeft { x, y })
    }

    /// Turn the wheel over the middle of the panel.
    fn wheel(&mut self, notches: i32) {
        let (x, y) = activity_rect(self.ui.activity.open, self.room()).centre();
        self.handler.cursor = Some((f64::from(x), f64::from(y)));
        self.handler.wheel = notches;
        wheel(&self.engine, &self.backend, &mut self.handler, &mut self.ui);
    }
}

#[test]
fn its_key_and_its_bar_open_and_close_it() {
    let mut w = Window::new(3);
    assert!(w.give(StarstrataInput::ToggleActivityLog));
    assert!(w.ui.activity.open);
    assert!(w.click(LogHit::Toggle));
    assert!(!w.ui.activity.open);
    assert!(w.click(LogHit::Toggle), "the bar opens it");
    assert!(w.ui.activity.open);
    assert!(!w.give(StarstrataInput::MouseLeft { x: 600, y: 60 }));
}

#[test]
fn tabs_and_words_pick_the_entries() {
    let mut w = Window::new(30);
    w.give(StarstrataInput::ToggleActivityLog);
    assert_eq!(w.ui.activity.lines.len(), 30);
    w.click(LogHit::Tab(Some(Topic::Combat)));
    assert_eq!(w.ui.activity.lines.len(), 10);
    w.click(LogHit::Search);
    assert!(w.ui.activity.wants_text());
    for c in "MANY 27".chars() {
        assert!(w.give(StarstrataInput::TextChar(c)));
    }
    assert_eq!(w.ui.activity.lines.len(), 1, "any case, any order");
    assert!(w.give(StarstrataInput::Back), "Esc only ends the typing");
    assert!(!w.ui.activity.wants_text() && w.ui.activity.open);
    assert!(!w.give(StarstrataInput::Back));
    w.click(LogHit::Clear);
    assert_eq!(w.ui.activity.lines.len(), 10);
}

#[test]
fn the_skill_ups_tab_shows_only_levels_gained() {
    let mut w = Window::new(9);
    let mut log = w
        .engine
        .ecs
        .resource_mut::<starstrata::game::activity::ActivityLog>();
    for i in [2, 5] {
        log.entries[i].topic = Topic::Skills;
    }
    w.give(StarstrataInput::ToggleActivityLog);
    w.click(LogHit::Tab(Some(Topic::Skills)));
    let shown: Vec<u64> = w.ui.activity.lines.iter().map(|l| l.number).collect();
    assert_eq!(shown, [2, 5]);
    w.click(LogHit::Tab(None));
    assert_eq!(w.ui.activity.lines.len(), 9);
}

#[test]
fn it_follows_the_newest_until_scrolled_back() {
    let mut w = Window::new(200);
    w.give(StarstrataInput::ToggleActivityLog);
    w.write(200);
    assert_eq!(w.ui.activity.end(), 201);
    w.wheel(2);
    let end = w.ui.activity.end();
    assert_eq!(end, 201 - 2 * NOTCH);
    w.write(201);
    assert_eq!(w.ui.activity.end(), end, "it stays put");
    w.wheel(1000);
    assert_eq!(
        w.ui.activity.end(),
        first_end(&w.ui.activity.view(), w.room())
    );
    w.click(LogHit::Newest);
    assert_eq!(w.ui.activity.end(), 202);
}

#[test]
fn the_wheel_away_from_it_is_left_for_the_zoom() {
    let mut w = Window::new(200);
    w.give(StarstrataInput::ToggleActivityLog);
    w.handler.cursor = Some((600.0, 60.0));
    w.handler.wheel = 3;
    wheel(&w.engine, &w.backend, &mut w.handler, &mut w.ui);
    assert_eq!((w.ui.activity.end(), w.handler.wheel), (200, 3));
}

#[test]
fn a_click_on_an_entry_goes_to_where_it_happened() {
    let mut w = Window::new(3);
    w.give(StarstrataInput::ToggleActivityLog);
    w.engine.look_at_grid(w.engine.grids_to_look_at()[1]);
    let elsewhere = w.engine.view_grid().id;
    w.click(LogHit::Entry(1));
    assert_ne!(w.engine.view_grid().id, elsewhere);
}

#[test]
fn possessed_it_keeps_clear_of_them_and_their_health() {
    let mut w = Window::new(3);
    w.engine = GameEngine::new_demo_scene();
    for open in [false, true] {
        let r = activity_rect(open, w.room());
        assert!(r.x > (W / 2) as i32 && r.bottom() <= health_hud::top_edge((W, H)));
    }
}
