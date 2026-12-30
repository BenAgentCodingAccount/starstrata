//! The menu of orders for the selected people at one tile ([`OrderMenu`]).
//!
//! Long lists (what can be built, what is in a storage unit, what someone
//! carries) are pages of their own behind a "..." row. A row nobody can do
//! now is grey and says what it takes.

use bevy_ecs::entity::Entity;

use super::menu::TAKE_ALL;
use super::{outline_element, LookScreen};
use crate::game::construction::SiteAction;
use crate::game::fabricator;
use crate::game::pawn_orders::{can_do, closest_first, OrderQueue, PawnOrder};
use crate::game::refining;
use crate::game::remains::Deed;
use crate::game::view::{OrderTile, TileItem};
use crate::game::world::Position;
use crate::game::GameEngine;
use crate::render::input::StarstrataInput;
use crate::render::ui::{with_key, Anchor, MenuAction, MenuLook, MenuState, UiElement};

/// What a row does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrderChoice {
    /// Send everyone selected to the tile.
    MoveHere,
    /// Send everyone selected with a gun after this enemy.
    Attack(u64),
    /// Send everyone selected there, to stay and shoot at what they see.
    Hold,
    /// Tell everyone selected to fetch arms, or to put them away.
    Arm(bool),
    /// An order for the closest who can do it.
    Order(PawnOrder),
    /// Show this page.
    Page(usize),
    /// The detailed look window.
    Look(LookScreen),
    /// The window of the fabricator there.
    Fabricator,
    /// The system map.
    SystemMap,
    /// Fly the ship from the helm there, through whoever is sent to it.
    TakeControls,
    /// The console of the machine there.
    Console,
    /// The window of what lies there and in the containers there.
    Things,
    /// The window of what lies under the floor there.
    UnderFloor,
    /// Have this done with the bodies there, by whom it takes.
    Bodies(Vec<u64>, Deed),
    /// Say next where these bodies are to be carried.
    MoveBodies(Vec<u64>),
    /// Set how it goes by the signal wire under it.
    WireRule,
    /// Open the Health page of this person (`PersistId`).
    MedicalOrders(u64),
    /// Choose anew what the plan there is to be made of.
    Materials,
    /// Choose other parts for the machine there.
    Parts,
    /// Switch the machine there on or off, at once.
    Switch(bool),
    /// The bunk there is this person's (`PersistId`) from now on, at once.
    GiveBunk(u64),
    /// Take back the orders of everyone selected.
    CancelOrders,
}

/// One row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderRow {
    pub label: String,
    /// Someone selected can do it as things are.
    pub able: bool,
    pub choice: OrderChoice,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Page {
    title: String,
    rows: Vec<OrderRow>,
}

/// What an input to the menu did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrderEffect {
    /// Nothing outside the menu.
    None,
    Close,
    /// A row was chosen (not one that shows a page).
    Choose(OrderRow),
}

/// The menu: a dropdown at the cursor for one tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderMenu {
    /// The tile it is for, on its own grid.
    pub at: Position,
    /// The tile outlined, on the view grid.
    outline: Option<(u16, u16)>,
    /// Its top left corner, in framebuffer pixels.
    pixel: (i32, i32),
    /// The first is the menu itself, the others what its "..." rows show.
    pages: Vec<Page>,
    page: usize,
    pub menu: MenuState,
}

/// Builds the rows: the engine, who could go, closest first, and whether
/// anyone selected has orders.
struct Rows<'a> {
    engine: &'a GameEngine,
    closest: Vec<Entity>,
    busy: bool,
}

impl OrderMenu {
    /// Open the menu for `selected` at tile `at`, its corner at framebuffer
    /// pixel `pixel`. `None` when there is nothing to offer.
    pub fn open(
        engine: &GameEngine,
        selected: &[Entity],
        at: Position,
        pixel: (i32, i32),
        outline: Option<(u16, u16)>,
    ) -> Option<Self> {
        let tile = engine.order_tile(at)?;
        let rows = Rows {
            engine,
            closest: closest_first(&engine.ecs, selected, at),
            busy: selected
                .iter()
                .any(|&who| engine.ecs.get::<OrderQueue>(who).is_some()),
        };
        let pages = rows.pages(&tile);
        let len = pages[0].rows.len();
        (len > 0).then(|| Self {
            at,
            outline,
            pixel,
            pages,
            page: 0,
            menu: MenuState::new(len),
        })
    }

