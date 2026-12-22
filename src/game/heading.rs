//! Headings: which of the four compass directions a thing faces.
//!
//! One type for characters (the player and crew turn and walk) and for
//! things placed on the map (a machine's front faces its heading).
//!
//! - **South is the default.** A character facing south faces the viewer;
//!   an object facing south has its front toward the bottom of the screen.
//! - **Local directions.** A kind's directional behaviour (which neighbour
//!   it feeds, which side it is used from) is written for the default
//!   heading, south. [`Heading::to_world`] turns such a local direction into
//!   the world direction for a thing at this heading; [`Heading::to_local`]
//!   is the inverse.
//! - **Placing.** A built thing turns its default (south) side toward its
//!   builder: its heading is the opposite of the builder's
//!   ([`Heading::placed_by`]).
//! - **Storage.** A thing at the default heading stores nothing:
//!   [`crate::game::world::TileMap`] keeps only non-south tile headings.
//!
//! Directions are on the map grid: x grows east, y grows south.

use serde::{Deserialize, Serialize};

/// One of the four compass directions.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Default,
    Serialize,
    Deserialize,
    bevy_ecs::component::Component,
)]
pub enum Heading {
    /// Toward the bottom of the map (+y). The default.
    #[default]
    S,
    /// Toward the top of the map (-y).
    N,
    /// Toward the right of the map (+x).
    E,
    /// Toward the left of the map (-x).
    W,
}

impl Heading {
    /// Every heading, in declaration order.
    pub const ALL: [Heading; 4] = [Heading::S, Heading::N, Heading::E, Heading::W];

    /// The heading of a unit offset `(dx, dy)`; `None` for anything else
    /// (zero, diagonal, or longer than one tile).
    pub const fn from_offset(dx: i8, dy: i8) -> Option<Heading> {
        match (dx, dy) {
            (0, 1) => Some(Heading::S),
            (0, -1) => Some(Heading::N),
            (1, 0) => Some(Heading::E),
            (-1, 0) => Some(Heading::W),
            _ => None,
        }
    }

    /// The one-tile step `(dx, dy)` in this direction.
    pub const fn offset(self) -> (i8, i8) {
        match self {
            Heading::S => (0, 1),
            Heading::N => (0, -1),
            Heading::E => (1, 0),
            Heading::W => (-1, 0),
        }
    }

    /// The step's x part.
    pub const fn dx(self) -> i8 {
        self.offset().0
    }

    /// The step's y part.
    pub const fn dy(self) -> i8 {
        self.offset().1
    }

    /// The tile one step this way from `(x, y)`; `None` past 0 or the
    /// largest coordinate.
    pub fn step(self, x: u16, y: u16) -> Option<(u16, u16)> {
        let to = |v: u16, d: i8| v.checked_add_signed(i16::from(d));
        Some((to(x, self.dx())?, to(y, self.dy())?))
    }

    /// The opposite direction.
    pub const fn opposite(self) -> Heading {
        match self {
            Heading::S => Heading::N,
            Heading::N => Heading::S,
            Heading::E => Heading::W,
            Heading::W => Heading::E,
        }
    }

    /// Quarter turns clockwise (as seen on screen) from south: S 0, W 1,
    /// N 2, E 3.
    pub const fn quarter_turns(self) -> u8 {
        match self {
            Heading::S => 0,
            Heading::W => 1,
            Heading::N => 2,
            Heading::E => 3,
        }
    }

    /// The heading `turns` quarter turns clockwise from south.
    pub const fn from_quarter_turns(turns: u8) -> Heading {
        match turns % 4 {
            0 => Heading::S,
            1 => Heading::W,
            2 => Heading::N,
            _ => Heading::E,
        }
    }

    /// This heading turned `turns` quarter turns clockwise.
    pub const fn turned(self, turns: u8) -> Heading {
        Heading::from_quarter_turns(self.quarter_turns() + turns % 4)
    }

    /// The world direction of `local`, a direction written for a thing at
    /// the default heading (south), on a thing at this heading.
    ///
    /// A thing facing west whose behaviour says "south" (its front) acts
    /// west; its local "east" (its left, seen from the front) becomes
    /// south.
    pub const fn to_world(self, local: Heading) -> Heading {
        local.turned(self.quarter_turns())
    }

    /// The local direction (as written for the default heading) that points
    /// to `world` on a thing at this heading. Inverse of [`Self::to_world`].
    pub const fn to_local(self, world: Heading) -> Heading {
        world.turned(4 - self.quarter_turns())
    }

    /// The heading of a thing built by someone facing `builder`: its
    /// default (south) side turns toward the builder.
    pub const fn placed_by(builder: Heading) -> Heading {
        builder.opposite()
    }

