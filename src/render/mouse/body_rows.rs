//! The rows for the dead at a tile, in the menu of orders: where to take
//! them, and what is done with them. What can't be undone says so in red.

use super::order_menu::{OrderChoice, OrderRow};
use crate::game::remains::Deed;
use crate::game::view::BodyView;
use crate::render::ui::widgets::{Ink, Rich};

/// The page's title and rows for `bodies`, all of them at once.
pub(super) fn page(bodies: &[BodyView], anyone: bool) -> Option<(String, Vec<OrderRow>)> {
    let title = match bodies {
        [] => return None,
        [one] => format!("The body of {}", one.name),
        more => format!("The {} bodies", more.len()),
    };
    let ids: Vec<u64> = bodies.iter().map(|b| b.id).collect();
    let row = |label: &str, able: bool, deed: Deed| OrderRow {
        label: label.to_string(),
        able: able && anyone,
        choice: OrderChoice::Bodies(ids.clone(), deed),
    };
    let gear = bodies.iter().any(|b| b.gear);
    let mut rows = vec![
        row("Take to the morgue", true, Deed::Morgue),
        OrderRow {
            label: "Move to...".to_string(),
            able: anyone,
            choice: OrderChoice::MoveBodies(ids.clone()),
        },
    ];
    if gear {
        rows.push(row("Strip here", true, Deed::Strip));
    }
    for strip in [true, false] {
        if strip && !gear {
            continue;
        }
        let how = |what: &str| match (strip, gear) {
            (true, _) => format!("Strip and {what}"),
            (_, true) => format!("{} as is", capital(what)),
            _ => capital(what),
        };
        rows.push(row(&how("throw into space"), true, Deed::Space { strip }));
        rows.push(row(&how("burn"), true, Deed::Burn { strip }));
    }
    Some((title, rows))
}

fn capital(text: &str) -> String {
    let mut all = text.chars();
    let first = all.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + all.as_str()
}

/// What is lost for good by `row`, in red after its words.
pub(super) fn warned(row: &OrderRow) -> Rich {
    let label = Rich::from(row.label.as_str());
    let lost = matches!(
        row.choice,
        OrderChoice::Bodies(
            _,
            Deed::Space { strip: false } | Deed::Burn { strip: false }
        )
    );
    match lost && row.label.ends_with("as is") {
        true => label.ink(Ink::Bad, "  their things are lost"),
        false => label,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(id: u64, gear: bool) -> BodyView {
        let name = "Vesna Rask".to_string();
        BodyView { id, name, gear }
    }

    fn labels(rows: &[OrderRow]) -> Vec<&str> {
        rows.iter().map(|r| r.label.as_str()).collect()
    }

    #[test]
    fn what_loses_their_things_says_so_in_red() {
        let (title, rows) = page(&[body(3, true)], true).unwrap();
        assert_eq!(title, "The body of Vesna Rask");
        let all = [
            "Take to the morgue",
            "Move to...",
            "Strip here",
            "Strip and throw into space",
            "Strip and burn",
            "Throw into space as is",
            "Burn as is",
        ];
        assert_eq!(labels(&rows), all);
        let red = |r: &&OrderRow| warned(r).words().iter().any(|&(ink, _)| ink == Ink::Bad);
        let red: Vec<&str> = rows.iter().filter(red).map(|r| r.label.as_str()).collect();
        assert_eq!(red, ["Throw into space as is", "Burn as is"]);
    }

    #[test]
    fn with_nothing_on_them_there_is_nothing_to_strip() {
        let (title, rows) = page(&[body(3, false), body(4, false)], true).unwrap();
        assert_eq!(title, "The 2 bodies");
        assert_eq!(rows[2].label, "Throw into space");
        assert_eq!(rows.len(), 4);
        assert_eq!(page(&[], true), None);
        let (_, rows) = page(&[body(3, true)], false).unwrap();
        assert!(rows.iter().all(|r| !r.able), "nobody to do it");
    }
}
