//! The free camera's build mode: B (or the bar's Build button) opens a
//! palette of tools in tabs, each buildable row with its cost, and the
//! tool picked plans blueprints with the mouse. Walls, windows, floor,
//! subfloor and what is laid on it are dragged out in a straight line;
//! anything else goes on the tile clicked; Mass deconstruct takes the top
//! layer off a dragged rectangle, and Cancel (drag) cancels the blueprints
//! and construction sites in one. While a tool is in hand a badge names
//! it ([`badge`]). Before the button
//! is let go, the tiles show green where it can be planned, red where not,
//! amber where something goes. Right-click or Esc puts the tool away, as
//! possessing someone does. Presentation only: the planning itself is the
//! engine's ([`GameEngine::place_line`] and the rest).
//!
//! The build screen of the possessed (B with someone possessed) is apart.

use starstrata::game::construction::{SiteAction, Structure};
use starstrata::game::defs::{Defs, PaletteTab, StockpileFilter};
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
    /// Cancel the blueprints and sites in a rectangle.
    CancelRect,
    /// Mark a rectangle a stockpile of this kind, or with `None` take the
    /// stockpiles in it away.
    StockpileRect(Option<StockpileFilter>),
}

/// The tool in hand and where the left button went down with it.
#[derive(Debug, Default)]
pub(super) struct BuildMode {
    pub tool: BuildTool,
    /// The tile pressed on, while the button is down.
    from: Option<Position>,
}

impl BuildMode {
    /// `tool` in hand, nothing pressed yet.
    pub fn with(tool: BuildTool) -> Self {
        Self { tool, from: None }
    }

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

/// A tab of the palette: the buildable kinds by their defs' `palette`
/// ([`PaletteTab`]), materials, then the rectangle tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tab {
    Of(PaletteTab),
    Materials,
    Tools,
}

/// The tabs, in order.
pub(super) const TABS: [Tab; 5] = [
    Tab::Of(PaletteTab::Linear),
    Tab::Of(PaletteTab::DoorsPower),
    Tab::Of(PaletteTab::FurnitureMed),
    Tab::Materials,
    Tab::Tools,
];

/// A tab's name.
pub(super) fn tab_label(tab: Tab) -> &'static str {
    match tab {
        Tab::Of(PaletteTab::Linear) => "Linear",
        Tab::Of(PaletteTab::DoorsPower) => "Doors/Power",
        Tab::Of(PaletteTab::FurnitureMed) => "Furniture/Med",
        Tab::Materials => "Materials",
        Tab::Tools => "Tools",
    }
}

/// A buildable row: its name and what placing it costs ("Wall: 1 Steel
/// Sheet"), with "(line)" for a material dragged out in lines (the
/// Linear tab's all are).
fn build_row(defs: &Defs, action: SiteAction, tab: Tab) -> (String, BuildTool) {
    let cost = action.cost(defs);
    let cost = if cost.is_empty() {
        "free".to_string()
    } else {
        defs.cost_string(&cost)
    };
    let line = tab == Tab::Materials && draws_lines(defs, action);
    let line = if line { " (line)" } else { "" };
    let label = format!("{}{line}: {cost}", action.label(defs));
    (label, BuildTool::Place(action))
}

/// Each tab's rows, in [`TABS`] order: every structure, material, thing
/// laid on subfloor and wall fixture under one tab, each in its defs'
/// order; the rectangle tools last.
pub(super) fn palette(defs: &Defs) -> Vec<(Tab, Vec<(String, BuildTool)>)> {
    let of = |tab: PaletteTab| -> Vec<SiteAction> {
        let structures = defs.structures.iter().filter(|s| s.palette == tab);
        let laid = defs.subfloor.iter().filter(|s| s.palette == tab);
        let fixtures = defs.fixtures.iter().filter(|f| f.palette == tab);
        structures
            .map(|s| SiteAction::Build(s.structure))
            .chain(laid.map(|s| SiteAction::Lay(s.kind)))
            .chain(fixtures.map(|f| SiteAction::Mount {
                kind: f.kind,
                side: Heading::N,
            }))
            .collect()
    };
    TABS.into_iter()
        .map(|tab| {
            let actions = match tab {
                Tab::Of(of_tab) => of(of_tab),
                Tab::Materials => defs
                    .materials
                    .iter()
                    .map(|m| SiteAction::BuildMaterial(m.id))
                    .collect(),
                Tab::Tools => Vec::new(),
            };
            let mut rows: Vec<(String, BuildTool)> = actions
                .into_iter()
                .map(|a| build_row(defs, a, tab))
                .collect();
            if tab == Tab::Tools {
                rows.push(("Mass deconstruct".to_string(), BuildTool::DeconstructRect));
                rows.push(("Cancel (drag)".to_string(), BuildTool::CancelRect));
                for filter in StockpileFilter::ALL {
                    let tool = BuildTool::StockpileRect(Some(filter));
                    rows.push((tool_name(defs, tool), tool));
                }
                let remove = BuildTool::StockpileRect(None);
                rows.push((tool_name(defs, remove), remove));
            }
            (tab, rows)
        })
        .collect()
}

