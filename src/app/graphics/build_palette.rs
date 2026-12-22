//! The free camera's build palette as a screen: what is in each of its tabs
//! and what picking does ([`starstrata::render::ui::PaletteView`] is how it
//! looks). A click on a tab shows it; the arrows at the ends of the row of
//! tabs, and the left and right arrow keys, step through them. A click on a
//! tool, or Enter, takes it in hand ([`super::build_mode`]).

use std::collections::HashMap;

use starstrata::game::construction::SiteAction;
use starstrata::game::defs::{Defs, PaletteTab, StockpileFilter};
use starstrata::game::world::Heading;
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::snapshot::SpriteId;
use starstrata::render::sprite_registry::SpriteRegistry;
use starstrata::render::ui::widgets::{Ink, Rich};
use starstrata::render::ui::{palette_elements, palette_hit};
use starstrata::render::ui::{MenuState, PaletteHit, PaletteView, UiElement};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::build_mode::{draws_lines, tool_name, BuildMode, BuildTool};
use super::screens::{Cx, Outcome, Screen};

/// A tab of the palette: the buildable kinds by their defs' `palette`
/// ([`PaletteTab`]), materials, then the rectangle tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Of(PaletteTab),
    Materials,
    Tools,
}

/// The tabs, in order.
const TABS: [Tab; 6] = [
    Tab::Of(PaletteTab::Linear),
    Tab::Of(PaletteTab::DoorsPower),
    Tab::Of(PaletteTab::HullSensors),
    Tab::Of(PaletteTab::FurnitureMed),
    Tab::Materials,
    Tab::Tools,
];

/// A tab's name.
fn tab_label(tab: Tab) -> &'static str {
    match tab {
        Tab::Of(PaletteTab::Linear) => "Walls & Floors",
        Tab::Of(PaletteTab::DoorsPower) => "Doors & Power",
        Tab::Of(PaletteTab::HullSensors) => "Hull & Sensors",
        Tab::Of(PaletteTab::FurnitureMed) => "Furniture & Medical",
        Tab::Materials => "Materials",
        Tab::Tools => "Orders & Zones",
    }
}

/// A tool in the palette: its name, and what it costs or how it is used.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    name: String,
    about: Rich,
    /// Its blueprint picture.
    icon: Option<SpriteId>,
    tool: BuildTool,
}

/// How many of a kind of item there are to build with.
type Stock<'a> = &'a dyn Fn(u16) -> u32;

/// `cost` in words, what there is too little of in amber.
fn cost_words(defs: &Defs, cost: &[(u16, u16)], stock: Stock) -> Rich {
    let mut out = Rich::default();
    for (i, &(item, count)) in cost.iter().enumerate() {
        let one = defs.cost_string(&[(item, count)]);
        out = out.plain(if i > 0 { " + " } else { "" });
        out = match stock(item) < u32::from(count) {
            true => out.ink(Ink::Warn, &one),
            false => out.plain(&one),
        };
    }
    match cost.is_empty() {
        true => "free".into(),
        false => out,
    }
}

/// A buildable thing with what placing it costs; of the materials, those
/// dragged out in lines say so (the walls' tab's all are).
fn build_entry(defs: &Defs, action: SiteAction, tab: Tab, stock: Stock) -> Entry {
    let cost = cost_words(defs, &action.cost(defs), stock);
    let line = tab == Tab::Materials && draws_lines(defs, action);
    Entry {
        name: action.label(defs),
        about: if line {
            Rich::from("drag  ·  ").then(&cost)
        } else {
            cost
        },
        icon: SpriteRegistry::new(defs).ghost(action),
        tool: BuildTool::Place(action),
    }
}

