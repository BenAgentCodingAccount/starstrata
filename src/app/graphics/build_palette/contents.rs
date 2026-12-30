//! What is in the build window: each category's things in their groups, from
//! `build_menu.ron`, then floor paint and the tools that take a dragged box.
//! Beside someone possessed it is only what can be done with the tile before
//! them.

use starstrata::game::construction::SiteAction;
use starstrata::game::defs::{
    BuildThing, Buildable, Defs, PaintColorId, RoomPart, StockpileFilter,
};
use starstrata::game::engine::Brush;
use starstrata::game::facing;
use starstrata::game::heading::UsedFrom;
use starstrata::game::world::{PlayerCommand, TileKind};
use starstrata::render::snapshot::{SiteMenuRow, SpriteId};
use starstrata::render::sprite_registry::SpriteRegistry;

use crate::app::graphics::build_mode::{draws_lines, tool_name, BuildTool, Stencil};

/// What picking a thing does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pick {
    /// Takes it in hand, to plan with the mouse.
    Tool(BuildTool),
    /// Has the possessed person do it to the tile before them.
    Do(PlayerCommand),
}

/// A thing that can be picked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    pub name: String,
    pub about: String,
    /// `(item id, count)` it takes, components too.
    pub cost: Vec<(u16, u16)>,
    /// What its card says in place of a cost.
    pub line: String,
    pub icon: Option<SpriteId>,
    /// The rules, each a name and what it says.
    pub facts: Vec<(String, String)>,
    pub pick: Pick,
    /// The colour it is known by, on its button on the card.
    pub color: Option<(u8, u8, u8)>,
    /// Every make of it, itself the first, where there is more than one;
    /// and which is chosen.
    pub makes: Vec<Entry>,
    pub make: usize,
}

impl Entry {
    /// The make chosen.
    pub fn chosen(&self) -> &Entry {
        self.makes.get(self.make).unwrap_or(self)
    }

    /// `all` makes of one thing as one card, `None` with none.
    fn of_makes(mut all: Vec<Entry>) -> Option<Entry> {
        match all.len() {
            0 | 1 => all.pop(),
            _ => Some(Entry {
                makes: all.clone(),
                ..all.swap_remove(0)
            }),
        }
    }

    /// What picking it builds, hangs or lays.
    pub fn builds_or_lays(&self) -> Option<SiteAction> {
        match self.pick {
            Pick::Tool(BuildTool::Place(action))
            | Pick::Do(PlayerCommand::PlaceSite { action }) => Some(action),
            _ => None,
        }
    }

    /// What picking it builds.
    pub fn builds(&self) -> Option<SiteAction> {
        match self.pick {
            Pick::Tool(BuildTool::Place(action))
            | Pick::Do(PlayerCommand::PlaceSite { action }) => action.is_build().then_some(action),
            _ => None,
        }
    }
}

/// Things that do one job, under a heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Group {
    pub name: String,
    pub entries: Vec<Entry>,
}

/// A category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Tab {
    pub name: String,
    pub groups: Vec<Group>,
    /// Its things come in the colour chosen.
    pub paints: bool,
}

impl Tab {
    fn new(name: &str, groups: Vec<Group>) -> Self {
        Self {
            name: name.into(),
            groups,
            paints: false,
        }
    }

    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.groups.iter().flat_map(|g| &g.entries)
    }
}

/// Everything, for planning with the mouse; paint is in `color`.
pub(super) fn all(defs: &Defs, color: PaintColorId) -> Vec<Tab> {
    let tool = |thing: &BuildThing| Some(Pick::Tool(BuildTool::Place(thing.what.action())));
    let mut tabs = things(defs, tool);
    tabs.push(Tab {
        paints: true,
        ..Tab::new("Floor Paint", brushes(defs, color))
    });
    tabs.push(Tab::new("Orders & Zones", box_tools(defs)));
    tabs
}

