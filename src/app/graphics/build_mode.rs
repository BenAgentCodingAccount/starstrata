//! The free camera's build mode: B (or the bar's Build button) opens a
//! palette of tools ([`super::build_palette`]), and the tool picked plans blueprints with the mouse. Walls, windows, floor,
//! subfloor and what is laid on it are dragged out in a line,
//! walls and windows at a slant too, and in the shape picked
//! ([`super::shape_bar`]); anything else goes on the tile clicked; Mass deconstruct takes the top
//! layer off a dragged rectangle, floor paint paints one at once, and Cancel plans cancels the blueprints
//! and construction sites in one. While a tool is in hand a badge names
//! it ([`badge`]). Before the button
//! is let go, what it would plan shows as it will stand, red where it can't
//! go; R turns it ([`turn`]). Tiles something goes from show amber. Right-click or Esc puts the tool away, as
//! possessing someone does. Presentation only: the planning itself is the
//! engine's ([`GameEngine::place_line`] and the rest).
//!
//! The build screen of the possessed (B with someone possessed) is apart.

use starstrata::game::blueprint::designate::Plan;
use starstrata::game::construction::{SiteAction, Structure};
use starstrata::game::defs::{Defs, EmblemId, PaintColorId, StockpileFilter};
use starstrata::game::engine::Brush;
use starstrata::game::facing;
use starstrata::game::world::{Art, Heading, Paint, Position, TileKind};
use starstrata::game::GameEngine;
use starstrata::render::build_preview::PreviewTile;
use starstrata::render::RenderBackend;

use super::glue::{camera, window_to_fb};
use super::screens::{MaterialScreen, Purpose};
use super::selection::units;
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

/// What a press in build mode does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum BuildTool {
    /// Not in build mode.
    #[default]
    None,
    /// Plan this: a line of it, or one, by [`draws_lines`].
    Place(SiteAction),
    /// Take down the top layer in a rectangle.
    DeconstructRect,
    /// Cancel the blueprints and sites in a rectangle.
    CancelRect,
    /// Mark a rectangle a stockpile of this kind, or with `None` take the
    /// stockpiles in it away.
    StockpileRect(Option<StockpileFilter>),
    /// Paint the floor of a rectangle, or take its paint off.
    Paint(Brush),
    /// Paint an emblem or words with their middle on the tile clicked.
    Stencil(Stencil, PaintColorId),
}

/// What is painted over several tiles at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stencil {
    Emblem(EmblemId),
    /// [`BuildMode::words`], one tile high, or two.
    Words {
        large: bool,
    },
}

/// The tool in hand and where the left button went down with it.
#[derive(Debug, Default)]
pub(super) struct BuildMode {
    pub tool: BuildTool,
    /// The way R turned what it plans; `None` as it sits by itself.
    pub turned: Option<Heading>,
    /// The paint colour last chosen, kept with no tool in hand.
    pub color: Option<PaintColorId>,
    /// The words last typed to paint, kept too.
    pub words: String,
    /// The makes last chosen in the build window of what has several, kept
    /// too.
    pub makes: Vec<SiteAction>,
    /// The tile pressed on, while the button is down.
    from: Option<Position>,
}

/// What the build mode shows before the button is let go.
#[derive(Debug, Default)]
pub(super) struct Preview {
    /// The things it would plan.
    pub plans: Vec<Plan>,
    /// The tiles a box tool would change.
    pub tiles: Vec<(Position, PreviewTile)>,
    /// The floors it would paint, and how they would be.
    pub paint: Vec<(Position, Paint)>,
}

impl BuildMode {
    /// `tool` in hand, nothing pressed yet.
    pub fn with(tool: BuildTool) -> Self {
        Self {
            tool,
            ..Self::default()
        }
    }

    /// The button went down on `at`.
    #[cfg(test)]
    pub fn press_at(&mut self, at: Position) {
        self.from = Some(at);
    }

