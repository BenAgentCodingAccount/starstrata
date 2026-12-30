//! Every window drawn as the game draws it, with no window to draw in: a
//! check that each is whole on the screen with none of its words cut, at
//! the size the game opens at and the smallest it supports.
//!
//! With `STARSTRATA_UI_PICTURES` set to a folder, each is also written
//! there as a PNG, to look over after changing how windows look: as the
//! graphics card draws it, or the CPU where there is none.

use std::io;
use std::path::Path;

use starstrata::game::sector::{BodyId, SiteKind};
use starstrata::game::world::{Position, TileKind};
use starstrata::render::graphics::frame::{draw_frame_cpu, RenderAssets};
use starstrata::render::graphics::framebuffer::FrameBuffer;
use starstrata::render::graphics::gpu::OffscreenGpu;
use starstrata::render::graphics::ui_draw::element_menu_layout;
use starstrata::render::graphics::GraphicsRenderer;
use starstrata::render::graphics_errors::GraphicsError;
use starstrata::render::mouse::{ContextMenu, LookScreen, OrderMenu};
use starstrata::render::snapshot::RenderSnapshot;
use starstrata::render::ui::{Popup, QuantityPrompt, Rect, UiElement};
use starstrata::render::{RenderTarget, StarstrataInput as I};

use super::*;

/// The sizes, and Windows' scaling: filling a 2560 x 1440 screen, as the
/// game opens; filling a 1080p one with everything a quarter larger; small.
const SIZES: [((u32, u32), f32); 3] = [
    ((2560, 1369), 1.0),
    ((1920, 1010), 1.25),
    ((1280, 720), 1.0),
];

/// The possessed person hurt inside and out, a leg gone.
fn wound(s: &mut Shown) {
    use starstrata::game::medical::{Body, Organ, PartDamage};
    let me = s.engine.player().unwrap();
    let def = s.engine.defs().medical.clone();
    let mut body = s.engine.ecs.get_mut::<Body>(me).unwrap();
    let hurt = |brute, burn| PartDamage { brute, burn };
    body.parts[1] = hurt(0, 1200);
    body.parts[2] = hurt(2900, 0);
    body.parts[5] = hurt(400, 0);
    body.bleeding[2] = 45;
    body.blood_lost = 9000;
    body.toxin = 700;
    body.organs[Organ::Heart.index()] = def.organ(Organ::Heart).max_damage * 2 / 5;
    body.sockets.0[Organ::LeftLeg.index()] = None;
    body.refresh(&def);
}

/// Someone with a bionic arm and a lost leg, more parts in stock and
/// operations ordered; their id.
fn patient(s: &mut Shown) -> u64 {
    use starstrata::game::crafting::{make, Ware};
    use starstrata::game::medical::surgery::parts::ware_part;
    use starstrata::game::medical::{Body, MedicalOrder, Organ};
    let person = &s.engine.roster()[0];
    let (id, who) = (person.id, person.who);
    let def = s.engine.defs().medical.clone();
    let mut wares = Vec::new();
    for level in [1, 6, 10] {
        let fill: Vec<Ware> = [146u16, 142, 141].map(Ware::from).into();
        let variant = make(&mut s.engine.ecs, 163, &fill, level);
        wares.push(Ware { item: 163, variant });
    }
    wares.extend([Ware::from(159), Ware::from(156), Ware::from(161)]);
    let at = *s.engine.ecs.get::<Position>(who).unwrap();
    let mut eye = 0;
    for ware in wares {
        let item = starstrata::game::world::Item {
            variant: ware.variant,
            ..s.engine.defs().new_item(ware.item, 1)
        };
        let item = s.engine.spawn_with_id((at, item));
        let id = s.engine.ecs.get::<starstrata::game::world::PersistId>(item);
        eye = id.unwrap().0;
    }
    let (_, arm) = ware_part(&s.engine.ecs, 162u16.into()).unwrap();
    let mut body = s.engine.ecs.get_mut::<Body>(who).unwrap();
    body.take_out(&def, Organ::LeftLeg);
    body.install(&def, Organ::RightArm, arm, 1500);
    s.engine.order_care(id, MedicalOrder::Tend);
    let organ = Organ::LeftEye;
    s.engine
        .order_care(id, MedicalOrder::Install { organ, item: eye });
    s.engine.order_care(id, MedicalOrder::Extract(Organ::Liver));
    id
}

/// Pipes in engineering, seen from the free camera: a pump filling a tank
/// through a valve, more layers beside them.
fn plant(s: &mut Shown) {
    use starstrata::game::world::{Heading, SubfloorKind as K};
    s.free();
    let map = s.engine.tile_map_mut();
    for x in (76..80).chain(81..84) {
        map.lay(x, 94, K::Pipe1).unwrap();
    }
    for x in 74..88 {
        for kind in [K::Pipe2, K::Pipe4, K::Pipe5] {
            map.lay(x, 97, kind).unwrap();
        }
    }
    for y in 94..98 {
        map.lay(78, y, K::Pipe3).unwrap();
        map.lay(82, y, K::Pipe4).unwrap();
    }
    let kinds = [
        (75, TileKind::GasPump),
        (80, TileKind::PipeValve),
        (84, TileKind::GasTank),
    ];
    for (x, kind) in kinds {
        map.set_tile(x, 94, kind).unwrap();
        let faces = if x == 84 { Heading::S } else { Heading::E };
        map.set_heading(x, 94, faces).unwrap();
        map.lay(x, 93, K::Cable).unwrap();
    }
    for _ in 0..300 {
        s.engine.tick();
    }
    glue::start_camera(&mut s.backend, &s.engine);
    let cam = glue::camera(&mut s.backend).unwrap();
    cam.set_zoom(48.0);
    cam.set_position(80.0, 96.0);
}

/// Dress the player in an EVA suit and helmet with a full tank.
fn suit_up(s: &mut Shown) {
    use starstrata::game::equipment::{EquipSlot, Equipment, ItemPlace};
    use starstrata::game::world::{PersistId, PlayerCommand as C};
    let who = s.engine.player().unwrap();
    for (slot, kind) in [
        (EquipSlot::OuterSuit, 27),
        (EquipSlot::Head, 28),
        (EquipSlot::Back, 22),
    ] {
        let item = s.engine.defs().new_item(kind, 1);
        let item = s.engine.spawn_with_id(item);
        let id = |s: &Shown, e| s.engine.ecs.get::<PersistId>(e).unwrap().0;
        let here = s.engine.player_position().unwrap();
        s.engine.ecs.entity_mut(item).insert(here);
        let old = s.engine.ecs.get::<Equipment>(who).unwrap().get(slot);
        let (item, count) = (id(s, item), 1);
        let to = ItemPlace::Slot(slot);
        let off = old.map(|old| C::Drop {
            item: id(s, old),
            count,
        });
        let on = [C::PickUp { item, count }, C::MoveItem { item, count, to }];
        for command in off.into_iter().chain(on) {
            s.engine.enqueue(command);
            s.engine.tick();
        }
    }
}

/// Push the player off the station's hull in a suit, turning for `turns`
/// ticks.
pub(super) fn push_off(s: &mut Shown, turns: usize) {
    use starstrata::game::world::PlayerCommand as C;
    let who = s.engine.player().unwrap();
    suit_up(s);
    let west = starstrata::game::demo_scene::STATION_MIN_X - 1;
    s.engine
        .ecs
        .entity_mut(who)
        .insert(Position::primary(west, 88));
    let steer = C::SteerDrift {
        thrust: 0,
        strafe: 0,
        turn: 1,
    };
    let start = [C::ToggleInternals, C::PushOff { dx: -1, dy: 0 }];
    let arm = [C::ToggleSuitRcs { on: true }];
    let all = start.into_iter().chain(arm);
    for command in all.chain(std::iter::repeat_n(steer, turns)) {
        s.engine.enqueue(command);
        s.engine.tick();
    }
    for _ in 0..12 {
        s.engine.tick();
    }
    glue::settle_camera(&mut s.backend, &s.engine);
}

fn open_visor(s: &mut Shown) {
    let command = s.engine.visor_toggle();
    s.engine.enqueue(command);
    s.engine.tick();
    s.engine.tick();
    glue::settle_camera(&mut s.backend, &s.engine);
}

/// The possessed person in a small bare room built on the free floor of
/// engineering: a morgue tray, an incinerator and an ejection chute before
/// them, all powered, a dead raider at their feet; the window of the
/// `n`th open once `then` was done with it.
fn morgue(s: &mut Shown, n: u16, then: &[starstrata::game::remains::holder::HolderAct]) {
    use starstrata::game::ai::raiders::{spawn_raider, RAIDER_FACTION};
    use starstrata::game::world::{Heading, PlayerCommand, SubfloorKind as K};
    let map = s.engine.tile_map_mut();
    let kinds = [
        TileKind::MorgueDrawers,
        TileKind::Incinerator,
        TileKind::EjectionChute,
        TileKind::MorgueSlab,
    ];
    for (x, kind) in (75..).step_by(2).zip(kinds) {
        map.set_tile(x, 94, kind).unwrap();
        map.set_heading(x, 94, Heading::S).unwrap();
        map.lay(x, 93, K::Cable).unwrap();
    }
    let x = 75 + 2 * n;
    let who = s.engine.player().unwrap();
    let front = Position::primary(x, 95);
    s.engine.ecs.entity_mut(who).insert(front);
    s.engine.tick();
    let at = Position::primary(x, 94);
    for &act in then {
        let dead = spawn_raider(&mut s.engine.ecs, front, RAIDER_FACTION);
        let mut body = s
            .engine
            .ecs
            .get_mut::<starstrata::game::medical::Body>(dead);
        body.as_mut().unwrap().dead = true;
        s.engine.enqueue(PlayerCommand::Holder { at, act });
        s.engine.tick();
    }
    glue::settle_camera(&mut s.backend, &s.engine);
    let screen = super::screens::MachineScreen::open(&s.engine, at);
    s.ui.screens.push(screen.expect("a console"));
}

/// The page of orders for a dead raider in the corridor.
fn dead_orders(s: &mut Shown) {
    use starstrata::game::ai::raiders::{spawn_raider, RAIDER_FACTION};
    s.free();
    let at = Position::primary(90, 90);
    let dead = spawn_raider(&mut s.engine.ecs, at, RAIDER_FACTION);
    let mut body = s
        .engine
        .ecs
        .get_mut::<starstrata::game::medical::Body>(dead);
    body.as_mut().unwrap().dead = true;
    glue::settle_camera(&mut s.backend, &s.engine);
    let selected = s.ui.selection.people(&s.engine);
    let menu = OrderMenu::open(&s.engine, &selected, at, (300, 200), None);
    let mut menu = menu.expect("orders");
    let mut rows = menu.rows().iter();
    let row = rows.position(|r| r.label.contains("The body of"));
    menu.choose(row.expect("a row for them"));
    s.ui.screens.push(menu);
}

/// Open the console of what [`plant`] put at `x`.
fn open_console(s: &mut Shown, x: u16) {
    let at = Position::primary(x, 94);
    let screen = super::screens::MachineScreen::open(&s.engine, at);
    s.ui.screens.push(screen.expect("a console"));
}

/// A sensor, a button and a pump along a run of two signal wires.
fn signal_row(s: &mut Shown) {
    use starstrata::game::world::SubfloorKind;
    let map = s.engine.tile_map_mut();
    for x in 74..81 {
        map.set_tile(x, 94, TileKind::Subfloor).unwrap();
        map.lay(x, 94, SubfloorKind::Wire1).unwrap();
        map.lay(x, 94, SubfloorKind::Wire2).unwrap();
    }
    let kinds = [
        (75, TileKind::SignalSensor),
        (77, TileKind::SignalButton),
        (78, TileKind::LogicBox),
        (79, TileKind::GasPump),
    ];
    for (x, kind) in kinds {
        map.set_tile(x, 94, kind).unwrap();
    }
    map.set_heading(78, 94, starstrata::game::world::Heading::E)
        .unwrap();
    s.free();
    glue::start_camera(&mut s.backend, &s.engine);
    let cam = glue::camera(&mut s.backend).unwrap();
    cam.set_zoom(48.0);
    cam.set_position(80.0, 96.0);
    s.ui.view.subfloor = true;
    for _ in 0..5 {
        s.engine.tick();
    }
}

