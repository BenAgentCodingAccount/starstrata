//! Input with no screen open: walking, turning, clicks on tiles, the
//! camera, the toggles, and the keys that open screens.

use starstrata::game::view::TileItem;
use starstrata::game::world::{PlayerCommand, TileKind};
use starstrata::game::{GameEngine, MoveIntent};
use starstrata::render::input::FreeKey;
use starstrata::render::mouse::{put_down, ClickEffect, ContextMenu, LookScreen};
use starstrata::render::snapshot::faced_site_menu;
use starstrata::render::ui::{pick_up_pressed, Page, PickUpStart};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::build_palette::BuildPalette;
use super::click::apply_click;
use super::glue::{camera, player_at, tile_under, window_to_fb};
use super::possession;
use super::production::ProductionScreen;
use super::screens::{FabricatorScreen, MachineScreen, WallScreen};
use super::state::UiState;
use super::system_map::SystemMapScreen;
use super::time_control::{SimSpeed, TimeControl};
use super::zoom;
use crate::app::winit_input::WinitInputHandler;

/// Act on `input` in the game (Esc opens the escape menu).
pub(super) fn handle_game_input(
    input: StarstrataInput,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) {
    use StarstrataInput as I;
    // Right-click and Esc put the build tool away first, then what is
    // picked.
    let stops_build = matches!(input, I::Back | I::MouseRight { .. });
    if engine.player().is_none() && ui.build.active() && stops_build {
        ui.build.stop();
        ui.say("Build mode off");
        return;
    }
    if engine.player().is_none() && ui.picks.any() && stops_build {
        ui.picks.put_away();
        return;
    }
    if engine.flies_from_afar() && !super::flying::takes(input) {
        ui.say("Hand back the controls first: Esc");
        return;
    }
    if engine.is_camera_free() && !possession::needs_nobody(input) {
        possession::handle_free_input(input, engine, backend, handler, ui);
        return;
    }
    // At a helm, WASD and the arrows fly the ship (read from the held keys
    // each frame): they neither walk nor turn the player. Adrift, they steer
    // the drifter the same way.
    let piloting = engine.piloting().is_some();
    let steers = piloting || engine.player_adrift().is_some();
    // Paused, orders queue up to run once time goes on, but at most one step
    // or turn: pressing keys at a still picture must not become a walk.
    let walks = matches!(
        input,
        I::FaceUp | I::FaceDown | I::FaceLeft | I::FaceRight | I::Up | I::Down | I::Left | I::Right
    );
    if walks && ui.speed() == SimSpeed::Paused && engine.queued_intents() > 0 {
        return;
    }
    match input {
        I::Back if engine.controls_holder().is_some() => super::flying::hand_back(engine, ui),
        I::Back => super::escape_input::open(handler, ui),
        // A fabricator with nothing for them to do now says what it makes,
        // any other machine shows its console.
        // A sensor console shows the system map to who sits down at it.
        I::Interact => match engine.faced_idle_fabricator() {
            Some(at) => {
                let screen = FabricatorScreen::open(engine, at, &ui.last_made);
                ui.screens.open(screen);
            }
            None => {
                let machine = engine.faced_idle_machine();
                let machine = machine.and_then(|at| MachineScreen::open(engine, at));
                if let Some(screen) = machine {
                    ui.screens.push(screen);
                    return;
                }
                if let Some(screen) = WallScreen::ahead(engine) {
                    ui.screens.push(screen);
                    return;
                }
                // Someone broken down ahead is talked to, a game played.
                let ahead = engine.talk_ahead().or_else(|| engine.game_ahead());
                engine.enqueue(ahead.unwrap_or(PlayerCommand::Interact));
                if engine.faced_console().is_some() {
                    ui.screens.push(SystemMapScreen::open(engine, false));
                }
            }
        },
        I::MouseLeft { x, y } => left_click(
            window_to_fb(handler, backend, x, y),
            piloting,
            engine,
            backend,
            ui,
        ),
        I::MouseRight { x, y } => right_click(
            window_to_fb(handler, backend, x, y),
            piloting,
            engine,
            backend,
            ui,
        ),
        I::FaceUp
        | I::FaceDown
        | I::FaceLeft
        | I::FaceRight
        | I::Up
        | I::Down
        | I::Left
        | I::Right
            if steers => {}
        I::FaceUp | I::FaceDown | I::FaceLeft | I::FaceRight => {
            if let Some((dx, dy)) = starstrata::render::input::face_direction(input) {
                // Keys are screen directions: the screen's up is the dock
                // tree's up.
                engine.enqueue_tree_face(dx, dy);
            }
        }
        I::Up => engine.enqueue_tree_move(MoveIntent::up()),
        I::Down => engine.enqueue_tree_move(MoveIntent::down()),
        I::Left => engine.enqueue_tree_move(MoveIntent::left()),
        I::Right => engine.enqueue_tree_move(MoveIntent::right()),
        I::ZoomIn => zoom::by(zoom::STEP, None, engine, backend, ui),
        I::ZoomOut => zoom::by(1.0 / zoom::STEP, None, engine, backend, ui),
        // The camera stays on the possessed person.
        I::PanUp | I::PanDown | I::PanLeft | I::PanRight => {}
        // Typing only means something in a text field.
        I::Skip | I::Confirm | I::TextChar(_) | I::TextBackspace => {}
        I::Build => build_facing(engine, ui),
        I::PickUp => match pick_up_pressed(&engine.ground_items()) {
            PickUpStart::Nothing => {}
            PickUpStart::Enqueue(cmd) => engine.enqueue(cmd),
            PickUpStart::Message(text) => ui.say(text),
            PickUpStart::Open(screen) => ui.screens.push(screen),
        },
        // Outside the menu, a drop is the whole stack at once.
        I::Drop(row) => {
            if let Some(command) = starstrata::render::snapshot::drop_row(engine, row) {
                engine.enqueue(command);
            }
        }
        I::Free(FreeKey::Alarm) => super::shortcuts::toggle_alarm(engine),
        I::Free(FreeKey::Trade) => super::shortcuts::open_trade(engine, ui),
        I::Free(FreeKey::Another) if !piloting => match engine.drop_held() {
            Some(drop) => engine.enqueue(drop),
            None => ui.say("Nothing in that hand"),
        },
        I::Free(_) => ui.say("That is for the free camera: Tab"),
        I::TogglePossession => possession::toggle(engine, ui),
        I::TogglePause => ui.time.toggle_pause(),
        // 1 to 3 set the speed; the other number keys open the inventory
        // panel (they drop nothing).
        I::SlotKey(n) => match TimeControl::of_key(n) {
            Some(speed) => ui.time.set(speed),
            None => ui.inventory.expanded = true,
        },
        // `I` opens the inventory panel, or collapses it to its tab.
        I::ToggleInventory => ui.inventory.toggle(),
        // `K` opens or closes the crew panel: possessed at their skills.
        I::ToggleSkills => match engine.player() {
            Some(_) => ui.skills.toggle_page(Page::Skills),
            None => ui.skills.toggle_person(),
        },
        // The comma lists the production machines, possessed or not.
        I::ToggleProduction => ui.screens.push(ProductionScreen::default()),
        I::SwapHands => engine.enqueue(PlayerCommand::SwapHands),
        I::Wield => engine.enqueue(PlayerCommand::Wield),
        I::Reload => engine.enqueue(PlayerCommand::Reload),
        I::ItemMenu => ui.screens.push(SystemMapScreen::open(engine, false)),
        // Taken before this (`debug_menu::click`).
        I::ToggleFullScreen | I::ToggleDebugMenu | I::ToggleActivityLog => {}
        I::ToggleDebugOverlay => ui.view.debug_overlay = !ui.view.debug_overlay,
        I::TogglePathDebug => ui.view.path_debug = !ui.view.path_debug,
        I::CycleAtmosOverlay => ui.view.atmos.cycle(),
        I::ToggleLighting => ui.view.lighting = !ui.view.lighting,
        I::ToggleSubfloorView => ui.view.subfloor = !ui.view.subfloor,
        I::DebugBoardNextGrid => engine.enqueue(PlayerCommand::DebugBoardNextGrid),
        I::DebugSpawnRaiders => {
            engine.debug_spawn_raiders();
        }
        I::DebugRaidShip => {
            engine.debug_raid_ship();
        }
        I::DebugStartFire => {
            engine.debug_start_fire();
        }
        // The view is the possessed person's own grid.
        I::LookAtGrid { .. } => {}
        I::ToggleVisor => {
            let command = engine.visor_toggle();
            engine.enqueue(command);
        }
        I::ToggleSuitRcs => {
            let command = engine.suit_rcs_toggle();
            engine.enqueue(command);
        }
        I::ToggleInternals | I::DebugHurt | I::DebugHeal => {
            if let Some(command) = starstrata::render::input::medical_command(input) {
                engine.enqueue(command);
            }
        }
        I::ClimbUp => engine.enqueue(PlayerCommand::Climb { up: true }),
        I::ClimbDown => engine.enqueue(PlayerCommand::Climb { up: false }),
        I::Rest => {
            let command = engine.rest_toggle();
            engine.enqueue(command);
        }
    }
}

