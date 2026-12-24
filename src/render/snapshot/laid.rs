//! What a snapshot shows of the subfloor layer ([`LaidView`]): the cables
//! and the like laid under each tile, and which of them show.
//!
//! A thing laid on the subfloor lies under the floor plate: it shows where
//! the subfloor is bare ([`crate::game::world::subfloor_exposed`]) or a
//! construction site is open on the tile, and everywhere while the
//! subfloor view (F2) is on.

use super::Cells;
use crate::game::world::{subfloor_exposed, SubfloorSet, TileMap};

/// The subfloor layer of one level, as drawn.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LaidView {
    /// What is laid on each tile, row-major, same layout as
    /// [`super::RenderSnapshot::tiles`]. Empty when nothing is laid on the
    /// level, the usual case for most grids. Joins (a cable's ends) read
    /// this, so a cable running under a plate still joins the bare one.
    pub all: Cells<SubfloorSet>,
    /// What shows without the subfloor view: laid on bare subfloor or
    /// under a site. Same layout; empty when `all` is.
    pub bare: Cells<SubfloorSet>,
    /// The subfloor view (F2): show everything laid, over the floor.
    /// Presentation state only, set by the graphics loop each frame.
    pub show_all: bool,
}

impl LaidView {
    /// The layer of `map`, with `sites` (tile coordinates) open on it.
    pub fn of(map: &TileMap, sites: impl Iterator<Item = (u16, u16)>) -> Self {
        if !map.has_laid() {
            return Self::default();
        }
        let all = map.laid_cells().to_vec();
        let (kinds, _) = map.cells();
        let bare: Vec<SubfloorSet> = all
            .iter()
            .zip(kinds)
            .map(|(&set, &kind)| match subfloor_exposed(kind) {
                true => set,
                false => SubfloorSet::EMPTY,
            })
            .collect();
        let mut view = Self {
            all: all.into(),
            bare: bare.into(),
            show_all: false,
        };
        view.open(usize::from(map.width()), sites);
        view
    }

    /// Show what is laid under `sites`, on a map `width` tiles wide.
    pub(super) fn open(&mut self, width: usize, sites: impl Iterator<Item = (u16, u16)>) {
        for (x, y) in sites {
            let idx = usize::from(y) * width + usize::from(x);
            match self.all.get(idx) {
                Some(&set) if self.bare[idx] != set => self.bare[idx] = set,
                _ => {}
            }
        }
    }

    /// What is laid on tile `idx`, shown or not.
    pub fn at(&self, idx: usize) -> SubfloorSet {
        self.all.get(idx).copied().unwrap_or_default()
    }

    /// What is drawn on tile `idx`: everything laid there while the
    /// subfloor view is on, else what shows through a bare subfloor or a
    /// site.
    pub fn shown_at(&self, idx: usize) -> SubfloorSet {
        let shown = if self.show_all { &self.all } else { &self.bare };
        shown.get(idx).copied().unwrap_or_default()
    }

    /// Whether anything at all is laid on the level.
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::{SubfloorKind, TileKind};

    fn cable() -> SubfloorSet {
        SubfloorSet::only(SubfloorKind::Cable)
    }

    /// A 3x1 row: cable under a floor, on bare subfloor, under a floor
    /// with a site.
    fn row() -> TileMap {
        let mut map = TileMap::new(3, 1);
        map.set_tile(1, 0, TileKind::Subfloor).unwrap();
        for x in 0..3 {
            map.set_subfloor(x, 0, true).unwrap();
            map.lay(x, 0, SubfloorKind::Cable).unwrap();
        }
        map
    }

    #[test]
    fn a_cable_shows_on_bare_subfloor_and_under_a_site_only() {
        let view = LaidView::of(&row(), [(2, 0)].into_iter());
        assert_eq!(view.at(0), cable(), "known under the plate");
        assert!(view.shown_at(0).is_empty(), "hidden under the plate");
        assert_eq!(view.shown_at(1), cable(), "bare subfloor");
        assert_eq!(view.shown_at(2), cable(), "being worked on");
    }

    #[test]
    fn the_subfloor_view_shows_everything() {
        let mut view = LaidView::of(&row(), std::iter::empty());
        view.show_all = true;
        assert_eq!(view.shown_at(0), cable());
        assert!(view.shown_at(9).is_empty(), "off the map");
    }

    #[test]
    fn a_level_with_nothing_laid_costs_nothing() {
        let view = LaidView::of(&TileMap::new(50, 50), std::iter::empty());
        assert!(view.is_empty());
        assert!(view.bare.is_empty());
    }
}
