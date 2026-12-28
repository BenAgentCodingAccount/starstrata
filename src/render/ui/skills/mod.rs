//! The skills and mood panel, the same with someone possessed and in the free
//! camera: one row per skill (its name, `level / 10`, a bar of ten
//! segments, the next one filling with experience, what the level does for
//! them now, and an arrow while they are learning), for one person. With several
//! selected, a row of their names under the page buttons picks whose sheet shows. Its
//! Schedule page has everyone's hours ([`ScheduleView`]).
//! Opened by its tab beside the inventory's (possessed), the free camera
//! bar's Skills button, or K.

use super::inventory::{tab_rect, TAB_GAP_X, TAB_H, TAB_W};
use super::widgets::{
    self, bar_segment, bar_segments, button, label, text_width, titled_window, Ink, Look, Rich,
};
use super::{filled, theme, Align, Rect, UiElement};
use crate::game::defs::Work;
use crate::game::view::{MoodBand, MoodSheet, SkillRow, SkillSheet};
use crate::render::health_hud::top_edge;

mod health;
mod mood;
mod schedule;
mod surgery;
pub use health::{HealthPage, HealthSpot};
pub use mood::{heading_text, mood_color};
pub use schedule::{ScheduleSpot, ScheduleView};
pub use surgery::{kills, order_text, waiting_text, PartSort, PartsView, SurgerySpot, SurgeryView};

/// The panel's size: what its largest page needs, and room for all of it in
/// the smallest window.
pub const PANEL_W: u32 = 700;
pub const PANEL_H: u32 = 600;
const PAD: i32 = theme::PAD;
/// From the panel's top to what is in it.
const TOP: i32 = theme::TITLE_H + 12;
const ROW_H: i32 = 66;
/// The mark beside a skill they learn at just now.
pub const GROWING: &str = "▲";
/// The tab's width.
const SKILLS_TAB_W: u32 = 170;
/// What the tab and the free camera bar's button are called.
pub const SKILLS_TAB: &str = "Skills, mood";
/// The page buttons over the rows, and a gap.
const PAGES_H: i32 = theme::BUTTON_H + 10;

/// What the panel shows of someone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Skills,
    Mood,
    /// What is wrong with them, part by part, and how they feel.
    Health,
    /// Their organs and limbs, and what is ordered done to them.
    Surgery,
    /// Everyone's hours, whoever is selected.
    Schedule,
}

/// What the panel shows: whose sheets it can show (`PersistId`, name), in
/// order, and the one it shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkillsPanelView {
    pub people: Vec<(u64, String)>,
    pub sheet: Option<SkillSheet>,
    pub page: Page,
    /// The mood of whose sheet it is, once they have one.
    pub mood: Option<(MoodSheet, MoodBand)>,
    /// Everyone's hours, on that page.
    pub schedule: Option<ScheduleView>,
    /// How their body is, on that page.
    pub health: Option<HealthPage>,
    /// What is in it and what is ordered, on that page.
    pub surgery: Option<SurgeryView>,
}

impl SkillsPanelView {
    /// Whether the row of names shows: more than one to choose from, on a
    /// page about one of them.
    pub fn chooses(&self) -> bool {
        self.people.len() > 1 && self.schedule.is_none()
    }
}

/// Under the speed buttons and the level.
const HIGHEST: i32 = 104;
/// The log's bar over the health doll, and a gap.
const LOG_BAR: i32 = 46;

/// The panel's box: at the right edge, halfway down, or higher on a small
/// window, clear of the log's bar and the health doll. The same on every page
/// and whoever it is about, so nothing in it moves from under the mouse.
pub fn panel_rect((win_w, win_h): (u32, u32)) -> Rect {
    let h = PANEL_H as i32;
    Rect {
        x: win_w as i32 - PANEL_W as i32 - theme::SCREEN_MARGIN,
        y: ((win_h as i32 - h) / 2)
            .min(top_edge((win_w, win_h)) - LOG_BAR - h)
            .max(HIGHEST),
        w: PANEL_W,
        h: PANEL_H,
    }
}

/// One of their traits' line.
const TRAIT_H: i32 = 20;

/// The traits of whoever the page is about, over it.
fn traits(view: &SkillsPanelView) -> &[(String, String)] {
    match (&view.sheet, &view.schedule) {
        (Some(sheet), None) if matches!(view.page, Page::Skills | Page::Mood) => &sheet.traits,
        _ => &[],
    }
}

fn traits_height(view: &SkillsPanelView) -> i32 {
    match traits(view).len() as i32 {
        0 => 0,
        n => n * TRAIT_H + 8,
    }
}

/// The page under the page buttons.
fn page_rect(view: &SkillsPanelView, win: (u32, u32)) -> Rect {
    let r = panel_rect(win);
    let top = r.y + TOP + PAGES_H + chooser_height(view) + traits_height(view);
    let wide = r.w as i32 - 2 * PAD;
    Rect::new(r.x + PAD, top, wide, r.bottom() - PAD - top)
}

