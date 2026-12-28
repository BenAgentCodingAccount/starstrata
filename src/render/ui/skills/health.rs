//! The panel's Health page: a picture of the body and what is wrong with it,
//! part by part, then what they feel. Words only, as far as anyone can tell
//! by themselves; with an analyzer, and in the command view, the numbers too
//! ([`HealthPage::exact`]), and what is inside.

use super::super::sheet::Sheet;
use super::super::widgets::{Ink, Look, Rich};
use super::super::{filled, theme, Align, Rect};
use crate::game::medical::{BodyPart, Stage};
use crate::game::view::{ConditionView, PartCondition, PartScan, ScanView};
use crate::render::health_hud::{doll, share_ink, DOLL_H, DOLL_W};
use crate::render::medical_text::{condition_words, feeling_words, organ_name, part_name};
use crate::render::ui::units;

/// How much larger than in the corner the body is drawn, in percent.
const SCALE: i32 = 170;
const LINE: i32 = 23;
const HEAD: i32 = 24;
/// Where the words begin.
const LEFT: i32 = DOLL_W * SCALE / 100 + 24;

/// What a click on the page does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthSpot {
    /// Treat this part, with what is held.
    Aim(BodyPart),
    /// Read the numbers with the analyzer they carry.
    Scan,
    /// Have every wound treated.
    Tend,
}

/// What the page shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthPage {
    pub id: u64,
    pub condition: ConditionView,
    /// The numbers, and the names of what is in the blood, once known.
    pub exact: Option<(ScanView, Vec<(String, u32)>)>,
    /// The part the possessed person treats.
    pub target: Option<BodyPart>,
    /// They carry an analyzer that isn't in use.
    pub can_scan: bool,
    /// Treating every wound is ordered already.
    pub tended: bool,
}

/// How bad a part is, for its colour: 0 to 4.
fn worst(p: &PartCondition) -> u8 {
    p.brute.max(p.burn).max(match p.bleeding {
        0 => 0,
        n => n + 1,
    })
}

fn colour(p: &PartCondition, dead: bool) -> theme::Rgba {
    match (dead || p.missing, worst(p)) {
        (true, _) => theme::SURFACE,
        (_, 0) => (70, 190, 90, 255),
        (_, 1) => (170, 200, 70, 255),
        (_, 2) => (230, 200, 60, 255),
        (_, 3) => (235, 140, 45, 255),
        _ => (215, 55, 45, 255),
    }
}

/// How they are, all in all.
fn overall(page: &HealthPage) -> Rich {
    let (words, ink) = match page.condition.stage {
        Stage::Dead => ("Dead", Ink::Bad),
        Stage::Critical => ("Dying", Ink::Bad),
        Stage::Hurt => ("Badly hurt", Ink::Warn),
        Stage::Fine if page.condition.parts.iter().all(PartCondition::is_fine) => {
            ("Unhurt", Ink::Good)
        }
        Stage::Fine => ("A little hurt", Ink::Good),
    };
    let Some((scan, _)) = &page.exact else {
        return Rich::inked(words, ink);
    };
    let share = i64::from(scan.health) * 100 / i64::from(scan.max.max(1));
    Rich::inked(words, ink)
        .plain(", ")
        .ink(share_ink(share), &format!("{share}%"))
}

/// The page drawn in `r`, and what a click where does.
pub(super) fn health_page(
    page: &HealthPage,
    r: Rect,
    cursor: Option<(i32, i32)>,
) -> Sheet<HealthSpot> {
    let mut sheet = Sheet::new(cursor);
    let dead = page.condition.stage == Stage::Dead;
    let wide = LEFT - 24;
    let at = Rect::new(r.x, r.y, wide, HEAD);
    sheet.say(at, Align::Centre, theme::TEXT, overall(page));
    let body = Rect::new(r.x, r.y + HEAD + 4, wide, DOLL_H * SCALE / 100);
    sheet.ui.push(filled(body, theme::WELL));
    let colours = page
        .condition
        .parts
        .iter()
        .map(|p| (p.part, colour(p, dead)));
    let drawn = doll((body.x, body.y), SCALE, colours, page.target);
    for (part, at, picture) in drawn {
        sheet.ui.extend(picture);
        if let (Some(_), Some(part)) = (page.target, part) {
            sheet.spot(at, HealthSpot::Aim(part));
        }
    }
    buttons(&mut sheet, page, body);

    let right = Rect::new(r.x + LEFT, r.y, r.w as i32 - LEFT, r.h as i32);
    let mut y = right.y;
    head(&mut sheet, right, &mut y, "Body");
    for (i, part) in page.condition.parts.iter().enumerate() {
        let line = Rect::new(right.x, y, right.w as i32, LINE - 2);
        let numbers = page.exact.as_ref().and_then(|(s, _)| s.parts.get(i));
        part_line(&mut sheet, page, part, numbers, line);
        y += LINE;
    }
    y += 8;
    let under = Rect::new(right.x, y, right.w as i32, (right.bottom() - y).max(0));
    match &page.exact {
        Some((scan, blood)) => inside(&mut sheet, scan, blood, under),
        None => feelings(&mut sheet, page, under),
    }
    sheet
}

fn head(sheet: &mut Sheet<HealthSpot>, r: Rect, y: &mut i32, words: &str) {
    let at = Rect::new(r.x, *y, r.w as i32, HEAD - 4);
    sheet.note(at, Align::Left, theme::TEXT_HEADING, words);
    *y += HEAD;
}