    /// Whether a tool is in hand.
    pub fn active(&self) -> bool {
        self.tool != BuildTool::None
    }

    /// Take `tool` in hand, for whatever was.
    pub fn take(&mut self, tool: BuildTool) {
        *self = Self {
            color: self.color,
            makes: std::mem::take(&mut self.makes),
            words: std::mem::take(&mut self.words),
            ..Self::with(tool)
        };
    }

    /// Whether the tool lays or takes up what lies under floors.
    pub fn is_under_floor(&self) -> bool {
        use SiteAction::{Lay, TakeUp};
        matches!(self.tool, BuildTool::Place(Lay(_) | TakeUp(_)))
    }

    /// Put the tool away.
    pub fn stop(&mut self) {
        self.take(BuildTool::None);
    }

    /// The emblem or words in hand, with their colour and the way their top
    /// is.
    fn art(&self) -> Option<(Art<'_>, PaintColorId, Heading)> {
        let BuildTool::Stencil(stencil, color) = self.tool else {
            return None;
        };
        let art = match stencil {
            Stencil::Emblem(id) => Art::Emblem(id),
            Stencil::Words { large } => Art::Words {
                words: &self.words,
                large,
            },
        };
        Some((art, color, self.turned.unwrap_or(Heading::N)))
    }

    /// The way a marking is painted: untouched, as its picture in the
    /// palette shows it.
    fn paint_turn(&self) -> Heading {
        self.turned.unwrap_or(Heading::S)
    }
}

/// Whether `action` is dragged out in a line: walls, windows, floor,
/// subfloor (of any material) and what is laid on subfloor.
pub(super) fn draws_lines(defs: &Defs, action: SiteAction) -> bool {
    let linear = |kind: TileKind| {
        matches!(
            kind,
            TileKind::Wall | TileKind::Window | TileKind::Floor | TileKind::Subfloor
        )
    };
    // A shaped piece goes in one by one: a plain line slants by itself.
    if action.shape().is_some() {
        return false;
    }
    match action {
        SiteAction::Build(s) => matches!(
            s,
            Structure::Wall | Structure::Window | Structure::Floor | Structure::Subfloor
        ),
        SiteAction::BuildMaterial(m) => defs.material(m).is_some_and(|d| linear(d.of)),
        SiteAction::Lay(_) | SiteAction::TakeUp(_) => true,
        _ => false,
    }
}

/// What the badge says while `tool` is in hand, and whether what it would
/// plan has its front `blocked`; `None` without one.
pub(super) fn badge(defs: &Defs, build: &BuildMode, blocked: bool) -> Option<String> {
    let tool = build.tool;
    if tool == BuildTool::None {
        return None;
    }
    let name = tool_name(defs, tool);
    let turns = match tool {
        BuildTool::Place(action) => facing::turns(defs, action) || action.shape().is_some(),
        BuildTool::Paint(brush) => marking_turns(defs, brush),
        BuildTool::Stencil(..) => true,
        _ => false,
    };
    let turn = match tool {
        BuildTool::Place(SiteAction::Lay(_)) => "R to take up instead  ·  ",
        BuildTool::Place(SiteAction::TakeUp(_)) => "R to lay instead  ·  ",
        BuildTool::Place(action) if action.takes_shape(defs) && !turns => {
            "Drag it out, at a slant too  ·  F for shapes  ·  "
        }
        _ if turns => "R to turn  ·  ",
        _ => "",
    };
    let blocked = if blocked {
        "Front is blocked  ·  "
    } else {
        ""
    };
    Some(format!(
        "{name}  ·  {blocked}{turn}right-click or Esc to stop"
    ))
}

/// Whether what `brush` paints looks different turned round.
fn marking_turns(defs: &Defs, brush: Brush) -> bool {
    let Brush::Marking(pattern, _) = brush else {
        return false;
    };
    defs.paint.pattern(pattern).is_some_and(|p| p.turns)
}