    /// Add the row for the window of what lies under the floor, when
    /// there is something to `see`.
    pub fn with_under_floor(mut self, see: bool) -> Self {
        if see {
            self.pages[0].rows.push(OrderRow {
                label: super::menu::UNDER_FLOOR.to_string(),
                able: true,
                choice: OrderChoice::UnderFloor,
            });
            self.show(0);
        }
        self
    }

    /// Add the row for how it goes by its signal wire, when one runs
    /// `under` it.
    pub fn with_wire_rule(mut self, under: bool) -> Self {
        if under {
            self.pages[0].rows.push(OrderRow {
                label: super::menu::WIRE_RULE.to_string(),
                able: true,
                choice: OrderChoice::WireRule,
            });
            self.show(0);
        }
        self
    }

    /// Add a row for the medical orders of each of the `people` there.
    pub fn with_patients(mut self, people: Vec<(u64, String)>) -> Self {
        let row = |(id, name): (u64, String)| OrderRow {
            label: super::menu::medical_label(&name),
            able: true,
            choice: OrderChoice::MedicalOrders(id),
        };
        if !people.is_empty() {
            self.pages[0].rows.extend(people.into_iter().map(row));
            self.show(0);
        }
        self
    }

    /// The rows shown.
    pub fn rows(&self) -> &[OrderRow] {
        &self.pages[self.page].rows
    }

    /// A key: arrows move, Enter or a row's number chooses, Esc goes back or closes.
    pub fn handle(&mut self, input: StarstrataInput) -> OrderEffect {
        if let StarstrataInput::SlotKey(n) = input {
            return self.choose(usize::from(n));
        }
        match self.menu.handle(input) {
            MenuAction::Activate(i) => self.choose(i),
            MenuAction::Close if self.page != 0 => {
                self.show(0);
                OrderEffect::None
            }
            MenuAction::Close => OrderEffect::Close,
            MenuAction::None => OrderEffect::None,
        }
    }

    /// Choose row `i`.
    pub fn choose(&mut self, i: usize) -> OrderEffect {
        let Some(row) = self.rows().get(i).cloned() else {
            return OrderEffect::None;
        };
        if let OrderChoice::Page(page) = row.choice {
            self.show(page);
            return OrderEffect::None;
        }
        OrderEffect::Choose(row)
    }

    fn show(&mut self, page: usize) {
        self.page = page;
        self.menu = MenuState::new(self.rows().len());
    }

    /// The dropdown (the game loop moves it to stay on screen).
    pub fn element(&self) -> UiElement {
        let rows = self.rows();
        let labels = rows.iter().enumerate();
        UiElement::Menu {
            anchor: Anchor::TopLeft,
            x: self.pixel.0,
            y: self.pixel.1.max(0) as u32,
            title: self.pages[self.page].title.clone(),
            rows: labels
                .map(|(i, r)| {
                    let key = with_key("", i);
                    super::body_rows::warned(r).then(&key)
                })
                .collect(),
            dimmed: rows.iter().map(|r| !r.able).collect(),
            selected: Some(self.menu.selected),
            size: 1600,
            closable: false,
            look: MenuLook::List,
            hint: String::new(),
        }
    }

    /// The outline of its tile.
    pub fn outline(&self) -> Option<UiElement> {
        self.outline.map(|(x, y)| outline_element(x, y))
    }
}