/// The tools that take a dragged box.
fn box_tools(defs: &Defs) -> Vec<Entry> {
    let stockpiles = StockpileFilter::ALL.map(|f| BuildTool::StockpileRect(Some(f)));
    [BuildTool::DeconstructRect, BuildTool::CancelRect]
        .into_iter()
        .chain(stockpiles)
        .chain([BuildTool::StockpileRect(None)])
        .map(|tool| Entry {
            name: tool_name(defs, tool),
            about: "drag a box".into(),
            icon: None,
            tool,
        })
        .collect()
}

/// Each tab's tools, in [`TABS`] order: every structure, material, thing
/// laid on subfloor and wall fixture under one tab, each in its defs'
/// order; the box tools last.
fn palette(defs: &Defs, stock: Stock) -> Vec<(Tab, Vec<Entry>)> {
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
    let entries = |tab: Tab| {
        let actions = match tab {
            Tab::Of(of_tab) => of(of_tab),
            Tab::Materials => {
                let materials = defs.materials.iter();
                materials.map(|m| SiteAction::BuildMaterial(m.id)).collect()
            }
            Tab::Tools => return box_tools(defs),
        };
        let built = actions
            .into_iter()
            .map(|a| build_entry(defs, a, tab, stock));
        built.collect()
    };
    TABS.into_iter().map(|tab| (tab, entries(tab))).collect()
}

/// The open palette; picking a tool takes it in hand.
pub(super) struct BuildPalette {
    tabs: Vec<(Tab, Vec<Entry>)>,
    tab: usize,
    menu: MenuState,
    /// The mouse, in framebuffer pixels.
    cursor: Option<(i32, i32)>,
}

impl BuildPalette {
    /// With what `engine`'s player has to build with now.
    pub fn open(engine: &GameEngine) -> Self {
        let kinds = engine.resources().into_iter().flat_map(|c| c.rows);
        let free: HashMap<u16, u32> = kinds.map(|r| (r.item, r.owned.available())).collect();
        let stock = |item| free.get(&item).copied().unwrap_or(0);
        let mut palette = Self {
            tabs: palette(engine.defs(), &stock),
            tab: 0,
            menu: MenuState::new(0),
            cursor: None,
        };
        palette.show(0);
        palette
    }

    /// Show tab `tab`, its first tool picked.
    fn show(&mut self, tab: usize) {
        self.tab = tab % self.tabs.len();
        self.menu = MenuState::new(self.entries().len());
    }

    /// Show the tab after this one, or before it.
    fn step(&mut self, on: bool) {
        let count = self.tabs.len();
        self.show(self.tab + if on { 1 } else { count - 1 });
    }

    fn entries(&self) -> &[Entry] {
        &self.tabs[self.tab].1
    }

    fn view(&self) -> PaletteView {
        let names = self.tabs.iter().map(|(tab, _)| tab_label(*tab).to_string());
        let rows = self.entries().iter();
        PaletteView {
            tabs: names.collect(),
            tab: self.tab,
            rows: rows.map(|e| (e.name.clone(), e.about.clone())).collect(),
            icons: self.entries().iter().map(|e| e.icon).collect(),
            selected: self.menu.selected,
            most_rows: self.tabs.iter().map(|(_, e)| e.len()).max().unwrap_or(0),
        }
    }

    /// Take tool `i` in hand.
    fn pick(&self, i: usize, build: &mut BuildMode) -> Outcome {
        match self.entries().get(i) {
            Some(entry) => {
                *build = BuildMode::with(entry.tool);
                Outcome::Close
            }
            None => Outcome::Stay,
        }
    }

    /// Act on `input`, a click on `hit` if it is one.
    fn act(
        &mut self,
        input: StarstrataInput,
        hit: Option<PaletteHit>,
        build: &mut BuildMode,
    ) -> Outcome {
        use PaletteHit as H;
        use StarstrataInput as I;
        match (hit, input) {
            (Some(H::Outside | H::Close), _) | (None, I::Back) => return Outcome::Close,
            (Some(H::Row(i)), _) => return self.pick(i, build),
            (None, I::Confirm) => return self.pick(self.menu.selected, build),
            (Some(H::Tab(tab)), _) => self.show(tab),
            (Some(H::Next), _) | (None, I::Right | I::FaceRight) => self.step(true),
            (Some(H::Previous), _) | (None, I::Left | I::FaceLeft) => self.step(false),
            (None, I::Up | I::Down) => {
                self.menu.handle(input);
            }
            (Some(H::Panel), _) | (None, _) => {}
        }
        Outcome::Stay
    }
}

