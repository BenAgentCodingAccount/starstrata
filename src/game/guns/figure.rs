//! People as a shot meets them (`docs/design/projectiles.md`, decisions 8
//! and 9): the body-shaped boxes of `hitbox.ron`, turned with the way a
//! person faces, and laid on their side when they lie down.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::path::{Path, Point};
use crate::game::defs::{Defs, HitboxDef};
use crate::game::grid::TRANSFORM_UNITS_PER_TILE as TILE;
use crate::game::medical::{is_lying, Body, BodyPart};
use crate::game::read;
use crate::game::spacewalk::drift::Drifting;
use crate::game::world::{Heading, PersistId, Position};

/// Someone a shot could hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Person {
    /// Their entity.
    pub entity: Entity,
    /// Their `PersistId`.
    pub id: u64,
    /// Their tile.
    pub at: Position,
    /// The way they face.
    pub heading: Heading,
    /// Whether they lie down.
    pub lying: bool,
}

/// Everyone with a body, in `PersistId` order.
pub fn people(world: &World) -> Vec<Person> {
    let mut out: Vec<Person> = read::with::<Body>(world)
        .filter_map(|(e, _)| {
            Some(Person {
                entity: e.id(),
                id: e.get::<PersistId>()?.0,
                at: *e.get::<Position>()?,
                heading: e.get::<Heading>().copied().unwrap_or_default(),
                lying: is_lying(world, e.id()),
            })
        })
        .collect();
    out.sort_unstable_by_key(|p| p.id);
    out
}

/// Someone adrift a shot could hit: their figure stands on a grid of their
/// own, of the one tile [`Drifting::pose`] gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Floating {
    /// `at` is that tile, on no real grid.
    pub person: Person,
    pub body: Drifting,
}

impl Floating {
    /// Where the way from `start` to `end` (in their sector, over a tick)
    /// meets them. `still`: they have moved already.
    pub fn meet(
        &self,
        def: &HitboxDef,
        (start, end): (Point, Point),
        aimed: i64,
        still: bool,
    ) -> Option<Meeting> {
        let now = self.body.pose(65536);
        let before = if still { now } else { self.body.pose(0) };
        let path = Path {
            a: before.from_parent(start.0, start.1),
            b: now.from_parent(end.0, end.1),
        };
        self.person.meet(def, &path, aimed)
    }
}

/// Everyone adrift with a body, in `PersistId` order.
pub fn floating(world: &World) -> Vec<Floating> {
    let mut out: Vec<Floating> = read::with::<Drifting>(world)
        .filter(|(e, _)| e.contains::<Body>())
        .filter_map(|(e, body)| {
            let person = Person {
                entity: e.id(),
                id: e.get::<PersistId>()?.0,
                at: Position::primary(0, 0),
                heading: e.get::<Heading>().copied().unwrap_or_default(),
                lying: false,
            };
            Some(Floating {
                person,
                body: *body,
            })
        })
        .collect();
    out.sort_unstable_by_key(|f| f.person.id);
    out
}

/// Where a path meets a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Meeting {
    /// Where it first meets the figure (a `t` of the path).
    pub t: i64,
    /// The part it hits.
    pub part: BodyPart,
}

/// A box of a figure: its part and corners, in 1/65536 tiles from the
/// top-left of the tile the person stands on.
type Box = (BodyPart, Point, Point);

impl Person {
    /// The boxes of this figure, the nearest to a viewer first, before it
    /// is mirrored for facing west.
    fn boxes(&self, def: &HitboxDef) -> Vec<Box> {
        let west = self.heading == Heading::W;
        let boxes = match self.heading {
            Heading::S => &def.front,
            Heading::N => &def.back,
            Heading::E | Heading::W => &def.side,
        };
        let scale = |v: i32| i64::from(v) * TILE / 100;
        boxes
            .iter()
            .map(|b| {
                let part = if west { other_side(b.part) } else { b.part };
                let lo = (scale(b.left), scale(b.top));
                (part, lo, (scale(b.right), scale(b.bottom)))
            })
            .collect()
    }

