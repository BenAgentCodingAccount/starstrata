//! Where the gases may still be uneven: the tiles of a level the mixing
//! pass must look at.

/// The tiles to look at with the neighbours to their right and below, a
/// mark each, row-major.
#[derive(Clone, Debug, Default)]
pub(in crate::game::atmosphere) struct MixMarks {
    look: Vec<bool>,
    /// Whether any is marked.
    any: bool,
}

impl MixMarks {
    /// Marks for a level of `size` tiles: every one, or none.
    pub fn new(size: usize, everywhere: bool) -> Self {
        Self {
            look: vec![everywhere; size],
            any: everywhere,
        }
    }

    /// Whether there is anything to look at.
    pub fn any(&self) -> bool {
        self.any
    }

    /// Whether to look at tile `idx` and those to its right and below.
    pub fn at(&self, idx: usize) -> bool {
        self.look[idx]
    }

    /// Tile `idx` changed: look at it with each of its four neighbours, on
    /// a level `width` wide. (At a row's start, "left" marks the end of the
    /// row above, which costs a look and changes nothing.)
    pub fn mark(&mut self, idx: usize, width: usize) {
        self.any = true;
        self.look[idx] = true;
        if let Some(left) = idx.checked_sub(1) {
            self.look[left] = true;
        }
        if let Some(up) = idx.checked_sub(width) {
            self.look[up] = true;
        }
    }

    /// Look everywhere.
    pub fn mark_all(&mut self) {
        self.any = true;
        self.look.fill(true);
    }

    /// Unmark every tile.
    pub fn clear(&mut self) {
        self.any = false;
        self.look.fill(false);
    }
}