fn pixel((x, y): (f32, f32)) -> (i32, i32) {
    (x as i32, y as i32)
}

impl Screen for BuildPalette {
    fn elements(&self, _engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        let win = (backend.width(), backend.height());
        palette_elements(&self.view(), win, self.cursor)
    }

    fn selected(&mut self) -> Option<&mut usize> {
        Some(&mut self.menu.selected)
    }

    fn hit(&self, at: (f32, f32), _: &GameEngine, backend: &mut RenderBackend) -> MenuHit {
        let win = (backend.width(), backend.height());
        match palette_hit(&self.view(), win, pixel(at)) {
            PaletteHit::Outside => MenuHit::Outside,
            PaletteHit::Close => MenuHit::Close,
            PaletteHit::Row(i) => MenuHit::Row(i),
            _ => MenuHit::Panel,
        }
    }

    fn point(&mut self, at: (f32, f32), _: &GameEngine, _: &mut RenderBackend) {
        self.cursor = Some(pixel(at));
    }

    fn handle(
        &mut self,
        input: StarstrataInput,
        click: Option<(f32, f32)>,
        cx: &mut Cx,
    ) -> Outcome {
        let win = (cx.backend.width(), cx.backend.height());
        let hit = click.map(|at| palette_hit(&self.view(), win, pixel(at)));
        self.act(input, hit, &mut cx.ui.build)
    }

    fn blocks_held_movement(&self) -> bool {
        false
    }