/// What `brush` is called: "Floor paint: Border, Red".
fn brush_name(defs: &Defs, brush: Brush) -> String {
    let color = |id| defs.paint.color(id).map_or("", |c| c.name.as_str());
    match brush {
        Brush::Floor(c) => format!("Floor paint: {}", color(c)),
        Brush::Marking(p, c) => {
            let pattern = defs.paint.pattern(p).map_or("", |p| p.name.as_str());
            format!("Floor paint: {pattern}, {}", color(c))
        }
        Brush::Clean => "Remove paint".to_string(),
    }
}

/// What `tool` is called.
pub(super) fn tool_name(defs: &Defs, tool: BuildTool) -> String {
    match tool {
        BuildTool::None => String::new(),
        BuildTool::Place(action) => action.label(defs),
        BuildTool::DeconstructRect => "Mass deconstruct".to_string(),
        BuildTool::CancelRect => "Cancel plans".to_string(),
        BuildTool::StockpileRect(Some(filter)) => {
            format!("Stockpile: {}", defs.stockpile(filter).name)
        }
        BuildTool::StockpileRect(None) => "Remove stockpile".to_string(),
        BuildTool::Paint(brush) => brush_name(defs, brush),
        BuildTool::Stencil(stencil, c) => {
            let color = defs.paint.color(c).map_or("", |c| c.name.as_str());
            let what = match stencil {
                Stencil::Emblem(id) => {
                    let emblem = defs.paint.emblem(id);
                    emblem.map_or(String::new(), |e| e.name.clone())
                }
                Stencil::Words { .. } => "words".into(),
            };
            format!("Floor paint: {what}, {color}")
        }
    }
}

/// The left button went down at framebuffer pixel `fb` with a tool in hand.
pub(super) fn press(
    fb: (f32, f32),
    engine: &GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) {
    ui.build.from = tile_at(fb, None, &ui.build, engine, backend);
}

/// R: turn what the tool in hand plans a quarter clockwise from the way it
/// shows. Once round, it sits by itself again (against whichever wall the
/// mouse is by). What lies under the floor has no way to turn: R goes from
/// laying it to taking it up, and back.
pub(super) fn turn(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) {
    let action = match ui.build.tool {
        BuildTool::Place(SiteAction::Lay(kind)) => {
            ui.build.tool = BuildTool::Place(SiteAction::TakeUp(kind));
            return;
        }
        BuildTool::Place(SiteAction::TakeUp(kind)) => {
            ui.build.tool = BuildTool::Place(SiteAction::Lay(kind));
            return;
        }
        BuildTool::Place(action) if action.takes_shape(engine.defs()) => {
            match action.shape() {
                Some(shape) => {
                    let turned = action.in_shape(engine.defs(), Some(shape.next_turn()));
                    ui.build.tool = BuildTool::Place(turned);
                }
                None => ui.say("Pick a shape first (F): a whole one looks the same every way"),
            }
            return;
        }
        BuildTool::Place(action) => action,
        BuildTool::Paint(brush) if marking_turns(engine.defs(), brush) => {
            ui.build.turned = facing::next(ui.build.paint_turn(), Heading::S);
            return;
        }
        BuildTool::Stencil(..) => {
            let turned = ui.build.turned.unwrap_or(Heading::N);
            ui.build.turned = facing::next(turned, Heading::N);
            return;
        }
        BuildTool::Paint(_) => {
            ui.say("That looks the same every way");
            return;
        }
        _ => return,
    };
    if !facing::turns(engine.defs(), action) {
        ui.say("That has no front to turn");
        return;
    }
    let at = cursor_tile(ui.build.from, &ui.build, engine, backend, handler);
    let shown = |turned| {
        let plan = at.and_then(|at| engine.plan_line(at, at, action, turned).pop());
        plan.and_then(|p| p.facing).or(turned).unwrap_or_default()
    };
    ui.build.turned = facing::next(shown(ui.build.turned), shown(None));
}