/// Put `kind` where [`plant`]'s pump is, two pipes ahead of it, and open its
/// console.
fn swap_pump(s: &mut Shown, kind: TileKind) {
    use starstrata::game::world::{Heading, SubfloorKind};
    let map = s.engine.tile_map_mut();
    map.set_tile(75, 94, kind).unwrap();
    map.set_heading(75, 94, Heading::E).unwrap();
    map.lay(76, 94, SubfloorKind::Pipe5).unwrap();
    for _ in 0..50 {
        s.engine.tick();
    }
    open_console(s, 75);
}

/// Put one of the crew in the machine at `at`, badly hurt.
fn lay_down_hurt(engine: &mut GameEngine, at: Position) {
    use starstrata::game::medical::{Body, BodyPart, Lying};
    let player = engine.player();
    let people = engine.people_in_view().into_iter().map(|p| p.who);
    let who = people.filter(|&p| Some(p) != player);
    let who = who.into_iter().find(|&p| engine.can_command(p)).unwrap();
    engine.ecs.entity_mut(who).insert((at, Lying));
    let mut body = engine.ecs.get_mut::<Body>(who).unwrap();
    body.parts[BodyPart::Chest.index()].brute = 3800;
    body.parts[BodyPart::LeftArm.index()].burn = 1700;
}

/// A graphics renderer that draws into memory.
pub(super) struct Offscreen {
    assets: RenderAssets,
    camera: Camera,
    size: (u32, u32),
}

impl Offscreen {
    /// `snapshot` drawn by `gpu` if there is one, a few seconds after it
    /// came up: RGBA bytes.
    fn picture(&mut self, snapshot: &RenderSnapshot, gpu: Option<&mut OffscreenGpu>) -> Vec<u8> {
        let Some(gpu) = gpu else {
            let (w, h) = self.camera.viewport();
            let mut fb = FrameBuffer::new(w, h).unwrap();
            draw_frame_cpu(&mut self.assets, snapshot, &self.camera, &mut fb).unwrap();
            return fb.as_bytes().to_vec();
        };
        gpu.mark_assets_changed();
        let mut at = |seconds| {
            gpu.set_time(seconds);
            gpu.render(&mut self.assets, snapshot, &self.camera)
                .unwrap()
        };
        at(0.0);
        at(4.0)
    }
}

impl GraphicsRenderer for Offscreen {
    fn draw(&mut self, _: &RenderSnapshot) -> Result<(), GraphicsError> {
        Ok(())
    }

    fn resize(&mut self, width: u32, height: u32) -> Result<(), GraphicsError> {
        self.size = (width, height);
        Ok(())
    }

    fn width(&self) -> u32 {
        self.camera.viewport().0
    }

    fn height(&self) -> u32 {
        self.camera.viewport().1
    }

    fn set_ui_scale(&mut self, scale: f32) {
        self.camera.set_screen(self.size, scale);
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn camera_mut(&mut self) -> &mut Camera {
        &mut self.camera
    }

    fn assets_mut(&mut self) -> &mut RenderAssets {
        &mut self.assets
    }

    fn assets(&self) -> &RenderAssets {
        &self.assets
    }
}

impl RenderTarget for Offscreen {
    fn draw_snapshot(&mut self, _: &RenderSnapshot) -> io::Result<()> {
        Ok(())
    }

    fn resize(&mut self, width: u32, height: u32) -> io::Result<()> {
        self.size = (width, height);
        Ok(())
    }

    fn width(&self) -> u32 {
        self.camera.viewport().0
    }