/// What on the Schedule page is at framebuffer pixel `at`.
pub fn schedule_at(
    view: &SkillsPanelView,
    win: (u32, u32),
    (x, y): (i32, i32),
) -> Option<ScheduleSpot> {
    let page = page_rect(view, win);
    let mut spots = schedule::spots(view.schedule.as_ref()?, page).into_iter();
    spots.find(|(_, r)| r.contains(x, y)).map(|(spot, _)| spot)
}

/// What on the Health page is at framebuffer pixel `at`.
pub fn health_at(view: &SkillsPanelView, win: (u32, u32), at: (i32, i32)) -> Option<HealthSpot> {
    health::health_page(view.health.as_ref()?, page_rect(view, win), None).at(at)
}

/// What on the Surgery page is at framebuffer pixel `at`.
pub fn surgery_at(view: &SkillsPanelView, win: (u32, u32), at: (i32, i32)) -> Option<SurgerySpot> {
    surgery::surgery_page(view.surgery.as_ref()?, page_rect(view, win), None).at(at)
}

/// Where each name goes, from the names' top-left corner, with several to
/// choose from: in lines as wide as the panel, as many as they need.
fn chooser_places(view: &SkillsPanelView) -> Vec<(u64, Rect)> {
    if !view.chooses() {
        return Vec::new();
    }
    let wide = PANEL_W as i32 - 2 * PAD;
    let (mut x, mut y) = (0, 0);
    let mut out = Vec::new();
    for (id, name) in &view.people {
        let w = widgets::button_width(name).min(wide);
        if x > 0 && x + w > wide {
            (x, y) = (0, y + theme::BUTTON_H + theme::GAP);
        }
        out.push((*id, Rect::new(x, y, w, theme::BUTTON_H)));
        x += w + theme::GAP;
    }
    out
}

/// How much room the names take over the rows.
fn chooser_height(view: &SkillsPanelView) -> i32 {
    let last = chooser_places(view).pop();
    last.map_or(0, |(_, r)| r.bottom() + 10)
}

/// Where each name to choose from is in the window.
pub fn chooser_rects(view: &SkillsPanelView, win: (u32, u32)) -> Vec<(u64, Rect)> {
    let panel = panel_rect(win);
    let mut out = chooser_places(view);
    for (_, r) in &mut out {
        r.x += panel.x + PAD;
        r.y += panel.y + TOP + PAGES_H;
    }
    out
}

/// The person whose name is at framebuffer pixel `at`, in the row under the
/// page buttons.
pub fn chooser_at(view: &SkillsPanelView, win: (u32, u32), (x, y): (i32, i32)) -> Option<u64> {
    let names = chooser_rects(view, win).into_iter();
    names
        .into_iter()
        .find(|(_, r)| r.contains(x, y))
        .map(|(id, _)| id)
}

/// Where the button of each page is, right under the title.
pub fn page_rects(win: (u32, u32)) -> [(Page, Rect); 5] {
    let panel = panel_rect(win);
    let (x, y) = (panel.x + PAD, panel.y + TOP);
    let w = (panel.w as i32 - 2 * PAD - 4 * theme::GAP) / 5;
    let at = |i: i32| Rect::new(x + i * (w + theme::GAP), y, w, theme::BUTTON_H);
    [
        (Page::Skills, at(0)),
        (Page::Mood, at(1)),
        (Page::Health, at(2)),
        (Page::Surgery, at(3)),
        (Page::Schedule, at(4)),
    ]
}

/// The page whose button is at framebuffer pixel `at`.
pub fn page_at(win: (u32, u32), (x, y): (i32, i32)) -> Option<Page> {
    let mut pages = page_rects(win).into_iter();
    pages.find(|(_, r)| r.contains(x, y)).map(|(page, _)| page)
}

/// What a row's skill does for them now, in a few words.
pub fn effect_text(row: &SkillRow) -> String {
    let better = i64::from(row.rate_pct) - 100;
    match row.work {
        Work::Shooting => format!("{better:+}% aim"),
        Work::Surgery => format!("{better:+}% surgery odds"),
        _ => format!(
            "{better:+}% speed, {}.{}% fail",
            row.fail_permille / 10,
            row.fail_permille % 10
        ),
    }
}

