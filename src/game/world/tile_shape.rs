//! Walls and windows that fill only part of their tile: a slant, half of a
//! gentler slope, a rounded corner, a hollow one, a notch
//! (`docs/design/shaped-walls.md`).
//!
//! A shape is one of [`TileShape::ALL`]; what follows from it (its outline,
//! which sides it closes, how much room it leaves) is worked out once for
//! each and looked up. A map keeps the shapes of its few shaped tiles
//! sparsely: a tile without one fills its square, or not, as its kind says.
//! The art draws the same shapes (`art/draw/shaped.py`): change them
//! together.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use super::{Heading, TileKind, TileMap};

/// Points of a shape are in these parts of a tile.
pub const PARTS: i32 = 64;

/// What a shape is, before it is turned: always solid at the lower left
/// corner and open at the upper right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ShapeForm {
    /// Cut from corner to corner.
    Slant,
    /// The low half of a slope over two tiles, rising to half a side.
    Low,
    /// Its high half, rising from there to the full side.
    High,
    /// A rounded corner, bulging out.
    Round,
    /// A rounded corner, hollowed in.
    Hollow,
    /// A square quarter taken out.
    Notch,
}

impl ShapeForm {
    /// Every form, in the order they are offered.
    pub const ALL: [ShapeForm; 6] = [
        ShapeForm::Slant,
        ShapeForm::Low,
        ShapeForm::High,
        ShapeForm::Round,
        ShapeForm::Hollow,
        ShapeForm::Notch,
    ];

    /// What it is called.
    pub fn name(self) -> &'static str {
        match self {
            ShapeForm::Slant => "Slanted",
            ShapeForm::Low => "Gentle slope, low end",
            ShapeForm::High => "Gentle slope, high end",
            ShapeForm::Round => "Rounded",
            ShapeForm::Hollow => "Inner curve",
            ShapeForm::Notch => "Notched",
        }
    }

    /// What something of it is, before its name: "Slanted Wall".
    pub fn adjective(self) -> &'static str {
        match self {
            ShapeForm::Slant => "Slanted",
            ShapeForm::Low | ShapeForm::High => "Gently Sloped",
            ShapeForm::Round => "Rounded",
            ShapeForm::Hollow => "Hollowed",
            ShapeForm::Notch => "Notched",
        }
    }

    /// Whether its mirror image is another shape than itself turned.
    fn has_mirror(self) -> bool {
        matches!(self, ShapeForm::Low | ShapeForm::High)
    }

    /// The outline of what is solid, in [`PARTS`].
    fn outline(self) -> &'static [(i32, i32)] {
        match self {
            ShapeForm::Slant => &[(0, 0), (64, 64), (0, 64)],
            ShapeForm::Low => &[(0, 64), (64, 32), (64, 64)],
            ShapeForm::High => &[(0, 32), (64, 0), (64, 64), (0, 64)],
            // Quarter circles, in steps of 15 degrees.
            ShapeForm::Round => &[
                (0, 0),
                (17, 2),
                (32, 9),
                (45, 19),
                (55, 32),
                (62, 47),
                (64, 64),
                (0, 64),
            ],
            ShapeForm::Hollow => &[
                (0, 0),
                (2, 17),
                (9, 32),
                (19, 45),
                (32, 55),
                (47, 62),
                (64, 64),
                (0, 64),
            ],
            ShapeForm::Notch => &[(0, 0), (32, 0), (32, 32), (64, 32), (64, 64), (0, 64)],
        }
    }
}

/// How a tile is filled: a form, turned and maybe mirrored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "u8", try_from = "u8")]
pub struct TileShape(u8);

