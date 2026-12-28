//! The panel's Health page: what someone's body is up to, what sits in each
//! socket, and what is ordered done to them; and, once a socket is to get
//! something, the table of parts to choose from.

use std::cmp::Reverse;

use super::super::sheet::{first_line, Sheet};
use super::super::widgets::{label, text_width, Look};
use super::super::{theme, Align, Rect, UiElement};
use crate::game::jobs::Waiting;
use crate::game::medical::{Abilities, MedicalOrder, Organ};
use crate::game::view::{BodySheet, OrderRow, PartRow, SocketRow};
use crate::render::medical_text::organ_name;

/// How wide the panel is with this page.
pub(super) const WIDE: u32 = 640;
const LINE: i32 = 26;
const ABILITIES_H: i32 = 50;
const HEAD: i32 = 26;
/// The most orders shown; the rest are told by number.
const ORDERS: usize = 4;
/// How many parts show at once.
const PARTS: usize = 11;

/// What the table of parts is sorted by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PartSort {
    #[default]
    Works,
    Dark,
    Harm,
    Near,
    Name,
}

/// What a click on the page does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthSpot {
    /// Have all their wounds treated.
    Tend,
    /// Have what is there taken out.
    Extract(Organ),
    /// Choose something to go in there.
    Pick(Organ),
    /// Back from choosing.
    Back,
    /// Have this item put in.
    Take(u64),
    Sort(PartSort),
    /// Strike this order off.
    Cancel(usize),
}

/// The choice of a part for a socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartsView {
    pub organ: Organ,
    pub rows: Vec<PartRow>,
    pub sort: PartSort,
    /// Sorted the other way round.
    pub turned: bool,
    /// The first line that shows.
    pub first: usize,
}

/// What the page shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthView {
    pub body: BodySheet,
    /// Choosing a part, if so.
    pub parts: Option<PartsView>,
    /// Asked once whether to take out what they can't live without.
    pub sure: Option<Organ>,
}

/// How tall the page is.
pub(super) fn height(view: &HealthView) -> i32 {
    let orders = view.body.orders.len().clamp(1, ORDERS + 1) as i32;
    ABILITIES_H + Organ::COUNT as i32 * LINE + 10 + LINE + 6 + orders * LINE
}

/// Whether taking `organ` out of `body` kills.
pub fn kills(body: &BodySheet, organ: Organ) -> bool {
    !body.dead && organ.is_vital()
}

/// What an order waits for, in words, and whether that needs the player.
pub fn waiting_text(why: Waiting) -> (String, bool) {
    let (words, needed) = match why {
        Waiting::No => ("Ready for a surgeon", false),
        Waiting::Turn => ("After the one before", false),
        Waiting::Alarm => ("Waits for the alarm to end", false),
        Waiting::Others => ("Someone else needs help first", false),
        Waiting::Patient => ("Waits until they are free", false),
        Waiting::Free => ("They are not down", true),
        Waiting::Busy => ("The surgeon is busy", false),
        Waiting::PartGone => ("The part is gone", true),
        Waiting::Table => ("Needs a free operating table or bed", true),
        Waiting::Supplies => ("The part or tools are out of reach", true),
        Waiting::Surgeon(level) => return (format!("Needs Medicine {level}"), true),
    };
    (words.to_string(), needed)
}

/// What `order` is, in words.
pub fn order_text(row: &OrderRow) -> String {
    let organ = |o| organ_name(o).to_lowercase();
    match row.order {
        MedicalOrder::Tend => "Treat every wound".to_string(),
        MedicalOrder::Extract(o) => format!("Take out the {}", organ(o)),
        MedicalOrder::Install { organ: o, .. } => {
            let part = row.part.as_deref().unwrap_or("Part");
            format!("{part}, for the {}", organ(o))
        }
    }
}

/// `n` thousandths, in percent.
fn percent(n: u32) -> String {
    format!("{}%", (n + 5) / 10)
}

fn ink(n: u32) -> theme::Rgba {
    match n {
        1010.. => theme::GOOD,
        950..=1009 => theme::TEXT,
        500..=949 => theme::WARN,
        _ => theme::BAD,
    }
}

/// `rows` as they are sorted.
pub(super) fn sorted(view: &PartsView) -> Vec<&PartRow> {
    let mut rows: Vec<&PartRow> = view.rows.iter().collect();
    match view.sort {
        PartSort::Works => rows.sort_by_key(|r| Reverse(r.now())),
        PartSort::Dark => rows.sort_by_key(|r| Reverse(r.stats.night)),
        PartSort::Harm => rows.sort_by_key(|r| r.harm),
        PartSort::Near => rows.sort_by_key(|r| (r.near.is_none(), r.near)),
        PartSort::Name => rows.sort_by(|a, b| a.name.cmp(&b.name)),
    }
    if view.turned {
        rows.reverse();
    }
    rows
}