impl Rows<'_> {
    /// Whose bunk it is, and a page to give it to somebody else.
    fn bunk_rows(&self, tile: &OrderTile, pages: &mut Vec<Page>) {
        let Some(owner) = self.engine.bunk_owner(tile.at) else {
            return;
        };
        let roster = self.engine.roster();
        let name = roster.iter().find(|r| Some(r.id) == owner).map(|r| &r.name);
        let title = match name {
            Some(name) => format!("{name}'s bunk: give it to"),
            None => "Nobody's bunk: give it to".to_string(),
        };
        let others = roster.iter().filter(|r| Some(r.id) != owner);
        let rows = others.map(|r| OrderRow {
            label: r.name.clone(),
            able: true,
            choice: OrderChoice::GiveBunk(r.id),
        });
        add_page(pages, title, rows.collect());
    }

    fn pages(&self, tile: &OrderTile) -> Vec<Page> {
        let mut pages = vec![Page {
            title: tile.name.clone(),
            rows: Vec::new(),
        }];
        self.attack_row(tile, &mut pages);
        if tile.standable {
            pages[0].rows.push(OrderRow {
                label: "Move here".to_string(),
                able: !self.closest.is_empty(),
                choice: OrderChoice::MoveHere,
            });
        }
        if let Some(on) = tile.switch {
            pages[0].rows.push(OrderRow {
                label: if on { "Switch off" } else { "Switch on" }.to_string(),
                able: true,
                choice: OrderChoice::Switch(!on),
            });
        }
        self.bunk_rows(tile, &mut pages);
        self.refine_row(tile, &mut pages);
        self.fabricator_rows(tile, &mut pages);
        self.sensors_row(tile, &mut pages);
        if let Some(ship) = self.engine.helm_to_take(tile.at) {
            pages[0].rows.push(OrderRow {
                label: format!("Take the controls of {ship}"),
                able: true,
                choice: OrderChoice::TakeControls,
            });
        }
        if self.engine.machine_view(tile.at).is_some() {
            pages[0].rows.push(OrderRow {
                label: "Open its console".to_string(),
                able: true,
                choice: OrderChoice::Console,
            });
        }
        self.site_rows(tile, &mut pages);
        self.breach_row(tile, &mut pages);
        if self.engine.refit_at(tile.at).is_some() {
            pages[0].rows.push(OrderRow {
                label: super::menu::PARTS.to_string(),
                able: true,
                choice: OrderChoice::Parts,
            });
        }
        for item in &tile.items {
            pages[0].rows.push(self.pick_up(tile.at, item, "Pick up "));
        }
        for stored in &tile.stored {
            let rows = stored.items.iter().map(|i| self.pick_up(tile.at, i, ""));
            let title = format!("Take from {}", stored.name.to_lowercase());
            add_page(&mut pages, title, rows.collect());
        }
        for fallen in &tile.fallen {
            let take = |item, label: String| {
                let order = PawnOrder::Loot {
                    who: fallen.id,
                    item,
                    at: tile.at,
                };
                self.row(label, "", order)
            };
            let each = fallen.items.iter();
            let each = each.map(|i| take(Some(i.id), stack(&i.name, i.count)));
            let rows = std::iter::once(take(None, TAKE_ALL.to_string())).chain(each);
            let title = format!("Take from {}", fallen.name);
            add_page(&mut pages, title, rows.collect());
        }
        let dead = match self.engine.sees_things_at(tile.at) {
            true => self.engine.dead_at(tile.at),
            false => Vec::new(),
        };
        if let Some((title, rows)) = super::body_rows::page(&dead, !self.closest.is_empty()) {
            add_page(&mut pages, title, rows);
        }
        let into = tile.unit.as_ref().map(|u| u.to_lowercase());
        if tile.floor || into.is_some() {
            let title = into.map_or("Put down".to_string(), |unit| format!("Put in {unit}"));
            add_page(&mut pages, title, self.put_down(tile.at));
        }
        self.fight_rows(tile, &mut pages);
        if self.busy {
            pages[0].rows.push(OrderRow {
                label: "Cancel orders".to_string(),
                able: true,
                choice: OrderChoice::CancelOrders,
            });
        }
        if tile.has_things() {
            pages[0].rows.push(OrderRow {
                label: super::menu::THINGS.to_string(),
                able: true,
                choice: OrderChoice::Things,
            });
        }
        if let Some(look) = self.look(tile.at) {
            pages[0].rows.push(look);
        }
        pages
    }

    /// An enemy there: to go after them.
    fn attack_row(&self, tile: &OrderTile, pages: &mut [Page]) {
        let Some(foe) = self.engine.enemy_at(tile.at) else {
            return;
        };
        let order = PawnOrder::Attack {
            who: foe,
            at: tile.at,
        };
        let row = self.row("Attack them".to_string(), "a loaded gun in hand", order);
        pages[0].rows.push(OrderRow {
            choice: OrderChoice::Attack(foe),
            ..row.without_need_when_able()
        });
    }

    /// Something shut there, while anyone who could go has something to break
    /// through it with.
    fn breach_row(&self, tile: &OrderTile, pages: &mut [Page]) {
        if self.engine.is_shut_at(tile.at) && self.engine.can_break_in(&self.closest) {
            let order = PawnOrder::Breach { at: tile.at };
            let needs = "a breaching charge or a loaded cutter";
            let row = self.row("Breach here".to_string(), needs, order);
            pages[0].rows.push(row.without_need_when_able());
        }
    }

    /// Standing guard, and taking up arms.
    fn fight_rows(&self, tile: &OrderTile, pages: &mut Vec<Page>) {
        if self.closest.is_empty() {
            return;
        }
        let row = |label: &str, able: bool, choice: OrderChoice| OrderRow {
            label: label.to_string(),
            able,
            choice,
        };
        let armed = |&who: &Entity| self.engine.has_taken_up_arms(who);
        let mut rows = vec![row("Take up arms", true, OrderChoice::Arm(true))];
        if tile.standable {
            rows.insert(0, row("Hold this spot", true, OrderChoice::Hold));
        }
        if self.closest.iter().any(armed) {
            rows.push(row("Put the arms away", true, OrderChoice::Arm(false)));
        }
        add_page(pages, "Fight".to_string(), rows);
    }

    /// A refinery with ore in it: to work it off.
    fn refine_row(&self, tile: &OrderTile, pages: &mut [Page]) {
        let status = refining::status(self.engine.grids(), self.engine.defs(), tile.at);
        if matches!(status, Some(refining::Status::Loaded { .. })) {
            let order = PawnOrder::Refine {
                item: None,
                at: tile.at,
            };
            let row = self.row("Refine the ore in it".to_string(), "", order);
            pages[0].rows.push(row);
        }
    }

    /// A fabricator: what it makes, and to work at it when it has all it
    /// takes.
    fn fabricator_rows(&self, tile: &OrderTile, pages: &mut [Page]) {
        if !self.engine.is_players_fabricator(tile.at) {
            return;
        }
        pages[0].rows.push(OrderRow {
            label: "Choose what it makes".to_string(),
            able: true,
            choice: OrderChoice::Fabricator,
        });
        let status = fabricator::status(self.engine.grids(), self.engine.defs(), tile.at);
        if matches!(status, Some(fabricator::Status::Making { .. })) {
            let order = PawnOrder::Fabricate {
                item: None,
                at: tile.at,
            };
            let row = self.row("Work at it".to_string(), "", order);
            pages[0].rows.push(row);
        }
    }

    /// A sensor console: the system map, and to work at it with something to
    /// find.
    fn sensors_row(&self, tile: &OrderTile, pages: &mut [Page]) {
        if self.engine.is_players_console(tile.at) {
            pages[0].rows.push(OrderRow {
                label: "Open the system map".to_string(),
                able: true,
                choice: OrderChoice::SystemMap,
            });
        }
        if let Some(chore) = self.engine.farm_chore(tile.at) {
            let row = self.row(chore.label().to_string(), "", PawnOrder::Farm(tile.at));
            pages[0].rows.push(row);
        }
        if self.engine.console_is_ready(tile.at) {
            let order = PawnOrder::ManSensors(tile.at);
            let row = self.row("Man the sensors".to_string(), "", order);
            pages[0].rows.push(row);
        }
    }

    /// The site there to finish or cancel; else what can be built, mended
    /// and taken down.
    fn site_rows(&self, tile: &OrderTile, pages: &mut Vec<Page>) {
        let at = tile.at;
        if let Some(action) = tile.site {
            let name = action.label(self.engine.defs());
            let order = PawnOrder::Build { action, at };
            pages[0]
                .rows
                .push(self.row(format!("Finish: {name}"), "", order));
            let cancel = PawnOrder::CancelSite(at);
            pages[0]
                .rows
                .push(self.row(format!("Cancel: {name}"), "", cancel));
            return;
        }
        if let Some((_, plan)) = self.engine.plan_at(at) {
            if self.engine.asks_materials(plan.action) {
                let name = plan.action.label(self.engine.defs());
                pages[0].rows.push(OrderRow {
                    label: format!("{name}: choose materials"),
                    able: true,
                    choice: OrderChoice::Materials,
                });
            }
        }
        let mut builds = Vec::new();
        for &action in &tile.options {
            let defs = self.engine.defs();
            let cost = defs.cost_string(&action.cost(defs));
            let order = match action {
                SiteAction::Deconstruct => PawnOrder::Deconstruct(at),
                SiteAction::Repair(_) | SiteAction::RepairObject(_) => PawnOrder::Repair(at),
                _ => PawnOrder::Build { action, at },
            };
            let row = self.row(action.label(defs), &cost, order);
            if action.is_build() || matches!(action, SiteAction::Lay(_)) {
                builds.push(row);
            } else {
                pages[0].rows.push(row);
            }
        }
        add_page(pages, "Build".to_string(), builds);
    }

    fn pick_up(&self, from: Position, item: &TileItem, verb: &str) -> OrderRow {
        let order = PawnOrder::PickUp {
            item: item.id,
            from,
        };
        let label = format!("{verb}{}", stack(&item.name, item.count));
        self.row(label, "room to carry it", order)
            .without_need_when_able()
    }

    /// What the closest of them holds or has in a bag; not what they wear.
    fn put_down(&self, at: Position) -> Vec<OrderRow> {
        let carried = self.closest.first().map(|&c| self.engine.carried_list(c));
        carried
            .unwrap_or_default()
            .into_iter()
            .filter(|item| item.slot.is_none_or(|slot| slot.is_hand()))
            .map(|item| {
                let order = PawnOrder::Drop { item: item.id, at };
                self.row(stack(&item.name, item.count), "room there", order)
                    .without_need_when_able()
            })
            .collect()
    }

    fn look(&self, at: Position) -> Option<OrderRow> {
        // Only the view grid can be looked at.
        let here = at.grid == self.engine.view_grid().id;
        let look = self.engine.look_at(at.x, at.y).filter(|_| here)?;
        Some(OrderRow {
            label: "Detailed look".to_string(),
            able: true,
            choice: OrderChoice::Look(LookScreen::detailed(&look)),
        })
    }

    /// The row of `order`, with what it `takes` ("" for nothing).
    fn row(&self, label: String, takes: &str, order: PawnOrder) -> OrderRow {
        let mut who = self.closest.iter();
        let able = who.any(|&who| can_do(&self.engine.ecs, who, order));
        let label = match (takes, able) {
            ("", _) => label,
            (takes, true) => format!("{label} ({takes})"),
            (takes, false) => format!("{label} (needs {takes})"),
        };
        let choice = OrderChoice::Order(order);
        OrderRow {
            label,
            able,
            choice,
        }
    }
}

impl OrderRow {
    /// Say what it takes only when that is missing.
    fn without_need_when_able(mut self) -> Self {
        if self.able {
            if let Some(end) = self.label.rfind(" (") {
                self.label.truncate(end);
            }
        }
        self
    }
}

/// A page of `rows`, and the row of the first page that shows it; nothing
/// without any.
fn add_page(pages: &mut Vec<Page>, title: String, rows: Vec<OrderRow>) {
    if rows.is_empty() {
        return;
    }
    let row = OrderRow {
        label: format!("{title}..."),
        able: rows.iter().any(|r| r.able),
        choice: OrderChoice::Page(pages.len()),
    };
    pages[0].rows.push(row);
    pages.push(Page { title, rows });
}

pub(super) fn stack(name: &str, count: u16) -> String {
    if count > 1 {
        format!("{name} x{count}")
    } else {
        name.to_string()
    }
}

#[cfg(test)]
#[path = "order_menu_tests.rs"]
mod tests;
