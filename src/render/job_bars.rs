//! One progress bar over every job under way, with its percentage: on each
//! building site work has begun on (one bar, however many work on it) and
//! each refinery and fabricator with its work begun, and
//! above each person treating someone or talking them down; and the fuse of
//! each breaching charge set off. Screen-sized and never darkened, so
//! they read at any zoom; none where the possessed person can't see.

use crate::game::construction::SITE_WORK;
use crate::game::looting::Looting;
use crate::game::medical::Treating;
use crate::game::mood::Mood;
use crate::game::{GameEngine, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::render::graphics::camera::Camera;
use crate::render::shots::place::middle;
use crate::render::snapshot::{Color, RenderSnapshot, SiteView};
use crate::render::ui::{UiElement, BUILD_FILL, DECONSTRUCT_FILL};

const TREAT_FILL: Color = (90, 180, 250, 255);
const FUSE_FILL: Color = (255, 96, 48, 255);
const TRACK: Color = (20, 20, 28, 220);
/// The narrowest a bar gets, in pixels, zoomed out.
const LEAST_WIDTH: f32 = 14.0;
/// The percentage shows from this zoom on, in pixels per tile.
const TEXT_ZOOM: f32 = 26.0;
const TEXT_SIZE: u32 = 1200;
/// About how wide a digit is at that size, and how tall the line, in pixels.
const DIGIT: i32 = 7;
const LINE: i32 = 16;

/// A job under way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Job {
    /// The middle of its tile in the view frame, in 1/65536 tiles.
    at: (i64, i64),
    done: u16,
    total: u16,
    fill: Color,
    /// Over a person: the bar goes above their head, not on the tile.
    person: bool,
}

/// Put the bars on `snapshot`, under what UI comes after.
pub fn push_job_bars(snapshot: &mut RenderSnapshot, engine: &GameEngine, camera: &Camera) {
    let sight = snapshot.grids.sight.as_ref();
    let seen = |job: &Job| {
        let tile = |v: i64| v.div_euclid(TILE) as i32;
        sight.is_none_or(|s| s.sees(tile(job.at.0), tile(job.at.1)))
    };
    let bars: Vec<UiElement> = jobs(snapshot, engine)
        .iter()
        .filter(|job| seen(job))
        .flat_map(|job| bar(job, camera))
        .collect();
    snapshot.ui.extend(bars);
}

/// Every job on the level in view, on any grid.
fn jobs(snapshot: &RenderSnapshot, engine: &GameEngine) -> Vec<Job> {
    let begun = |s: &&SiteView| s.progress > 0;
    let site = |s: &SiteView, at| Job {
        at,
        done: s.progress,
        total: SITE_WORK,
        fill: if s.deconstruct {
            DECONSTRUCT_FILL
        } else {
            BUILD_FILL
        },
        person: false,
    };
    let own = snapshot.sites.iter().filter(begun);
    let mut out: Vec<Job> = own.map(|s| site(s, (middle(s.x), middle(s.y)))).collect();
    for layer in &snapshot.grids.others {
        let sites = layer.snapshot.sites.iter().filter(begun);
        out.extend(sites.map(|s| site(s, layer.pose.to_parent(middle(s.x), middle(s.y)))));
    }
    out.extend(engine.people_in_view().into_iter().filter_map(|p| {
        let treating = engine.ecs.get::<Treating>(p.who);
        let treating = treating.map(|t| (t.left, t.total, TREAT_FILL));
        let looting = || engine.ecs.get::<Looting>(p.who);
        let looting = || looting().map(|l| (l.left, l.total, DECONSTRUCT_FILL));
        let talking = || engine.ecs.get::<Mood>(p.who)?.talk;
        let talking = || talking().map(|t| (t.left, t.total, TREAT_FILL));
        let body = || engine.body_work(p.who);
        let body = || body().map(|(left, of)| (left, of, TREAT_FILL));
        let (left, total, fill) = treating.or_else(looting).or_else(talking).or_else(body)?;
        Some(Job {
            at: p.middle,
            done: total.saturating_sub(left),
            total,
            fill,
            person: true,
        })
    }));
    let machines = engine.machines_in_view().into_iter();
    out.extend(engine.armed_in_view().into_iter().map(|c| Job {
        at: c.middle,
        done: c.total.saturating_sub(c.left),
        total: c.total,
        fill: FUSE_FILL,
        person: false,
    }));
    out.extend(machines.map(|r| Job {
        at: r.middle,
        done: r.pct as u16,
        total: 100,
        fill: BUILD_FILL,
        person: false,
    }));
    out
}

