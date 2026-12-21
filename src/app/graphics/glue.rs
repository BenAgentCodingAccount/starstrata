//! Small bridges between the window, the renderer and the engine: the
//! renderer behind the backend, the camera, window-to-tile mapping and
//! menu hit tests.

use starstrata::assets::{embedded_bytes, AssetRoot};
use starstrata::game::world::Position;
use starstrata::game::{Defs, GameEngine};
use starstrata::render::graphics::camera::Camera;
use starstrata::render::graphics::gpu::WgpuRenderer;
use starstrata::render::graphics::softbuffer_renderer::SoftbufferRenderer;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::graphics::GraphicsRenderer;
use starstrata::render::ui::UiElement;
use starstrata::render::RenderBackend;

use super::camera_mode;
use crate::app::winit_input::WinitInputHandler;

/// Load the font and sprites from the asset folder ([`AssetRoot`]:
/// `./assets`, `../assets` or `STARSTRATA_ASSETS_DIR`); `defs` says which
/// kinds are drawn per heading. A failure only warns: drawing goes on
/// without the missing asset. A missing font falls back to the copy built
/// into the binary, so menus always have text.
pub(super) fn load_graphics_assets(backend: &mut RenderBackend, defs: &Defs) {
    let Some(renderer) = graphics_renderer(backend) else {
        return;
    };
    let root = AssetRoot::from_env_or_default();
    if root.is_embedded_only() {
        eprintln!(
            "Warning: no assets folder found (looked for ./assets and ../assets;              set STARSTRATA_ASSETS_DIR to a relative path); drawing without sprites"
        );
    } else {
        for warning in renderer.assets_mut().load_from(root.root(), defs) {
            eprintln!("Warning: {warning}");
        }
    }
    if renderer.assets().font.is_none() {
        let font = embedded_bytes(std::path::Path::new("fonts/default.ttf"));
        if let Some(Ok(())) = font.map(|bytes| renderer.assets_mut().load_font(&bytes)) {
            eprintln!("Note: using the font built into the binary");
        }
    }
}

/// The graphics renderer behind `backend` (GPU or CPU), or `None` for the
/// terminal renderer.
pub(super) fn graphics_renderer(backend: &mut RenderBackend) -> Option<&mut dyn GraphicsRenderer> {
    let any = backend.as_any_mut();
    if any.is::<WgpuRenderer>() {
        return any
            .downcast_mut::<WgpuRenderer>()
            .map(|r| r as &mut dyn GraphicsRenderer);
    }
    any.downcast_mut::<SoftbufferRenderer>()
        .map(|r| r as &mut dyn GraphicsRenderer)
}

/// The camera, when the backend has one.
pub(super) fn camera(backend: &mut RenderBackend) -> Option<&mut Camera> {
    graphics_renderer(backend).map(|r| r.camera_mut())
}

/// Set the zoom to `f(current zoom)`; the update step then keeps it within
/// the camera mode's limits.
pub(super) fn zoom_with(backend: &mut RenderBackend, f: impl FnOnce(f32) -> f32) {
    if let Some(cam) = camera(backend) {
        cam.set_zoom(f(cam.zoom()));
    }
}

/// Start the camera for a game just begun or loaded ([`camera_mode::start`]).
pub(super) fn start_camera(backend: &mut RenderBackend, engine: &GameEngine) {
    if let Some(cam) = camera(backend) {
        camera_mode::start(cam, engine);
    }
}

/// With nobody possessed, point the view at the tile `at`: its grid, its
/// level, the camera on it. Returns whether the view went there.
pub(super) fn look_at(at: Position, engine: &mut GameEngine, backend: &mut RenderBackend) -> bool {
    let there = engine.look_at_place(at);
    if let Some(cam) = camera(backend).filter(|_| there) {
        cam.set_position(f32::from(at.x) + 0.5, f32::from(at.y) + 0.5);
    }
    there
}

/// Put the camera where its mode wants it ([`camera_mode::settle`]).
pub(super) fn settle_camera(backend: &mut RenderBackend, engine: &GameEngine) {
    if let Some(cam) = camera(backend) {
        camera_mode::settle(cam, engine);
    }
}

/// Window pixel `(x, y)` as a framebuffer pixel.
pub(super) fn window_to_fb(
    handler: &WinitInputHandler,
    backend: &RenderBackend,
    x: i32,
    y: i32,
) -> (f32, f32) {
    starstrata::render::mouse::window_to_framebuffer(
        f64::from(x),
        f64::from(y),
        handler.window_size,
        (backend.width(), backend.height()),
    )
}

/// The view-grid tile under framebuffer pixel `(fx, fy)`, if any.
pub(super) fn tile_under(backend: &mut RenderBackend, fx: f32, fy: f32) -> Option<(u16, u16)> {
    let (wx, wy) = camera(backend)?.screen_to_world(fx, fy);
    let (tx, ty) = (wx.floor(), wy.floor());
    let in_range = |v: f32| (0.0..=f32::from(u16::MAX)).contains(&v);
    (in_range(tx) && in_range(ty)).then_some((tx as u16, ty as u16))
}

/// The tile under the cursor, given in window pixels.
pub(super) fn tile_at_cursor(
    handler: &WinitInputHandler,
    backend: &mut RenderBackend,
    (x, y): (f64, f64),
) -> Option<(u16, u16)> {
    let (fx, fy) = window_to_fb(handler, backend, x as i32, y as i32);
    tile_under(backend, fx, fy)
}

/// The player's tile and facing on the view grid, for click reach.
pub(super) fn player_at(engine: &GameEngine) -> Option<starstrata::render::mouse::PlayerAt> {
    let pos = engine.player_position()?;
    Some(starstrata::render::mouse::PlayerAt {
        x: pos.x,
        y: pos.y,
        facing: engine.player_facing()?,
    })
}

/// A menu element moved, if needed, so all of it is on screen.
pub(super) fn fit_on_screen(backend: &mut RenderBackend, element: UiElement) -> UiElement {
    use starstrata::render::graphics::ui_draw::element_menu_layout;
    let (fb_w, fb_h) = (backend.width() as i32, backend.height() as i32);
    let Some(renderer) = graphics_renderer(backend) else {
        return element;
    };
    let Some(font) = renderer.assets().font.as_ref() else {
        return element;
    };
    let Some(layout) = element_menu_layout(font, &element) else {
        return element;
    };
    let dx = (fb_w - (layout.panel_x + layout.panel_w as i32)).min(0);
    let dy = (fb_h - (layout.panel_y + layout.panel_h as i32)).min(0);
    match element {
        UiElement::Menu {
            anchor,
            x,
            y,
            title,
            rows,
            dimmed,
            selected,
            size,
            closable,
        } => UiElement::Menu {
            anchor,
            x: (x + dx).max(0),
            y: (y as i32 + dy).max(0) as u32,
            title,
            rows,
            dimmed,
            selected,
            size,
            closable,
        },
        other => other,
    }
}

/// Where framebuffer pixel `(fx, fy)` lands on a menu element
/// ([`MenuHit::Outside`] when no font is loaded to lay it out).
pub(super) fn menu_hit(
    backend: &mut RenderBackend,
    element: &UiElement,
    fx: f32,
    fy: f32,
) -> MenuHit {
    let Some(font) = graphics_renderer(backend).and_then(|r| r.assets().font.as_ref()) else {
        return MenuHit::Outside;
    };
    starstrata::render::graphics::ui_draw::menu_hit(font, element, fx as i32, fy as i32)
}