/// Follow the mouse, once an update: plan once the button is up. Someone
/// possessed puts the tool away.
pub(super) fn follow(
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) {
    if !engine.is_camera_free() {
        ui.build.stop();
        return;
    }
    let Some(from) = ui.build.from.filter(|_| !handler.left_down) else {
        return;
    };
    ui.build.from = None;
    let turned = ui.build.turned;
    let to = cursor_tile(Some(from), &ui.build, engine, backend, handler).unwrap_or(from);
    let planned = match ui.build.tool {
        BuildTool::None => return,
        BuildTool::Place(action) => {
            let to = match draws_lines(engine.defs(), action) {
                true => to,
                false => from,
            };
            let place = handler.cursor.map(|(x, y)| (x as i32, y as i32));
            let place = place.map(|(x, y)| window_to_fb(handler, backend, x, y));
            place_or_ask(engine, (from, to), (action, turned), place, ui)
        }
        BuildTool::DeconstructRect => engine.deconstruct_rect(from, to),
        BuildTool::CancelRect => {
            let n = engine.cancel_in(from, to);
            ui.say(format!("Cancelled {n}"));
            return;
        }
        BuildTool::StockpileRect(filter) => {
            if engine.mark_stockpile(from, to, filter) == 0 {
                ui.say("No stockpile can go there");
            }
            // Paused, no tick would have the readout count again.
            ui.resources.tally.forget();
            return;
        }
        BuildTool::Stencil(..) => {
            let art = ui.build.art();
            let painted = art.map(|(art, color, turn)| engine.paint_art(to, art, color, turn));
            if painted == Some(0) {
                ui.say("Nothing to paint there");
            }
            ui.world.forget();
            return;
        }
        BuildTool::Paint(brush) => {
            let turn = ui.build.paint_turn();
            if engine.paint_rect(from, to, brush, turn) == 0 {
                ui.say(match brush {
                    Brush::Clean => "No paint there",
                    _ => "Nothing to paint there",
                });
            }
            // The button came up, which no press marks.
            ui.world.forget();
            return;
        }
    };
    if planned == 0 {
        ui.say("Nothing can be planned there");
    }
}

/// Plan `action` from the first of `line` to the last; where there is
/// something to choose, ask what of first ([`MaterialScreen`]), with the
/// place at `place` on the screen. How many were planned, or could be.
fn place_or_ask(
    engine: &mut GameEngine,
    line: (Position, Position),
    (action, turned): (SiteAction, Option<Heading>),
    place: Option<(f32, f32)>,
    ui: &mut UiState,
) -> usize {
    let (from, to) = line;
    let can = engine.plan_line(from, to, action, turned);
    let can = can.iter().filter(|p| p.can_be_built()).count();
    if can == 0 {
        return 0;
    }
    let purpose = Purpose::Plan { to, turned };
    let of = (from, action);
    let asks = MaterialScreen::open(engine, of, purpose, &ui.last_built, place);
    match asks {
        Some(screen) => {
            ui.screens.push(screen);
            can
        }
        None => engine.place_line(from, to, action, turned, &[]),
    }
}

