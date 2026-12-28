use super::super::widgets::text_width;
use super::*;

const ROOM: Room = Room {
    left: 12,
    right: 1268,
    bottom: 708,
    top: 100,
};

fn lines(n: u64) -> Vec<LogLine> {
    let line = |number| LogLine {
        number,
        tick: number * 10,
        topic: Topic::Combat,
        tone: Tone::Plain,
        text: format!("Entry {number}: {}", "some words ".repeat(12).trim_end()),
    };
    (0..n).map(line).collect()
}

fn view(lines: &[LogLine]) -> ActivityView<'_> {
    ActivityView {
        open: true,
        tab: None,
        search: "",
        typing: false,
        lines,
        end: lines.len(),
        newest: lines.last(),
    }
}

/// The entry numbers drawn, newest first.
fn numbers(view: &ActivityView) -> Vec<usize> {
    let rows = shown(view, activity_rect(true, ROOM));
    rows.into_iter().map(|(i, ..)| i).collect()
}

#[test]
fn it_opens_on_the_newest_and_scrolls_to_the_first() {
    let all = lines(200);
    let mut v = view(&all);
    let rows = numbers(&v);
    assert_eq!(rows[0], 199);
    assert!(rows.len() > 8, "a bunch of lines: {}", rows.len());
    assert_eq!(
        activity_hit(&v, ROOM, newest_rect(activity_rect(true, ROOM)).centre())
            .map(|h| matches!(h, LogHit::Entry(_))),
        Some(true)
    );
    v.end = first_end(&v, ROOM);
    assert_eq!(numbers(&v).last(), Some(&0));
    let newest = newest_rect(activity_rect(true, ROOM)).centre();
    assert_eq!(activity_hit(&v, ROOM, newest), Some(LogHit::Newest));
}

#[test]
fn entries_stay_in_the_well_and_do_not_overlap() {
    let all = lines(50);
    let r = activity_rect(true, ROOM);
    let well = list_rect(r);
    let rows = shown(&view(&all), r);
    for two in rows.windows(2) {
        assert!(two[1].1.bottom() <= two[0].1.y);
    }
    assert!(rows
        .iter()
        .all(|(_, row, _)| row.y >= well.y && row.bottom() <= well.bottom()));
    // A few start at the top.
    let few = lines(2);
    let rows = shown(&view(&few), r);
    assert_eq!(rows.last().unwrap().1.y, well.y + 5);
}

#[test]
fn every_part_is_hit_where_it_is_drawn() {
    let all = lines(3);
    let mut v = view(&all);
    let r = activity_rect(true, ROOM);
    let hit = |v: &ActivityView, at: Rect| activity_hit(v, ROOM, at.centre());
    assert_eq!(hit(&v, close_rect(r)), Some(LogHit::Toggle));
    assert_eq!(hit(&v, search_rect(r)), Some(LogHit::Search));
    for (tab, _, rect) in tab_rects(r) {
        assert_eq!(hit(&v, rect), Some(LogHit::Tab(tab)));
    }
    v.search = "x";
    assert_eq!(hit(&v, clear_rect(r)), Some(LogHit::Clear));
    v.open = false;
    assert_eq!(hit(&v, activity_rect(false, ROOM)), Some(LogHit::Toggle));
    assert_eq!(activity_hit(&v, ROOM, (r.x + 5, r.y + 5)), None);
}

#[test]
fn only_the_words_that_matter_are_coloured() {
    use crate::game::defs::Defs;
    use crate::render::ui::widgets::Ink;
    let words = Lexicon::new(Defs::builtin());
    let (raider, crew) = (
        crate::game::names::name_of(900),
        crate::game::names::name_of(3),
    );
    let mut all = lines(1);
    all[0].text = format!(
        "{raider} (Raider) hit {crew} (Engineer) hard in the left arm with a Pistol: \
         12.5 brute damage, now gashed (Armour Vest stopped 7.5)"
    );
    all[0].tone = Tone::Bad;
    let mut v = view(&all);
    for open in [true, false] {
        v.open = open;
        let drawn = activity_elements(&v, &words, ROOM, None);
        let said: Vec<_> = drawn.iter().flat_map(UiElement::inked).collect();
        let raider = format!("{raider} (Raider)");
        assert_eq!(said[..2], [(Ink::Foe, &*raider), (Ink::Person, &*crew)]);
        let has = |ink, word| said.contains(&(ink, word));
        // It wraps inside the damage: both ends stay marked.
        assert!(has(Ink::Damage, "12.5 brute") || !open, "{said:?}");
        assert!(has(Ink::Damage, "damage") || !open, "{said:?}");
        // The rest of the line is plain, however bad the news.
        let plain = |e: &UiElement| match e {
            UiElement::Label { color, text, .. } if text.contains(" hit ") => {
                Some(*color == theme::TEXT)
            }
            _ => None,
        };
        assert_eq!(drawn.iter().find_map(plain), Some(true));
    }
}

#[test]
fn a_tab_with_nothing_in_it_says_what_it_is_for() {
    let none = lines(0);
    let mut said = Vec::new();
    for (tab, _) in TABS {
        let v = ActivityView { tab, ..view(&none) };
        said.push(nothing(&v));
    }
    let all = said.len();
    said.sort();
    said.dedup();
    assert_eq!(said.len(), all);
    let v = ActivityView {
        search: "vest",
        ..view(&none)
    };
    assert_eq!(nothing(&v), "Nothing matches \"vest\"");
}

#[test]
fn text_wraps_between_words_and_is_cut_with_dots() {
    let text = "one two three four five six seven";
    let wrapped = wrap(text, SIZE, 90);
    assert!(wrapped.len() > 1);
    assert_eq!(wrapped.join(" "), text);
    assert!(wrapped.iter().all(|l| text_width(l, SIZE) <= 90));
    assert_eq!(shorten("short", SIZE, 90), "short");
    let cut = shorten(text, SIZE, 90);
    assert!(cut.ends_with('…') && text_width(&cut, SIZE) <= 90);
}