/// What `rows` say can be done with one tile: the categories with what can be
/// built there (some may be empty), and the rest under "This tile".
pub(super) fn at_tile(defs: &Defs, rows: &[SiteMenuRow]) -> Vec<Tab> {
    let action = |row: &SiteMenuRow| match row.command {
        PlayerCommand::PlaceSite { action } => Some(action),
        _ => None,
    };
    let builds =
        |what: Buildable, row: &SiteMenuRow| action(row).is_some_and(|a| what.is_built_by(a));
    let mut tabs = things(defs, |thing| {
        let row = rows.iter().find(|row| builds(thing.what, row))?;
        Some(Pick::Do(row.command))
    });
    let menu = defs.build_menu.iter().flat_map(|c| &c.groups);
    let things = menu.flat_map(|g| &g.things);
    let listed: Vec<Buildable> = things.flat_map(|t| t.makes()).map(|t| t.what).collect();
    let rest = rows
        .iter()
        .filter(|row| !listed.iter().any(|&what| builds(what, row)));
    let entries: Vec<Entry> = rest.map(|row| other(defs, row)).collect();
    let groups = match entries.is_empty() {
        true => Vec::new(),
        false => vec![Group {
            name: "What is there now".into(),
            entries,
        }],
    };
    tabs.push(Tab::new("This tile", groups));
    tabs
}

/// The categories of `build_menu.ron` with the things `pick` gives something
/// for; groups with none are left out.
fn things(defs: &Defs, pick: impl Fn(&BuildThing) -> Option<Pick>) -> Vec<Tab> {
    let sprites = SpriteRegistry::new(defs);
    let tab = |category: &starstrata::game::defs::BuildCategory| {
        let groups = category.groups.iter().map(|group| Group {
            name: group.name.clone(),
            entries: (group.things.iter())
                .filter_map(|thing| {
                    let makes = thing.makes();
                    let entry = |t| Some(entry(defs, &sprites, t, pick(t)?));
                    Entry::of_makes(makes.filter_map(entry).collect())
                })
                .collect(),
        });
        let groups = groups.filter(|g| !g.entries.is_empty()).collect();
        Tab::new(&category.name, groups)
    };
    defs.build_menu.iter().map(tab).collect()
}

fn entry(defs: &Defs, sprites: &SpriteRegistry, thing: &BuildThing, pick: Pick) -> Entry {
    let action = thing.what.action();
    let planned = matches!(pick, Pick::Tool(_));
    let mut facts = facts(defs, thing, planned);
    if planned && draws_lines(defs, action) {
        let how = match action.takes_shape(defs) {
            true => "Drag out a line, at a slant too",
            false => "Drag out a line",
        };
        facts.push(("Placing".into(), how.into()));
    }
    if action.takes_shape(defs) {
        facts.push(("Shapes".into(), "F for the next, R turns it".into()));
    }
    Entry {
        name: action.label(defs),
        about: thing.about.clone(),
        cost: (defs.build_asks(action).iter())
            .map(|ask| (ask.of, ask.slot.count))
            .collect(),
        line: "Free".into(),
        icon: sprites.ghost(action),
        facts,
        pick,
        color: match thing.what {
            Buildable::Laid(kind) => Some(defs.subfloor(kind).color),
            Buildable::Material(id) => {
                let glass = defs.material(id).and_then(|m| m.glass);
                glass.map(|g| g.color)
            }
            Buildable::Structure(s) => {
                let kind = defs.structure(s).becomes;
                defs.tile(kind).glass.map(|g| g.color)
            }
            _ => None,
        },
        makes: Vec::new(),
        make: 0,
    }
}

