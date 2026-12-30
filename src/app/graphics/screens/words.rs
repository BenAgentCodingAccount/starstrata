//! Typing the words to paint on the floor ([`starstrata::render::ui::words`]):
//! Enter takes them in hand, to place with the mouse.

use starstrata::game::world::{is_letter, MOST_LETTERS};
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::words::{words_elements, words_hit, WordsHit};
use starstrata::render::ui::UiElement;
use starstrata::render::{RenderBackend, StarstrataInput};

use super::{Cx, Outcome, Screen};
use crate::app::graphics::build_mode::BuildTool;

/// The words being typed for `tool`.
pub(in crate::app::graphics) struct WordsScreen {
    tool: BuildTool,
    words: String,
    cursor: Option<(i32, i32)>,
}

fn win(backend: &RenderBackend) -> (u32, u32) {
    (backend.width(), backend.height())
}

fn pixel(at: (f32, f32)) -> (i32, i32) {
    (at.0 as i32, at.1 as i32)
}

impl WordsScreen {
    /// With the `last` words typed, to change or to paint again.
    pub fn new(tool: BuildTool, last: &str) -> Self {
        Self {
            tool,
            words: last.into(),
            cursor: None,
        }
    }
}

impl Screen for WordsScreen {
    fn elements(&self, _: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement> {
        words_elements(&self.words, win(backend), self.cursor)
    }

    fn selected(&mut self) -> Option<&mut usize> {
        None
    }

    fn hit(&self, at: (f32, f32), _: &GameEngine, backend: &mut RenderBackend) -> MenuHit {
        match words_hit(win(backend), pixel(at)) {
            WordsHit::Outside => MenuHit::Outside,
            WordsHit::Close => MenuHit::Close,
            WordsHit::Panel | WordsHit::Done => MenuHit::Panel,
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
        use StarstrataInput as I;
        let hit = match (click, input) {
            (Some(at), _) => words_hit(win(cx.backend), pixel(at)),
            (None, I::Confirm) => WordsHit::Done,
            (None, I::Back) => WordsHit::Close,
            (None, I::TextChar(c)) => {
                let c = c.to_ascii_uppercase();
                let known = u8::try_from(c).is_ok_and(is_letter);
                if known && self.words.len() < MOST_LETTERS {
                    self.words.push(c);
                }
                WordsHit::Panel
            }
            (None, I::TextBackspace) => {
                self.words.pop();
                WordsHit::Panel
            }
            _ => WordsHit::Panel,
        };
        match hit {
            WordsHit::Outside | WordsHit::Close => Outcome::Close,
            WordsHit::Done if !self.words.trim().is_empty() => {
                cx.ui.build.take(self.tool);
                cx.ui.build.words = self.words.trim().into();
                Outcome::Close
            }
            WordsHit::Panel | WordsHit::Done => Outcome::Stay,
        }
    }

    fn wants_text(&self) -> bool {
        true
    }

    fn releases_held_on_close(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::pictures::Shown;
    use super::*;
    use crate::app::graphics::build_mode::Stencil;
    use starstrata::game::defs::PaintColorId;
    use StarstrataInput as I;

    /// What is typed is painted where the mouse then clicks, and is there
    /// to change the next time.
    #[test]
    fn typed_words_are_taken_in_hand() {
        let mut s = Shown::new((1280, 720), false);
        s.free();
        let tool = BuildTool::Stencil(Stencil::Words { large: false }, PaintColorId(12));
        s.ui.screens.push(WordsScreen::new(tool, "BAY"));
        s.send(&[I::Confirm]);
        assert!(!s.ui.screens.any_open());
        assert_eq!((s.ui.build.tool, s.ui.build.words.as_str()), (tool, "BAY"));
        s.ui.screens.push(WordsScreen::new(tool, "BAY"));
        s.send(&[I::TextBackspace, I::TextChar('t'), I::TextChar('\n')]);
        s.send(&[I::Back]);
        assert_eq!(s.ui.build.words, "BAY", "called off");
        s.ui.screens.push(WordsScreen::new(tool, "BAY"));
        s.send(&[I::TextBackspace, I::TextChar('t'), I::Confirm]);
        assert_eq!(s.ui.build.words, "BAT");
    }
}