/// The panel drawn; the name under `cursor` brighter.
pub fn skills_elements(
    view: &SkillsPanelView,
    win: (u32, u32),
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let r = panel_rect(win);
    let title = match &view.sheet {
        Some(sheet) if view.schedule.is_none() => format!("{:?}: {}", view.page, sheet.name),
        _ => format!("{:?}", view.page),
    };
    let mut out = titled_window(r, crate::render::ui::Dept::Crew, &title, cursor);
    let shown = view.sheet.as_ref().map(|s| s.id);
    for (id, chip) in chooser_rects(view, win) {
        let on = cursor.is_some_and(|(x, y)| chip.contains(x, y));
        let name = view.people.iter().find(|p| p.0 == id);
        let name = name.map_or("", |p| &p.1);
        out.extend(button(chip, name, Look::on(Some(id) == shown), on));
    }
    for (page, at) in page_rects(win) {
        let on = cursor.is_some_and(|(x, y)| at.contains(x, y));
        let look = Look::on(page == view.page);
        out.extend(button(at, &format!("{page:?}"), look, on));
    }
    if let Some(hours) = &view.schedule {
        out.extend(schedule::schedule_page(hours, page_rect(view, win), cursor));
        return out;
    }
    if let Some(body) = &view.health {
        out.extend(health::health_page(body, page_rect(view, win), cursor).ui);
        return out;
    }
    if let Some(body) = &view.surgery {
        out.extend(surgery::surgery_page(body, page_rect(view, win), cursor).ui);
        return out;
    }
    let top = page_rect(view, win).y;
    let inside = r.inset(PAD, 0);
    let row = |i: i32| Rect::new(inside.x, top + i * ROW_H, inside.w as i32, ROW_H - 6);
    let Some(sheet) = &view.sheet else {
        let hint = "Select someone to see their skills and mood";
        let color = theme::TEXT_DIM;
        out.push(label(row(0), Align::Centre, theme::BODY, color, hint));
        return out;
    };
    let traits_top = top - traits_height(view);
    for (i, (name, words)) in traits(view).iter().enumerate() {
        let y = traits_top + i as i32 * TRAIT_H;
        let line = Rect::new(inside.x, y, inside.w as i32, TRAIT_H);
        let words = format!("{name}: {}", words.to_lowercase());
        out.push(label(line, Align::Left, theme::SMALL, theme::TEXT, words));
    }
    if view.page == Page::Mood {
        let tall = r.bottom() - PAD - top;
        if let Some((mood, band)) = &view.mood {
            let page = Rect::new(inside.x, top, inside.w as i32, tall);
            out.extend(mood::mood_page(mood, *band, page));
        }
        return out;
    }
    for (i, skill) in sheet.rows.iter().enumerate() {
        out.extend(row_elements(skill, row(i as i32)));
    }
    out
}

/// One skill's row in `r`.
fn row_elements(row: &SkillRow, r: Rect) -> Vec<UiElement> {
    let line = |y: i32, h: i32| Rect::new(r.x, r.y + y, r.w as i32, h);
    let level = format!("{} / {}", row.level, row.max);
    let (dim, small) = (theme::TEXT_DIM, theme::SMALL);
    let own = Ink::Skill(row.skill);
    let name = Rich::inked(format!("{:?}", row.skill), own);
    let mut out = vec![
        label(line(0, 22), Align::Left, theme::BODY, theme::TEXT, name),
        label(line(0, 22), Align::Right, theme::BODY, theme::TEXT, level),
        label(line(38, 20), Align::Left, small, dim, effect_text(row)),
    ];
    let of = (u32::from(row.level), u32::from(row.max.max(1)));
    out.extend(bar_segments(line(25, 10), of, own.color()));
    let Some((xp, cost)) = row.progress else {
        return out;
    };
    // What they have of the next level, inside its segment.
    let next = bar_segment(line(25, 10), of.0, of.1);
    let part = u64::from(next.w) * u64::from(xp) / u64::from(cost.max(1));
    if part > 0 {
        let part = Rect::new(next.x, next.y, part as i32, next.h as i32);
        out.push(filled(part, theme::faint(own.color())));
    }
    let xp = format!("{xp} / {cost} xp");
    out.push(label(line(38, 20), Align::Right, small, dim, xp));
    if row.growing {
        let x = text_width(&format!("{:?}", row.skill), theme::BODY) as i32 + 8;
        let r = Rect::new(r.x + x, r.y, 20, 22);
        out.push(label(r, Align::Left, theme::BODY, theme::GOOD, GROWING));
    }
    out
}

/// The skills tab: beside the inventory tab, at the window's bottom-left.
pub fn skills_tab_rect(win: (u32, u32)) -> Rect {
    let inventory = tab_rect(win);
    Rect {
        x: inventory.x + TAB_W as i32 + TAB_GAP_X,
        y: inventory.y,
        w: SKILLS_TAB_W,
        h: TAB_H,
    }
}

/// The tab's look: lit while the panel is open, brighter under the mouse.
pub fn skills_tab_elements(win: (u32, u32), open: bool, hovered: bool) -> Vec<UiElement> {
    widgets::key_button(
        skills_tab_rect(win),
        SKILLS_TAB,
        "K",
        Look::on(open),
        hovered,
    )
}

#[cfg(test)]
mod tests;