/// The way each shape is made, by its number.
const MADE: [(ShapeForm, u8, bool); TileShape::COUNT] = {
    let mut made = [(ShapeForm::Slant, 0, false); TileShape::COUNT];
    let (mut n, mut form) = (0, 0);
    while form < ShapeForm::ALL.len() {
        let f = ShapeForm::ALL[form];
        let sides = if matches!(f, ShapeForm::Low | ShapeForm::High) {
            2
        } else {
            1
        };
        let mut side = 0;
        while side < sides {
            let mut turn = 0;
            while turn < 4 {
                made[n] = (f, turn, side == 1);
                n += 1;
                turn += 1;
            }
            side += 1;
        }
        form += 1;
    }
    made
};

/// All that follows from each shape, by its number.
static FACTS: LazyLock<Vec<ShapeFacts>> =
    LazyLock::new(|| MADE.iter().map(|&made| ShapeFacts::of(made)).collect());

/// What follows from a shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapeFacts {
    /// Round what is solid, in [`PARTS`] from the tile's upper left corner.
    pub outline: Vec<(i32, i32)>,
    /// What of each side (north, east, south, west) is solid, from and to,
    /// in [`PARTS`] from the west or the north. Empty when they are equal.
    pub sides: [(i32, i32); 4],
    /// The share of the tile that is open, in thousandths.
    pub open: i64,
    /// The middle of what is solid, in [`PARTS`].
    pub middle: (i32, i32),
}

impl ShapeFacts {
    fn of((form, turn, flipped): (ShapeForm, u8, bool)) -> Self {
        let place = |&(x, y): &(i32, i32)| {
            let (mut x, mut y) = if flipped { (PARTS - x, y) } else { (x, y) };
            for _ in 0..turn {
                (x, y) = (PARTS - y, x);
            }
            (x, y)
        };
        let mut outline: Vec<_> = form.outline().iter().map(place).collect();
        if flipped {
            outline.reverse();
        }
        let edges = || outline.iter().zip(outline.iter().cycle().skip(1));
        // Twice the area, by the shoelace formula.
        let doubled: i32 = edges().map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
        let whole = i64::from(2 * PARTS * PARTS);
        let along = |on: &dyn Fn(&(i32, i32)) -> Option<i32>| {
            let pair = |(a, b)| Some((on(a)?, on(b)?));
            let side = edges().find_map(pair).unwrap_or((0, 0));
            (side.0.min(side.1), side.0.max(side.1))
        };
        let sides = [
            along(&|p| (p.1 == 0).then_some(p.0)),
            along(&|p| (p.0 == PARTS).then_some(p.1)),
            along(&|p| (p.1 == PARTS).then_some(p.0)),
            along(&|p| (p.0 == 0).then_some(p.1)),
        ];
        // Its centre of mass, by the same formula.
        let moment = |of: &dyn Fn(&(i32, i32)) -> i32| {
            let of = |(a, b): (&(i32, i32), &(i32, i32))| (of(a) + of(b)) * (a.0 * b.1 - b.0 * a.1);
            edges().map(of).sum::<i32>() / (3 * doubled)
        };
        ShapeFacts {
            sides,
            middle: (moment(&|p| p.0), moment(&|p| p.1)),
            open: (whole - i64::from(doubled.abs())) * 1000 / whole,
            outline,
        }
    }
}

/// The number of a side: north 0, east 1, south 2, west 3.
pub fn side_of(heading: Heading) -> usize {
    match heading {
        Heading::N => 0,
        Heading::E => 1,
        Heading::S => 2,
        Heading::W => 3,
    }
}

impl TileShape {
    /// How many there are.
    pub const COUNT: usize = 32;

    /// Every shape, each form's together.
    pub fn all() -> impl Iterator<Item = TileShape> {
        (0..Self::COUNT as u8).map(TileShape)
    }

    /// `form` turned `turn` quarter turns clockwise, after it was mirrored
    /// left to right if `flipped`.
    pub fn new(form: ShapeForm, turn: u8, flipped: bool) -> Self {
        // One that is its own mirror image turned three times is that.
        let made = match flipped && !form.has_mirror() {
            true => (form, (turn + 3) % 4, false),
            false => (form, turn % 4, flipped),
        };
        let at = MADE.iter().position(|&m| m == made);
        TileShape(at.expect("every form, turn and mirror image is made") as u8)
    }

