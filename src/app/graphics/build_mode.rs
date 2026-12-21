//! The free camera's build mode: B opens a palette of tools, and the tool
//! picked plans blueprints with the mouse. Walls, windows, floor, subfloor
//! and what is laid on it are dragged out in a straight line; anything
//! else goes on the tile clicked; Mass deconstruct takes the top layer off
//! a dragged rectangle, and Cancel blueprints clears one. Before the button
//! is let go, the tiles show green where it can be planned, red where not,
//! amber where something goes. Right-click or Esc puts the tool away, as
//! possessing someone does. Presentation only: the planning itself is the
//! engine's ([`GameEngine::place_line`] and the rest).
//!
//! The build screen of the possessed (B with someone possessed) is apart.

use starstrata::game::construction::{SiteAction, Structure};
use starstrata::game::defs::Defs;
use starstrata::game::world::{Heading, Position, TileKind};
use starstrata::game::GameEngine;
use starstrata::render::build_preview::PreviewTile;
use starstrata::render::ui::{Anchor, MenuState, UiElement};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::{camera, window_to_fb};
use super::screens::{as_key, Cx, Outcome, Screen};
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
    /// Cancel the blueprints in a rectangle.
    CancelRect,
}

/// The tool in hand and where the left button went down with it.
#[derive(Debug, Default)]
pub(super) struct BuildMode {
    pub tool: BuildTool,
    /// The tile pressed on, while the button is down.
    from: Option<Position>,
}

impl BuildMode {
    /// Whether a tool is in hand.
    pub fn active(&self) -> bool {
        self.tool != BuildTool::None
    }

    /// Put the tool away.
    pub fn stop(&mut self) {
        *self = Self::default();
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
    match action {
        SiteAction::Build(s) => matches!(
            s,
            Structure::Wall | Structure::Window | Structure::Floor | Structure::Subfloor
        ),
        SiteAction::BuildMaterial(m) => defs.material(m).is_some_and(|d| linear(d.of)),
        SiteAction::Lay(_) => true,
        _ => false,
    }
}

/// The palette's rows, in groups: lines, single tiles, then the two
/// rectangle tools.
pub(super) fn palette(defs: &Defs) -> Vec<(String, BuildTool)> {
    let builds = defs
        .structures
        .iter()
        .map(|s| SiteAction::Build(s.structure))
        .chain(
            defs.materials
                .iter()
                .map(|m| SiteAction::BuildMaterial(m.id)),
        )
        .chain(defs.subfloor.iter().map(|s| SiteAction::Lay(s.kind)))
        .chain(defs.fixtures.iter().map(|f| SiteAction::Mount {
            kind: f.kind,
            side: Heading::N,
        }));
    let (lines, singles): (Vec<SiteAction>, Vec<SiteAction>) =
        builds.partition(|&a| draws_lines(defs, a));
    let row =
        |prefix: &str, a: SiteAction| (format!("{prefix}{}", a.label(defs)), BuildTool::Place(a));
    lines
        .into_iter()
        .map(|a| row("Line: ", a))
        .chain(singles.into_iter().map(|a| row("Place: ", a)))
        .chain([
            ("Mass deconstruct".to_string(), BuildTool::DeconstructRect),
            ("Cancel blueprints".to_string(), BuildTool::CancelRect),
        ])
        .collect()
}

/// The palette: a menu of tools; picking one takes it in hand.
pub(super) struct BuildPalette {
    rows: Vec<(String, BuildTool)>,
    menu: MenuState,
}

impl BuildPalette {
    pub fn open(defs: &Defs) -> Self {
        let rows = palette(defs);
        let menu = MenuState::new(rows.len());
        Self { rows, menu }
    }
}

impl Screen for BuildPalette {
    fn elements(&self, _engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        vec![UiElement::Menu {
            anchor: Anchor::Center,
            x: (backend.width() / 2) as i32,
            y: backend.height() / 2,
            title: "Build mode (Enter: pick, Esc: close)".to_string(),
            rows: self.rows.iter().map(|(label, _)| label.clone()).collect(),
            dimmed: vec![false; self.rows.len()],
            selected: Some(self.menu.selected),
            size: 1600,
            closable: true,
        }]
    }

    fn selected(&mut self) -> Option<&mut usize> {
        Some(&mut self.menu.selected)
    }

    fn handle(
        &mut self,
        input: StarstrataInput,
        click: Option<(f32, f32)>,
        cx: &mut Cx,
    ) -> Outcome {
        let Some(input) = as_key(self, input, click, cx) else {
            return Outcome::Stay;
        };
        match input {
            StarstrataInput::Confirm => {
                let (label, tool) = self.rows[self.menu.selected].clone();
                cx.ui.build = BuildMode { tool, from: None };
                cx.ui.say(format!("{label} (right-click or Esc to stop)"));
                Outcome::Close
            }
            StarstrataInput::Back => Outcome::Close,
            StarstrataInput::Up | StarstrataInput::Down => {
                self.menu.handle(input);
                Outcome::Stay
            }
            _ => Outcome::Stay,
        }
    }

