//! Traders. Now and then one's ship docks at a free airlock of the player's
//! home station and stays a while. The player makes deals with it
//! ([`deal`]): goods for goods, goods for credits, or both at once. Numbers:
//! `trade.ron`; what things are worth: `value` in `items.ron`.
//!
//! What is sold comes out of the stockpiles, what is bought is put down
//! inside the airlock, for the crew to put away. Nobody is aboard: who
//! trades is not a person of the simulation.

use bevy_ecs::system::Resource;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use crate::game::activity::other as news;
use crate::game::defs::{Defs, TradeDef};
use crate::game::demo_scene::plan::Plan;
use crate::game::dock::{self, DockLink};
use crate::game::grid::{GridId, GridOwner, Grids};
use crate::game::raid::{craft, entry, menace};
use crate::game::rng::SimRng;
use crate::game::schedule::with_grids;
use crate::game::visitors::{self, Course};

mod deal;

pub use crate::game::crafting::Ware;
pub use deal::{deal, Good, TradeRow, TradeView};

/// Trading: what the player has to pay with, and who is here. Saved.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trade {
    /// The player's.
    pub credits: u32,
    /// Ticks until the next trader sets out; with one here, 0.
    pub next: u32,
    pub here: Option<Trader>,
}

impl Trade {
    /// How a new game starts. The same in each: the first one's ticks are
    /// the least of `first_ticks` (nothing is drawn before the first tick).
    pub fn new(def: &TradeDef) -> Self {
        Self {
            credits: def.start_credits,
            next: def.first_ticks.0,
            here: None,
        }
    }
}

/// A trader.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trader {
    pub name: String,
    pub ship: GridId,
    /// How it docks: `link.parent` is the station's airlock.
    pub link: DockLink,
    /// What they have, in order.
    pub goods: Vec<Good>,
    pub credits: u32,
    pub stage: Stage,
}

/// How far a visit is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    /// On its way; for how many ticks something has been in its way.
    Coming { stuck: u16 },
    /// Docked: ticks until it leaves.
    Docked { left: u16 },
    /// Flying off: ticks until it is gone.
    Away { left: u16 },
}

/// Something in the way this long, and it turns back.
const GIVE_UP_TICKS: u16 = 300;

/// With no free airlock, or raiders about, another try after this long.
const AGAIN_TICKS: u32 = 1200;

/// Its ship: a round hold full of shelves, as big as a raiders' craft, so that the
/// way in is found the same way.
const PLAN: Plan = Plan {
    origin: (0, 0),
    rows: &[
        "**#A#**", //
        "*##=##*", //
        "##[=]##", //
        "#S.=.S#", //
        "#S.=.S#", //
        "#S.=.S#", //
        "#[===]#", //
        "##=H=##", //
        "*#===#*", //
        "*#===#*", //
        "*##o##*", //
        "**J*J**", //
    ],
};

/// The trader here, if any.
pub fn trader(world: &World) -> Option<&Trader> {
    world.get_resource::<Trade>()?.here.as_ref()
}

/// Give a trader on its way its velocity.
pub(crate) fn steer(world: &World, grids: &mut Grids) {
    let Some(trader) = trader(world) else {
        return;
    };
    let course = match trader.stage {
        Stage::Coming { .. } => Course::To(0),
        Stage::Away { .. } => Course::Away,
        Stage::Docked { .. } => return,
    };
    let speed = world.resource::<Defs>().trade.speed;
    visitors::steer(grids, trader.ship, &trader.link, (course, speed));
}

/// The next trader comes nearer; one that is here goes on with its visit.
pub fn trade_system(world: &mut World) {
    let Some(mut trade) = world.remove_resource::<Trade>() else {
        return;
    };
    with_grids(world, |world, grids| match trade.here.take() {
        Some(mut trader) => match go_on(world, grids, &mut trader) {
            Some(stage) => trade.here = Some(Trader { stage, ..trader }),
            None => {
                let (least, most) = world.resource::<Defs>().trade.every_ticks;
                trade.next = world.resource_mut::<SimRng>().range(least, most);
            }
        },
        None if trade.next > 0 => trade.next -= 1,
        None => match set_out(world, grids) {
            Some(trader) => trade.here = Some(trader),
            None => trade.next = AGAIN_TICKS,
        },
    });
    world.insert_resource(trade);
}

/// A trader comes, unless there are raiders about or nowhere to dock.
pub(crate) fn set_out(world: &mut World, grids: &mut Grids) -> Option<Trader> {
    if !crate::game::raid::raids(world).is_empty() {
        return None;
    }
    let target = menace::target(world, grids)?;
    let mut rng = world.remove_resource::<SimRng>()?;
    let def = world.resource::<Defs>().trade.clone();
    let (far, speed_names) = (def.from_tiles, def.names.len() as u32);
    let port = entry::choose(world, grids, target, (&[true], far, false), &mut rng);
    let name = def.names[rng.range(0, speed_names - 1) as usize].clone();
    let (goods, credits) = deal::stock(world, &def, &mut rng);
    world.insert_resource(rng);
    let link = DockLink::new(port?, craft::port(grids.next_id()));
    let start = (grids.sector_of(target), visitors::off(grids, &link, far)?);
    let ship = craft::spawn(world, grids, start, GridOwner::Neutral, (&name, &PLAN));
    news::trader(world, &format!("The trader {name} is coming in to dock"));
    Some(Trader {
        name,
        ship,
        link,
        goods,
        credits,
        stage: Stage::Coming { stuck: 0 },
    })
}

/// The next stage of the visit; `None` when it is over.
fn go_on(world: &mut World, grids: &mut Grids, trader: &mut Trader) -> Option<Stage> {
    let (ship, link) = (trader.ship, trader.link);
    let def = &world.resource::<Defs>().trade;
    let (stay, away) = (
        def.stay_ticks,
        visitors::ticks_away(def.from_tiles, def.speed),
    );
    match trader.stage {
        Stage::Coming { stuck } => {
            let there = Some(grids.get(ship)?.transform) == visitors::off(grids, &link, 0);
            if !there && visitors::together(grids, ship, &link) && stuck < GIVE_UP_TICKS {
                let still = grids.get(ship)?.velocity == Default::default();
                let stuck = if still { stuck + 1 } else { 0 };
                return Some(Stage::Coming { stuck });
            }
            let port = visitors::is_port(grids, &link);
            if !there || !port || dock::join(grids, link).is_err() {
                news::trader(world, &format!("The trader {} turned back", trader.name));
                return Some(Stage::Away { left: away });
            }
            news::trader(world, &format!("The trader {} docked", trader.name));
            Some(Stage::Docked { left: stay })
        }
        Stage::Docked { left } => {
            // Undocked by something else (its airlock shot away): it goes.
            let docked = grids.docks.parent_link(ship).is_some();
            if left > 0 && docked {
                return Some(Stage::Docked { left: left - 1 });
            }
            visitors::cast_off(world, grids, ship, &link);
            news::trader(world, &format!("The trader {} left", trader.name));
            Some(Stage::Away { left: away })
        }
        Stage::Away { left: 0..=1 } => {
            visitors::vanish(world, grids, ship);
            None
        }
        Stage::Away { left } => Some(Stage::Away { left: left - 1 }),
    }
}

#[cfg(test)]
mod tests;