    /// Its place among [`Self::all`].
    pub fn index(self) -> usize {
        usize::from(self.0)
    }

    /// What it is before it is turned.
    pub fn form(self) -> ShapeForm {
        MADE[self.index()].0
    }

    /// How many quarter turns clockwise it is turned.
    pub fn turn(self) -> u8 {
        MADE[self.index()].1
    }

    /// Whether it is mirrored.
    pub fn is_flipped(self) -> bool {
        MADE[self.index()].2
    }

    /// Turned `turns` more quarter turns clockwise.
    pub fn turned(self, turns: u8) -> Self {
        let (form, turn, flipped) = MADE[self.index()];
        Self::new(form, (turn + turns) % 4, flipped)
    }

    /// Its mirror image, left for right.
    pub fn mirrored(self) -> Self {
        let (form, turn, flipped) = MADE[self.index()];
        Self::new(form, (4 - turn) % 4, !flipped)
    }

    /// The next one round: each turn, then the mirror image's, if it has one.
    pub fn next_turn(self) -> Self {
        let (form, turn, flipped) = MADE[self.index()];
        Self::new(form, turn + 1, flipped != (turn == 3 && form.has_mirror()))
    }

    /// What follows from it.
    pub fn facts(self) -> &'static ShapeFacts {
        &FACTS[self.index()]
    }

    /// What of its side `side` ([`side_of`]) is solid.
    pub fn side(self, side: usize) -> (i32, i32) {
        self.facts().sides[side]
    }

    /// Whether its side toward `heading` is solid all along.
    pub fn is_flush(self, heading: Heading) -> bool {
        self.side(side_of(heading)) == (0, PARTS)
    }

    /// The middle of what is solid, in tiles.
    pub fn middle(self) -> (f32, f32) {
        let (x, y) = self.facts().middle;
        (x as f32 / PARTS as f32, y as f32 / PARTS as f32)
    }

    /// Whether point `(x, y)` of the tile, in [`PARTS`], is solid.
    pub fn is_solid_at(self, x: i32, y: i32) -> bool {
        let outline = &self.facts().outline;
        let mut inside = false;
        for (a, b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
            if (a.1 > y) != (b.1 > y) {
                // Left of the edge: compared without dividing.
                let (rise, run) = (b.1 - a.1, b.0 - a.0);
                let left = (x - a.0) * rise < run * (y - a.1);
                inside ^= left == (rise > 0);
            }
        }
        inside
    }
}

impl From<TileShape> for u8 {
    fn from(shape: TileShape) -> u8 {
        shape.0
    }
}

impl TryFrom<u8> for TileShape {
    type Error = String;

    fn try_from(n: u8) -> Result<Self, String> {
        match usize::from(n) < Self::COUNT {
            true => Ok(TileShape(n)),
            false => Err(format!("no tile shape {n}")),
        }
    }
}

/// Whether a tile of `kind` can be shaped.
pub fn takes_shape(kind: TileKind) -> bool {
    matches!(
        kind,
        TileKind::Wall | TileKind::Window | TileKind::BrokenWindow | TileKind::AsteroidRock
    )
}

/// The turn of a shape for a corner, where just two sides next to each
/// other, by side ([`side_of`]), are `solid`; `None` anywhere else.
pub fn corner_turn(solid: [bool; 4]) -> Option<u8> {
    match solid {
        [false, false, true, true] => Some(0),
        [true, false, false, true] => Some(1),
        [true, true, false, false] => Some(2),
        [false, true, true, false] => Some(3),
        _ => None,
    }
}

