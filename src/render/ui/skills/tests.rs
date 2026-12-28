//! Tests of the skills panel's layout and words.

use super::*;
use crate::game::defs::Skill;

const WIN: (u32, u32) = (1200, 800);

fn sheet(id: u64) -> SkillSheet {
    let row = |skill, level, work, rate_pct, fail_permille| SkillRow {
        skill,
        level,
        max: 10,
        progress: Some((0, 100)),
        growing: false,
        work,
        rate_pct,
        fail_permille,
    };
    SkillSheet {
        id,
        traits: Vec::new(),
        name: "Engineer".to_string(),
        rows: vec![
            row(Skill::Engineering, 4, Work::Machines, 110, 70),
            row(Skill::Construction, 3, Work::Build, 110, 55),
            row(Skill::Medicine, 1, Work::Surgery, 76, 0),
            row(Skill::Combat, 1, Work::Shooting, 80, 0),
            row(Skill::Farming, 1, Work::Farm, 90, 0),
        ],
    }
}

#[test]
fn each_row_says_its_level_and_what_it_does() {
    let view = SkillsPanelView {
        people: vec![(7, "Engineer".into())],
        sheet: Some(sheet(7)),
        ..Default::default()
    };
    let texts: Vec<String> = skills_elements(&view, WIN, None)
        .iter()
        .filter_map(|e| e.text().map(str::to_string))
        .collect();
    for want in [
        "Engineering",
        "4 / 10",
        "+10% speed, 7.0% fail",
        "-24% surgery odds",
        "-20% aim",
    ] {
        assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
    }
    assert!(!view.chooses());
    assert!(chooser_rects(&view, WIN).is_empty());
    // Five bars of ten segments each.
    let panels = skills_elements(&view, WIN, None)
        .into_iter()
        .filter(|e| matches!(e, UiElement::Frame { rect, .. } if rect.h == 10))
        .count();
    assert_eq!(panels, 50);
}

#[test]
fn each_skill_has_its_own_colour_in_its_name_and_bar() {
    let mut own = sheet(7);
    own.rows[0].progress = Some((50, 100));
    own.rows[0].growing = true;
    let view = SkillsPanelView {
        people: vec![(7, "Engineer".into())],
        sheet: Some(own),
        ..Default::default()
    };
    let drawn = skills_elements(&view, WIN, None);
    let said: Vec<_> = drawn.iter().flat_map(UiElement::inked).collect();
    let want = Skill::ALL.map(|s| (Ink::Skill(s), format!("{s:?}")));
    let said: Vec<_> = said.iter().map(|(i, w)| (*i, w.to_string())).collect();
    assert_eq!(said, want);
    for (skill, filled) in Skill::ALL.into_iter().zip([4, 3, 1, 1, 1]) {
        let color = Ink::Skill(skill).color();
        let bars = drawn
            .iter()
            .filter(|e| matches!(e, UiElement::Frame { fill, .. } if *fill == color));
        assert_eq!(bars.count(), filled, "{skill:?}");
    }
    let part = theme::faint(Ink::Skill(Skill::Engineering).color());
    let begun = |e: &UiElement| matches!(e, UiElement::Panel { fill, .. } if *fill == part);
    assert!(drawn.iter().any(begun), "half of the next level");
    let arrow = drawn.iter().find(|e| e.text() == Some(GROWING));
    assert!(matches!(arrow, Some(UiElement::Label { color, .. }) if *color == theme::GOOD));
}

#[test]
fn with_several_a_row_of_names_picks_whose_sheet() {
    let view = SkillsPanelView {
        people: vec![(7, "Engineer".into()), (9, "Quartermaster".into())],
        sheet: Some(sheet(7)),
        ..Default::default()
    };
    assert!(view.chooses());
    let names = chooser_rects(&view, WIN);
    assert_eq!(names.iter().map(|n| n.0).collect::<Vec<_>>(), [7, 9]);
    let second = names[1].1;
    let at = (second.x + 3, second.y + 3);
    assert_eq!(chooser_at(&view, WIN, at), Some(9));
    assert_eq!(chooser_at(&view, WIN, (0, 0)), None);
    // The rows sit below the names.
    let one = SkillsPanelView {
        people: vec![(7, "Engineer".into())],
        ..view.clone()
    };
    assert!(panel_rect(&view, WIN).h > panel_rect(&one, WIN).h);
}

#[test]
fn every_name_shows_on_as_many_lines_as_they_need() {
    let view = SkillsPanelView {
        people: (0..12).map(|id| (id, "Quartermaster".into())).collect(),
        sheet: Some(sheet(0)),
        ..Default::default()
    };
    let win = (1280, 720);
    let panel = panel_rect(&view, win);
    assert!(panel.bottom() <= 720);
    let names = chooser_rects(&view, win);
    assert_eq!(names.len(), 12);
    for (id, r) in names {
        assert!(r.x >= panel.x && r.right() <= panel.right());
        assert_eq!(chooser_at(&view, win, r.centre()), Some(id));
    }
}

#[test]
fn nobody_to_show_says_so_and_the_tab_sits_beside_the_inventory_s() {
    let view = SkillsPanelView::default();
    let hint = skills_elements(&view, WIN, None)
        .iter()
        .filter_map(UiElement::text)
        .any(|text| text.starts_with("Select someone"));
    assert!(hint);
    let tab = skills_tab_rect(WIN);
    let inventory = tab_rect(WIN);
    assert_eq!(tab.y, inventory.y);
    assert!(tab.x > inventory.x + inventory.w as i32);
}

