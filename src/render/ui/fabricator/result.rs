//! How the chosen thing would come out, who makes it, how many, and how many
//! to keep in stock.

use super::{FabField, FabHit, FabWindow, HEAD_H};
use crate::game::defs::Boost;
use crate::game::fabricator::Maker;
use crate::game::view::crafting::percent;
use crate::game::view::{Expected, FabRecipe};
use crate::render::ui::sheet::Sheet;
use crate::render::ui::widgets::{bar, heading, slot, Look};
use crate::render::ui::{filled, theme, Align, ItemIcons, Rect};

/// The well with the picture of what comes out.
const PICTURE: i32 = 46;
const LINE: i32 = 22;
const STAT_H: i32 = 36;
/// How many each step of keeping in stock is, in runs.
const KEEP_RUNS: u16 = 1;

pub(super) fn draw(
    sheet: &mut Sheet<FabHit>,
    r: Rect,
    (of, recipe): (&FabWindow, &FabRecipe),
    icons: &ItemIcons,
) {
    let line = |y: i32, h: i32| Rect::new(r.x, y, r.w as i32, h);
    let title = line(r.y, PICTURE);
    let picture = Rect::new(r.x, r.y, PICTURE, PICTURE);
    sheet.ui.extend(slot(picture, icons.get(recipe.item), None));
    let name = match recipe.makes {
        1 => recipe.name.clone(),
        n => format!("{} ×{n}", recipe.name),
    };
    let words = Rect::new(r.x + PICTURE + 10, r.y, r.w as i32 - PICTURE - 10, PICTURE);
    let color = match sheet.hovers(title) {
        true => theme::HOLO_BRIGHT,
        false => theme::TEXT,
    };
    sheet.say(words, Align::Left, color, name);
    sheet.spot(title, FabHit::About(recipe.item));
    let mut y = title.bottom() + 8;
    for stat in &of.preview.stats {
        expected(sheet, line(y, STAT_H), stat);
        y += STAT_H;
    }
    if !of.preview.does.is_empty() {
        y += 4;
    }
    for (stat, worse, better) in &of.preview.does {
        let row = line(y, LINE);
        sheet.note(row, Align::Left, theme::TEXT_DIM, stat.name());
        let words = match worse == better {
            true => percent(*better),
            false => format!("{} to {}", percent(*worse), percent(*better)),
        };
        sheet.note(row, Align::Right, theme::TEXT, words);
        y += LINE;
    }
    if let Some((boost, secs)) = recipe.boost {
        let does = match boost {
            Boost::Energy => "Works faster",
            Boost::Mending => "Wounds heal",
            Boost::Steady => "Aims better",
        };
        let words = format!("{does} for {} min", secs / 60);
        sheet.note(line(y, LINE), Align::Left, theme::GOOD, words);
        y += LINE;
    }
    if of.preview.stats.is_empty() && recipe.boost.is_none() {
        let words = "Always comes out the same";
        sheet.note(line(y, LINE), Align::Left, theme::TEXT_DIM, words);
    }

    // The rest stands at the bottom, where it stays put.
    let kept = recipe.kept.as_ref().map_or(0, |k| k.count);
    let mut y = r.bottom() - (HEAD_H + 36 + 38 + 34 + 14) - (HEAD_H + 30 + 6);
    // What is made now and what is kept in stock, each on a ground of its own.
    let ground = |y: i32, h: i32| filled(line(y, h).inset(-8, 0), theme::ZEBRA);
    sheet.ui.push(ground(y - 2, HEAD_H + 36 + 38 + 34 + 8));
    sheet
        .ui
        .push(ground(y + HEAD_H + 36 + 38 + 34 + 12, HEAD_H + 30 + 10));
    sheet.ui.extend(heading(line(y, HEAD_H), "Make now"));
    y += HEAD_H;
    maker(sheet, line(y, 30), (of, recipe));
    y += 36;
    sheet.note(line(y, 32), Align::Left, theme::TEXT_DIM, "How many");
    let n = of.amount;
    let does = [
        (n > 1).then(|| FabHit::Amount(n - 1)),
        Some(FabHit::Amount(n + 1)),
        Some(FabHit::Type(FabField::Amount)),
    ];
    let at = Rect::new(r.right() - 170, y, 170, 32);
    sheet.stepper(at, (n, of.typed(FabField::Amount)), does);
    y += 38;
    let add = match recipe.makes {
        1 => "Add to queue".to_string(),
        m => format!("Add to queue, makes {}", u32::from(m) * u32::from(n)),
    };
    sheet.button(line(y, 34), &add, Look::On, Some(FabHit::Add));
    y += 34 + 14;
    sheet.ui.extend(heading(line(y, HEAD_H), "Keep in stock"));
    y += HEAD_H;
    let step = recipe.makes * KEEP_RUNS;
    let does = [
        (kept > 0).then(|| FabHit::Keep(kept.saturating_sub(step))),
        Some(FabHit::Keep(kept + step)),
        Some(FabHit::Type(FabField::Kept)),
    ];
    let at = Rect::new(r.right() - 170, y, 170, 30);
    sheet.stepper(at, (kept, of.typed(FabField::Kept)), does);
    let chooses = kept > 0 && recipe.slots.iter().any(|s| s.which);
    let made_of = Rect::new(r.x, y, 122, 30);
    let look = Look::on(of.ranked.is_some());
    sheet.button(made_of, "Made of…", look, chooses.then_some(FabHit::KeptOf));
}