/// The tiles to show before the button is let go: what a press there would
/// plan, or, while dragging, what letting go would.
pub(super) fn preview(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &UiState,
) -> Preview {
    if !ui.build.active() || ui.screens.any_open() {
        return Preview::default();
    }
    let Some(to) = cursor_tile(ui.build.from, &ui.build, engine, backend, handler) else {
        return Preview::default();
    };
    let from = ui.build.from.unwrap_or(to);
    let tiles = match ui.build.tool {
        BuildTool::None => Vec::new(),
        BuildTool::Place(action) => {
            let to = if draws_lines(engine.defs(), action) {
                to
            } else {
                from
            };
            return Preview {
                plans: engine.plan_line(from, to, action, ui.build.turned),
                ..Preview::default()
            };
        }
        BuildTool::DeconstructRect => engine
            .plan_deconstruct(from, to)
            .into_iter()
            .map(|(at, _)| (at, PreviewTile::Remove))
            .collect(),
        BuildTool::CancelRect => engine
            .cancellable_in(from, to)
            .into_iter()
            .map(|at| (at, PreviewTile::Remove))
            .collect(),
        BuildTool::StockpileRect(filter) => {
            let shown = if filter.is_some() {
                PreviewTile::Ok
            } else {
                PreviewTile::Remove
            };
            let tiles = engine.plan_stockpile(from, to, filter).into_iter();
            tiles.map(|at| (at, shown)).collect()
        }
        BuildTool::Stencil(..) => {
            let art = ui.build.art();
            let plan = art.map(|(art, color, turn)| engine.plan_art(to, art, color, turn));
            return Preview {
                paint: plan.unwrap_or_default(),
                ..Preview::default()
            };
        }
        BuildTool::Paint(brush) => {
            let paint = engine.plan_paint(from, to, brush, ui.build.paint_turn());
            if brush != Brush::Clean {
                return Preview {
                    paint,
                    ..Preview::default()
                };
            }
            let gone = paint.into_iter();
            gone.map(|(at, _)| (at, PreviewTile::Remove)).collect()
        }
    };
    Preview {
        tiles,
        ..Preview::default()
    }
}

/// The tile under the cursor: on `from`'s grid and level while dragging,
/// else whichever is there.
fn cursor_tile(
    from: Option<Position>,
    build: &BuildMode,
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
) -> Option<Position> {
    let (x, y) = handler.cursor?;
    let fb = window_to_fb(handler, backend, x as i32, y as i32);
    tile_at(fb, from, build, engine, backend)
}