/// The page drawn in `r`, and what a click where does.
pub(super) fn health_page(
    view: &HealthView,
    r: Rect,
    cursor: Option<(i32, i32)>,
) -> Sheet<HealthSpot> {
    let mut sheet = Sheet::new(cursor);
    abilities(&mut sheet, &view.body.abilities, r);
    let main = Rect::new(
        r.x,
        r.y + ABILITIES_H,
        r.w as i32,
        Organ::COUNT as i32 * LINE,
    );
    match &view.parts {
        Some(parts) => part_table(&mut sheet, parts, main),
        None => {
            for (i, row) in view.body.sockets.iter().enumerate() {
                let at = Rect::new(main.x, main.y + i as i32 * LINE, main.w as i32, LINE - 4);
                socket(&mut sheet, view, row, at);
            }
        }
    }
    let top = main.bottom() + 10;
    orders(
        &mut sheet,
        &view.body,
        Rect::new(r.x, top, r.w as i32, r.bottom() - top),
    );
    sheet
}

/// What their organs and limbs come to, in two lines.
fn abilities(sheet: &mut Sheet<HealthSpot>, a: &Abilities, r: Rect) {
    let all = [
        ("Sight", a.sight),
        ("In the dark", a.night),
        ("Work", a.work),
        ("Walking", a.walk),
        ("Stamina", a.pulse),
        ("Breathing", a.breath),
        ("Clears toxins", a.filter),
    ];
    let w = r.w as i32 / 4;
    for (i, (name, n)) in all.into_iter().enumerate() {
        let (col, line) = (i as i32 % 4, i as i32 / 4);
        let at = Rect::new(r.x + col * w, r.y + line * 22, w - 16, 20);
        sheet.note(at, Align::Left, theme::TEXT_DIM, name);
        sheet.note(at, Align::Right, ink(n.into()), percent(n.into()));
    }
}

const EXTRACT_W: i32 = 96;
const PICK_W: i32 = 96;

fn socket(sheet: &mut Sheet<HealthSpot>, view: &HealthView, row: &SocketRow, r: Rect) {
    let organ = row.organ;
    let cell = |x: i32, w: i32| Rect::new(r.x + x, r.y, w, r.h as i32);
    sheet.note(cell(0, 90), Align::Left, theme::TEXT, organ_name(organ));
    let (what, color) = match (&row.fitted, row.missing) {
        (_, true) => ("Missing", theme::BAD),
        (Some(name), _) => (name.as_str(), theme::ACCENT_EDGE),
        (None, _) => ("Their own", theme::TEXT_DIM),
    };
    let buttons = EXTRACT_W + PICK_W + theme::GAP;
    let wide = r.w as i32 - 90 - 60 - buttons - 16;
    sheet.note(cell(90, wide), Align::Left, color, what);
    if !row.missing {
        let at = cell(90 + wide, 60);
        sheet.note(at, Align::Right, ink(row.works), percent(row.works));
    }
    // Nobody lives on with another's brain, or without one.
    if organ == Organ::Brain {
        return;
    }
    let from = r.w as i32 - buttons;
    let ordered = view.body.orders.iter().map(|o| o.order);
    let out = ordered.clone().any(|o| o == MedicalOrder::Extract(organ));
    let into = |o| matches!(o, MedicalOrder::Install { organ: at, .. } if at == organ);
    let sure = view.sure == Some(organ);
    if !row.missing {
        let (word, look) = match (sure, out) {
            (true, _) => ("Kills them!", Look::Danger),
            (_, on) => ("Take out", Look::on(on)),
        };
        let does = HealthSpot::Extract(organ);
        sheet.button(cell(from, EXTRACT_W), word, look, Some(does));
    }
    let word = if row.missing { "Put in" } else { "Replace" };
    let look = Look::on(ordered.clone().any(into));
    let at = cell(from + EXTRACT_W + theme::GAP, PICK_W);
    sheet.button(at, word, look, Some(HealthSpot::Pick(organ)));
}