    /// A and D pan the camera behind it.
    fn arrows_only(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use starstrata::game::construction::Structure;
    use StarstrataInput as I;

    fn open() -> BuildPalette {
        BuildPalette::open(&GameEngine::new_demo_scene())
    }

    #[test]
    fn every_buildable_kind_is_under_one_tab_with_its_cost() {
        let engine = GameEngine::new_demo_scene();
        let defs = engine.defs();
        let tabs = palette(defs, &|_| 0);
        assert_eq!(tabs.iter().map(|(t, _)| *t).collect::<Vec<_>>(), TABS);
        let all: Vec<(Tab, &Entry)> = tabs
            .iter()
            .flat_map(|(tab, entries)| entries.iter().map(move |e| (*tab, e)))
            .collect();
        let materials = defs.materials.iter();
        let wanted = defs
            .structures
            .iter()
            .map(|s| SiteAction::Build(s.structure))
            .chain(materials.map(|m| SiteAction::BuildMaterial(m.id)))
            .chain(defs.subfloor.iter().map(|s| SiteAction::Lay(s.kind)))
            .chain(defs.fixtures.iter().map(|f| SiteAction::Mount {
                kind: f.kind,
                side: Heading::N,
            }));
        let of = |action| {
            let of_it = all.iter().filter(|e| e.1.tool == BuildTool::Place(action));
            of_it.collect::<Vec<_>>()
        };
        for action in wanted {
            let entries = of(action);
            assert_eq!(entries.len(), 1, "{action:?} once");
            let cost = defs.cost_string(&action.cost(defs));
            let about = &entries[0].1.about;
            assert!(!cost.is_empty() && about.ends_with(&cost), "{about}");
        }
        let in_tab = |tab: Tab, action| of(action)[0].0 == tab;
        let linear = Tab::Of(PaletteTab::Linear);
        assert!(in_tab(linear, SiteAction::Build(Structure::Wall)));
        assert!(in_tab(linear, SiteAction::Lay(defs.subfloor[0].kind)));
        let doors = Tab::Of(PaletteTab::DoorsPower);
        assert!(in_tab(doors, SiteAction::Build(Structure::Door)));
        let med = Tab::Of(PaletteTab::FurnitureMed);
        assert!(in_tab(med, SiteAction::Build(Structure::MedicalBed)));
        let wall = of(SiteAction::Build(Structure::Wall))[0].1;
        let words = (wall.name.as_str(), &*wall.about);
        assert_eq!(words, ("Wall", "1 Steel Sheet"));
    }

    #[test]
    fn only_what_there_is_too_little_of_stands_out() {
        let defs = Defs::builtin();
        // 2 Steel Sheet and 3 Cable Coil, with 2 and 2 of them.
        let cost = [(4, 2), (5, 3)];
        let words = |stock: Stock| {
            let said = cost_words(defs, &cost, stock);
            assert_eq!(said, defs.cost_string(&cost));
            let own = said.words().into_iter().map(|(i, w)| (i, w.to_string()));
            own.collect::<Vec<_>>()
        };
        assert_eq!(words(&|_| 2), [(Ink::Warn, "3 Cable Coil".to_string())]);
        assert_eq!(words(&|_| 3), []);
        assert_eq!(cost_words(defs, &[], &|_| 0), "free");
    }

    #[test]
    fn the_box_tools_are_the_last_tab() {
        let engine = GameEngine::new_demo_scene();
        let tools = palette(engine.defs(), &|_| 0).pop().unwrap().1;
        // The two orders, a stockpile of each kind, taking them away.
        assert_eq!(tools.len(), 2 + StockpileFilter::ALL.len() + 1);
        assert_eq!(tools[0].tool, BuildTool::DeconstructRect);
        assert_eq!(tools[1].tool, BuildTool::CancelRect);
        let food = BuildTool::StockpileRect(Some(StockpileFilter::Food));
        let named = |e: &&Entry| e.name == "Stockpile: Food";
        assert_eq!(tools.iter().find(named).unwrap().tool, food);
        assert_eq!(tools.last().unwrap().tool, BuildTool::StockpileRect(None));
    }

    #[test]
    fn the_arrows_step_round_the_tabs_and_a_click_shows_one() {
        let mut build = BuildMode::default();
        let mut palette = open();
        palette.act(I::Left, None, &mut build);
        assert_eq!(TABS[palette.tab], Tab::Tools, "round to the last");
        palette.act(I::Right, None, &mut build);
        assert_eq!((palette.tab, palette.menu.selected), (0, 0));
        let click = I::MouseLeft { x: 0, y: 0 };
        palette.act(click, Some(PaletteHit::Next), &mut build);
        assert_eq!(palette.tab, 1);
        palette.act(click, Some(PaletteHit::Previous), &mut build);
        assert_eq!(palette.tab, 0);
        let stays = palette.act(click, Some(PaletteHit::Tab(4)), &mut build);
        assert_eq!((stays, palette.tab), (Outcome::Stay, 4));
        assert!(!build.active());
        assert!(palette.arrows_only(), "A and D are not its keys");
    }

    #[test]
    fn a_click_or_enter_takes_a_tool_in_hand() {
        let click = I::MouseLeft { x: 0, y: 0 };
        for (input, hit) in [(click, Some(PaletteHit::Row(1))), (I::Confirm, None)] {
            let mut build = BuildMode::default();
            let mut palette = open();
            palette.show(TABS.len() - 1);
            palette.act(I::Down, None, &mut build);
            assert_eq!(palette.act(input, hit, &mut build), Outcome::Close);
            assert_eq!(build.tool, BuildTool::CancelRect);
        }
        let mut build = BuildMode::default();
        let closed = open().act(click, Some(PaletteHit::Close), &mut build);
        assert_eq!((closed, build.active()), (Outcome::Close, false));
    }
}