    /// `point` of their grid's tile space in their figure's own space:
    /// upright, its tile's top-left at the origin, facing east for west.
    /// Lying down is the figure turned a quarter clockwise about the
    /// middle of its tile, as it is drawn.
    fn to_figure(self, (x, y): Point) -> Point {
        let (mut x, mut y) = (
            x - i64::from(self.at.x) * TILE,
            y - i64::from(self.at.y) * TILE,
        );
        if self.lying {
            // The figure is a tile and a half high: its middle is a quarter
            // tile down its tile.
            (x, y) = (y, TILE / 2 + TILE / 4 - x);
        }
        if self.heading == Heading::W {
            x = TILE - x;
        }
        (x, y)
    }

    /// Where `path` (in their grid's tile space) meets them, if it does.
    /// The part is the one at `aimed` when that place on the path is on
    /// the figure (the shooter picked it), else the one half way through.
    pub fn meet(&self, def: &HitboxDef, path: &Path, aimed: i64) -> Option<Meeting> {
        let path = Path {
            a: self.to_figure(path.a),
            b: self.to_figure(path.b),
        };
        let crossed: Vec<(BodyPart, i64, i64)> = self
            .boxes(def)
            .into_iter()
            .filter_map(|(part, lo, hi)| {
                let (first, last) = path.inside(lo, hi)?;
                Some((part, first, last))
            })
            .collect();
        let first = crossed.iter().map(|c| c.1).min()?;
        let last = crossed.iter().map(|c| c.2).max()?;
        let place = if (first..=last).contains(&aimed) {
            aimed
        } else {
            first + (last - first) / 2
        };
        // The nearest box to that place; the first listed when it is in two.
        let off = |c: &(BodyPart, i64, i64)| (c.1 - place).max(place - c.2).max(0);
        let part = crossed.iter().min_by_key(|c| off(c))?.0;
        Some(Meeting { t: first, part })
    }

    /// The part at `point` (in their grid's tile space), if it is on them.
    pub fn part_at(&self, def: &HitboxDef, point: Point) -> Option<BodyPart> {
        let (x, y) = self.to_figure(point);
        self.boxes(def)
            .into_iter()
            .find(|(_, lo, hi)| (lo.0..hi.0).contains(&x) && (lo.1..hi.1).contains(&y))
            .map(|(part, ..)| part)
    }
}

/// The same part on the other side.
fn other_side(part: BodyPart) -> BodyPart {
    match part {
        BodyPart::LeftArm => BodyPart::RightArm,
        BodyPart::RightArm => BodyPart::LeftArm,
        BodyPart::LeftLeg => BodyPart::RightLeg,
        BodyPart::RightLeg => BodyPart::LeftLeg,
        BodyPart::Head | BodyPart::Chest => part,
    }
}

/// Whom a click at `point` on `grid`'s tiles, on the tile next to `near`,
/// points at: whoever's figure is under it, else whoever is on the tile
/// `on`. Of several, the one drawn in front (lowest on the screen), then
/// the lowest `PersistId`. Never `except`.
pub fn pointed_at(
    world: &World,
    point: Point,
    on: Position,
    near: Position,
    except: Entity,
) -> Option<(Person, BodyPart)> {
    let def = &world.resource::<Defs>().hitbox;
    let beside = |p: &Person| {
        (p.at.grid, p.at.z) == (near.grid, near.z)
            && p.at.x.abs_diff(near.x) <= 1
            && p.at.y.abs_diff(near.y) <= 1
    };
    let mut close: Vec<Person> = people(world)
        .into_iter()
        .filter(|p| p.entity != except && beside(p))
        .collect();
    close.sort_by_key(|p| std::cmp::Reverse(p.at.y));
    let under = close
        .iter()
        .find_map(|p| Some((*p, p.part_at(def, point)?)));
    under.or_else(|| {
        let person = close.iter().find(|p| p.at == on)?;
        Some((*person, BodyPart::Chest))
    })
}