/// What the badge says while `tool` is in hand; `None` without one.
pub(super) fn badge(defs: &Defs, tool: BuildTool) -> Option<String> {
    if tool == BuildTool::None {
        return None;
    }
    let name = tool_name(defs, tool);
    Some(format!("TOOL: {name} [right-click or Esc to stop]"))
}

/// What `tool` is called.
fn tool_name(defs: &Defs, tool: BuildTool) -> String {
    match tool {
        BuildTool::None => String::new(),
        BuildTool::Place(action) => action.label(defs),
        BuildTool::DeconstructRect => "Mass deconstruct".to_string(),
        BuildTool::CancelRect => "Cancel (drag)".to_string(),
        BuildTool::StockpileRect(Some(filter)) => {
            format!("Stockpile: {} (drag)", defs.stockpile(filter).name)
        }
        BuildTool::StockpileRect(None) => "Remove stockpile (drag)".to_string(),
    }
}

/// The palette: tabs of tools; picking one takes it in hand. Its first
/// row names the tabs: picking it (or A/D, Left/Right) shows the next.
pub(super) struct BuildPalette {
    tabs: Vec<(Tab, Vec<(String, BuildTool)>)>,
    tab: usize,
    menu: MenuState,
}

impl BuildPalette {
    pub fn open(defs: &Defs) -> Self {
        let tabs = palette(defs);
        let mut palette = Self {
            tabs,
            tab: 0,
            menu: MenuState::new(1),
        };
        palette.show(0);
        palette
    }

    /// Show tab `tab`, its first tool picked.
    fn show(&mut self, tab: usize) {
        self.tab = tab % self.tabs.len();
        self.menu = MenuState::new(self.rows().len() + 1);
        self.menu.selected = 1.min(self.rows().len());
    }

    fn rows(&self) -> &[(String, BuildTool)] {
        &self.tabs[self.tab].1
    }

    /// The row naming the tabs, the one shown in brackets.
    fn tab_row(&self) -> String {
        let names = self.tabs.iter().enumerate().map(|(i, (tab, _))| {
            if i == self.tab {
                format!("[{}]", tab_label(*tab))
            } else {
                tab_label(*tab).to_string()
            }
        });
        format!("< {} >", names.collect::<Vec<_>>().join("  "))
    }
}

