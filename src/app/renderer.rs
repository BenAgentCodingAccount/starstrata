//! Choosing and building the renderer: terminal, or a window drawn on the
//! GPU (or the CPU when no GPU starts).

use std::io;

use starstrata::launcher::{cli::RendererChoice, options::Options};
use starstrata::render::terminal::TerminalRenderer;
use starstrata::render::RenderBackend;

#[cfg(feature = "graphics")]
use super::winit_input::WinitInputHandler;

/// Resolved renderer backend plus any graphics-specific resources.
///
/// The winit `EventLoop` is `!Send + !Sync` and must stay on the main thread,
/// which is fine since `main()` runs on the main thread. It is only present
/// for the graphics backend mode.
pub(crate) enum ResolvedRenderer {
    Terminal {
        backend: RenderBackend,
    },
    #[cfg(feature = "graphics")]
    Graphics {
        backend: RenderBackend,
        // Boxed: on Linux these are far larger than the Terminal variant
        // (clippy::large_enum_variant; the variant was >= 336 bytes).
        event_loop: Box<winit::event_loop::EventLoop<()>>,
        handler: Box<WinitInputHandler>,
        /// The window, also held by the renderer; the game asks it for
        /// redraws.
        window: std::sync::Arc<winit::window::Window>,
    },
}

fn terminal() -> ResolvedRenderer {
    ResolvedRenderer::Terminal {
        backend: RenderBackend::new(Box::new(TerminalRenderer::new())),
    }
}

/// Resolve the renderer choice: explicit CLI flag > options file > Auto.
///
/// Construction happens before raw mode so renderer errors surface cleanly.
pub(crate) fn resolve_renderer(
    cli_renderer: Option<RendererChoice>,
    options_renderer: RendererChoice,
    options: &Options,
) -> io::Result<ResolvedRenderer> {
    match cli_renderer.unwrap_or(options_renderer) {
        RendererChoice::Terminal => Ok(terminal()),
        RendererChoice::Graphics => graphics(options),
        // Try graphics once per startup, fall back to the terminal.
        RendererChoice::Auto => Ok(graphics(options).unwrap_or_else(|_| terminal())),
    }
}

/// `--renderer graphics`: open the window and build its renderer.
///
/// The framebuffer matches the window's inner size (clamped to the
/// framebuffer limit), and the camera starts at [`Camera::start_zoom`].
///
/// [`Camera::start_zoom`]: starstrata::render::graphics::camera::Camera::start_zoom
#[cfg(feature = "graphics")]
fn graphics(options: &Options) -> io::Result<ResolvedRenderer> {
    use std::sync::Arc;
    use std::time::Duration;

    use starstrata::render::graphics::camera::Camera;
    use starstrata::render::graphics::gpu::WgpuRenderer;
    use starstrata::render::graphics::softbuffer_renderer::SoftbufferRenderer;
    use starstrata::render::graphics::GraphicsRenderer;
    use winit::platform::pump_events::EventLoopExtPumpEvents;

    let mut event_loop = winit::event_loop::EventLoop::new()
        .map_err(|e| io::Error::other(format!("failed to create winit event loop: {e}")))?;

    let mut handler = WinitInputHandler::default();
    // Pump once to trigger `resumed()`, which creates the window, so a
    // window or renderer that fails can still fall back to the terminal.
    // The game then hands the same event loop to `run_app`, which goes on
    // from here (winit allows pumping before running).
    let _status = event_loop.pump_app_events(Some(Duration::ZERO), &mut handler);

    let window = handler
        .window
        .take()
        .ok_or_else(|| io::Error::other("failed to create winit window (no resumed event)"))?;

    let inner = window.inner_size();
    let (width, height, _, _) = Camera::fit_framebuffer(inner.width.max(1), inner.height.max(1));
    let zoom = Camera::start_zoom(width, height, options.start_tiles_each_way);
    let window = Arc::new(window);
    let shared = Arc::clone(&window);

    // The GPU renderer is the default; the CPU one is used when asked for
    // (`--software-render`) or when no GPU starts.
    let gpu = if options.software_render {
        None
    } else {
        match WgpuRenderer::new(Arc::clone(&window), width, height) {
            Ok(renderer) => {
                eprintln!("Graphics: GPU renderer on {}", renderer.adapter_name());
                Some(renderer)
            }
            Err(e) => {
                eprintln!("Warning: {e}; drawing on the CPU instead");
                None
            }
        }
    };
    let renderer: Box<dyn starstrata::render::RenderTarget> = match gpu {
        Some(mut renderer) => {
            renderer.camera_mut().set_zoom(zoom);
            Box::new(renderer)
        }
        None => {
            let mut renderer =
                SoftbufferRenderer::new_shared(window, width, height).map_err(|e| {
                    io::Error::other(format!("failed to create softbuffer renderer: {e}"))
                })?;
            renderer.camera_mut().set_zoom(zoom);
            Box::new(renderer)
        }
    };

    Ok(ResolvedRenderer::Graphics {
        backend: RenderBackend::new(renderer),
        event_loop: Box::new(event_loop),
        handler: Box::new(handler),
        window: shared,
    })
}

#[cfg(not(feature = "graphics"))]
fn graphics(_options: &Options) -> io::Result<ResolvedRenderer> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "graphics renderer not yet available; use --renderer terminal or --renderer auto",
    ))
}