/// "Integrity 58 of 71" over a bar: what they get out of it, and how much
/// there is to get.
fn expected(sheet: &mut Sheet<FabHit>, r: Rect, stat: &Expected) {
    let words = Rect { h: 20, ..r };
    sheet.note(words, Align::Left, theme::TEXT, stat.stat.name());
    let whole = |n: u16| (n + 5) / 10;
    let reached = match stat.from == stat.to {
        true => whole(stat.to).to_string(),
        false => format!("{} to {}", whole(stat.from), whole(stat.to)),
    };
    let much = format!("{reached} of {}", whole(stat.best));
    sheet.note(words, Align::Right, theme::TEXT, much);
    let track = Rect::new(r.x, r.y + 21, r.w as i32, 9);
    let inner = track.inset(1, 1);
    let to = |n: u16| (inner.w * u32::from(n) / 1000) as i32;
    sheet.ui.extend(bar(track, (0, 1), theme::GOOD));
    let part = |from: u16, n: u16| {
        Rect::new(
            inner.x + to(from),
            inner.y,
            to(n) - to(from),
            inner.h as i32,
        )
    };
    let parts = [
        (0, stat.from, theme::GOOD),
        (stat.from, stat.to, theme::faint(theme::GOOD)),
        (stat.to, stat.best, theme::EDGE),
    ];
    for (from, n, color) in parts.into_iter().filter(|p| p.1 > p.0) {
        sheet.ui.push(filled(part(from, n), color));
    }
}

/// Who makes it, with an arrow each way.
fn maker(sheet: &mut Sheet<FabHit>, r: Rect, (of, recipe): (&FabWindow, &FabRecipe)) {
    let side = r.h as i32;
    let turns = (!of.makers.is_empty()).then_some(());
    let left = Rect { w: r.h, ..r };
    let right = Rect::new(r.right() - side, r.y, side, side);
    let words = Rect::new(left.right() + 4, r.y, right.x - left.right() - 8, side);
    sheet.button(left, "←", Look::Normal, turns.map(|_| FabHit::Maker(false)));
    sheet.button(right, "→", Look::Normal, turns.map(|_| FabHit::Maker(true)));
    let (skill, least) = recipe.skill;
    let (who, color) = match (of.maker, &of.preview.maker) {
        _ if of.makers.is_empty() => (format!("Nobody has {skill:?} {least}"), theme::WARN),
        (Maker::Anyone, _) => (format!("Anyone with {skill:?} {least}"), theme::TEXT),
        (Maker::Best, Some((name, level))) => (format!("The best: {name}, {level}"), theme::TEXT),
        (_, Some((name, level))) => (format!("{name}, {skill:?} {level}"), theme::TEXT),
        (_, None) => ("They are gone".to_string(), theme::WARN),
    };
    sheet.note(words, Align::Centre, color, who);
}
