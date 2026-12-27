//! The trade window as a screen: its buttons change what the deal would be,
//! and make it. The game goes on behind it, and it closes when the trader
//! leaves.

use std::collections::BTreeMap;

use starstrata::game::trade::Ware;
use starstrata::game::view::ResourceGroup;
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::{
    trade_elements, trade_hit, trade_pages, trade_tabs, ItemIcons, TradeHit, UiElement,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{Cx, Outcome, Screen};

pub(in crate::app::graphics) struct TradeScreen {
    icons: ItemIcons,
    /// Bought above 0, sold below.
    amounts: BTreeMap<Ware, i32>,
    shown: (ResourceGroup, usize),
    cursor: Option<(i32, i32)>,
}

impl TradeScreen {
    /// The window, with a trader docked.
    pub fn open(engine: &GameEngine) -> Option<Self> {
        let view = engine.trade_view()?;
        let first = trade_tabs(&view).first().copied();
        Some(Self {
            icons: ItemIcons::of(engine.defs()),
            amounts: BTreeMap::new(),
            shown: (first.unwrap_or(ResourceGroup::Materials), 0),
            cursor: None,
        })
    }

    /// The window with `amounts` chosen already, for a picture.
    #[cfg(test)]
    pub fn with(self, amounts: &[(u16, i32)]) -> Self {
        let amounts = amounts.iter().map(|&(i, n)| (i.into(), n)).collect();
        Self { amounts, ..self }
    }

    fn hit_at(&self, at: (f32, f32), engine: &GameEngine, win: (u32, u32)) -> TradeHit {
        let at = (at.0 as i32, at.1 as i32);
        match engine.trade_view() {
            Some(view) => trade_hit(&view, &self.amounts, self.shown, win, at),
            None => TradeHit::Outside,
        }
    }

    /// Left and right step through the tabs, Enter makes the deal.
    fn key(&self, input: StarstrataInput, engine: &GameEngine) -> TradeHit {
        use StarstrataInput as I;
        let tab = |forward: bool| {
            let tabs = engine.trade_view().map_or(Vec::new(), |v| trade_tabs(&v));
            let now = tabs.iter().position(|&t| t == self.shown.0).unwrap_or(0);
            let by = if forward { 1 } else { tabs.len().max(1) - 1 };
            let next = tabs.get((now + by) % tabs.len().max(1));
            next.map_or(TradeHit::Panel, |&t| TradeHit::Tab(t))
        };
        match input {
            I::Back | I::Interact => TradeHit::Close,
            I::Confirm => TradeHit::Deal,
            I::Right | I::FaceRight => tab(true),
            I::Left | I::FaceLeft => tab(false),
            I::Down | I::FaceDown => TradeHit::NextPage,
            _ => TradeHit::Panel,
        }
    }
}

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

impl Screen for TradeScreen {
    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        let view = engine.trade_view();
        view.map_or(Vec::new(), |view| {
            let icons = &self.icons;
            let win = win(backend);
            trade_elements(&view, &self.amounts, icons, win, self.shown, self.cursor)
        })
    }

    fn selected(&mut self) -> Option<&mut usize> {
        None
    }

    fn hit(&self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) -> MenuHit {
        match self.hit_at(at, engine, win(backend)) {
            TradeHit::Outside => MenuHit::Outside,
            TradeHit::Close => MenuHit::Close,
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
            TradeHit::Outside | TradeHit::Close => return Outcome::Close,
            TradeHit::Panel => {}
            TradeHit::Tab(group) => self.shown = (group, 0),
            TradeHit::NextPage => {
                let view = cx.engine.trade_view();
                let pages = view.map_or(1, |v| trade_pages(&v, self.shown.0, win(cx.backend)));
                self.shown.1 = (self.shown.1 + 1) % pages;
            }
            TradeHit::Set(ware, amount) => {
                self.amounts.insert(ware, amount);
            }
            TradeHit::Clear => self.amounts.clear(),
            TradeHit::Deal => match cx.engine.trade(&self.amounts) {
                Ok(()) => self.amounts.clear(),
                Err(why) => cx.ui.say(why),
            },
        }
        Outcome::Stay
    }

    fn releases_held_on_close(&self) -> bool {
        true
    }

    fn stale(&self, engine: &GameEngine) -> bool {
        !engine.trader_docked()
    }
}