    /// Whether the tile at offset `(dx, dy)` from a character facing this
    /// way is in reach of a click: its own tile, the faced tile and the two
    /// front diagonals (a wide cone). Offsets beyond one tile never reach.
    pub fn reaches(self, dx: i8, dy: i8) -> bool {
        if dx.abs() > 1 || dy.abs() > 1 {
            return false;
        }
        if (dx, dy) == (0, 0) {
            return true;
        }
        // Dot product with the heading: the faced tile and both front
        // diagonals score 1; side tiles score 0 and behind -1.
        let (hx, hy) = self.offset();
        i16::from(dx) * i16::from(hx) + i16::from(dy) * i16::from(hy) > 0
    }
}

/// The sides a kind of thing is used from, by the way it faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UsedFrom {
    /// All round.
    #[default]
    Any,
    /// The side it faces and no other.
    Front,
    /// Every side but its back.
    NotBack,
}

/// How a kind of thing uses headings, read from its definition
/// (`heading: (...)` in `assets/defs/*.ron`). The flags are independent:
/// every combination is valid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HeadingDef {
    /// Its behaviour depends on its heading (which side it works from).
    pub oriented: bool,
    /// It is drawn differently per heading (`_s`, `_n`, `_e` images).
    pub sprite_per_heading: bool,
    /// The sides it is used from ([`crate::game::front`]).
    pub used_from: UsedFrom,
    /// West is drawn as the mirrored east image. `false` loads its own
    /// `_w` image.
    pub mirror_west: bool,
}

impl Default for HeadingDef {
    fn default() -> Self {
        HeadingDef {
            oriented: false,
            sprite_per_heading: false,
            used_from: UsedFrom::Any,
            mirror_west: true,
        }
    }
}

impl HeadingDef {
    /// Whether things of this kind keep a heading at all (for behaviour or
    /// for drawing). Kinds that don't are always at the default.
    pub const fn has_heading(self) -> bool {
        self.oriented || self.sprite_per_heading
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_round_trip_and_only_unit_steps_are_headings() {
        for h in Heading::ALL {
            let (dx, dy) = h.offset();
            assert_eq!(Heading::from_offset(dx, dy), Some(h));
        }
        assert_eq!(Heading::from_offset(1, 1), None);
        assert_eq!(Heading::from_offset(0, 0), None);
        assert_eq!(Heading::from_offset(0, 2), None);
    }

    #[test]
    fn south_is_the_default() {
        assert_eq!(Heading::default(), Heading::S);
        assert!(!HeadingDef::default().has_heading());
        assert!(HeadingDef::default().mirror_west);
    }

    #[test]
    fn quarter_turns_go_clockwise_on_screen() {
        assert_eq!(Heading::S.turned(1), Heading::W);
        assert_eq!(Heading::W.turned(1), Heading::N);
        assert_eq!(Heading::N.turned(1), Heading::E);
        assert_eq!(Heading::E.turned(1), Heading::S);
        for h in Heading::ALL {
            assert_eq!(h.turned(4), h);
            assert_eq!(h.turned(2), h.opposite());
        }
    }

    #[test]
    fn a_builder_facing_east_gets_a_thing_facing_west() {
        let thing = Heading::placed_by(Heading::E);
        assert_eq!(thing, Heading::W);
        // Its default (south, front) behaviour now acts west, toward the builder.
        assert_eq!(thing.to_world(Heading::S), Heading::W);
    }

    #[test]
    fn the_front_always_faces_the_builder() {
        for builder in Heading::ALL {
            let thing = Heading::placed_by(builder);
            assert_eq!(thing.to_world(Heading::S), builder.opposite());
        }
    }

    #[test]
    fn local_directions_rotate_with_the_heading() {
        // At the default heading, local is world.
        for local in Heading::ALL {
            assert_eq!(Heading::S.to_world(local), local);
        }
        // Facing west (a quarter turn clockwise): local east turns to south.
        assert_eq!(Heading::W.to_world(Heading::E), Heading::S);
        assert_eq!(Heading::W.to_world(Heading::N), Heading::E);
        // Facing north (half a turn): everything flips.
        for local in Heading::ALL {
            assert_eq!(Heading::N.to_world(local), local.opposite());
        }
    }

    #[test]
    fn to_local_undoes_to_world() {
        for h in Heading::ALL {
            for local in Heading::ALL {
                assert_eq!(h.to_local(h.to_world(local)), local);
            }
        }
    }

    #[test]
    fn reach_is_a_front_cone() {
        let h = Heading::E;
        assert!(h.reaches(0, 0));
        assert!(h.reaches(1, 0));
        assert!(h.reaches(1, 1) && h.reaches(1, -1));
        assert!(!h.reaches(0, 1) && !h.reaches(-1, 0));
        assert!(!h.reaches(2, 0));
    }
}