fn part_table(sheet: &mut Sheet<HealthSpot>, view: &PartsView, r: Rect) {
    let title = format!("What goes in: {}", organ_name(view.organ).to_lowercase());
    let head = Rect::new(r.x, r.y, r.w as i32, theme::BUTTON_H);
    let back = Rect::new(r.right() - 80, r.y, 80, theme::BUTTON_H);
    sheet.say(head, Align::Left, theme::TEXT, title);
    sheet.button(back, "Back", Look::Normal, Some(HealthSpot::Back));
    let eye = view.organ.kind() == crate::game::medical::OrganKind::Eye;
    let mut columns = vec![("Works", PartSort::Works, 70)];
    if eye {
        columns.push(("In the dark", PartSort::Dark, 100));
    }
    columns.push(("Damage", PartSort::Harm, 80));
    columns.push(("Away", PartSort::Near, 70));
    let wide: i32 = columns.iter().map(|c| c.2).sum();
    let name_w = r.w as i32 - wide - 12;
    let top = r.y + theme::BUTTON_H + 4;
    let mut x = r.x + name_w;
    let heading = |sheet: &mut Sheet<HealthSpot>, at: Rect, align, word: &str, by| {
        let color = match (view.sort == by, sheet.hovers(at)) {
            (true, _) => theme::ACCENT_EDGE,
            (false, true) => theme::TEXT,
            (false, false) => theme::TEXT_HEADING,
        };
        sheet.note(at.inset(4, 0), align, color, word);
        sheet.spot(at, HealthSpot::Sort(by));
    };
    let name_at = Rect::new(r.x, top, name_w, HEAD);
    heading(sheet, name_at, Align::Left, "Part", PartSort::Name);
    for &(word, by, w) in &columns {
        heading(sheet, Rect::new(x, top, w, HEAD), Align::Right, word, by);
        x += w;
    }
    let rows = sorted(view);
    if rows.is_empty() {
        let at = Rect::new(r.x, top + HEAD + 8, r.w as i32, LINE);
        let words = "There is none. A fabricator makes them, under Implants.";
        sheet.note(at, Align::Left, theme::TEXT_DIM, words);
        return;
    }
    let shown = shown_parts(r);
    let first = first_line(view.first, shown, rows.len());
    for (i, row) in rows.iter().skip(first).take(shown).enumerate() {
        let y = top + HEAD + i as i32 * LINE;
        let at = Rect::new(r.x, y, r.w as i32 - 10, LINE - 2);
        sheet.row(at, false, HealthSpot::Take(row.item));
        let name = match row.have {
            1 => row.name.clone(),
            n => format!("{} x{n}", row.name),
        };
        let color = if row.grown {
            theme::TEXT
        } else {
            theme::ACCENT_EDGE
        };
        let its = Rect::new(r.x + 4, y, name_w - 8, LINE - 2);
        sheet.note(its, Align::Left, color, name);
        let mut x = r.x + name_w;
        for &(_, by, w) in &columns {
            let (words, color) = match by {
                PartSort::Dark => {
                    let n = u32::from(row.stats.night);
                    (percent(n), ink(n))
                }
                PartSort::Harm if row.harm == 0 => ("–".to_string(), theme::TEXT_DIM),
                PartSort::Harm => (percent(row.harm), theme::WARN),
                PartSort::Near => (
                    row.near.map_or("–".into(), |n| format!("{n} m")),
                    theme::TEXT_DIM,
                ),
                _ => (percent(row.now()), ink(row.now())),
            };
            let at = Rect::new(x, y, w, LINE - 2).inset(4, 0);
            sheet.note(at, Align::Right, color, words);
            x += w;
        }
    }
    let list = Rect::new(r.x, top + HEAD, r.w as i32, shown as i32 * LINE);
    sheet.scroll_bar(list, (first, shown, rows.len()));
}

fn shown_parts(r: Rect) -> usize {
    let room = (r.h as i32 - theme::BUTTON_H - 4 - HEAD) / LINE;
    (room.max(1) as usize).min(PARTS)
}

fn orders(sheet: &mut Sheet<HealthSpot>, body: &BodySheet, r: Rect) {
    let line = |i: i32| Rect::new(r.x, r.y + i * LINE, r.w as i32, LINE - 4);
    let head = line(0);
    sheet.say(head, Align::Left, theme::TEXT, "Ordered");
    let tends = body.orders.iter().any(|o| o.order == MedicalOrder::Tend);
    let word = "Treat every wound";
    let w = text_width(word, theme::BODY) + 28;
    let at = Rect::new(r.right() - w, head.y, w, head.h as i32);
    let does = (!body.dead && !tends).then_some(HealthSpot::Tend);
    sheet.button(at, word, Look::Normal, does);
    let from = Rect::new(r.x, r.y + 6, r.w as i32, r.h as i32);
    let line = |i: usize| {
        Rect::new(
            from.x,
            from.y + (i as i32 + 1) * LINE,
            from.w as i32,
            LINE - 4,
        )
    };
    if body.orders.is_empty() {
        let words = "Nothing. Surgeons do what is ordered here, one after another.";
        sheet.note(line(0), Align::Left, theme::TEXT_DIM, words);
    }
    for (i, row) in body.orders.iter().take(ORDERS).enumerate() {
        let at = line(i);
        let side = at.h as i32;
        let cancel = Rect::new(at.right() - side, at.y, side, side);
        let words = Rect::new(at.x, at.y, at.w as i32 - side - 8, side);
        sheet.note(words, Align::Left, theme::TEXT, order_text(row));
        let (why, needed) = match body.under_way {
            Some(organ) if row.order.organ() == Some(organ) => ("Under way".to_string(), false),
            _ => waiting_text(row.why),
        };
        let color = if needed { theme::WARN } else { theme::TEXT_DIM };
        sheet.note(words, Align::Right, color, why);
        sheet.button(cancel, "×", Look::Normal, Some(HealthSpot::Cancel(i)));
    }
    if let Some(more) = body.orders.len().checked_sub(ORDERS).filter(|&n| n > 0) {
        let at = line(ORDERS);
        let words = format!("{more} more after these");
        let more: UiElement = label(at, Align::Left, theme::SMALL, theme::TEXT_DIM, words);
        sheet.ui.push(more);
    }
}