/// A left click at framebuffer pixel `fb`: shoot at that point with a gun in
/// the active hand, else act on the tile under it. At a helm the hands are
/// busy, so a click only looks.
fn left_click(
    (fx, fy): (f32, f32),
    piloting: bool,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) {
    if let Some(rock) = super::rock_pointer::under(engine, backend, (fx, fy)) {
        engine.enqueue(engine.mark_toggle(rock));
        return;
    }
    let on = tile_under(backend, fx, fy).filter(|&tile| ui.sees(tile) && !piloting);
    let on = on.and_then(|(x, y)| Some(engine.player_position()?.with_xy(x, y)));
    if let Some(command) = on.and_then(|at| engine.break_or_hit(at)) {
        engine.enqueue(command);
        return;
    }
    let held = engine.player().and_then(|p| engine.stance_of(p));
    ui.cutting = held.is_some_and(|gun| gun.cutter) && !piloting;
    if let Some(gun) = held.filter(|_| !piloting) {
        let point = camera(backend).map(|cam| cam.screen_to_world(fx, fy));
        if let (Some(point), Some(at)) = (point, engine.player_position()) {
            let effect = starstrata::render::mouse::aim::shoot(&gun, point);
            apply_click(effect, engine, (at.x, at.y), ui);
        }
        return;
    }
    let tile = tile_under(backend, fx, fy).filter(|&tile| ui.sees(tile));
    if let Some(spray) = tile
        .filter(|_| !piloting)
        .and_then(|(x, y)| engine.spray_at(x, y))
    {
        engine.enqueue(spray);
        return;
    }
    let look = tile.and_then(|(tx, ty)| engine.look_at(tx, ty));
    let (Some(mut look), Some(player)) = (look, player_at(engine)) else {
        return;
    };
    // The thing pointed at comes before the others on the tile; pointing at
    // none puts down what is held, on a table.
    let point = camera(backend).map(|cam| cam.screen_to_world(fx, fy));
    if let Some(point) = point.filter(|_| !piloting && !look.dark()) {
        match engine.item_at_point(point) {
            Some(id) => look.items.sort_by_key(|i| i.id == id),
            None if look.tile == TileKind::Table && look.crew.is_empty() => {
                if let Some(held) = engine.held() {
                    let effect = put_down(held.id, point, player);
                    apply_click(effect, engine, (look.x, look.y), ui);
                    return;
                }
            }
            None => {}
        }
    }
    let clicked = engine.player_position().map(|p| p.with_xy(look.x, look.y));
    let fabricator = clicked.and_then(|at| FabricatorScreen::open(engine, at, &ui.last_made));
    if let Some(screen) = fabricator.filter(|_| !piloting) {
        ui.screens.push(screen);
        return;
    }
    // What lies on a machine is picked up first.
    let machine = clicked.filter(|_| !piloting && look.items.is_empty());
    let machine = machine.and_then(|at| MachineScreen::open(engine, at));
    if let Some(screen) = machine {
        ui.screens.push(screen);
        return;
    }
    // A sensor console in reach is used too; one farther off shows the map.
    let console = clicked.is_some_and(|at| engine.is_players_console(at)) && !piloting;
    let shows = clicked.filter(|_| !piloting && look.crew.is_empty() && !look.dark());
    let wall_screen = shows.and_then(|at| WallScreen::open(engine, at));
    let effect = if piloting {
        ClickEffect::Look(LookScreen::detailed(&look))
    } else {
        starstrata::render::mouse::left_click(&look, player)
    };
    match effect {
        ClickEffect::Look(_) if console => {}
        ClickEffect::Look(_) if wall_screen.is_some() => ui.screens.open(wall_screen),
        effect => apply_click(effect, engine, (look.x, look.y), ui),
    }
    if console {
        ui.screens.push(SystemMapScreen::open(engine, false));
    }
}

