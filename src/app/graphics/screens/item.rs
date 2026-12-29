//! The window about one item, as a screen: of an item there is, wherever
//! it is. The game goes on behind it, and it closes when the item is gone.

use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::{item_elements, item_hit, Beside, ItemHit, ItemIcons};
use starstrata::render::ui::{ItemSheet, UiElement};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{Cx, Outcome, Screen};
use crate::app::graphics::picks::{self, ActButton};

/// What a window is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum About {
    /// The item with this `PersistId`.
    One(u64),
    /// Any item of this kind.
    Kind(u16),
}

/// What there is to know of an item.
pub(in crate::app::graphics) struct ItemScreen {
    about: About,
    /// Whose things it is compared with, with nobody possessed.
    who: Option<u64>,
    icons: ItemIcons,
    cursor: Option<(i32, i32)>,
    /// At the right, clear of where the item lies.
    aside: bool,
}

impl ItemScreen {
    /// The window for the item `id`, beside what `who` has, with nobody
    /// possessed.
    pub fn open(engine: &GameEngine, id: u64, who: Option<u64>) -> Option<Self> {
        engine.item_view(id).map(|_| Self {
            about: About::One(id),
            who,
            icons: ItemIcons::of(engine.defs()),
            cursor: None,
            aside: false,
        })
    }

    /// It leaves the middle of the view clear, where the item is.
    pub fn aside(self) -> Self {
        Self {
            aside: true,
            ..self
        }
    }

    /// The window for items of `kind`, whether there are any or not.
    pub fn of_kind(engine: &GameEngine, kind: u16) -> Self {
        Self {
            about: About::Kind(kind),
            who: None,
            icons: ItemIcons::of(engine.defs()),
            cursor: None,
            aside: false,
        }
    }

    /// The item it is about, when it is about one.
    fn id(&self) -> Option<u64> {
        match self.about {
            About::One(id) => Some(id),
            About::Kind(_) => None,
        }
    }

    /// What can be done with it.
    fn acts(&self, engine: &GameEngine) -> Vec<ActButton> {
        self.id()
            .map_or(Vec::new(), |id| picks::acts(engine, &[id]))
    }

    fn sheet(&self, engine: &GameEngine) -> Option<ItemSheet> {
        let id = match self.about {
            About::One(id) => id,
            About::Kind(kind) => {
                let defs = engine.defs();
                return Some(ItemSheet::new(defs, &self.icons, kind, None, None));
            }
        };
        let view = engine.item_view(id)?;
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
        Some(ItemSheet {
            aside: self.aside,
            ..sheet
        })
    }

    fn hit_at(&self, at: (f32, f32), engine: &GameEngine, win: (u32, u32)) -> ItemHit {
        let at = (at.0 as i32, at.1 as i32);
        let sheet = self.sheet(engine);
        sheet.map_or(ItemHit::Outside, |s| {
            let acts = self.acts(engine);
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
            let acts = self.acts(engine);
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
                let acts = self.acts(cx.engine);
                let append = cx.handler.modifiers.shift_key();
                let done = acts.get(n).is_some_and(|&(act, ..)| {
                    (self.id()).is_some_and(|id| picks::act(act, &[id], append, cx.engine, cx.ui))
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
        (self.id()).is_some_and(|id| engine.item_view(id).is_none())
    }
}