/// The tile beside one, by side ([`side_of`]).
pub const BESIDE: [(i16, i16); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// What of a side is open, where `solid` of it is not: a solid part always
/// starts at one of its ends.
fn free((from, to): (i32, i32)) -> (i32, i32) {
    match from {
        0 => (to, PARTS),
        _ => (0, from),
    }
}

impl TileMap {
    /// The shape of the tile at `(x, y)`; `None` when it fills its square.
    pub fn shape(&self, x: u16, y: u16) -> Option<TileShape> {
        self.shapes.get((x, y), self.width())
    }

    /// Whether the tile at `(x, y)` or one on a side of it has a shape: if
    /// not, all its sides are whole.
    #[inline]
    pub fn is_by_shape(&self, x: u16, y: u16) -> bool {
        self.shapes.is_near((x, y), self.width())
    }

    /// Give the tile at `(x, y)` `shape`, or fill its square (`None`). Only
    /// a kind that [`takes_shape`] keeps one.
    pub fn set_shape(
        &mut self,
        x: u16,
        y: u16,
        shape: Option<TileShape>,
    ) -> Result<(), &'static str> {
        let kind = self.tile(x, y).ok_or("set_shape out of bounds")?;
        if shape.is_some() && !takes_shape(kind) {
            return Err("set_shape on a tile that takes none");
        }
        let width = self.width();
        let old = self.shapes.set((x, y), width, shape);
        if old != shape {
            self.air_changed();
        }
        Ok(())
    }

    /// The shape of what keeps air out of part of the tile at `(x, y)`: a
    /// broken pane keeps none out.
    fn airtight_shape(&self, x: u16, y: u16) -> Option<TileShape> {
        self.shape(x, y).filter(|_| self.is_blocked(x, y))
    }

    /// Whether the side of the tile at `(x, y)` toward `side` is solid all
    /// along, so that something can be mounted on it. Only the shape is
    /// looked at.
    pub fn is_flush(&self, (x, y): (u16, u16), side: Heading) -> bool {
        self.shape(x, y).is_none_or(|s| s.is_flush(side))
    }

    /// How much room for air the tile at `(x, y)` has that holds any, in
    /// thousandths of a whole tile.
    pub fn room(&self, x: u16, y: u16) -> i64 {
        let shape = self.airtight_shape(x, y);
        shape.map_or(1000, |shape| shape.facts().open)
    }

    /// How much of the side between the tile at `(x, y)` and the one beside
    /// it ([`side_of`]) their shapes leave open to air, in [`PARTS`]: all of
    /// it between two tiles without one.
    pub fn gap(&self, x: u16, y: u16, side: usize) -> i32 {
        self.gap_where(x, y, side, |x, y| self.airtight_shape(x, y))
    }

    /// [`Self::gap`] for what only some shapes stop: those `of` gives.
    pub fn gap_where(
        &self,
        x: u16,
        y: u16,
        side: usize,
        of: impl Fn(u16, u16) -> Option<TileShape>,
    ) -> i32 {
        if !self.is_by_shape(x, y) {
            return PARTS;
        }
        let (dx, dy) = BESIDE[side];
        let beside = (x.checked_add_signed(dx), y.checked_add_signed(dy));
        let own = of(x, y).map_or((0, 0), |s| s.side(side));
        let other = match beside {
            (Some(x), Some(y)) => of(x, y).map(|s| s.side((side + 2) % 4)),
            _ => None,
        };
        let ((a, b), (c, d)) = (free(own), free(other.unwrap_or((0, 0))));
        (b.min(d) - a.max(c)).max(0)
    }

    /// Every shaped tile, by `(x, y)`.
    pub fn shapes(&self) -> &std::collections::BTreeMap<(u16, u16), TileShape> {
        self.shapes.all()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_is_solid_where_it_should_be() {
        let slant = TileShape::new(ShapeForm::Slant, 0, false);
        assert_eq!(slant.facts().open, 500);
        assert_eq!(slant.facts().sides, [(0, 0), (0, 0), (0, 64), (0, 64)]);
        assert!(slant.is_solid_at(10, 50) && !slant.is_solid_at(50, 10));
        assert!(slant.is_flush(Heading::W) && !slant.is_flush(Heading::N));
        // Once round the clock: solid at the upper left.
        let next = slant.next_turn();
        assert!(next.is_solid_at(10, 10) && !next.is_solid_at(50, 50));
        let notch = TileShape::new(ShapeForm::Notch, 0, false);
        assert_eq!(notch.facts().open, 250);
        assert_eq!(notch.facts().sides, [(0, 32), (32, 64), (0, 64), (0, 64)]);
    }

    #[test]
    fn the_two_halves_of_a_slope_meet() {
        for flipped in [false, true] {
            for turn in 0..4 {
                let low = TileShape::new(ShapeForm::Low, turn, flipped);
                let high = TileShape::new(ShapeForm::High, turn, flipped);
                let halves = |s: TileShape| {
                    let sides = s.facts().sides;
                    let half = |&(a, b): &(i32, i32)| b - a == PARTS / 2;
                    let at = sides.iter().position(half).unwrap();
                    (at, sides[at])
                };
                let ((a, from), (b, to)) = (halves(low), halves(high));
                assert_eq!((a + 2) % 4, b, "opposite sides");
                assert_eq!(from, to);
                assert_eq!(low.facts().open + high.facts().open, 1000);
            }
        }
    }

    #[test]
    fn going_round_comes_to_every_turn_of_a_form() {
        for first in TileShape::all() {
            let mut seen = vec![first];
            while seen[seen.len() - 1].next_turn() != first {
                seen.push(seen[seen.len() - 1].next_turn());
            }
            let of_form = TileShape::all().filter(|s| s.form() == first.form());
            assert_eq!(seen.len(), of_form.count());
            assert_eq!(first.turned(4), first);
            assert_eq!(TileShape::try_from(u8::from(first)), Ok(first));
        }
        assert!(TileShape::try_from(32).is_err());
        let mirrored = TileShape::new(ShapeForm::Slant, 0, true);
        assert!(mirrored.is_solid_at(50, 50) && !mirrored.is_solid_at(10, 10));
    }

    #[test]
    fn a_shape_stays_until_the_tile_changes_kind() {
        let mut map = TileMap::filled(4, 4, TileKind::Wall);
        let (built, air) = (map.built_generation(), map.air_generation());
        let shape = TileShape::new(ShapeForm::Round, 2, false);
        map.set_shape(1, 1, Some(shape)).unwrap();
        assert!(map.built_generation() > built && map.air_generation() > air);
        assert_eq!((map.shape(1, 1), map.shape(2, 1)), (Some(shape), None));
        map.set_tile(1, 1, TileKind::Wall).unwrap();
        assert_eq!(map.shape(1, 1), Some(shape));
        map.set_tile(1, 1, TileKind::Floor).unwrap();
        assert!(map.shapes().is_empty());
        assert!(map.set_shape(1, 1, Some(shape)).is_err());
        assert!(map.set_shape(9, 9, None).is_err());
    }

    #[test]
    fn a_gap_is_what_both_sides_leave_open() {
        let mut map = TileMap::filled(4, 4, TileKind::Wall);
        assert_eq!(map.gap(1, 1, 0), PARTS, "no shapes, all open");
        // Solid at the lower left.
        let low = TileShape::new(ShapeForm::Low, 0, false);
        map.set_shape(1, 1, Some(low)).unwrap();
        let gaps = [0, 1, 2, 3].map(|side| map.gap(1, 1, side));
        assert_eq!(gaps, [PARTS, PARTS / 2, 0, PARTS]);
        assert_eq!((map.gap(1, 0, 2), map.gap(1, 2, 0)), (PARTS, 0));
        // One beside it that is solid where that is open.
        let high = TileShape::new(ShapeForm::High, 2, true);
        map.set_shape(2, 1, Some(high)).unwrap();
        assert_eq!(high.side(3), (0, 32));
        assert_eq!((map.gap(1, 1, 1), map.gap(2, 1, 3)), (0, 0));
    }
}