/// The bodies and loose things at `at` the player could throw into space
/// from where they stand.
fn thrown_out(
    engine: &GameEngine,
    at: starstrata::game::world::Position,
    look: &starstrata::game::look::TileLook,
) -> Vec<(String, u64)> {
    let dead = engine.dead_at(at).into_iter().map(|b| (b.name, b.id));
    let things = look.items.iter().map(|i| (i.name.clone(), i.id));
    let all = dead.chain(things);
    all.filter(|&(_, id)| !look.dark() && engine.throw_out(id).is_some())
        .collect()
}

/// A right click at framebuffer pixel `fb`: open the menu for the tile
/// under it (only "look" rows while piloting).
fn right_click(
    (fx, fy): (f32, f32),
    piloting: bool,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) {
    let Some((tx, ty)) = tile_under(backend, fx, fy).filter(|&tile| ui.sees(tile)) else {
        return;
    };
    let Some(look) = engine.look_at(tx, ty) else {
        return;
    };
    let rows = if piloting {
        Vec::new()
    } else {
        starstrata::render::snapshot::site_menu_at(engine, tx, ty)
    };
    let held = held_tool(engine);
    let pulling = engine
        .player()
        .and_then(|p| engine.pulled_by(p))
        .map(|(id, _)| id);
    let at = starstrata::game::world::Position::new(engine.view_grid().id, tx, ty, engine.view_z());
    let menu = ContextMenu::open(&look, (fx as i32, fy as i32), &rows)
        .with_held(held.as_ref())
        .with_pull(pulling)
        .with_throw_out(thrown_out(engine, at, &look))
        .with_put_down(put_down_row(engine, backend, at, (fx, fy)).filter(|_| !piloting))
        .with_fallen(if piloting {
            Vec::new()
        } else {
            engine.fallen_at(at)
        })
        .with_jobs(if piloting {
            Vec::new()
        } else {
            engine.jobs_by_hand(at)
        })
        .with_parts(!piloting && engine.refit_at(at).is_some())
        .with_things(!piloting && engine.tile_things(at).is_some())
        .with_under_floor(engine.can_look_under(at, ui.sees_under_floors()))
        .with_wire_rule(engine.wire_rule(at).is_some())
        .with_patients(if piloting {
            Vec::new()
        } else {
            engine.patients_at(at)
        })
        .with_sleeper(&sleeper_stock(engine))
        .with_surgery(
            &look
                .lying
                .map(|p| engine.surgery_options(p))
                .unwrap_or_default(),
        );
    ui.screens.push(menu);
}