    fn height(&self) -> u32 {
        self.camera.viewport().1
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// The game in a window of its own.
pub(super) struct Shown {
    pub engine: GameEngine,
    pub backend: RenderBackend,
    pub handler: WinitInputHandler,
    pub ui: UiState,
    _dir: tempfile::TempDir,
}

impl Shown {
    /// Fill the activity log with a fight and some work.
    fn fill_log(&mut self) {
        use starstrata::game::activity::{ActivityLog, Entry, Tone, Topic};
        let lines = [
            (Topic::Construction, Tone::Plain, "Ravi Falk (Engineer) built a Wall on Station"),
            (Topic::Other, Tone::Plain, "Ines Hale (Quartermaster) hauled 20 Steel Sheet to storage on Station"),
            (Topic::Combat, Tone::Plain, "Ravi Falk (Engineer) missed Edith Dorn (Raider) with a Taser: the shot hit a Wall, which has 82 integrity left"),
            (Topic::Combat, Tone::Bad, "Edith Dorn (Raider) hit Ravi Falk (Engineer) in the left arm with a Pistol, aiming at Ines Hale (Quartermaster): 12.5 brute damage, now gashed (Armour Vest stopped 7.5)"),
            (Topic::Combat, Tone::Warning, "Ravi Falk (Engineer) is bleeding from the left arm"),
            (Topic::Combat, Tone::Bad, "Edith Dorn (Raider) collapsed unconscious, in critical condition from their wounds"),
            (Topic::Construction, Tone::Bad, "A Window on Station was destroyed"),
            (Topic::Other, Tone::Good, "Ines Hale (Quartermaster) treated Ravi Falk (Engineer) on the left arm with a Gauze"),
            (Topic::Skills, Tone::Good, "Ravi Falk (Engineer) got better at Construction: level 2 → 3"),
        ];
        let at = self.engine.view_grid().id;
        let mut log = self.engine.ecs.resource_mut::<ActivityLog>();
        for i in 0..60 {
            let (topic, tone, text) = lines[i % lines.len()];
            log.entries.push_back(Entry {
                tick: 40 * i as u64,
                topic,
                tone,
                text: text.to_string(),
                at: Some(Position::new(at, 12, 9, 0)),
            });
            log.written += 1;
        }
    }

    /// The demo as it starts, someone possessed; without `sprites` only the
    /// font is loaded.
    pub fn new(size: (u32, u32), sprites: bool) -> Self {
        Self::scaled(size, 1.0, sprites)
    }

    /// [`Self::new`] on a monitor Windows scales by `windows`.
    pub fn scaled((w, h): (u32, u32), windows: f32, sprites: bool) -> Self {
        let mut engine = GameEngine::new_demo_scene();
        engine.tick();
        let offscreen = Offscreen {
            assets: RenderAssets::new(),
            camera: Camera::new(w, h),
            size: (w, h),
        };
        let mut backend = RenderBackend::new(Box::new(offscreen));
        if sprites {
            glue::load_graphics_assets(&mut backend, engine.defs());
        } else {
            let font = include_bytes!("../../../assets/fonts/default.ttf");
            let renderer = glue::graphics_renderer(&mut backend).unwrap();
            renderer.assets_mut().load_font(font).unwrap();
            for (face, path, _) in starstrata::render::graphics::frame::FACE_FONTS {
                let bytes = starstrata::assets::embedded_bytes(Path::new(path)).unwrap();
                renderer.assets_mut().load_face(face, &bytes).unwrap();
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let mut ui = UiState {
            options_path: dir.path().join("starstrata.toml"),
            windows_scale: windows,
            ..UiState::default()
        };
        ui_scale::follow((w, h), windows, &mut backend, &mut ui);
        ui_scale::start_zoom(&mut backend, &ui);
        glue::start_camera(&mut backend, &engine);
        Self {
            engine,
            backend,
            handler: WinitInputHandler {
                window_size: (w, h),
                ..Default::default()
            },
            ui,
            _dir: dir,
        }
    }

    /// Everyone selected in the free camera, all that is owned counted.
    pub fn free(&mut self) {
        self.engine.release_player();
        self.ui.resources.prefs.count_owned = true;
        let people = self.engine.people_in_view();
        let ours = people.iter().filter(|p| self.engine.can_command(p.who));
        for person in ours.collect::<Vec<_>>() {
            self.ui.selection.click(Some(person.id), true);
        }
    }

    fn shuttle_helm(&self) -> Position {
        use starstrata::game::{demo_scene::SHUTTLE_HELM, grid::GridId};
        Position::new(GridId(1), SHUTTLE_HELM.0, SHUTTLE_HELM.1, 0)
    }

    /// Wait for whoever was sent to the helm to get there.
    fn fly_from_afar(&mut self) {
        for _ in 0..6000 {
            self.engine.tick();
            if self.engine.flies_from_afar() {
                return;
            }
        }
    }

    /// Click the steel in the resource readout.
    fn find_steel(&mut self) {
        let (backend, ui) = (&mut self.backend, &mut self.ui);
        super::resource_panel::jump_to(4, &mut self.engine, backend, ui);
    }

    /// The open crew panel turned to its Health page.
    fn open_health(&mut self) {
        let on = self.find("Health");
        self.click(on, false);
    }

    /// A ship being built west of the station: its hull closed, with a helm,
    /// a second airlock and an engine, and the next plans on it.
    fn ship_hull(&mut self) {
        use starstrata::game::construction::{SiteAction, Structure as B};
        use starstrata::game::world::{Heading, TileKind as T};
        self.free();
        let at = Position::primary(61, 90);
        self.engine
            .place_line(at, at, SiteAction::Build(B::ShipFrame), None, &[]);
        let begun = |g: &&starstrata::game::Grid| g.unfinished;
        while self.engine.grids().iter().find(begun).is_none() {
            self.engine.tick();
        }
        let ship = self.engine.grids().iter().find(begun).unwrap().id;
        let link = self.engine.grids().docks.parent_link(ship).unwrap();
        let (x, y) = link.child.tile;
        let grid = self.engine.grids_mut().get_mut(ship).unwrap();
        let map = &mut grid.level_mut(0).unwrap().tile_map;
        for (c, r) in (x - 8..=x).flat_map(|c| (y - 3..=y + 3).map(move |r| (c, r))) {
            let edge = c == x - 8 || c == x || r == y - 3 || r == y + 3;
            if (c, r) != (x, y) {
                map.set_subfloor(c, r, true).unwrap();
                let kind = if edge { T::Wall } else { T::Floor };
                map.set_tile(c, r, kind).unwrap();
            }
        }
        map.set_tile(x - 8, y, T::Airlock).unwrap();
        map.set_tile(x - 7, y - 2, T::Helm).unwrap();
        map.set_tile(x - 5, y + 4, T::Engine).unwrap();
        map.set_heading(x - 5, y + 4, Heading::S).unwrap();
        self.engine.tick();
        assert!(self.engine.look_at_grid(ship));
        let next = [(x - 3, B::Bunk), (x - 2, B::Storage), (x - 1, B::Table)];
        for (c, what) in next {
            let at = Position::new(ship, c, y - 2, 0);
            let planned = self
                .engine
                .place_line(at, at, SiteAction::Build(what), None, &[]);
            assert_eq!(planned, 1);
        }
        glue::start_camera(&mut self.backend, &self.engine);
        let cam = glue::camera(&mut self.backend).unwrap();
        cam.set_zoom(44.0);
        cam.set_position(f32::from(x) - 3.0, f32::from(y) + 1.0);
    }

    /// At the helm of the shuttle in space, its mining module two tiles off
    /// a wall of rock and half through the first of it.
    fn mine(&mut self) {
        use starstrata::game::world::{Heading, Piloting, TileKind};
        use starstrata::game::{demo_scene::SHUTTLE_HELM as HELM, GridId, GridTransform};
        let ship = GridId(1);
        let grids = self.engine.grids_mut();
        starstrata::game::dock::undock(grids, ship, |_| false).unwrap();
        let shuttle = grids.get_mut(ship).unwrap();
        shuttle.sector = starstrata::game::sector::SectorId::ASTEROID_BELT;
        shuttle.mining_on = true;
        shuttle.auto_mine = true;
        shuttle.transform = GridTransform::at_tile(900, 900, 0);
        shuttle.previous_transform = shuttle.transform;
        let map = &mut shuttle.level_mut(0).unwrap().tile_map;
        // In place of those on its nose, for the power.
        for x in [3, 11] {
            map.set_tile(x, 1, TileKind::Space).unwrap();
        }
        map.set_tile(13, 4, TileKind::MiningModule).unwrap();
        map.set_heading(13, 4, Heading::E).unwrap();
        let defs = &starstrata::game::defs::Defs::builtin().sectors.asteroids;
        let rocks = starstrata::game::sector::belt::asteroid_belt(defs, 5, 4);
        for ((rock, _), at) in rocks.into_iter().zip([(915, 895), (893, 878), (917, 917)]) {
            let id = grids.spawn_grid(rock, GridTransform::at_tile(at.0, at.1, 0), true);
            grids.get_mut(id).unwrap().sector = starstrata::game::sector::SectorId::ASTEROID_BELT;
        }
        let player = self.engine.player().unwrap();
        self.engine.ecs.entity_mut(player).insert((
            Position::new(ship, HELM.0, HELM.1 + 1, 0),
            Heading::N,
            Piloting::new(ship, 0, HELM),
        ));
        for _ in 0..30 {
            self.engine.tick();
        }
        glue::start_camera(&mut self.backend, &self.engine);
    }

    /// At the shuttle's helm, on its way to the home planet.
    fn under_way(&mut self) {
        use starstrata::game::world::PlayerCommand::Transit;
        self.mine();
        self.know_the_map();
        let ship = starstrata::game::GridId(1);
        let grids = self.engine.grids_mut();
        grids.get_mut(ship).unwrap().transform.y -= 400 << 16;
        let mut sites = self.engine.sector_map().sites.iter();
        let orbit = |s: &&starstrata::game::sector::SectorSite| {
            s.kind == SiteKind::Orbit && s.by == BodyId::HOME_PLANET
        };
        let to = sites.find(orbit).unwrap().id;
        self.engine.enqueue(Transit { to });
        for _ in 0..500 {
            self.engine.tick();
        }
        glue::start_camera(&mut self.backend, &self.engine);
    }

    /// The system map looking at `body`, or at the first giant.
    fn system_map(&mut self, body: Option<BodyId>) {
        use starstrata::game::sector::BodyKind;
        self.free();
        self.know_the_map();
        let bodies = &self.engine.sector_map().bodies;
        let giant = || bodies.iter().position(|b| b.kind == BodyKind::Giant);
        let body = body.unwrap_or_else(|| BodyId(giant().unwrap() as u16));
        let mut map = super::system_map::SystemMapScreen::open(&self.engine, false);
        map.look_at(body, &self.engine, &self.backend);
        self.ui.screens.push(map);
    }

    /// The map by the station's moon with a ping aimed up and to the right.
    fn aim_ping(&mut self) {
        self.free();
        self.know_the_map();
        let mut map = super::system_map::SystemMapScreen::open(&self.engine, false);
        map.look_at(BodyId::HOME_MOON, &self.engine, &self.backend);
        map.aim_toward((700, 200), &self.engine, &mut self.backend);
        self.ui.screens.push(map);
    }

    /// Of the sites of the system map every other one resolved, the others
    /// known by kind or as blips.
    fn know_the_map(&mut self) {
        use starstrata::game::sector::IntelLevel;
        let mut map = self.engine.sector_map_mut();
        for (i, site) in map.sites.iter_mut().enumerate().skip(2) {
            if site.kind == SiteKind::Orbit {
                continue;
            }
            match i % 4 {
                1 => (site.intel, site.scan_progress) = (IntelLevel::Blip, 340),
                3 => (site.intel, site.scan_progress) = (IntelLevel::RoughType, 710),
                _ => site.resolve(),
            }
        }
    }

    pub fn send(&mut self, inputs: &[I]) {
        self.handler.inputs.extend_from_slice(inputs);
        route_inputs(
            &mut self.engine,
            &mut self.backend,
            &mut self.handler,
            &mut self.ui,
        );
    }

    /// Open the console at tile `at`, set up by `with`, from the open floor
    /// below it.
    fn console(&mut self, (x, y): (u16, u16), with: fn(&mut GameEngine, Position)) {
        use starstrata::game::world::Heading;
        let at = Position::primary(x, y);
        let player = self.engine.player().unwrap();
        let front = Position::primary(x, y + 1);
        let mut person = self.engine.ecs.entity_mut(player);
        person.insert((front, Heading::N));
        for _ in 0..3 {
            self.engine.tick();
        }
        with(&mut self.engine, at);
        assert!(selection::open_console(&self.engine, at, &mut self.ui));
    }

    /// A `kind` where the station's fabricator stands, set up by `with`,
    /// its console open.
    fn machine(&mut self, kind: TileKind, with: fn(&mut GameEngine, Position)) {
        let (x, y) = starstrata::game::demo_scene::STATION_FABRICATOR;
        let at = Position::primary(x, y);
        let level = self.engine.grids_mut().get_mut(at.grid).unwrap();
        let level = level.level_mut(at.z).unwrap();
        level.tile_map.set_tile(x, y, kind).unwrap();
        self.console((x, y), with);
    }

    /// The window's pixel at the UI's pixel `at`: what the mouse is in.
    fn in_window(&mut self, (x, y): (i32, i32)) -> (i32, i32) {
        let scale = glue::camera(&mut self.backend).unwrap().scale();
        let to = |v: i32| (v as f32 * scale) as i32;
        (to(x), to(y))
    }

    /// Put the mouse at the UI's pixel `at`.
    pub fn point(&mut self, at: (i32, i32)) {
        let (x, y) = self.in_window(at);
        self.handler.cursor = Some((f64::from(x), f64::from(y)));
        self.handler.cursor_moved = true;
        menu_mouse::hover(
            &self.engine,
            &mut self.backend,
            &mut self.handler,
            &mut self.ui,
        );
    }

    /// Click on the UI's pixel `at`.
    pub fn click(&mut self, at: (i32, i32), right: bool) {
        let (x, y) = self.in_window(at);
        self.send(&[if right {
            I::MouseRight { x, y }
        } else {
            I::MouseLeft { x, y }
        }]);
    }

    /// The pixel in the middle of the view-grid tile `at`.
    pub fn on(&mut self, at: Position) -> (i32, i32) {
        let cam = glue::camera(&mut self.backend).unwrap();
        let (x, y) = cam.world_to_screen(f32::from(at.x) + 0.5, f32::from(at.y) + 0.5);
        (x as i32, y as i32)
    }

    /// Send a raid of four against the station, to get aboard by `mode`.
    fn raid(&mut self, mode: starstrata::game::raid::EntryMode) {
        use starstrata::game::raid::{launch_by, Aim};
        starstrata::game::schedule::with_grids(&mut self.engine.ecs, |world, grids| {
            let who = (None, Aim::Kill, 4);
            launch_by(world, grids, starstrata::game::GridId::PRIMARY, who, mode)
        });
    }

    /// A raider down beside the player: where.
    fn fallen_raider(&mut self) -> Position {
        use starstrata::game::ai::raiders::{spawn_raider, RAIDER_FACTION};
        let at = self.engine.player_position().unwrap();
        let at = at.with_xy(at.x + 1, at.y);
        let who = spawn_raider(&mut self.engine.ecs, at, RAIDER_FACTION);
        let mut body = self
            .engine
            .ecs
            .get_mut::<starstrata::game::medical::Body>(who);
        body.as_mut().unwrap().dead = true;
        self.engine.tick();
        at
    }

    /// Pick the open menu's row with `text` by the keys.
    fn pick_row(&mut self, text: &str) {
        let drawn = self.compose().ui;
        let row = drawn.iter().rev().find_map(|e| match e {
            UiElement::Menu { rows, .. } => rows.iter().position(|r| r.contains(text)),
            _ => None,
        });
        let row = row.unwrap_or_else(|| panic!("{text} is a row"));
        let mut keys = vec![I::Down; row];
        keys.push(I::Confirm);
        self.send(&keys);
    }

    /// Where the words `text` were last drawn.
    pub fn find(&mut self, text: &str) -> (i32, i32) {
        let drawn = self.compose().ui;
        let on = drawn.iter().rev().find_map(|e| match e {
            UiElement::Label { rect, text: t, .. } if t == text => Some(rect.centre()),
            _ => None,
        });
        on.unwrap_or_else(|| panic!("{text} is drawn"))
    }

    pub fn compose(&mut self) -> RenderSnapshot {
        // Scenes change the world as they like.
        self.ui.world.forget();
        frame::compose_frame(
            &mut self.engine,
            &mut self.backend,
            &self.handler,
            &mut self.ui,
            0,
        )
    }

    /// What of `drawn` is off the screen, and which words were cut.
    fn faults(&mut self, drawn: &[UiElement]) -> Vec<String> {
        let win = (self.backend.width(), self.backend.height());
        let renderer = glue::graphics_renderer(&mut self.backend).unwrap();
        let font = renderer.assets().font.as_ref().unwrap();
        let whole = |r: Rect| {
            r.x >= 0 && r.y >= 0 && r.right() <= win.0 as i32 && r.bottom() <= win.1 as i32
        };
        let mut out = Vec::new();
        for element in drawn {
            match element {
                UiElement::Frame { rect, .. } if !whole(*rect) => out.push(format!("{rect:?}")),
                UiElement::Shape(shape) if !whole(shape.rect) => out.push(format!("{shape:?}")),
                UiElement::Label {
                    rect,
                    face,
                    size,
                    text,
                    ..
                } => {
                    let wide = font.measure_in(*face, text, *size as f32 / 100.0).0;
                    if wide > rect.w || !whole(*rect) {
                        out.push(format!("{text:?}: {wide} in {}", rect.w));
                    }
                }
                UiElement::Menu { title, .. } => {
                    let layout = element_menu_layout(font, element, win).unwrap();
                    if !whole(layout.panel) {
                        out.push(format!("{title}: {:?}", layout.panel));
                    }
                }
                _ => {}
            }
        }
        out
    }
}

type Scene = (&'static str, fn(&mut Shown));

/// The build window, for planning, on the category `name`.
fn build_tab(s: &mut Shown, name: &str) {
    s.free();
    s.send(&[I::Build]);
    let on = s.find(name);
    s.click(on, false);
}

/// The window about a new item of kind `kind`, lying at the player's feet.
fn item_window(s: &mut Shown, kind: u16) {
    let at = s.engine.player_position().unwrap();
    let item = s.engine.defs().new_item(kind, 1);
    let item = s.engine.spawn_with_id((at, item));
    let id = s.engine.persist_id(item).unwrap();
    let screen = super::screens::ItemScreen::open(&s.engine, id, None);
    s.ui.screens.open(screen);
}

/// The station's fabricator's window at `recipe`, with `queued` queued.
fn fabricate(s: &mut Shown, recipe: u16, queued: &[u16]) {
    let (x, y) = starstrata::game::demo_scene::STATION_FABRICATOR;
    let at = Position::primary(x, y);
    for (&queued, runs) in queued.iter().zip([4, 12, 1, 3, 2, 6, 1]) {
        s.engine.queue_fabrication(at, queued, runs);
    }
    for _ in 0..30 {
        s.engine.tick();
    }
    show_made(s, at, recipe);
}

fn show_made(s: &mut Shown, at: Position, recipe: u16) {
    let last = &s.ui.last_made;
    let mut screen = super::screens::FabricatorScreen::open(&s.engine, at, last).unwrap();
    screen.show(recipe, &s.engine, last);
    screen.reveal(&s.engine);
    s.ui.screens.open(Some(screen));
}

/// A rifle, with components to choose from and a queue.
fn fabricator_weapons(s: &mut Shown) {
    // Chassis and arms of several materials to choose from.
    let near = Position::primary(80, 90);
    let parts = [
        (146, &[4][..], 3),
        (146, &[99], 1),
        (146, &[150], 2),
        (142, &[4, 148], 2),
        (142, &[99, 148], 1),
        (143, &[154, 148], 1),
    ];
    for (kind, of, count) in parts {
        let made = made_part(&mut s.engine, (kind, of));
        let made = (made.item, made.variant);
        starstrata::game::equipment::stock::pile_up_made(&mut s.engine.ecs, near, made, count);
    }
    fabricate(s, 82, &[1, 2, 10, 74, 60]);
}

/// The question what to build `action` of, with some of every metal and
/// several emitters and scanners about, and the mouse at `mouse`.
fn ask_materials(
    s: &mut Shown,
    action: starstrata::game::construction::SiteAction,
    long: u16,
    mouse: (i32, i32),
) {
    use super::screens::{LastBuilt, MaterialScreen, Purpose};
    use starstrata::game::equipment::stock;
    s.free();
    let at = Position::primary(80, 90);
    for (metal, count) in [(99, 12), (148, 30), (150, 2), (152, 8)] {
        stock::put_down(&mut s.engine.ecs, at, metal, count);
    }
    let parts: [(u16, &[u16]); 4] = [
        (144, &[101, 148]),
        (144, &[148, 148]),
        (143, &[101, 148]),
        (140, &[148, 94]),
    ];
    for part in parts {
        let made = made_part(&mut s.engine, part);
        stock::pile_up_made(&mut s.engine.ecs, at, (made.item, made.variant), 2);
    }
    let to = Position::primary(80 + long, 90);
    let purpose = Purpose::Plan { to, turned: None };
    let place = Some((300.0, 200.0));
    let last = LastBuilt::default();
    let screen = MaterialScreen::open(&s.engine, (at, action), purpose, &last, place);
    s.ui.screens
        .push(screen.expect("there is something to choose"));
    s.point(mouse);
}

/// A row of walls of every metal: steel, copper, titanium, aluminium,
/// tungsten and alloy.
fn metal_walls(s: &mut Shown) {
    use starstrata::game::building::{Layer, MadeOf};
    use starstrata::game::world::TileKind;
    let at = s.engine.player_position().unwrap();
    s.free();
    for (i, metal) in (0..).zip([4u16, 148, 99, 150, 152, 100]) {
        let made = MadeOf::new(s.engine.defs(), &Default::default(), [(4, metal.into())]);
        let map = s.engine.tile_map_mut();
        for x in 0..2 {
            let x = at.x + i * 2 + x - 6;
            map.set_tile(x, at.y - 2, TileKind::Wall).unwrap();
            map.set_made((x, at.y - 2, Layer::Top), made.clone())
                .unwrap();
        }
    }
}

/// A `kind` made of `of`, one for each slot, by a master.
fn made_part(
    engine: &mut GameEngine,
    (kind, of): (u16, &[u16]),
) -> starstrata::game::crafting::Ware {
    use starstrata::game::crafting::{make, Ware};
    let from: Vec<Ware> = of.iter().map(|&item| item.into()).collect();
    Ware {
        item: kind,
        variant: make(&mut engine.ecs, kind, &from, 10),
    }
}

/// The possessed gets a [`made_part`].
fn hand_part(engine: &mut GameEngine, part: (u16, &[u16])) -> u64 {
    let made = made_part(engine, part);
    let mut item = engine.defs().new_item(made.item, 1);
    item.variant = made.variant;
    let at = engine.player_position().unwrap();
    let item = engine.spawn_with_id((at, item));
    engine.persist_id(item).unwrap()
}

/// A refinery in the open with a poor manipulator in it, which the player
/// put there.
fn refinery_with_a_part(s: &mut Shown) -> Position {
    use starstrata::game::world::{Heading, PlayerCommand};
    let at = Position::primary(90, 99);
    let map = &mut s.engine.base_level_mut().tile_map;
    map.set_tile(at.x, at.y, TileKind::Refinery).unwrap();
    let player = s.engine.player().unwrap();
    let beside = (Position::primary(at.x, at.y + 1), Heading::N);
    s.engine.ecs.entity_mut(player).insert(beside);
    let item = hand_part(&mut s.engine, (142, &[4, 148]));
    let count = 1;
    for command in [
        PlayerCommand::PickUp { item, count },
        PlayerCommand::Fit { item },
    ] {
        s.engine.enqueue(command);
        s.engine.tick();
    }
    assert!(s.engine.parts_view(at).unwrap().does().is_some(), "fitted");
    at
}

/// Several things go wrong at once.
fn trouble(s: &mut Shown) {
    s.compose();
    use bevy_ecs::entity::Entity;
    use starstrata::game::medical::{Body, BodyPart};
    use starstrata::game::power::fuel::{fuel_of, ReactorFuel};
    use starstrata::game::world::Decoration;
    // One hurt, one down; the fuel almost gone.
    let ids: Vec<u64> = s.engine.roster().iter().map(|r| r.id).collect();
    for (id, brute, knocked) in [(ids[1], 5500, 0), (ids[2], 0, 900)] {
        let who = s.engine.body_by_id(id).unwrap();
        let mut body = s.engine.ecs.get_mut::<Body>(who).unwrap();
        body.parts[BodyPart::Chest.index()].brute = brute;
        body.knocked_ticks = knocked;
    }
    let mut objects = s.engine.ecs.query::<(Entity, &Decoration)>();
    let all: Vec<Entity> = objects.iter(&s.engine.ecs).map(|(e, _)| e).collect();
    for e in all {
        if fuel_of(&s.engine.ecs, e).is_some() {
            s.engine.ecs.entity_mut(e).insert(ReactorFuel(900));
        }
    }
    for _ in 0..10 {
        s.engine.tick();
    }
}

/// The station's decorations round `at` from as near as `zoom`, after a
/// minute.
fn decorated(s: &mut Shown, at: (f32, f32), zoom: f32) {
    s.free();
    for _ in 0..600 {
        s.engine.tick();
    }
    s.compose();
    let cam = glue::camera(&mut s.backend).unwrap();
    cam.set_position(at.0, at.1);
    cam.set_zoom(zoom);
}

/// The screen over `(x, y)` opened large, `ticks` on.
fn wall_screen(s: &mut Shown, (x, y): (u16, u16), ticks: usize) {
    s.free();
    for _ in 0..ticks {
        s.engine.tick();
    }
    let at = starstrata::game::world::Position::primary(x, y);
    let screen = super::screens::WallScreen::open(&s.engine, at).unwrap();
    s.ui.screens.push(screen);
}

/// `stencil` in hand over the corridor's floor, with some words typed.
fn stencil(s: &mut Shown, stencil: super::build_mode::Stencil) {
    use super::build_mode::BuildTool;
    decorated(s, (90.0, 91.0), 90.0);
    s.ui.build.words = "LOADING BAY 2".into();
    let blue = starstrata::game::defs::PaintColorId(12);
    s.ui.build.take(BuildTool::Stencil(stencil, blue));
    s.point((640, 380));
}

/// [`trouble`], seen by the free camera.
fn alerts(s: &mut Shown) {
    s.free();
    trouble(s);
}

/// Every window, and how to come to it.
const SCENES: [Scene; 182] = [
    // What a new game opens on.
    ("new-game", |s| {
        s.engine = GameEngine::new_game(starstrata::game::Defs::builtin().clone(), 1);
        s.engine.tick();
    }),
    ("screen-graph", |s| wall_screen(s, (83, 89), 9000)),
    ("screen-graph-zoomed", |s| {
        wall_screen(s, (83, 89), 9000);
        s.point((500, 400));
        s.send(&[I::Up, I::Up, I::Up, I::Left, I::Left]);
    }),
    ("screen-power", |s| wall_screen(s, (79, 93), 600)),
    ("screen-picture", |s| wall_screen(s, (87, 87), 10)),
    ("paint-words", |s| {
        stencil(s, super::build_mode::Stencil::Words { large: false });
    }),
    ("paint-emblem", |s| {
        let id = starstrata::game::defs::EmblemId(1);
        stencil(s, super::build_mode::Stencil::Emblem(id));
    }),
    ("paint-type", |s| {
        s.free();
        let words = super::build_mode::Stencil::Words { large: false };
        let blue = starstrata::game::defs::PaintColorId(12);
        let tool = super::build_mode::BuildTool::Stencil(words, blue);
        let screen = super::screens::WordsScreen::new(tool, "LOADING BAY 2");
        s.ui.screens.push(screen);
    }),
    ("build-decorations", |s| {
        let screen = super::build_palette::BuildPalette::showing(&s.engine, "Potted plant");
        s.ui.screens.push(screen);
    }),
    ("build-paint", |s| {
        let screen = super::build_palette::BuildPalette::showing(&s.engine, "Large words");
        s.ui.screens.push(screen);
    }),
    // What decorates the station: the corridor's screens and signs, the
    // command room, from near, and the medbay's emblem on its floor.
    ("decor-corridor", |s| decorated(s, (87.0, 90.0), 60.0)),
    ("decor-command", |s| decorated(s, (68.0, 97.0), 96.0)),
    ("decor-screen", |s| decorated(s, (83.5, 88.7), 400.0)),
    ("decor-stores", |s| decorated(s, (108.0, 96.0), 70.0)),
    ("decor-docks", |s| decorated(s, (124.0, 90.0), 70.0)),
    ("build-signs", |s| {
        let screen = super::build_palette::BuildPalette::showing(&s.engine, "Holo screen");
        s.ui.screens.push(screen);
    }),
    ("decor-medbay", |s| decorated(s, (101.0, 83.0), 80.0)),
    // Micrometeoroids seen on their way: the alert, and the log.
    ("meteoroids-coming", |s| {
        s.free();
        s.engine.debug_meteoroids();
        for _ in 0..20 {
            s.engine.tick();
        }
        s.compose();
    }),
    // One of them hitting a wall in view.
    ("meteoroid-hits", |s| {
        s.free();
        s.engine.debug_meteoroids();
        s.engine.tick();
        let at = s.engine.alerts().iter().map(|a| a.at).next().unwrap();
        s.engine.look_at_place(at);
        for _ in 0..200 {
            s.engine.tick();
        }
        s.compose();
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_position(f32::from(at.x) + 0.5, f32::from(at.y) + 0.5);
    }),
    // Two charges on a wall, one of them about to go off.
    ("breaching-charge", |s| {
        use starstrata::game::breach::ArmedCharge;
        use starstrata::game::world::{Position, TileKind};
        s.free();
        let at = |x, y| Position::primary(x, y);
        for x in 74..80 {
            let map = s.engine.tile_map_mut();
            map.set_tile(x, 90, TileKind::Wall).unwrap();
        }
        for (x, left) in [(76, 40), (78, 8)] {
            let armed = ArmedCharge {
                item: 167,
                push: (0, -1),
                left,
            };
            starstrata::game::spawn_with_id(&mut s.engine.ecs, (at(x, 90), armed));
        }
        s.compose();
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_position(77.5, 90.5);
    }),
    ("flying-off", |s| {
        use starstrata::game::ai::raiders::{spawn_raider, RAIDER_FACTION};
        use starstrata::game::remains::flung::Flung;
        s.free();
        let tile = starstrata::game::TRANSFORM_UNITS_PER_TILE;
        let sector = s.engine.view_grid().sector;
        // Out in the open, west of the hull, one further on than the other.
        for (x, flown) in [(59, 25), (54, 330)] {
            let at = Position::primary(76, 90);
            let who = spawn_raider(&mut s.engine.ecs, at, RAIDER_FACTION);
            let flung = Flung {
                sector,
                x: x * tile,
                y: 90 * tile,
                vx: -tile,
                vy: 0,
                angle: 9000,
                spin: 100,
                flown,
                of: 625,
            };
            let mut who = s.engine.ecs.entity_mut(who);
            who.remove::<Position>().insert(flung);
        }
        s.engine.tick();
        glue::start_camera(&mut s.backend, &s.engine);
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_position(58.0, 90.0);
    }),
    ("morgue-tray", |s| {
        use starstrata::game::remains::holder::HolderAct as Act;
        morgue(s, 0, &[Act::Open(0), Act::Shut, Act::Open(2)]);
    }),
    ("incinerator", |s| {
        use starstrata::game::remains::holder::HolderAct as Act;
        morgue(s, 1, &[Act::Load, Act::Run]);
    }),
    ("ejection-chute", |s| {
        use starstrata::game::remains::holder::HolderAct as Act;
        morgue(s, 2, &[Act::Load]);
    }),
    ("dead-orders", dead_orders),
    ("morgue-level", |s| {
        s.engine.release_player();
        assert!(s.engine.look_at_next_level(false));
        glue::start_camera(&mut s.backend, &s.engine);
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_position(104.0, 83.0);
    }),
    ("morgue-inside", |s| {
        let who = s.engine.player().unwrap();
        let at = Position::new(starstrata::game::GridId::PRIMARY, 101, 84, -1);
        s.engine.ecs.entity_mut(who).insert(at);
        for _ in 0..3 {
            s.engine.tick();
        }
        glue::settle_camera(&mut s.backend, &s.engine);
    }),
    ("possessed", |_| {}),
    ("free", |s| s.free()),
    ("alerts", alerts),
    ("alerts-pointed", |s| {
        alerts(s);
        let edge = s.backend.width() as i32 - 60;
        s.point((edge, 120));
    }),
    ("alerts-possessed", |s| {
        trouble(s);
    }),
    // The arrow to a fire, and one down the ladder.
    ("arrow", |s| {
        trouble(s);
        let kind = s.engine.alert_log().open[0].kind;
        let target = super::pointer::Target::Alert(kind);
        super::pointer::show(target, &mut s.engine, &mut s.backend, &mut s.ui);
    }),
    ("arrow-level", |s| {
        let at = s.engine.player_position().unwrap();
        let below = Position::new(at.grid, 74, 100, at.z - 1);
        let target = super::pointer::Target::Place(below);
        super::pointer::show(target, &mut s.engine, &mut s.backend, &mut s.ui);
    }),
    // A stack found by a click on its line of the readout.
    ("found", |s| {
        s.free();
        s.compose();
        s.find_steel();
    }),
    ("alerts-window", |s| {
        alerts(s);
        let screen = super::alerts_panel::AlertsScreen::open(&s.engine, &s.ui);
        s.ui.screens.push(screen);
    }),
    ("alarm", |s| {
        s.free();
        s.engine.set_alarm(true);
        for _ in 0..250 {
            s.engine.tick();
        }
        s.engine.debug_spawn_raiders();
        for _ in 0..40 {
            s.engine.tick();
        }
    }),
    ("raid", |s| {
        s.free();
        s.raid(starstrata::game::raid::EntryMode::Dock);
        for _ in 0..215 {
            s.engine.tick();
        }
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_zoom(32.0);
        cam.set_position(60.0, 90.0);
    }),
    // Raiders in suits on their way over from their craft.
    ("raid-suits", |s| {
        use starstrata::game::spacewalk::drift::Drifting;
        use starstrata::game::world::PersistId;
        s.free();
        s.raid(starstrata::game::raid::EntryMode::EvaBoard);
        let mut out = s.engine.ecs.query::<(&PersistId, &Drifting)>();
        while out.iter(&s.engine.ecs).count() < 3 {
            s.engine.tick();
        }
        let all: Vec<_> = out.iter(&s.engine.ecs).map(|(_, b)| (b.x, b.y)).collect();
        let tiles = |v: i64| (v / all.len() as i64) as f32 / 65536.0;
        let (x, y) = all.iter().fold((0, 0), |(x, y), b| (x + b.0, y + b.1));
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_zoom(40.0);
        cam.set_position(tiles(x), tiles(y));
    }),
    // A trader docked, seen from the free camera.
    ("trader", |s| {
        s.free();
        s.engine.debug_trader();
        while !s.engine.trader_docked() {
            s.engine.tick();
        }
        let at = starstrata::game::trade::trader(&s.engine.ecs)
            .unwrap()
            .link
            .parent;
        glue::look_at(at.position(), &mut s.engine, &mut s.backend);
    }),
    // The trade window, a deal half made up.
    ("trade", |s| {
        use starstrata::render::input::FreeKey;
        s.free();
        s.engine.debug_trader();
        while !s.engine.trader_docked() {
            s.engine.tick();
        }
        s.send(&[I::Free(FreeKey::Trade)]);
        assert!(s.ui.screens.any_open(), "J opens it");
        s.send(&[I::Back]);
        let deal = [(4, -20), (5, 40), (6, -3)];
        let screen = super::screens::TradeScreen::open(&s.engine).unwrap();
        s.ui.screens.push(screen.with(&deal));
    }),
    // A ship being built: its hull closed, and what it still needs.
    ("ship", |s| {
        s.ship_hull();
    }),
    ("ship-window", |s| {
        s.ship_hull();
        s.ui.screens.push(super::screens::ShipScreen::default());
    }),
    // A lifeboat, its people waiting to be found.
    ("beacon", |s| {
        use starstrata::game::sector::SiteKind;
        s.free();
        let sites = &s.engine.sector_map().sites;
        let calls = sites.iter().find(|s| s.kind == SiteKind::DistressBeacon);
        let to = calls.unwrap().id;
        s.engine.debug_make_place(to);
        for _ in 0..5 {
            s.engine.tick();
        }
        let id = s.engine.grids().in_sector(to).next().unwrap().id;
        s.engine.look_at_grid(id);
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_zoom(48.0);
        cam.set_position(5.0, 3.0);
    }),
    // An outpost as it is found, the raiders at their posts.
    ("outpost-held", |s| {
        use starstrata::game::sector::SiteKind;
        s.free();
        let sites = &s.engine.sector_map().sites;
        let held = sites.iter().find(|s| s.kind == SiteKind::HostileOutpost);
        let to = held.unwrap().id;
        s.engine.debug_make_place(to);
        for _ in 0..5 {
            s.engine.tick();
        }
        let id = s.engine.grids().in_sector(to).next().unwrap().id;
        s.engine.look_at_grid(id);
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_zoom(40.0);
        cam.set_position(8.0, 6.0);
    }),
    // Crew in suits building on the station's hull, unasked.
    ("work-outside", |s| {
        use starstrata::game::construction::{SiteAction, Structure};
        use starstrata::game::world::{Position, WorkingOn};
        s.free();
        let floor = SiteAction::Build(Structure::Subfloor);
        for x in [60, 61] {
            let (a, b) = (Position::primary(x, 92), Position::primary(x, 95));
            assert!(s.engine.place_line(a, b, floor, None, &[]) > 0);
        }
        let builds = |e: &starstrata::game::GameEngine| {
            let mut at_work = e.ecs.iter_entities().filter(|e| e.contains::<WorkingOn>());
            at_work.any(|w| w.get::<Position>().is_some_and(|p| p.x < 61 && p.y > 92))
        };
        while !builds(&s.engine) {
            s.engine.tick();
        }
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_zoom(48.0);
        cam.set_position(64.0, 92.0);
    }),
    // Off the station's west side, its up still the screen's.
    ("adrift", |s| push_off(s, 0)),
    // Turned with the suit's thrusters.
    ("adrift-turned", |s| push_off(s, 5)),
    // In a suit indoors, and holding on outside.
    ("suit-inside", |s| {
        suit_up(s);
        glue::settle_camera(&mut s.backend, &s.engine);
    }),
    // Its visor open: in good air, and adrift.
    ("suit-visor-open", |s| {
        suit_up(s);
        open_visor(s);
    }),
    ("adrift-visor-open", |s| {
        push_off(s, 5);
        open_visor(s);
    }),
    ("suit-hull", |s| {
        let who = s.engine.player().unwrap();
        suit_up(s);
        let west = starstrata::game::demo_scene::STATION_MIN_X - 1;
        let at = Position::primary(west, 88);
        s.engine.ecs.entity_mut(who).insert(at);
        s.engine.tick();
        glue::settle_camera(&mut s.backend, &s.engine);
    }),
    // Robbers after what is worth most.
    ("robbers", |s| {
        s.free();
        s.engine.debug_raid_ship();
        for _ in 0..330 {
            s.engine.tick();
        }
    }),
    ("fire", |s| {
        s.engine.debug_start_fire();
        for _ in 0..20 {
            s.engine.tick();
        }
    }),
    // Flying, turned: only its hull hides the stars, which stay put.
    ("ship-flying", |s| {
        use starstrata::game::grid::{GridId, GridTransform};
        let ship = GridId(1);
        let grids = s.engine.grids_mut();
        starstrata::game::dock::undock(grids, ship, |_| false).unwrap();
        let grid = grids.get_mut(ship).unwrap();
        grid.transform = GridTransform::at_tile(130, 80, 0x0E39);
        grid.previous_transform = grid.transform;
        s.engine.tick();
        s.engine.release_player();
        s.engine.look_at_grid(ship);
        s.compose();
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_position(7.5, 9.5);
    }),
    ("mining", |s| s.mine()),
    // A while in, with some rock marked and more pointed at.
    ("mining-marked", |s| {
        s.mine();
        for _ in 0..500 {
            s.engine.tick();
        }
        let rock = s.engine.grids().iter().map(|g| g.id).max().unwrap();
        let rock = starstrata::game::GridId(rock.0 - 2);
        for (x, y) in [(5, 8), (6, 8), (6, 9), (7, 9), (5, 5)] {
            let at = Position::new(rock, x, y, 0);
            s.engine.enqueue(s.engine.mark_toggle(at));
            s.engine.tick();
        }
        for _ in 0..75 {
            s.engine.tick();
        }
        s.send(&[I::ZoomOut; 9]);
        s.point((1000, 412));
    }),
    ("helm", |s| {
        use starstrata::game::world::PlayerCommand::Helm;
        s.mine();
        // Backing off to the left as it turns.
        s.engine.enqueue(Helm {
            forward: -1,
            strafe: -1,
            turn: 1,
        });
        s.engine.tick();
        glue::start_camera(&mut s.backend, &s.engine);
    }),
    // Three rocks about, two of them too near to jump.
    ("helm-held", |s| {
        use starstrata::game::world::{TileKind, TileMap};
        use starstrata::game::{sector::SectorId, GridTransform};
        s.mine();
        for (x, y, name) in [(870, 890, "Asteroid 4"), (890, 960, "Asteroid 7")] {
            let rock = TileMap::filled(12, 9, TileKind::AsteroidRock);
            let grids = s.engine.grids_mut();
            let id = grids.spawn_grid(rock, GridTransform::at_tile(x, y, 0), true);
            let rock = grids.get_mut(id).unwrap();
            rock.sector = SectorId::ASTEROID_BELT;
            rock.name = name.to_string();
        }
        s.engine.tick();
        glue::start_camera(&mut s.backend, &s.engine);
    }),
    // A helm clicked in the free camera, and the ship then flown from afar.
    ("helm-window", |s| {
        use super::flying;
        s.free();
        let at = s.shuttle_helm();
        flying::take(at, &[], &mut s.engine, &mut s.ui);
        s.fly_from_afar();
        flying::hand_back(&mut s.engine, &mut s.ui);
        s.engine.tick();
        glue::look_at(at, &mut s.engine, &mut s.backend);
        selection::open_console(&s.engine, at, &mut s.ui);
    }),
    ("flown", |s| {
        s.free();
        let at = s.shuttle_helm();
        super::flying::take(at, &[], &mut s.engine, &mut s.ui);
        s.fly_from_afar();
        glue::settle_camera(&mut s.backend, &s.engine);
    }),
    ("system-map", |s| {
        s.free();
        s.know_the_map();
        s.send(&[I::ItemMenu]);
    }),
    // Out from the station's moon: its planet, the whole system, and a
    // giant with its moons.
    ("system-map-planet", |s| {
        s.system_map(Some(BodyId::HOME_PLANET));
    }),
    ("system-map-whole", |s| {
        s.system_map(Some(BodyId::SUN));
    }),
    ("system-map-giant", |s| {
        s.system_map(None);
    }),
    // A ping being aimed, from the station's moon.
    ("system-map-aim", |s| {
        s.aim_ping();
    }),
    ("under-way", |s| {
        s.under_way();
        s.send(&[]);
    }),
    ("system-map-trip", |s| {
        s.under_way();
        s.send(&[I::ItemMenu]);
    }),
    ("system-map-helm", |s| {
        s.mine();
        s.know_the_map();
        s.send(&[I::ItemMenu]);
    }),
    ("fabricator", |s| {
        use starstrata::game::demo_scene::STATION_FABRICATOR as AT;
        use starstrata::game::world::{Heading, Position};
        let at = Position::primary(AT.0, AT.1);
        let front = at.with_xy(AT.0, AT.1 + 1);
        let player = s.engine.player().unwrap();
        let mut person = s.engine.ecs.entity_mut(player);
        person.insert((front, Heading::N));
        s.engine.queue_fabrication(at, 1, 99);
        s.engine.queue_fabrication(at, 2, 6);
        s.engine.keep_fabricated(at, 2, 200);
        for _ in 0..12 {
            s.engine.tick();
        }
        s.send(&[I::Interact]);
        assert!(s.ui.screens.any_open(), "E opens it");
    }),
    // Engineering's cables with every floor seen through, two more layers
    // laid across them.
    ("subfloor", |s| {
        use starstrata::game::world::SubfloorKind as K;
        s.free();
        let map = s.engine.tile_map_mut();
        for d in 0..14 {
            map.lay(73 + d, 96, K::Cable2).unwrap();
            map.lay(73 + d, 97, K::Cable3).unwrap();
        }
        for y in 93..100 {
            map.lay(79, y, K::Cable2).unwrap();
            map.lay(82, y, K::Cable3).unwrap();
        }

        glue::start_camera(&mut s.backend, &s.engine);
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_zoom(48.0);
        cam.set_position(80.0, 96.0);
        s.ui.view.subfloor = true;
        let at = Position::primary(79, 96);
        s.engine.tick();
        let screen = super::screens::UnderFloorScreen::open(&s.engine, at, true);
        s.ui.screens.push(screen.expect("two cables cross there"));
    }),
    // A pump, a valve and a tank on pipes, over the pump's window.
    ("pipes", |s| {
        plant(s);
        s.ui.view.subfloor = true;
    }),
    ("gas-pump", |s| {
        plant(s);
        open_console(s, 75);
    }),
    ("hungry", |s| {
        let player = s.engine.player().unwrap();
        let mut body = s
            .engine
            .ecs
            .get_mut::<starstrata::game::medical::Body>(player);
        body.as_mut().unwrap().hunger = 1600;
        s.engine.tick();
    }),
    ("tray", |s| {
        for _ in 0..100 {
            s.engine.tick();
        }
        s.console((66, 83), |_, _| {});
    }),
    ("ice-melter", |s| {
        for _ in 0..200 {
            s.engine.tick();
        }
        s.console((90, 99), |_, _| {});
    }),
    ("gas-tank", |s| {
        plant(s);
        open_console(s, 84);
    }),
    ("signal-sensor", |s| {
        signal_row(s);
        open_console(s, 75);
    }),
    ("signal-button", |s| {
        signal_row(s);
        open_console(s, 77);
    }),
    ("logic-box", |s| {
        signal_row(s);
        open_console(s, 78);
    }),
    ("wire-rule", |s| {
        signal_row(s);
        let at = Position::primary(79, 94);
        let screen = super::screens::MachineScreen::open_rule(&s.engine, at);
        s.ui.screens.open(screen);
    }),
    ("gas-filter", |s| {
        plant(s);
        swap_pump(s, TileKind::GasFilter);
    }),
    ("air-supply", |s| {
        plant(s);
        swap_pump(s, TileKind::AirSupply);
    }),
    // A line of cable being laid through a room, under its floor.
    ("build-cable", |s| {
        use starstrata::game::construction::SiteAction;
        use starstrata::game::world::SubfloorKind;
        s.free();
        glue::start_camera(&mut s.backend, &s.engine);
        let cable = SiteAction::Lay(SubfloorKind::Cable2);
        let (from, to) = (Position::primary(74, 93), Position::primary(74, 99));
        assert_eq!(s.engine.place_line(from, to, cable, None, &[]), 7);
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_zoom(48.0);
        cam.set_position(80.0, 96.0);
        s.ui.build.take(super::build_mode::BuildTool::Place(cable));
    }),
    ("build-under-floor", |s| {
        s.free();
        s.send(&[I::Build, I::Down, I::Down]);
    }),
    ("plan-reactor", |s| {
        use super::build_mode::BuildTool;
        use starstrata::game::construction::SiteAction;
        let reactor = SiteAction::BuildObject(1);
        let at = s.engine.player_position().unwrap();
        s.engine.release_player();
        let planned = s.engine.place_line(at, at, reactor, None, &[]);
        assert_eq!(planned, 1, "room for one in the corridor");
        s.ui.build.take(BuildTool::Place(reactor));
    }),
    ("stove-meals", |s| {
        use starstrata::game::demo_scene::STATION_STOVE as AT;
        show_made(s, Position::primary(AT.0, AT.1), 110);
    }),
    ("fabricator-medicines", |s| {
        use starstrata::game::demo_scene::STATION_FABRICATOR as AT;
        use starstrata::game::world::{Heading, Position};
        let front = Position::primary(AT.0, AT.1 + 1);
        let player = s.engine.player().unwrap();
        let mut person = s.engine.ecs.entity_mut(player);
        person.insert((front, Heading::N));
        s.send(&[I::Interact]);
        assert!(s.ui.screens.any_open(), "E opens it");
        let search = s.find("Search");
        s.click(search, false);
        s.send(&"pill".chars().map(I::TextChar).collect::<Vec<_>>());
        s.send(&[I::Confirm, I::Down]);
    }),
    ("fabricator-components", |s| {
        fabricate(s, 72, &[]);
    }),
    ("fabricator-weapons", fabricator_weapons),
    ("reactor", |s| {
        s.console(starstrata::game::demo_scene::STATION_REACTOR, |_, _| {});
    }),
    ("reactor-low", |s| {
        use starstrata::game::power::{fault::ReactorFault, fuel::ReactorFuel};
        s.console(
            starstrata::game::demo_scene::STATION_REACTOR,
            |engine, at| {
                let object = starstrata::game::objects::object_at(&engine.ecs, at);
                let mut object = engine.ecs.entity_mut(object.unwrap().entity);
                object.insert((ReactorFuel(900), ReactorFault));
            },
        );
    }),
    ("battery", |s| s.machine(TileKind::Battery, |_, _| {})),
    ("machine-parts", |s| {
        use starstrata::game::world::PlayerCommand;
        s.machine(TileKind::Refinery, |engine, _| {
            for part in [(142, &[99, 148][..]), (140, &[148, 117])] {
                let item = hand_part(engine, part);
                let count = 1;
                engine.enqueue(PlayerCommand::PickUp { item, count });
                engine.tick();
                engine.enqueue(PlayerCommand::Fit { item });
                engine.tick();
            }
        });
    }),
    ("change-parts", |s| {
        let at = refinery_with_a_part(s);
        for part in [(142, &[99, 148][..]), (140, &[148, 117]), (145, &[117, 4])] {
            hand_part(&mut s.engine, part);
        }
        s.free();
        let on = s.on(at);
        s.click(on, true);
        s.pick_row("Change its parts...");
    }),
    ("make-a-part", |s| {
        let at = refinery_with_a_part(s);
        s.free();
        let on = s.on(at);
        s.click(on, true);
        s.pick_row("Change its parts...");
        let row = s.find("make");
        s.click(row, false);
    }),
    ("refinery", |s| {
        s.machine(TileKind::Refinery, |engine, at| {
            let level = engine.grids_mut().get_mut(at.grid).unwrap();
            let level = level.level_mut(at.z).unwrap();
            let load = starstrata::game::refining::Refining {
                ore: 105,
                variant: None,
                count: 6,
                done: 9000,
            };
            level.refining.insert(at.xy(), load);
        });
    }),
    ("oxygen-generator", |s| {
        s.machine(TileKind::OxygenGenerator, |_, _| {});
    }),
    ("sleeper", |s| s.machine(TileKind::Sleeper, lay_down_hurt)),
    ("body-scanner", |s| {
        s.machine(TileKind::BodyScanner, lay_down_hurt);
    }),
    ("possessed-build", |s| {
        let player = s.engine.player().unwrap();
        let on = Position::primary(80, 90);
        s.engine.ecs.entity_mut(player).insert(on);
        s.engine.tick();
        s.send(&[I::Build]);
        assert!(s.ui.screens.any_open(), "there is floor ahead");
    }),
    ("free-tooltip", |s| {
        s.free();
        let on = s.find("Medical items");
        s.point(on);
    }),
    // How much there is of each grade of a metal.
    ("free-grades", |s| {
        use starstrata::game::crafting::grade::graded;
        s.free();
        let at = Position::primary(111, 95);
        for (grade, count) in [(2, 6), (7, 14), (9, 3)] {
            let mut item = s.engine.defs().new_item(148, count);
            item.variant = graded(&mut s.engine.ecs, 148, grade);
            s.engine.spawn_with_id((at, item));
        }
        let on = s.find("Copper Sheet");
        s.point(on);
    }),
    ("resources-menu", |s| {
        s.free();
        s.ui.resources.menu.open = true;
        let medical = starstrata::game::view::ResourceGroup::Medical;
        s.ui.resources.menu.expanded = Some(medical);
        let on = s.find("Fuel and batteries  ▼");
        s.point(on);
    }),
    ("build-walls", |s| build_tab(s, "Structure")),
    ("build-power", |s| build_tab(s, "Power & Light")),
    ("build-air", |s| build_tab(s, "Air & Water")),
    ("build-production", |s| build_tab(s, "Production")),
    ("build-furniture", |s| build_tab(s, "Living")),
    ("build-medical", |s| build_tab(s, "Medical")),
    ("build-hull", |s| build_tab(s, "Ship & Defence")),
    ("build-signals", |s| build_tab(s, "Signals")),
    ("build-search", |s| {
        build_tab(s, "Structure");
        let on = s.find("Search");
        s.click(on, false);
        s.send(&"air".chars().map(I::TextChar).collect::<Vec<_>>());
    }),
    ("build-orders", |s| {
        s.free();
        s.send(&[I::Build, I::Left, I::Down]);
    }),
    // A wall in the window, its shapes to choose from.
    ("build-shapes", |s| {
        s.free();
        s.send(&[I::Build, I::Rest]);
        s.send(&[I::Right, I::Right, I::Rest]);
        s.send(&[I::Reload, I::Rest]);
    }),
    ("build-paint", |s| {
        s.free();
        s.ui.build.color = Some(starstrata::game::defs::PaintColorId(5));
        s.send(&[I::Build, I::Left, I::Left]);
    }),
    // A painted corner of the shuttle, and a border about to go on.
    ("build-painting", |s| {
        use starstrata::game::defs::{PaintColorId as Color, PaintPatternId as Pattern};
        use starstrata::game::{engine::Brush, world::Heading, GridId};
        s.free();
        let ship = GridId(1);
        s.engine.look_at_grid(ship);
        glue::start_camera(&mut s.backend, &s.engine);
        let at = |x, y| Position::new(ship, x, y, 0);
        let floor = Brush::Floor(Color(11));
        s.engine.paint_rect(at(2, 2), at(5, 5), floor, Heading::N);
        let brush = Brush::Marking(Pattern(6), Color(8));
        s.engine.paint_rect(at(6, 2), at(6, 6), brush, Heading::E);
        s.ui.build.take(super::build_mode::BuildTool::Paint(brush));
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_zoom(40.0);
        cam.set_position(7.0, 6.0);
        let (x, y) = cam.world_to_screen(4.5, 4.5);
        s.point((x as i32, y as i32));
        s.send(&[I::Rest]);
    }),
    // The shuttle under way, its engines burning.
    ("flight", |s| {
        s.mine();
        s.engine
            .enqueue(starstrata::game::world::PlayerCommand::LeaveHelm);
        s.engine.tick();
        s.free();
        let ship = starstrata::game::GridId(1);
        s.engine.look_at_grid(ship);
        let grid = s.engine.grids_mut().get_mut(ship).unwrap();
        grid.velocity.y = -20_000;
        glue::start_camera(&mut s.backend, &s.engine);
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_zoom(40.0);
        cam.set_position(8.0, 13.0);
    }),
    ("build-tool", |s| {
        s.free();
        s.send(&[I::Build, I::Confirm, I::CycleAtmosOverlay]);
    }),
    // Furniture planned every way, and a module on the docked shuttle.
    ("build-turned", |s| {
        use starstrata::game::construction::{SiteAction, Structure as B};
        use starstrata::game::{world::Heading, GridId};
        s.free();
        let ship = GridId(1);
        s.engine.look_at_grid(ship);
        glue::start_camera(&mut s.backend, &s.engine);
        let kinds = [B::Machine, B::Storage, B::Bunk, B::Table, B::Lamp];
        for (x, kind) in (3..).zip(kinds) {
            for (y, way) in (2..).zip(Heading::ALL) {
                let at = Position::new(ship, x, y, 0);
                s.engine
                    .place_line(at, at, SiteAction::Build(kind), Some(way), &[]);
            }
        }
        let module = Position::new(ship, 13, 5, 0);
        let action = SiteAction::Build(B::MiningModule);
        s.engine.place_line(module, module, action, None, &[]);
        s.ui.build =
            super::build_mode::BuildMode::with(super::build_mode::BuildTool::Place(action));
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_zoom(40.0);
        cam.set_position(9.0, 7.0);
        let (x, y) = cam.world_to_screen(13.5, 3.5);
        s.point((x as i32, y as i32));
        s.send(&[I::Rest]);
    }),
    // The station's own slanted and rounded corners.
    ("shapes-station", |s| {
        s.free();
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_zoom(26.0);
        cam.set_position(74.0, 88.0);
    }),
    // A wall dragged out at a slant, a plan of another shape beside it.
    ("shapes-drag", |s| {
        use super::build_mode::{BuildMode, BuildTool};
        use starstrata::game::construction::{SiteAction, Structure};
        use starstrata::game::world::{ShapeForm, TileShape};
        s.free();
        let wall = SiteAction::Build(Structure::Wall);
        let defs = s.engine.defs().clone();
        let at = |x, y| Position::primary(x, y);
        for (x, form) in (78..).step_by(2).zip(ShapeForm::ALL) {
            let shape = TileShape::new(form, 0, false);
            let what = wall.in_shape(&defs, Some(shape));
            s.engine.place_line(at(x, 90), at(x, 90), what, None, &[]);
        }
        let window = SiteAction::Build(Structure::Window);
        s.engine
            .place_line(at(76, 103), at(81, 100), window, None, &[]);
        s.ui.build = BuildMode::with(BuildTool::Place(wall));
        s.ui.build.press_at(at(76, 98));
        s.handler.left_down = true;
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_zoom(48.0);
        cam.set_position(82.0, 96.0);
        let (x, y) = cam.world_to_screen(80.5, 94.5);
        s.point((x as i32, y as i32));
    }),
    // A slanted wall in hand, turned, its shapes under the badge.
    ("shapes-tool", |s| {
        use super::build_mode::{BuildMode, BuildTool};
        use starstrata::game::construction::{SiteAction, Structure};
        s.free();
        s.ui.build = BuildMode::with(BuildTool::Place(SiteAction::Build(Structure::Wall)));
        s.send(&[I::Reload, I::Rest]);
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_zoom(48.0);
        cam.set_position(82.0, 96.0);
        let (x, y) = cam.world_to_screen(80.5, 94.5);
        s.point((x as i32, y as i32));
    }),
    ("build-blocked", |s| {
        use starstrata::game::construction::{SiteAction, Structure};
        s.free();
        s.engine.look_at_grid(starstrata::game::GridId(1));
        glue::start_camera(&mut s.backend, &s.engine);
        let action = SiteAction::Build(Structure::Machine);
        s.ui.build =
            super::build_mode::BuildMode::with(super::build_mode::BuildTool::Place(action));
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_zoom(40.0);
        cam.set_position(9.0, 7.0);
        let (x, y) = cam.world_to_screen(6.5, 5.5);
        s.point((x as i32, y as i32));
    }),
    ("orders", |s| {
        s.free();
        let at = s.engine.people_in_view()[0].middle;
        let tile = |v: i64| v as f32 / starstrata::game::grid::TRANSFORM_UNITS_PER_TILE as f32;
        let cam = glue::camera(&mut s.backend).unwrap();
        let (x, y) = cam.world_to_screen(tile(at.0), tile(at.1));
        s.click((x as i32, y as i32), true);
    }),
    ("escape", |s| s.send(&[I::Back])),
    ("escape-help", |s| {
        s.send(&[I::Back, I::Down, I::Down, I::Down, I::Confirm])
    }),
    ("escape-settings", |s| {
        s.send(&[I::Back, I::Up, I::Up, I::Confirm])
    }),
    ("escape-exit", |s| s.send(&[I::Back, I::Up, I::Confirm])),
    ("escape-save", |s| {
        s.send(&[I::Back, I::Down, I::Confirm]);
        s.send(&['m', 'a', 'r', 's'].map(I::TextChar));
    }),
    ("escape-load", |s| {
        let saves = (0..40).map(|i| format!("Station {i}")).collect();
        let settings = s.ui.settings;
        let menu =
            starstrata::render::ui::EscapeMenu::open_load(settings, vec![], saves, "".into());
        s.ui.screens.push(menu);
    }),
    ("dead", |s| {
        s.ui.screens
            .push(starstrata::render::ui::DeathScreen::default())
    }),
    ("debug-menu", |s| {
        s.send(&[I::ToggleDebugMenu]);
        s.ui.view.path_debug = true;
        let on = s.find("Crew paths");
        s.point(on);
    }),
    ("machines", |s| {
        let (x, y) = starstrata::game::demo_scene::STATION_FABRICATOR;
        for (recipe, runs) in [(1, 4), (10, 2)] {
            let at = Position::primary(x, y);
            s.engine.queue_fabrication(at, recipe, runs);
        }
        for _ in 0..200 {
            s.engine.tick();
        }
        s.send(&[I::ToggleProduction]);
        s.point((500, 300));
    }),
    ("machines-free", |s| {
        s.free();
        s.send(&[I::ToggleProduction]);
    }),
    ("skills", |s| {
        s.free();
        s.send(&[I::ToggleSkills]);
        let shown = s.ui.selection.ids()[0];
        let who = s.engine.body_by_id(shown).unwrap();
        let traits = starstrata::game::traits::Traits(vec![
            starstrata::game::defs::Trait::Brave,
            starstrata::game::defs::Trait::Gloomy,
        ]);
        s.engine.ecs.entity_mut(who).insert(traits);
        let learnt = starstrata::game::skills::Practice {
            xp: [350, 40, 0, 499, 20],
            grew: [Some(s.engine.tick_count()), None, None, None, None],
        };
        s.engine.ecs.entity_mut(who).insert(learnt);
    }),
    // What someone possessed can tell of their own wounds, and the numbers an
    // analyzer gives, which the command view always has.
    ("health-felt", |s| {
        wound(s);
        s.send(&[I::ToggleSkills]);
        s.open_health();
    }),
    ("health-scan", |s| {
        wound(s);
        let id = s.engine.player_id().unwrap();
        s.ui.skills.show_scan(id);
    }),
    ("health-command", |s| {
        wound(s);
        s.free();
        s.send(&[I::ToggleSkills]);
        s.open_health();
    }),
    // A body with a bionic arm, a lost leg and orders waiting.
    ("surgery", |s| {
        s.free();
        let id = patient(s);
        s.ui.skills.show_surgery(id);
    }),
    // What there is to put in for the lost leg.
    ("surgery-parts", |s| {
        s.free();
        let id = patient(s);
        s.ui.skills.show_surgery(id);
        let on = s.find("Put in");
        s.click(on, false);
    }),
    // What is on someone's mind, from the mood on their chip.
    ("mood", |s| {
        use starstrata::game::mood::{everyone_remembers, Cause, Mood};
        for _ in 0..10 {
            s.engine.tick();
        }
        s.free();
        let crew = s.engine.roster();
        for cause in [Cause::CrewmateDied, Cause::Raided, Cause::FineMeal] {
            everyone_remembers(&mut s.engine.ecs, cause, None);
        }
        for (person, level) in crew.iter().zip([2200, 7800]) {
            s.engine.ecs.get_mut::<Mood>(person.who).unwrap().level = level;
        }
        s.ui.selection.click(Some(crew[0].id), false);
        s.ui.skills.show_mood();
    }),
    // One broken down, one near it: their marks, alerts and the page.
    ("breakdown", |s| {
        use starstrata::game::mood::{breakdown, Mood};
        for _ in 0..10 {
            s.engine.tick();
        }
        s.free();
        let crew = s.engine.roster();
        let refuse = breakdown::BreakKind::Refuse;
        breakdown::break_down(&mut s.engine.ecs, crew[0].who, refuse);
        s.engine.ecs.get_mut::<Mood>(crew[0].who).unwrap().level = 900;
        let mut near = s.engine.ecs.get_mut::<Mood>(crew[1].who).unwrap();
        (near.level, near.low) = (1200, 30);
        s.ui.selection.click(Some(crew[0].id), false);
        s.ui.skills.show_mood();
    }),
    // Everyone's hours, from the clock.
    ("schedule", |s| {
        s.free();
        starstrata::game::clock::give_schedules(&mut s.engine.ecs);
        let first = s.engine.roster()[0].id;
        s.engine
            .set_hour(first, 12, starstrata::game::clock::Slot::Free);
        s.ui.skills.toggle_schedule();
    }),
    // The night shift's sleepers, and how rested one of them is.
    ("asleep", |s| {
        s.free();
        starstrata::game::clock::give_schedules(&mut s.engine.ecs);
        for _ in 0..600 {
            s.engine.tick();
        }
        let crew = s.engine.roster();
        let abed = |r: &&starstrata::game::view::RosterEntry| {
            s.engine.rest_of(r.who).is_some_and(|rest| rest.asleep)
        };
        let id = crew.iter().find(abed).expect("someone sleeps").id;
        s.ui.selection.click(Some(id), false);
        s.ui.skills.show_mood();
    }),
    // One asleep in a bunk each way round.
    ("beds", |s| {
        use starstrata::game::medical::Lying;
        use starstrata::game::world::Heading;
        let me = s.engine.player_position().unwrap();
        s.free();
        let crew: Vec<_> = s.engine.roster().iter().map(|r| r.who).take(4).collect();
        for (i, (who, heading)) in crew.into_iter().zip(Heading::ALL).enumerate() {
            let at = me.with_xy(me.x - 3 + 2 * i as u16, me.y);
            let map = s.engine.tile_map_mut();
            map.set_tile(at.x, at.y, TileKind::Bunk).unwrap();
            map.set_heading(at.x, at.y, heading).unwrap();
            s.engine.ecs.entity_mut(who).insert((at, Lying));
        }
        s.ui.world.forget();
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_position(f32::from(me.x) + 0.5, f32::from(me.y) + 0.5);
    }),
    // The day shift's evening off, in the lounge.
    ("lounge", |s| {
        s.free();
        starstrata::game::clock::give_schedules(&mut s.engine.ecs);
        s.engine
            .ecs
            .resource_mut::<starstrata::game::schedule::TickCount>()
            .0 = 11 * 600;
        for _ in 0..500 {
            s.engine.tick();
        }
        let crew = s.engine.roster();
        let plays = |r: &&starstrata::game::view::RosterEntry| {
            s.engine.fun_of(r.who).is_some_and(|f| f.doing.is_some())
        };
        let one = crew.iter().find(plays).expect("someone has fun");
        let at = *s
            .engine
            .ecs
            .get::<starstrata::game::world::Position>(one.who)
            .unwrap();
        while s.engine.view_z() < at.z {
            assert!(s.engine.look_at_next_level(true));
        }
        glue::start_camera(&mut s.backend, &s.engine);
        let cam = glue::camera(&mut s.backend).unwrap();
        cam.set_position(f32::from(at.x) + 2.0, f32::from(at.y) + 1.0);
        s.ui.selection.click(Some(one.id), false);
        s.ui.skills.show_mood();
    }),
    ("bunk-menu", |s| {
        s.free();
        starstrata::game::clock::give_schedules(&mut s.engine.ecs);
        for _ in 0..100 {
            s.engine.tick();
        }
        let who = s.engine.roster()[0].who;
        let rest = s.engine.ecs.get::<starstrata::game::sleep::Rest>(who);
        let at = rest.and_then(|r| r.bunk).expect("they have a bunk");
        let menu = starstrata::render::mouse::OrderMenu::open(&s.engine, &[], at, (400, 200), None);
        s.ui.screens.push(menu.expect("a bunk can be given away"));
    }),
    ("mood-possessed", |s| {
        for _ in 0..10 {
            s.engine.tick();
        }
        s.ui.skills.show_mood();
    }),
    ("log", |s| {
        s.free();
        s.fill_log();
        s.send(&[I::ToggleActivityLog]);
    }),
    ("log-closed", |s| {
        s.free();
        s.fill_log();
    }),
    ("log-search", |s| {
        s.free();
        s.fill_log();
        s.send(&[I::ToggleActivityLog]);
        s.compose();
        let on = s.find("Combat");
        s.click(on, false);
        let on = s.find("Search");
        s.click(on, false);
        s.send(&['v', 'e', 's', 't'].map(I::TextChar));
        s.point((900, 400));
    }),
    ("log-possessed", |s| {
        s.engine
            .enqueue(starstrata::game::world::PlayerCommand::DebugHurt {
                kind: starstrata::game::medical::DamageKind::Brute,
                part: Some(starstrata::game::medical::BodyPart::LeftArm),
                amount: 4000,
            });
        s.engine.tick();
        s.fill_log();
        s.send(&[I::ToggleActivityLog]);
    }),
    ("inventory", |s| {
        s.send(&[I::ToggleSkills, I::ToggleInventory]);
        let boxes = s.engine.ground_items();
        if let Some(item) = boxes.first() {
            s.ui.inventory.open_container(item.id);
        }
    }),
    ("inventory-menu", |s| {
        s.send(&[I::ToggleInventory]);
        let on = s.find("Jumpsuit");
        s.click((on.0, on.1 + 24), true);
    }),
    ("inventory-prompt", |s| {
        s.send(&[I::ToggleInventory]);
        let prompt = QuantityPrompt::new("Drop how many Steel Sheet?", 20);
        s.ui.inventory.screen.popup = Some(Popup::Prompt { item: 1, prompt });
    }),
    ("context-menu", |s| {
        let at = s.engine.player_position().unwrap();
        let on = s.on(at);
        s.click(on, true);
    }),
    // The window about an item: a gun, armour beside what is worn, food,
    // medicine and what everything is made of.
    ("fabricator-tip", |s| {
        fabricator_weapons(s);
        s.point((430, 216));
    }),
    ("fabricator-tip-gun", |s| {
        fabricator_weapons(s);
        s.point((1050, 77));
    }),
    ("item-kind", |s| {
        let screen = super::screens::ItemScreen::of_kind(&s.engine, 146);
        s.ui.screens.push(screen);
    }),
    ("build-turret", |s| {
        let screen = super::build_palette::BuildPalette::showing(&s.engine, "Laser turret");
        s.ui.screens.push(screen);
    }),
    ("build-materials", |s| {
        use starstrata::game::construction::{SiteAction, Structure};
        ask_materials(s, SiteAction::Build(Structure::Wall), 19, (560, 500));
    }),
    ("build-components", |s| {
        use starstrata::game::construction::{SiteAction, Structure};
        ask_materials(s, SiteAction::Build(Structure::LaserTurret), 0, (560, 560));
    }),
    ("metal-walls", metal_walls),
    ("item-made-gun", |s| {
        use starstrata::game::crafting::make;
        let parts: [(u16, &[u16]); 3] = [(146, &[99]), (142, &[99, 148]), (143, &[101, 148])];
        let parts = parts.map(|part| made_part(&mut s.engine, part));
        let mut gun = s.engine.defs().new_item(106, 1);
        gun.variant = make(&mut s.engine.ecs, 106, &parts, 8);
        let at = s.engine.player_position().unwrap();
        let gun = s.engine.spawn_with_id((at, gun));
        let id = s.engine.persist_id(gun).unwrap();
        let screen = super::screens::ItemScreen::open(&s.engine, id, None);
        s.ui.screens.open(screen);
    }),
    ("item-gun", |s| {
        item_window(s, 85);
    }),
    // Beside the pistol in hand.
    ("item-beside", |s| {
        use starstrata::game::world::PlayerCommand;
        let at = s.engine.player_position().unwrap();
        let pistol = s.engine.defs().new_item(85, 1);
        let pistol = s.engine.spawn_with_id((at, pistol));
        let id = s.engine.persist_id(pistol).unwrap();
        s.engine
            .enqueue(PlayerCommand::PickUp { item: id, count: 1 });
        s.engine.tick();
        item_window(s, 106);
    }),
    ("item-armour", |s| {
        item_window(s, 8);
    }),
    ("item-food", |s| {
        item_window(s, 128);
    }),
    ("item-medicine", |s| {
        item_window(s, 34);
    }),
    ("item-steel", |s| {
        item_window(s, 4);
    }),
    ("item-titanium", |s| {
        item_window(s, 99);
    }),
    // A chassis somebody made.
    ("item-chassis", |s| {
        use starstrata::game::crafting::make;
        let variant = make(&mut s.engine.ecs, 146, &[99.into()], 5);
        let mut item = s.engine.defs().new_item(146, 1);
        item.variant = variant;
        let at = s.engine.player_position().unwrap();
        let item = s.engine.spawn_with_id((at, item));
        let id = s.engine.persist_id(item).unwrap();
        s.ui.screens
            .open(super::screens::ItemScreen::open(&s.engine, id, None));
    }),
    // A clicked storage unit, with things lying on it and in it.
    ("things", |s| {
        s.free();
        let grid = s.engine.view_grid();
        let (id, w, h) = (
            grid.id,
            s.engine.tile_map().width(),
            s.engine.tile_map().height(),
        );
        let tiles = (0..h).flat_map(|y| (0..w).map(move |x| Position::new(id, x, y, 0)));
        let held = |at: &Position| {
            let things = s.engine.tile_things(*at);
            let stored = things.and_then(|t| t.stored).unwrap_or_default();
            stored.iter().map(|c| c.items.len()).sum::<usize>()
        };
        let at = tiles.max_by_key(held).expect("a tile");
        for kind in [1, 2, 85] {
            s.engine
                .spawn_with_id((at, s.engine.defs().new_item(kind, 1)));
        }
        let screen = super::screens::TileScreen::open(&s.engine, at, &[]);
        s.ui.screens.open(screen);
    }),
    // Several things picked with Shift: the orders for them all.
    ("things-picked", |s| {
        s.free();
        let at = s.engine.nearest_resource(4, false, (0, 0)).unwrap().0;
        for kind in [1, 2, 85] {
            let item = s.engine.defs().new_item(kind, 1);
            let item = s.engine.spawn_with_id((at, item));
            s.ui.picks.toggle(s.engine.persist_id(item).unwrap());
        }
        let left = s.engine.tile_things(at).unwrap().lying[0].id;
        s.engine.leave_alone(left, true);
        let picked = s.ui.picks.ids();
        let screen = super::screens::TileScreen::open(&s.engine, at, picked);
        s.ui.screens.open(screen);
    }),
    ("things-picked-bar", |s| {
        let at = s.engine.player_position().unwrap();
        s.free();
        for x in 1..4 {
            let item = s.engine.defs().new_item(1, 1);
            let item = s.engine.spawn_with_id((at.with_xy(at.x + x, at.y), item));
            s.ui.picks.toggle(s.engine.persist_id(item).unwrap());
        }
    }),
    // Things put on a table by clicking, and what else can be done there.
    ("table", |s| {
        use starstrata::game::world::{Item, TileKind};
        let me = s.engine.player_position().unwrap();
        let at = me.with_xy(me.x + 1, me.y);
        let map = s.engine.tile_map_mut();
        map.set_tile(at.x, at.y, TileKind::Table).unwrap();
        for kind in [1, 2, 85] {
            s.engine.spawn_with_id((at, Item::new(kind, 1, 1)));
        }
        // The same, one by one, by hand on the floor.
        let floor = me.with_xy(me.x + 1, me.y + 1);
        for kind in [18, 53] {
            s.engine.spawn_with_id((floor, Item::new(kind, 1, 1)));
        }
        s.engine.tick();
        s.compose();
        let on = s.on(at);
        s.click((on.0 + 28, on.1 + 28), true);
    }),
    // Taking off a fallen raider's clothes, and what they still have.
    ("loot", |s| {
        let at = s.fallen_raider();
        s.compose();
        let on = s.on(at);
        s.click(on, true);
        let menu = s.engine.fallen_at(at).remove(0);
        s.pick_row(&format!("Take from {}...", menu.name));
        s.pick_row("Raider Fatigues");
        for _ in 0..12 {
            s.engine.tick();
        }
    }),
    ("loot-order", |s| {
        let at = s.fallen_raider();
        s.free();
        s.compose();
        let on = s.on(at);
        s.click(on, true);
        let menu = s.engine.fallen_at(at).remove(0);
        s.pick_row(&format!("Take from {}...", menu.name));
    }),
    ("context-menu-corner", |s| {
        let at = s.engine.player_position().unwrap();
        let look = s.engine.look_at(at.x, at.y).unwrap();
        let rows = starstrata::render::snapshot::site_menu_at(&s.engine, at.x, at.y + 1);
        let corner = (s.backend.width() as i32 - 5, s.backend.height() as i32 - 5);
        s.ui.screens.push(ContextMenu::open(&look, corner, &rows));
    }),
    ("look", |s| {
        let at = s.engine.player_position().unwrap();
        let look = s.engine.look_at(at.x, at.y).unwrap();
        s.ui.screens.push(LookScreen::detailed(&look));
    }),
    ("scan", |s| {
        use starstrata::game::medical::{BodyPart, DamageKind};
        for (kind, part, amount) in [
            (DamageKind::Brute, BodyPart::LeftArm, 4000),
            (DamageKind::Burn, BodyPart::Chest, 1500),
        ] {
            s.engine
                .enqueue(starstrata::game::world::PlayerCommand::DebugHurt {
                    kind,
                    part: Some(part),
                    amount,
                });
            s.engine.tick();
        }
        let player = s.engine.player().unwrap();
        let scan = s.engine.scan_of(player).unwrap();
        let title = "Health analyzer: you".to_string();
        let screen = LookScreen::scan(s.engine.defs(), &scan, title);
        s.ui.screens.push(screen);
    }),
];

/// Draw one window at one size; what is wrong with it.
fn check(
    (name, set_up): Scene,
    (size, windows): ((u32, u32), f32),
    folder: Option<&Path>,
    gpu: Option<&mut OffscreenGpu>,
) -> Vec<String> {
    let mut shown = Shown::scaled(size, windows, folder.is_some());
    set_up(&mut shown);
    let drawn = shown.compose();
    if let Some(folder) = folder {
        let any = shown.backend.as_any_mut();
        let offscreen = any.downcast_mut::<Offscreen>().unwrap();
        let fb = offscreen.picture(&drawn, gpu);
        let path = folder.join(format!("{name}-{}.png", size.0));
        let kind = image::ColorType::Rgba8;
        image::save_buffer(path, &fb, size.0, size.1, kind).unwrap();
    }
    let faults = shown.faults(&drawn.ui).into_iter();
    faults.map(|f| format!("{name} at {size:?}: {f}")).collect()
}

/// Whether to draw this scene: only those `STARSTRATA_UI_SCENES` names,
/// with commas between, if it is set; for a quick look at a few.
fn is_wanted(name: &str) -> bool {
    let only = std::env::var("STARSTRATA_UI_SCENES");
    only.map_or(true, |only| only.split(',').any(|one| one == name))
}

#[test]
fn every_window_is_whole_and_none_of_its_words_are_cut() {
    let folder = std::env::var_os("STARSTRATA_UI_PICTURES");
    let folder = folder.as_deref().map(Path::new);
    // A few at a time.
    const AT_ONCE: usize = 6;
    let faults = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..AT_ONCE)
            .map(|n| {
                scope.spawn(move || {
                    let wanted = SCENES.into_iter().filter(|s| is_wanted(s.0));
                    let mine = wanted.skip(n).step_by(AT_ONCE);
                    let sizes = mine.flat_map(|scene| SIZES.map(|size| (scene, size)));
                    let mut gpu = folder.and_then(|_| OffscreenGpu::new().ok());
                    let found =
                        sizes.flat_map(|(scene, size)| check(scene, size, folder, gpu.as_mut()));
                    found.collect::<Vec<_>>()
                })
            })
            .collect();
        let found = workers.into_iter().flat_map(|w| w.join().unwrap());
        found.collect::<Vec<_>>()
    });
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The buttons that close a window or panel: the crosses in their title
/// bars, those of the topmost last.
fn crosses(s: &mut Shown) -> Vec<Rect> {
    let drawn = s.compose().ui;
    let win = (s.backend.width(), s.backend.height());
    let renderer = glue::graphics_renderer(&mut s.backend).unwrap();
    let font = renderer.assets().font.as_ref().unwrap();
    let cross = |e: &UiElement| match e {
        UiElement::Label { rect, size, .. } if *size == 2400 && e.text() == Some("×") => {
            Some(*rect)
        }
        UiElement::Menu { .. } => element_menu_layout(font, e, win)?.close,
        _ => None,
    };
    drawn.iter().filter_map(cross).collect()
}

/// Whatever window is open, a click on its cross closes it, and so does one
/// on each of those under it. One opened from the escape menu goes back to
/// that first, and a menu over a window closes before the window does.
#[test]
fn every_cross_closes_its_window() {
    const AT_ONCE: usize = 6;
    let close = |(name, set_up): Scene| {
        let mut s = Shown::new((1280, 720), false);
        set_up(&mut s);
        let mut left = crosses(&mut s);
        let seen = left.len();
        while let Some(&top) = left.last() {
            s.click(top.centre(), false);
            let mut now = crosses(&mut s);
            if now.len() == left.len() {
                s.click(now[now.len() - 1].centre(), false);
                now = crosses(&mut s);
            }
            if now.len() >= left.len() {
                let fault = format!("{name}: the cross at {top:?} did nothing");
                return (seen, Some(fault));
            }
            left = now;
        }
        (seen, None)
    };
    let tried: Vec<_> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..AT_ONCE)
            .map(|n| {
                let mine = SCENES.into_iter().skip(n).step_by(AT_ONCE);
                scope.spawn(move || mine.map(close).collect::<Vec<_>>())
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect()
    });
    let faults: Vec<_> = tried.iter().filter_map(|t| t.1.clone()).collect();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    let windows = tried.iter().filter(|t| t.0 > 0).count();
    assert!(windows > 60, "only {windows} scenes have a cross");
}

/// What the free camera's keys do for the whole station, the possessed do too.
#[test]
fn the_possessed_trade_and_raise_the_alarm() {
    use starstrata::render::input::FreeKey;
    let mut s = Shown::new((1280, 720), false);
    assert!(s.engine.player().is_some());
    s.send(&[I::Free(FreeKey::Alarm)]);
    assert!(s.engine.alarm());
    s.send(&[I::Free(FreeKey::Alarm)]);
    assert!(!s.engine.alarm());
    s.engine.debug_trader();
    while !s.engine.trader_docked() {
        s.engine.tick();
    }
    s.send(&[I::Free(FreeKey::Trade)]);
    assert!(s.ui.screens.any_open());
}