    fn blocks_held_movement(&self) -> bool {
        false
    }
}

/// The left button went down at framebuffer pixel `fb` with a tool in hand.
pub(super) fn press(
    fb: (f32, f32),
    engine: &GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) {
    ui.build.from = tile_at(fb, None, engine, backend);
}

/// Follow the mouse, once an update: plan once the button is up. Someone
/// possessed puts the tool away.
pub(super) fn follow(
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) {
    if engine.player().is_some() {
        ui.build.stop();
        return;
    }
    let Some(from) = ui.build.from.filter(|_| !handler.left_down) else {
        return;
    };
    ui.build.from = None;
    let to = cursor_tile(Some(from), engine, backend, handler).unwrap_or(from);
    let planned = match ui.build.tool {
        BuildTool::None => return,
        BuildTool::Place(action) if draws_lines(engine.defs(), action) => {
            engine.place_line(from, to, action)
        }
        BuildTool::Place(action) => engine.place_line(from, from, action),
        BuildTool::DeconstructRect => engine.deconstruct_rect(from, to),
        BuildTool::CancelRect => {
            let n = engine.cancel_blueprints_in(from, to);
            ui.say(format!("Cancelled {n}"));
            return;
        }
    };
    if planned == 0 {
        ui.say("Nothing can be planned there");
    }
}

/// The tiles to show before the button is let go: what a press there would
/// plan, or, while dragging, what letting go would.
pub(super) fn preview(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &UiState,
) -> Vec<(Position, PreviewTile)> {
    if !ui.build.active() || ui.screens.any_open() {
        return Vec::new();
    }
    let Some(to) = cursor_tile(ui.build.from, engine, backend, handler) else {
        return Vec::new();
    };
    let from = ui.build.from.unwrap_or(to);
    let shown = |plan: Option<SiteAction>| match plan {
        Some(_) => PreviewTile::Ok,
        None => PreviewTile::Blocked,
    };
    match ui.build.tool {
        BuildTool::None => Vec::new(),
        BuildTool::Place(action) => {
            let to = if draws_lines(engine.defs(), action) {
                to
            } else {
                from
            };
            let plan = engine.plan_line(from, to, action);
            plan.into_iter().map(|(at, a)| (at, shown(a))).collect()
        }
        BuildTool::DeconstructRect => engine
            .plan_deconstruct(from, to)
            .into_iter()
            .map(|(at, _)| (at, PreviewTile::Remove))
            .collect(),
        BuildTool::CancelRect => engine
            .blueprints_in(from, to)
            .into_iter()
            .map(|at| (at, PreviewTile::Remove))
            .collect(),
    }
}

/// The tile under the cursor: on `from`'s grid and level while dragging,
/// else whichever is there.
fn cursor_tile(
    from: Option<Position>,
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
) -> Option<Position> {
    let (x, y) = handler.cursor?;
    let fb = window_to_fb(handler, backend, x as i32, y as i32);
    tile_at(fb, from, engine, backend)
}

/// The tile at framebuffer pixel `fb`: on `on`'s grid and level if given.
fn tile_at(
    fb: (f32, f32),
    on: Option<Position>,
    engine: &GameEngine,
    backend: &mut RenderBackend,
) -> Option<Position> {
    let (wx, wy) = camera(backend)?.screen_to_world(fb.0, fb.1);
    let (x, y) = (units(wx), units(wy));
    match on {
        Some(p) => engine.tile_on_grid(p.grid, p.z, x, y),
        None => engine.tile_at_point(x, y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walls_floors_and_cables_are_lines_and_the_rest_single() {
        let engine = GameEngine::new_demo_scene();
        let defs = engine.defs();
        let rows = palette(defs);
        let label = |t: BuildTool| rows.iter().find(|r| r.1 == t).map(|r| r.0.clone());
        let wall = BuildTool::Place(SiteAction::Build(Structure::Wall));
        let door = BuildTool::Place(SiteAction::Build(Structure::Door));
        assert_eq!(label(wall).as_deref(), Some("Line: Wall"));
        assert_eq!(label(door).as_deref(), Some("Place: Door"));
        let cable = rows
            .iter()
            .find(|r| matches!(r.1, BuildTool::Place(SiteAction::Lay(_))));
        assert!(cable.unwrap().0.starts_with("Line: "));
        let last: Vec<BuildTool> = rows.iter().rev().take(2).map(|r| r.1).collect();
        assert_eq!(last, [BuildTool::CancelRect, BuildTool::DeconstructRect]);
        let lines_first = rows.iter().position(|r| r.0.starts_with("Place: "));
        assert!(rows[..lines_first.unwrap()]
            .iter()
            .all(|r| r.0.starts_with("Line: ")));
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
}