/// Where it goes, its power, its size and what it holds. The crew lay what
/// is `planned` under the floor; by hand the floor plate comes up first.
fn facts(defs: &Defs, thing: &BuildThing, planned: bool) -> Vec<(String, String)> {
    let kind = match thing.what {
        Buildable::Structure(s) => Some(defs.structure(s).becomes),
        Buildable::Material(m) => defs.material(m).map(|m| m.of),
        _ => None,
    };
    let on = |kinds: &[TileKind]| {
        let names: Vec<&str> = kinds.iter().map(|&k| defs.tile(k).name.as_str()).collect();
        names.join(", ")
    };
    let goes_on = thing.goes_on.clone().unwrap_or_else(|| match thing.what {
        Buildable::Laid(_) if planned => "Subfloor, under floors, walls and doors too".into(),
        Buildable::Laid(_) => "Bare subfloor: take the floor plate up first".into(),
        Buildable::Object(_) => "Floor".into(),
        Buildable::Fixture(kind) => on(&defs.fixture(kind).mounts_on),
        _ => {
            let built = defs.structures.iter().find(|s| Some(s.becomes) == kind);
            built.map_or(String::new(), |s| on(&s.builds_on))
        }
    });
    let mut out = vec![("Goes on".to_string(), goes_on)];
    let mut say = |name: &str, says: String| out.push((name.into(), says));
    let object = match thing.what {
        Buildable::Object(kind) => defs.decoration(kind),
        _ => None,
    };
    if let Some(def) = object {
        say("Size", format!("{} by {} tiles", def.size.0, def.size.1));
        if def.power_output > 0 {
            say("Power", format!("Makes {}", def.power_output));
        }
    }
    let draw = match thing.what {
        Buildable::Fixture(kind) => defs.fixture(kind).power_draw,
        _ => kind.map_or(0, |k| defs.tile(k).power_draw),
    };
    // What makes things draws more for some recipes.
    let recipes = defs.fabricator.recipes.iter();
    let made = recipes.filter(|r| Some(r.tab.maker()) == kind);
    let most = made.map(|r| r.power_draw).max().unwrap_or(0).max(draw);
    if draw > 0 {
        let uses = match most > draw {
            true => format!("{draw} to {most}, by what it makes"),
            false => draw.to_string(),
        };
        let from = "from a cable under or beside it";
        say("Power", format!("Uses {uses}, {from}"));
    }
    let Some(tile) = kind.map(|k| defs.tile(k)) else {
        return out;
    };
    if let Some(battery) = &tile.battery {
        let (keeps, gives) = (battery.capacity, battery.max_discharge_rate);
        say(
            "Power",
            format!("Keeps {keeps}, gives up to {gives} at a time"),
        );
    }
    if let Some(storage) = tile.storage.as_ref().filter(|s| s.allows.is_empty()) {
        let litres = |ml: u32| ml / 1000;
        let (all, one) = (litres(storage.capacity_ml), litres(storage.max_item_ml));
        say("Holds", format!("{all} L, in items of up to {one} L"));
    }
    let of_its_own = match thing.what {
        Buildable::Material(m) => defs.material(m).and_then(|m| m.toughness.as_ref()),
        _ => None,
    };
    if let Some(tough) = of_its_own.or(tile.toughness.as_ref()) {
        if tile.room == RoomPart::Bound {
            say("Strength", tough.integrity.to_string());
        }
    }
    match (
        tile.heading.used_from,
        facing::turns(defs, thing.what.action()),
    ) {
        (UsedFrom::Front, _) => say("Used", "From its front. R turns it".into()),
        (_, true) => say("Turning", "R turns it".into()),
        _ => {}
    }
    out
}

/// What is done to a tile besides building on it: taking down, mending,
/// calling off.
fn other(defs: &Defs, row: &SiteMenuRow) -> Entry {
    let mends = matches!(
        row.command,
        PlayerCommand::PlaceSite {
            action: SiteAction::Repair(_) | SiteAction::RepairObject(_)
        }
    );
    let (about, gives) = match row.command {
        PlayerCommand::PlaceSite { action } if mends => {
            let cost = action.cost(defs).into_owned();
            return Entry {
                cost,
                ..plain(
                    &row.label,
                    "Makes it as good as new.",
                    "Mend it",
                    Pick::Do(row.command),
                )
            };
        }
        PlayerCommand::PlaceSite { .. } => (
            "Takes it down. What it was built with comes back.",
            match row.cost.is_empty() {
                true => String::new(),
                false => row.cost.clone(),
            },
        ),
        _ => (
            "Calls it off. What was brought for it comes back.",
            String::new(),
        ),
    };
    let mut entry = plain(&row.label, about, "Take it down", Pick::Do(row.command));
    if !gives.is_empty() {
        entry.facts.push(("Gives".into(), gives));
    }
    if matches!(row.command, PlayerCommand::CancelSite) {
        entry.line = "Call it off".into();
    }
    entry
}

/// An entry that takes nothing and has no picture.
fn plain(name: &str, about: &str, line: &str, pick: Pick) -> Entry {
    Entry {
        name: name.into(),
        about: about.into(),
        cost: Vec::new(),
        line: line.into(),
        icon: None,
        facts: Vec::new(),
        pick,
        color: None,
        makes: Vec::new(),
        make: 0,
    }
}