/// `job`'s bar and percentage; nothing off the screen.
fn bar(job: &Job, camera: &Camera) -> Vec<UiElement> {
    let tiles = |v: i64| v as f32 / TILE as f32;
    let (x, y) = camera.world_to_screen(tiles(job.at.0), tiles(job.at.1));
    let zoom = camera.zoom();
    let w = (zoom * 0.9).max(LEAST_WIDTH).round() as i32;
    let h = (zoom / 6.0).clamp(4.0, 8.0).round() as i32;
    let left = x.round() as i32 - w / 2;
    // A person's picture stands half a tile over their tile.
    let rise = if job.person { zoom } else { zoom / 2.0 };
    let edge = (y - rise).round() as i32;
    // On a site's tile along its top, the number below; above a person's.
    let (top, text_top) = if job.person {
        (edge - h, edge - h - LINE)
    } else {
        (edge + 1, edge + 1 + h)
    };
    let (win_w, win_h) = camera.viewport();
    let shown = left + w > 0 && left < win_w as i32 && top >= 0 && top < win_h as i32;
    if !shown {
        return Vec::new();
    }
    let (done, total) = (
        i32::from(job.done.min(job.total)),
        i32::from(job.total.max(1)),
    );
    let panel = |x, y: i32, w: i32, h: i32, fill| UiElement::Panel {
        x,
        y: y as u32,
        w: w as u32,
        h: h as u32,
        fill,
    };
    let mut out = vec![panel(left, top, w, h, TRACK)];
    let filled = (w - 2) * done / total;
    if filled > 0 {
        out.push(panel(left + 1, top + 1, filled, h - 2, job.fill));
    }
    if zoom >= TEXT_ZOOM && text_top >= 0 {
        let text = format!("{}%", done * 100 / total);
        let wide = text.len() as i32 * DIGIT + 4;
        let from = left + w / 2 - wide / 2;
        out.push(panel(from, text_top, wide, LINE, TRACK));
        out.push(UiElement::Text {
            x: from + 2,
            y: text_top as u32,
            size: TEXT_SIZE,
            color: (255, 255, 255, 255),
            text,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::PersistId;
    use crate::render::build_snapshot;
    use crate::render::sight::SightField;

    fn site(x: u16, y: u16, progress: u16) -> SiteView {
        SiteView {
            x,
            y,
            label: "Wall".to_string(),
            progress,
            deconstruct: false,
        }
    }

    /// The demo scene in the free camera, over the first person.
    fn scene(zoom: f32) -> (GameEngine, RenderSnapshot, Camera, (u16, u16)) {
        let mut engine = GameEngine::new_demo_scene();
        let at = engine.player_position().unwrap().xy();
        engine.release_player();
        let mut snapshot = build_snapshot(&engine);
        snapshot.ui.clear();
        let mut camera = Camera::new(640, 640);
        camera.set_zoom(zoom);
        camera.set_position(f32::from(at.0) + 0.5, f32::from(at.1) + 0.5);
        (engine, snapshot, camera, at)
    }

    fn texts(snapshot: &RenderSnapshot) -> Vec<&str> {
        let text = |e: &'_ UiElement| matches!(e, UiElement::Text { .. });
        let found = snapshot.ui.iter().filter(|e| text(e));
        found
            .map(|e| match e {
                UiElement::Text { text, .. } => text.as_str(),
                _ => unreachable!(),
            })
            .collect()
    }

    #[test]
    fn a_begun_site_has_one_bar_filled_as_far_as_the_work() {
        let (engine, mut snapshot, camera, (x, y)) = scene(40.0);
        snapshot.sites = vec![site(x, y, SITE_WORK / 2), site(x + 1, y, 0)];
        push_job_bars(&mut snapshot, &engine, &camera);
        assert_eq!(texts(&snapshot), ["50%"], "nothing on one not begun");
        let widths: Vec<_> = snapshot
            .ui
            .iter()
            .filter_map(|e| match e {
                UiElement::Panel { w, fill, .. } => Some((*w, *fill)),
                _ => None,
            })
            .collect();
        let number = (25, TRACK);
        assert_eq!(widths, [(36, TRACK), (17, BUILD_FILL), number]);
    }

    #[test]
    fn a_refinery_shows_how_far_its_load_is() {
        let (mut engine, mut snapshot, camera, (x, y)) = scene(40.0);
        let ticks = engine.defs().refining.recipe(96).unwrap().ticks;
        let level = engine.base_level_mut();
        level
            .tile_map
            .set_tile(x, y, crate::game::world::TileKind::Refinery)
            .unwrap();
        let load = crate::game::refining::Refining {
            ore: 96,
            variant: None,
            count: 2,
            done: ticks * 50,
        };
        level.refining.insert((x, y), load);
        push_job_bars(&mut snapshot, &engine, &camera);
        assert_eq!(texts(&snapshot), ["25%"]);
    }

    #[test]
    fn zoomed_out_there_is_a_bar_and_no_number() {
        let (engine, mut snapshot, camera, (x, y)) = scene(6.0);
        snapshot.sites = vec![site(x, y, SITE_WORK)];
        push_job_bars(&mut snapshot, &engine, &camera);
        assert_eq!(snapshot.ui.len(), 2);
    }

    #[test]
    fn sites_on_other_grids_count_where_they_are_drawn() {
        let (engine, mut snapshot, _, _) = scene(40.0);
        let layer = &mut snapshot.grids.others[0];
        layer.snapshot.sites = vec![site(2, 3, 1)];
        let at = layer.pose.to_parent(middle(2), middle(3));
        assert_eq!(jobs(&snapshot, &engine)[0].at, at);
    }

    #[test]
    fn someone_treating_has_a_bar_above_them() {
        let (mut engine, mut snapshot, camera, (x, y)) = scene(40.0);
        let person = engine.people_in_view();
        let person = person
            .iter()
            .find(|p| p.middle == (middle(x), middle(y)))
            .unwrap();
        let at = engine.person_position(person.id).unwrap();
        let id = engine.ecs.get::<PersistId>(person.who).unwrap().0;
        engine.ecs.entity_mut(person.who).insert(Treating {
            item: 0,
            patient: id,
            part: crate::game::medical::BodyPart::Chest,
            left: 15,
            total: 20,
            at,
            patient_at: at,
        });
        push_job_bars(&mut snapshot, &engine, &camera);
        assert_eq!(texts(&snapshot), ["25%"]);
        let UiElement::Panel { y, h, .. } = snapshot.ui[0] else {
            panic!("the track first");
        };
        assert_eq!(y + h, 280, "half a tile over their tile");
    }

    #[test]
    fn jobs_out_of_sight_show_no_bar() {
        let (engine, mut snapshot, camera, (x, y)) = scene(40.0);
        snapshot.sites = vec![site(x, y, SITE_WORK / 8), site(x + 1, y, SITE_WORK / 8)];
        snapshot.grids.sight = Some(SightField {
            origin: (i32::from(x), i32::from(y)),
            side: 1,
            hidden: vec![0],
        });
        push_job_bars(&mut snapshot, &engine, &camera);
        assert_eq!(texts(&snapshot), ["12%"]);
    }
}