/// What is held and where a click at framebuffer pixel `fb`, on tile `at`,
/// would put it.
fn put_down_row(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    at: starstrata::game::world::Position,
    fb: (f32, f32),
) -> Option<(TileItem, (f32, f32))> {
    let held = engine.held().filter(|_| engine.can_put_down_on(at))?;
    Some((held, camera(backend)?.screen_to_world(fb.0, fb.1)))
}

/// The reagents a sleeper gives, with their names.
fn sleeper_stock(engine: &GameEngine) -> Vec<(starstrata::game::medical::Reagent, String)> {
    let defs = engine.defs();
    let stock = &defs.medical.sleeper.reagents;
    stock
        .iter()
        .map(|&r| (r, defs.reagent(r).name.clone()))
        .collect()
}

/// What the player holds in the active hand, if it treats or scans.
fn held_tool(engine: &GameEngine) -> Option<starstrata::render::mouse::HeldTool> {
    use starstrata::game::defs::MedicineKind;
    let player = engine.player()?;
    let hand = engine.active_hand(player)?.slot();
    let row = engine
        .carried_list(player)
        .into_iter()
        .find(|r| r.slot == Some(hand))?;
    let bottle = row
        .medicine
        .as_ref()
        .is_some_and(|m| m.kind == MedicineKind::Bottle);
    let medicine = row.medicine.filter(|m| m.kind != MedicineKind::Bottle);
    let treats = row.food || row.wound_care || medicine.is_some_and(|m| !m.contents.is_empty());
    let hangs = bottle || row.blood.is_some();
    (treats || row.scans || hangs).then(|| starstrata::render::mouse::HeldTool {
        id: row.id,
        name: row.name.clone(),
        treats,
        feeds: row.food,
        scans: row.scans,
        hangs,
    })
}
/// Open the build window for the tile the possessed person faces.
pub(super) fn build_facing(engine: &GameEngine, ui: &mut UiState) {
    let site_menu = faced_site_menu(engine);
    if site_menu.is_empty() {
        ui.say("Nothing to build here");
    } else {
        ui.screens.push(BuildPalette::beside(engine, &site_menu));
    }
}
