//! Tests of the skills panel's layout and words.

use super::*;
use crate::game::defs::Skill;

const WIN: (u32, u32) = (1200, 800);

fn sheet(id: u64) -> SkillSheet {
    let row = |skill, level, work, rate_pct, fail_permille| SkillRow {
        skill,
        level,
        max: 10,
        work,
        rate_pct,
        fail_permille,
    };
    SkillSheet {
        id,
        name: "Engineer",
        rows: vec![
            row(Skill::Engineering, 4, Work::Machines, 110, 70),
            row(Skill::Construction, 3, Work::Build, 110, 55),
            row(Skill::Medicine, 1, Work::Surgery, 76, 0),
            row(Skill::Combat, 1, Work::Shooting, 80, 0),
        ],
    }
}

#[test]
fn each_row_says_its_level_and_what_it_does() {
    let view = SkillsPanelView {
        people: vec![(7, "Engineer".into())],
        sheet: Some(sheet(7)),
    };
    let texts: Vec<String> = skills_elements(&view, WIN, None)
        .into_iter()
        .filter_map(|e| match e {
            UiElement::Text { text, .. } => Some(text),
            _ => None,
        })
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
    // Four bars of ten segments each.
    let panels = skills_elements(&view, WIN, None)
        .into_iter()
        .filter(|e| matches!(e, UiElement::Panel { h: 7, .. }))
        .count();
    assert_eq!(panels, 40);
}

#[test]
fn with_several_a_row_of_names_picks_whose_sheet() {
    let view = SkillsPanelView {
        people: vec![(7, "Engineer".into()), (9, "Quartermaster".into())],
        sheet: Some(sheet(7)),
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
fn nobody_to_show_says_so_and_the_tab_sits_beside_the_inventory_s() {
    let view = SkillsPanelView::default();
    let hint = skills_elements(&view, WIN, None)
        .into_iter()
        .any(|e| matches!(e, UiElement::Text { text, .. } if text.starts_with("Select someone")));
    assert!(hint);
    let tab = skills_tab_rect(WIN);
    let inventory = tab_rect(WIN);
    assert_eq!(tab.y, inventory.y);
    assert!(tab.x > inventory.x + inventory.w as i32);
}