impl Screen for BuildPalette {
    fn elements(&self, _engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        let mut rows = vec![self.tab_row()];
        rows.extend(self.rows().iter().map(|(label, _)| label.clone()));
        let dimmed = vec![false; rows.len()];
        vec![UiElement::Menu {
            anchor: Anchor::Center,
            x: (backend.width() / 2) as i32,
            y: backend.height() / 2,
            title: "Build (A/D: tab, Enter: pick, Esc: close)".to_string(),
            rows,
            dimmed,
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
        use StarstrataInput as I;
        let Some(input) = as_key(self, input, click, cx) else {
            return Outcome::Stay;
        };
        match input {
            I::Confirm if self.menu.selected == 0 => {
                self.show(self.tab + 1);
                self.menu.selected = 0;
                Outcome::Stay
            }
            I::Confirm => {
                let (_, tool) = self.rows()[self.menu.selected - 1].clone();
                cx.ui.build = BuildMode::with(tool);
                Outcome::Close
            }
            I::Right | I::FaceRight => {
                self.show(self.tab + 1);
                Outcome::Stay
            }
            I::Left | I::FaceLeft => {
                self.show(self.tab + self.tabs.len() - 1);
                Outcome::Stay
            }
            I::Back => Outcome::Close,
            I::Up | I::Down => {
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
        assert!(draws_lines(defs, SiteAction::Build(Structure::Wall)));
        assert!(!draws_lines(defs, SiteAction::Build(Structure::Door)));
        let cable = SiteAction::Lay(defs.subfloor[0].kind);
        assert!(draws_lines(defs, cable));
    }

    #[test]
    fn every_buildable_kind_is_under_one_tab_with_its_cost() {
        let engine = GameEngine::new_demo_scene();
        let defs = engine.defs();
        let tabs = palette(defs);
        assert_eq!(tabs.iter().map(|(t, _)| *t).collect::<Vec<_>>(), TABS);
        let all: Vec<(Tab, &String, BuildTool)> = tabs
            .iter()
            .flat_map(|(tab, rows)| rows.iter().map(move |(l, t)| (*tab, l, *t)))
            .collect();
        let wanted = defs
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
        for action in wanted {
            let rows: Vec<_> = all
                .iter()
                .filter(|r| r.2 == BuildTool::Place(action))
                .collect();
            assert_eq!(rows.len(), 1, "{action:?} once");
            let cost = defs.cost_string(&action.cost(defs));
            assert!(
                !cost.is_empty() && rows[0].1.ends_with(&cost),
                "{}",
                rows[0].1
            );
        }
        let in_tab = |tab: Tab, action: SiteAction| {
            all.iter()
                .any(|r| r.0 == tab && r.2 == BuildTool::Place(action))
        };
        let linear = Tab::Of(PaletteTab::Linear);
        assert!(in_tab(linear, SiteAction::Build(Structure::Wall)));
        assert!(in_tab(linear, SiteAction::Lay(defs.subfloor[0].kind)));
        let doors = Tab::Of(PaletteTab::DoorsPower);
        assert!(in_tab(doors, SiteAction::Build(Structure::Door)));
        let med = Tab::Of(PaletteTab::FurnitureMed);
        assert!(in_tab(med, SiteAction::Build(Structure::MedicalBed)));
        let wall = all
            .iter()
            .find(|r| r.2 == BuildTool::Place(SiteAction::Build(Structure::Wall)));
        assert_eq!(wall.unwrap().1, "Wall: 1 Steel Sheet");
        let tools: Vec<(&String, BuildTool)> = all
            .iter()
            .filter(|r| r.0 == Tab::Tools)
            .map(|r| (r.1, r.2))
            .collect();
        // The drag tools, a stockpile of each kind, taking them away.
        assert_eq!(tools.len(), 2 + StockpileFilter::ALL.len() + 1);
        assert_eq!(tools[0].1, BuildTool::DeconstructRect);
        assert_eq!(
            (tools[1].0.as_str(), tools[1].1),
            ("Cancel (drag)", BuildTool::CancelRect)
        );
        let food = BuildTool::StockpileRect(Some(StockpileFilter::Food));
        assert!(tools.contains(&(&"Stockpile: Food (drag)".to_string(), food)));
        let remove = tools.last().unwrap();
        assert_eq!(remove.0, "Remove stockpile (drag)");
        assert_eq!(remove.1, BuildTool::StockpileRect(None));
    }

    #[test]
    fn the_palette_moves_between_tabs_round_and_round() {
        let engine = GameEngine::new_demo_scene();
        let mut palette = BuildPalette::open(engine.defs());
        assert_eq!(palette.tab, 0);
        assert_eq!(palette.menu.selected, 1, "its first tool");
        assert!(palette.tab_row().starts_with("< [Linear]"));
        palette.show(palette.tab + TABS.len() - 1);
        assert_eq!(TABS[palette.tab], Tab::Tools);
        assert_eq!(palette.rows()[1].1, BuildTool::CancelRect);
        palette.show(palette.tab + 1);
        assert_eq!(palette.tab, 0, "round to the first");
    }

    #[test]
    fn a_tool_in_hand_has_a_badge() {
        let engine = GameEngine::new_demo_scene();
        let defs = engine.defs();
        assert_eq!(badge(defs, BuildTool::None), None);
        assert_eq!(
            badge(defs, BuildTool::CancelRect).as_deref(),
            Some("TOOL: Cancel (drag) [right-click or Esc to stop]")
        );
        let wall = BuildTool::Place(SiteAction::Build(Structure::Wall));
        assert!(badge(defs, wall).unwrap().starts_with("TOOL: Wall"));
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
        for filter in [Some(StockpileFilter::Medical), None] {
            ui.build = BuildMode::with(BuildTool::StockpileRect(filter));
            ui.build.from = Some(at);
            follow(&mut engine, &mut backend, &handler, &mut ui);
            let marked: Vec<_> = engine
                .stockpiles_on(grid, 0)
                .into_iter()
                .map(|t| t.1)
                .collect();
            assert_eq!(marked, filter.into_iter().collect::<Vec<_>>());
        }
    }
}