/// Under the picture: read the numbers, and have the wounds seen to.
fn buttons(sheet: &mut Sheet<HealthSpot>, page: &HealthPage, body: Rect) {
    let at = |i: i32| {
        let y = body.bottom() + theme::GAP + i * (theme::BUTTON_H + theme::GAP);
        Rect::new(body.x, y, body.w as i32, theme::BUTTON_H)
    };
    let hurt = page.condition.parts.iter().any(|p| worst(p) > 0);
    let mut next = 0;
    if hurt && page.condition.stage != Stage::Dead {
        let does = (!page.tended).then_some(HealthSpot::Tend);
        let words = ["Treat wounds", "Treatment ordered"][usize::from(page.tended)];
        sheet.button(at(0), words, Look::Normal, does);
        next = 1;
    }
    if page.can_scan {
        let does = Some(HealthSpot::Scan);
        sheet.button(at(next), "Use analyzer", Look::Normal, does);
    }
}

/// "Left arm", what is wrong with it and, if known, the numbers.
fn part_line(
    sheet: &mut Sheet<HealthSpot>,
    page: &HealthPage,
    part: &PartCondition,
    numbers: Option<&PartScan>,
    r: Rect,
) {
    if page.target.is_some() {
        sheet.row(
            r,
            page.target == Some(part.part),
            HealthSpot::Aim(part.part),
        );
    }
    let cell = |x: i32, w: i32| Rect::new(r.x + x, r.y, w, r.h as i32);
    let mut name = part_name(part.part).to_string();
    name[..1].make_ascii_uppercase();
    sheet.note(cell(6, 90), Align::Left, theme::TEXT, name);
    let ink = match worst(part) {
        _ if part.missing => theme::BAD,
        0 => theme::TEXT_DIM,
        1 => theme::TEXT,
        2 | 3 => theme::WARN,
        _ => theme::BAD,
    };
    let words = condition_words(part);
    let wide = r.w as i32 - 100;
    sheet.note(cell(96, wide), Align::Left, ink, words);
    let Some(n) = numbers.filter(|n| n.brute + n.burn > 0 && !part.missing) else {
        return;
    };
    let said = match (n.brute, n.burn) {
        (b, 0) => format!("{} brute", units(b)),
        (0, u) => format!("{} burn", units(u)),
        (b, u) => format!("{} brute, {} burn", units(b), units(u)),
    };
    sheet.note(cell(96, wide - 2), Align::Right, theme::TEXT, said);
}

/// What they feel, or what shows on them.
fn feelings(sheet: &mut Sheet<HealthSpot>, page: &HealthPage, r: Rect) {
    let mut y = r.y;
    let own = page.target.is_some();
    head(
        sheet,
        r,
        &mut y,
        if own { "How you feel" } else { "What you see" },
    );
    let line = |y: i32| Rect::new(r.x + 6, y, r.w as i32 - 6, LINE - 2);
    if page.condition.feelings.is_empty() {
        let words = if own { "Well" } else { "Nothing else" };
        sheet.note(line(y), Align::Left, theme::TEXT_DIM, words);
        return;
    }
    for &feeling in &page.condition.feelings {
        if y + LINE > r.bottom() {
            return;
        }
        let (words, ink) = feeling_words(feeling);
        sheet.note(line(y), Align::Left, ink, words);
        y += LINE;
    }
}

/// What an analyzer reads inside: the organs at the left, blood and what is
/// in it at the right.
fn inside(sheet: &mut Sheet<HealthSpot>, scan: &ScanView, blood: &[(String, u32)], r: Rect) {
    let half = r.w as i32 / 2 - 10;
    let (left, right) = (
        Rect::new(r.x, r.y, half, r.h as i32),
        Rect::new(r.x + half + 20, r.y, half, r.h as i32),
    );
    let mut line = |r: Rect, y: &mut i32, name: &str, value: String, ink: theme::Rgba| {
        if *y + LINE - 4 > r.bottom() {
            return;
        }
        let at = Rect::new(r.x + 6, *y, r.w as i32 - 6, LINE - 4);
        sheet.note(at, Align::Left, theme::TEXT_DIM, name);
        sheet.note(at, Align::Right, ink, value);
        *y += LINE - 2;
    };
    let mut y = r.y + HEAD;
    for &(organ, harm) in scan.organs.iter().filter(|(o, _)| o.limb().is_none()) {
        let whole = i64::from(1000 - harm.min(1000)) / 10;
        let ink = share_ink(whole).color();
        line(left, &mut y, organ_name(organ), format!("{whole}%"), ink);
    }
    let mut y = r.y + HEAD;
    let share = i64::from(scan.blood) * 100 / i64::from(scan.blood_normal.max(1));
    let type_ = format!("{share}%, {}", scan.blood_type.label());
    line(right, &mut y, "Blood", type_, share_ink(share).color());
    let bleeding: u32 = scan.parts.iter().map(|p| p.bleeding).sum();
    if bleeding > 0 {
        // Ten ticks a second.
        let words = format!("{} a second", units(bleeding * 10));
        line(right, &mut y, "Bleeding", words, theme::BAD);
    }
    for (name, n) in [
        ("Poison", scan.toxin),
        ("Suffocation", scan.oxy),
        ("Starvation", scan.starved),
    ] {
        let ink = [theme::TEXT_DIM, theme::WARN][usize::from(n > 0)];
        line(right, &mut y, name, units(n), ink);
    }
    for (name, n) in blood {
        let ink = [Ink::Medicine.color(), theme::BAD][usize::from(scan.overdosed)];
        line(right, &mut y, name, format!("{}u", units(*n)), ink);
    }
    if scan.overdosed {
        line(right, &mut y, "Overdose", "yes".into(), theme::BAD);
    }
    let mut y = r.y;
    head(sheet, left, &mut y, "Inside");
    let mut y = r.y;
    head(sheet, right, &mut y, "Blood");
}
