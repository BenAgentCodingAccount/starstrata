use super::*;
use crate::game::construction::Structure;
use crate::game::crafting::grade::FINEST;

const STEEL: u16 = 4;
const CABLE: u16 = 5;

fn defs() -> &'static Defs {
    Defs::builtin()
}

fn item(name: &str) -> u16 {
    let found = defs()
        .items
        .iter()
        .find(|i| i.name == format!("Refined {name}"));
    found.unwrap_or_else(|| panic!("no {name}")).id
}

#[test]
fn plain_steel_changes_nothing() {
    let variants = ItemVariants::default();
    let made = MadeOf::new(defs(), &variants, [(STEEL, STEEL.into())]);
    assert!(made.is_plain());
    assert_eq!(defs().make(Some(&made)), Make::PLAIN);
    assert_eq!(defs().make(None), Make::PLAIN);
}

#[test]
fn a_metal_is_as_strong_and_heavy_as_its_numbers() {
    let make = |name| defs().metal_make((item(name), NORMAL));
    let (titanium, tungsten, aluminium) = (make("Titanium"), make("Tungsten"), make("Aluminium"));
    assert!(titanium.strength > PLAIN && titanium.weight < PLAIN);
    assert!(tungsten.heat > titanium.heat && tungsten.weight > PLAIN);
    assert!(aluminium.weight < titanium.weight && aluminium.heat < PLAIN);
    // Better metal is stronger, and no lighter.
    let best = defs().metal_make((item("Titanium"), FINEST));
    assert!(best.strength > titanium.strength && best.weight == titanium.weight);
}

#[test]
fn what_was_paid_is_what_was_used() {
    let titanium = item("Titanium");
    let used = [(STEEL, titanium.into()), (CABLE, CABLE.into())];
    let made = MadeOf::new(defs(), &ItemVariants::default(), used);
    let cost = [(STEEL, 2), (CABLE, 1)];
    let back = vec![(titanium.into(), 2), (CABLE.into(), 1)];
    assert_eq!(paid(Some(&made), &cost), back);
    assert_eq!(paid(None, &cost), plain(&cost));
    assert!(made.is_valid(defs(), &ItemVariants::default()));
}

#[test]
fn a_wall_asks_for_metal_and_a_battery_for_its_component() {
    let wall = defs().build_asks(SiteAction::Build(Structure::Wall));
    assert_eq!(wall.len(), 1);
    assert!(defs().slot_asks_which(&wall[0].slot));
    let battery = defs().build_asks(SiteAction::Build(Structure::Battery));
    assert!(battery.iter().any(|a| a.part));
    // Nothing asks for more than a command can say.
    let objects = defs().decorations.iter().filter(|d| d.buildable);
    let objects = objects.map(|d| SiteAction::BuildObject(d.kind));
    let tiles = Structure::ALL.iter().map(|&s| SiteAction::Build(s));
    for action in objects.chain(tiles) {
        assert!(defs().build_asks(action).len() <= Picks::MOST, "{action:?}");
    }
}

#[test]
fn picks_come_back_as_they_were_given() {
    let all = vec![Pick::Any(STEEL), Pick::This(CABLE.into())];
    let picks: Picks = all.iter().copied().collect();
    assert_eq!(picks.to_vec(), all);
}