/// The tools that take a dragged box.
fn box_tools(defs: &Defs) -> Vec<Group> {
    let tool = |tool: BuildTool, about: &str| {
        plain(
            &tool_name(defs, tool),
            about,
            "Drag a box",
            Pick::Tool(tool),
        )
    };
    let zone = |filter: StockpileFilter| {
        let about = match filter {
            StockpileFilter::All => "The crew bring anything that lies about here.".to_string(),
            _ => {
                let name = defs.stockpile(filter).name.to_lowercase();
                format!("The crew bring what lies about of this kind here: {name}.")
            }
        };
        tool(BuildTool::StockpileRect(Some(filter)), &about)
    };
    let mut zones: Vec<Entry> = StockpileFilter::ALL.map(zone).into();
    zones.push(tool(
        BuildTool::StockpileRect(None),
        "Takes the stockpiles in the box away. What lies in them stays where it is.",
    ));
    vec![
        Group {
            name: "Orders".into(),
            entries: vec![
                tool(
                    BuildTool::DeconstructRect,
                    "The crew take the top layer off everything in the box: what stands there first, then the floor. What it was built with comes back.",
                ),
                tool(
                    BuildTool::CancelRect,
                    "Calls off every plan and building site in the box.",
                ),
            ],
        },
        Group {
            name: "Stockpiles".into(),
            entries: zones,
        },
    ]
}

/// What floors are painted with, in the colour `color`: the whole plate,
/// each pattern, and cleaning; and emblems and words over several plates.
pub(super) fn brushes(defs: &Defs, color: PaintColorId) -> Vec<Group> {
    let sprites = SpriteRegistry::new(defs);
    let paint = |name: &str, about: &str, icon, turns: bool, brush| {
        let pick = Pick::Tool(BuildTool::Paint(brush));
        let mut entry = plain(name, about, "Drag a box", pick);
        entry.icon = icon;
        entry.facts.push(("Goes on".into(), "Floor".into()));
        if turns {
            entry.facts.push(("Turning".into(), "R turns it".into()));
        }
        entry
    };
    let plate = Some(sprites.painted_plate());
    let mut entries = vec![paint(
        "Whole tile",
        "Colours the whole plate. Free, and done at once.",
        plate,
        false,
        Brush::Floor(color),
    )];
    entries.extend(defs.paint.patterns.iter().map(|p| {
        let icon = sprites.paint_pattern(p.id);
        let about = "A marking over the plate's own colour. Free, and done at once.";
        paint(&p.name, about, icon, p.turns, Brush::Marking(p.id, color))
    }));
    entries.push(paint(
        "Remove paint",
        "Cleans the plates in the box.",
        None,
        false,
        Brush::Clean,
    ));
    let stencil = |name: &str, about: &str, icon, size: Option<(u8, u8)>, what| {
        let pick = Pick::Tool(BuildTool::Stencil(what, color));
        let mut entry = plain(name, about, "Click a tile", pick);
        entry.icon = icon;
        entry.facts.push(("Goes on".into(), "Floor".into()));
        let size = size.map(|(w, h)| ("Size".into(), format!("{w} by {h} tiles")));
        entry.facts.extend(size);
        entry.facts.push(("Turning".into(), "R turns it".into()));
        entry
    };
    let words =
        |name: &str, about: &str, large| stencil(name, about, None, None, Stencil::Words { large });
    entries.push(words(
        "Small words",
        "What you type, two letters to a tile. Free, and done at once.",
        false,
    ));
    entries.push(words(
        "Large words",
        "What you type, each letter two tiles high. Free, and done at once.",
        true,
    ));
    let emblems = defs.paint.emblems.iter().map(|e| {
        let about = "Painted over the plates and what is on them. Free, and done at once.";
        let what = Stencil::Emblem(e.id);
        stencil(&e.name, about, sprites.emblem(e.id), Some(e.size), what)
    });
    vec![
        Group {
            name: "Floor paint".into(),
            entries,
        },
        Group {
            name: "Emblems".into(),
            entries: emblems.collect(),
        },
    ]
}