#[test]
fn experience_fills_the_next_segment_and_learning_shows_an_arrow() {
    let arrows = |view: &SkillsPanelView| {
        let all = skills_elements(view, WIN, None);
        all.iter().filter(|e| e.text() == Some(GROWING)).count()
    };
    let mut view = SkillsPanelView {
        people: vec![(7, "Engineer".into())],
        sheet: Some(sheet(7)),
        ..Default::default()
    };
    assert_eq!(arrows(&view), 0);
    let before = skills_elements(&view, WIN, None).len();
    let rows = &mut view.sheet.as_mut().unwrap().rows;
    rows[0].progress = Some((50, 100));
    rows[0].growing = true;
    rows[1].progress = None;
    rows[1].level = 10;
    assert_eq!(arrows(&view), 1);
    let all = skills_elements(&view, WIN, None);
    // One arrow and one part more; the full skill has no experience line.
    assert_eq!(all.len(), before + 2 - 1);
    assert!(all.iter().any(|e| e.text() == Some("50 / 100 xp")));
    let r = panel_rect(&view, WIN).inset(PAD, 0);
    let bar = Rect::new(r.x, 0, r.w as i32, 10);
    let next = bar_segment(bar, 4, 10);
    let part = all
        .iter()
        .any(|e| matches!(e, UiElement::Panel { x, w, .. } if *x == next.x && *w == next.w / 2));
    assert!(part, "half of the fifth segment");
}

#[test]
fn the_mood_page_lists_every_thought_and_adds_up_what_does_not_fit() {
    use crate::game::view::{MoodBand, MoodSheet, MoodState, ThoughtRow};
    let thought = |words: &str, points, left| ThoughtRow {
        words: words.to_string(),
        points,
        left,
    };
    let mut view = SkillsPanelView {
        people: vec![(7, "Engineer".into())],
        sheet: Some(sheet(7)),
        page: Page::Mood,
        mood: Some((
            MoodSheet {
                points: 41,
                heading: 32,
                base: 55,
                work_pct: 85,
                rest: Some(crate::game::view::RestView {
                    pct: 64,
                    asleep: false,
                    has_bunk: false,
                    tired: false,
                }),
                fun: Some(crate::game::view::FunView {
                    pct: 12,
                    doing: Some("playing cards"),
                    bored: true,
                }),
                state: MoodState::Near {
                    wait: 0,
                    pct_a_minute: 26,
                },
                thoughts: vec![
                    thought("Hungry", -5, None),
                    thought("A crewmate died", -18, Some(1000)),
                ],
            },
            MoodBand::Plain,
        )),
        schedule: None,
        health: None,
    };
    let texts = |view: &SkillsPanelView| -> Vec<String> {
        let all = skills_elements(view, WIN, None);
        let texts = all.iter().filter_map(|e| e.text().map(str::to_string));
        texts.collect()
    };
    let shown = texts(&view);
    for want in [
        "41 / 100, falling to 32",
        "-15% work speed",
        "May break down: 26% chance a minute",
        "Hungry",
        "-5",
        "-18",
        "17 min",
        "64%, no bunk",
        "12%, playing cards",
    ] {
        assert!(shown.iter().any(|t| t == want), "{want} in {shown:?}");
    }
    assert!(!shown.iter().any(|t| t == "Engineering"));
    let many = &mut view.mood.as_mut().unwrap().0.thoughts;
    many.extend((0..30).map(|_| thought("A crewmate died", -18, Some(9))));
    let shown = texts(&view);
    let more = shown.iter().find(|t| t.ends_with(" more")).unwrap();
    let hidden: i32 = more.split(' ').next().unwrap().parse().unwrap();
    assert!(shown.contains(&format!("{:+}", hidden * -18)));
    // The buttons over the page pick it.
    let [skills, mood, ..] = page_rects(&view, WIN);
    assert_eq!(page_at(&view, WIN, skills.1.centre()), Some(Page::Skills));
    assert_eq!(page_at(&view, WIN, mood.1.centre()), Some(Page::Mood));
}

#[test]
fn everyones_hours_are_a_row_each_and_each_hour_can_be_clicked() {
    use crate::game::clock::Slot;
    use crate::game::view::ScheduleRow;
    let row = |id: u64| ScheduleRow {
        id,
        name: format!("Person {id}"),
        hours: [Slot::Work; 24],
        shift: (id == 1).then_some(0),
    };
    let view = SkillsPanelView {
        people: vec![(1, "a".into()), (2, "b".into())],
        page: Page::Schedule,
        schedule: Some(ScheduleView {
            rows: (1..=12).map(row).collect(),
            shifts: ["Day", "Evening", "Night"].map(String::from).to_vec(),
            brush: Slot::Sleep,
            hour: 9,
        }),
        ..Default::default()
    };
    // Twelve fit a small window.
    let small = (1280, 720);
    let panel = panel_rect(&view, small);
    assert!(panel.x >= 0 && panel.bottom() <= 720, "{panel:?}");
    let mut found = Vec::new();
    for y in panel.y..panel.bottom() {
        for x in panel.x..panel.right() {
            let spot = schedule_at(&view, small, (x, y));
            found.extend(spot.filter(|s| !found.contains(s)));
        }
    }
    // Three things to paint with, and for each three shifts and 24 hours.
    assert_eq!(found.len(), 3 + 12 * (3 + 24));
    let texts: Vec<String> = skills_elements(&view, small, None)
        .iter()
        .filter_map(|e| e.text().map(str::to_string))
        .collect();
    for want in ["Person 12", "Night", "Sleep", "18"] {
        assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
    }
}
