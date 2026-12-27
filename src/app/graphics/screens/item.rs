//! The window about one item, as a screen: of an item there is, wherever
//! it is. The game goes on behind it, and it closes when the item is gone.

use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::{item_elements, item_hit, Beside, ItemHit, ItemIcons};
use starstrata::render::ui::{ItemSheet, UiElement};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{Cx, Outcome, Screen};
use crate::app::graphics::picks;

/// What there is to know of the item `id`.
pub(in crate::app::graphics) struct ItemScreen {
    id: u64,
    /// Whose things it is compared with, with nobody possessed.
    who: Option<u64>,
    icons: ItemIcons,
    cursor: Option<(i32, i32)>,
}

impl ItemScreen {
    /// The window for the item `id`, beside what `who` has, with nobody
    /// possessed.
    pub fn open(engine: &GameEngine, id: u64, who: Option<u64>) -> Option<Self> {
        engine.item_view(id).map(|_| Self {
            id,
            who,
            icons: ItemIcons::of(engine.defs()),
            cursor: None,
        })
    }

    fn sheet(&self, engine: &GameEngine) -> Option<ItemSheet> {
        let view = engine.item_view(self.id)?;
        let kind = view.row.kind;
        let me = engine.player();
        let who = me.or_else(|| engine.body_by_id(self.who?));
        let has = who.and_then(|who| engine.instead_of(who, kind));
        let has = has.and_then(|row| engine.item_view(row.id));
        let beside = has.as_ref().map(|has| Beside {
            how: match (me, who) {
                (None, Some(who)) => format!("{} has", engine.person_name(who)),
                _ => "you have".into(),
            },
            has,
        });
        let sheet = ItemSheet::new(engine.defs(), &self.icons, kind, Some(&view), beside);
        Some(sheet)
    }

    fn hit_at(&self, at: (f32, f32), engine: &GameEngine, win: (u32, u32)) -> ItemHit {
        let at = (at.0 as i32, at.1 as i32);
        let sheet = self.sheet(engine);
        sheet.map_or(ItemHit::Outside, |s| {
            let acts = picks::acts(engine, &[self.id]);
            item_hit(&s, &picks::buttons(&acts), win, at)
        })
    }
}

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

impl Screen for ItemScreen {
    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        let sheet = self.sheet(engine);
        sheet.map_or(Vec::new(), |s| {
            let acts = picks::acts(engine, &[self.id]);
            item_elements(&s, &picks::buttons(&acts), win(backend), self.cursor)
        })
    }

    fn selected(&mut self) -> Option<&mut usize> {
        None
    }

    fn hit(&self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) -> MenuHit {
        match self.hit_at(at, engine, win(backend)) {
            ItemHit::Outside => MenuHit::Outside,
            ItemHit::Close => MenuHit::Close,
            ItemHit::Panel | ItemHit::Button(_) => MenuHit::Panel,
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
        use StarstrataInput as I;
        let hit = match (click, input) {
            (Some(at), _) => self.hit_at(at, cx.engine, win(cx.backend)),
            (None, I::Back | I::Interact | I::Confirm) => ItemHit::Close,
            _ => ItemHit::Panel,
        };
        match hit {
            ItemHit::Outside | ItemHit::Close => Outcome::Close,
            ItemHit::Panel => Outcome::Stay,
            ItemHit::Button(n) => {
                let acts = picks::acts(cx.engine, &[self.id]);
                let append = cx.handler.modifiers.shift_key();
                let done = acts.get(n).is_some_and(|&(act, ..)| {
                    picks::act(act, &[self.id], append, cx.engine, cx.ui)
                });
                match done {
                    true => Outcome::Close,
                    false => Outcome::Stay,
                }
            }
        }
    }

    fn releases_held_on_close(&self) -> bool {
        true
    }

    fn stale(&self, engine: &GameEngine) -> bool {
        engine.item_view(self.id).is_none()
    }
}