/// The tile at framebuffer pixel `fb`: on `on`'s grid and level if given,
/// else where what the tool plans can go ([`GameEngine::build_tile_at`]).
fn tile_at(
    fb: (f32, f32),
    on: Option<Position>,
    build: &BuildMode,
    engine: &GameEngine,
    backend: &mut RenderBackend,
) -> Option<Position> {
    let (wx, wy) = camera(backend)?.screen_to_world(fb.0, fb.1);
    let (x, y) = (units(wx), units(wy));
    match (on, build.tool) {
        (Some(p), _) => engine.tile_on_grid(p.grid, p.z, x, y),
        (None, BuildTool::Place(action)) => engine.build_tile_at(x, y, action, build.turned),
        (None, _) => engine.tile_at_point(x, y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walls_floors_and_cables_are_lines_and_the_rest_single() {
        let engine = GameEngine::new_demo_scene();
        let defs = engine.defs();
        assert!(draws_lines(defs, SiteAction::Build(Structure::Wall)));
        assert!(!draws_lines(defs, SiteAction::Build(Structure::Door)));
        let cable = SiteAction::Lay(defs.subfloor[0].kind);
        assert!(draws_lines(defs, cable));
    }

    #[test]
    fn a_tool_in_hand_has_a_badge() {
        let engine = GameEngine::new_demo_scene();
        let defs = engine.defs();
        assert_eq!(badge(defs, &BuildMode::with(BuildTool::None), false), None);
        assert_eq!(
            badge(defs, &BuildMode::with(BuildTool::CancelRect), false).as_deref(),
            Some("Cancel plans  ·  right-click or Esc to stop")
        );
        let wall = BuildTool::Place(SiteAction::Build(Structure::Wall));
        assert!(badge(defs, &BuildMode::with(wall), false)
            .unwrap()
            .starts_with("Wall  "));
        assert!(!badge(defs, &BuildMode::with(wall), false)
            .unwrap()
            .contains("R to turn"));
        let bunk = BuildTool::Place(SiteAction::Build(Structure::Bunk));
        assert!(badge(defs, &BuildMode::with(bunk), false)
            .unwrap()
            .contains("R to turn"));
        assert!(badge(defs, &BuildMode::with(bunk), true)
            .unwrap()
            .contains("Front is blocked"));
    }

    #[test]
    fn possessing_someone_puts_the_tool_away() {
        let mut engine = GameEngine::new_demo_scene();
        let mut backend = RenderBackend::new(Box::new(
            starstrata::render::terminal::TerminalRenderer::new(),
        ));
        let handler = WinitInputHandler::default();
        let mut ui = UiState::default();
        ui.build.tool = BuildTool::DeconstructRect;
        follow(&mut engine, &mut backend, &handler, &mut ui);
        assert!(!ui.build.active());
    }

    #[test]
    fn the_stockpile_tool_marks_where_it_is_let_go_and_takes_away() {
        let mut engine = GameEngine::new_demo_scene();
        engine.release_player();
        let mut backend = RenderBackend::new(Box::new(
            starstrata::render::terminal::TerminalRenderer::new(),
        ));
        let handler = WinitInputHandler::default();
        let mut ui = UiState::default();
        let at = Position::primary(80, 90);
        let grid = starstrata::game::grid::GridId::PRIMARY;
        let started = engine.stockpiles_on(grid, 0);
        for filter in [Some(StockpileFilter::Medical), None] {
            ui.build = BuildMode::with(BuildTool::StockpileRect(filter));
            ui.build.from = Some(at);
            follow(&mut engine, &mut backend, &handler, &mut ui);
            let marked: Vec<_> = engine
                .stockpiles_on(grid, 0)
                .into_iter()
                .filter(|t| !started.contains(t))
                .map(|t| t.1)
                .collect();
            assert_eq!(marked, filter.into_iter().collect::<Vec<_>>());
        }
    }

    #[test]
    fn paint_goes_on_where_the_button_is_let_go_and_says_its_name() {
        let mut engine = GameEngine::new_with_test_room();
        engine.release_player();
        let mut backend = RenderBackend::new(Box::new(
            starstrata::render::terminal::TerminalRenderer::new(),
        ));
        let handler = WinitInputHandler::default();
        let mut ui = UiState::default();
        let defs = Defs::builtin();
        let (pattern, color) = (&defs.paint.patterns[0], &defs.paint.colors[4]);
        let tool = BuildTool::Paint(Brush::Marking(pattern.id, color.id));
        ui.build.take(tool);
        let said = badge(defs, &BuildMode::with(tool), false).unwrap();
        assert!(said.starts_with("Floor paint: Border, Red") && said.contains("R to turn"));
        turn(&engine, &mut backend, &handler, &mut ui);
        let at = Position::primary(4, 4);
        ui.build.from = Some(at);
        follow(&mut engine, &mut backend, &handler, &mut ui);
        let level = engine.grids().get(at.grid).unwrap().level(0).unwrap();
        let marking = level.tile_map.paint(4, 4).marking.unwrap();
        assert_eq!((marking.pattern, marking.turn), (pattern.id, Heading::W));
        assert!(ui.build.active(), "still in hand");
    }

    #[test]
    fn turning_a_marking_goes_round_and_what_has_no_way_says_so() {
        let engine = GameEngine::new_with_test_room();
        let mut backend = RenderBackend::new(Box::new(
            starstrata::render::terminal::TerminalRenderer::new(),
        ));
        let handler = WinitInputHandler::default();
        let mut ui = UiState::default();
        let paint = &engine.defs().paint;
        ui.build.take(BuildTool::Paint(Brush::Marking(
            paint.patterns[0].id,
            paint.colors[0].id,
        )));
        let mut seen = Vec::new();
        for _ in 0..4 {
            turn(&engine, &mut backend, &handler, &mut ui);
            seen.push(ui.build.paint_turn());
        }
        assert_eq!(seen, [Heading::W, Heading::N, Heading::E, Heading::S]);
        ui.build
            .take(BuildTool::Paint(Brush::Floor(paint.colors[0].id)));
        turn(&engine, &mut backend, &handler, &mut ui);
        assert_eq!(ui.build.turned, None);
    }
}
