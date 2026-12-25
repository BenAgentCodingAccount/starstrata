//! The window's opening size and place: maximised, and when it is made
//! smaller, about 85% of the monitor, centred.

use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::monitor::MonitorHandle;

/// How much of the monitor the window covers on each axis when it is not
/// maximised.
pub(crate) const MONITOR_FRACTION: f64 = 0.85;

/// The window's size, in logical pixels, when no monitor is known.
const FALLBACK_SIZE: (f64, f64) = (1280.0, 720.0);

/// The window size for a monitor of `monitor` pixels: [`MONITOR_FRACTION`]
/// of each axis, at least 1 pixel.
pub(crate) fn size_for_monitor(monitor: (u32, u32)) -> (u32, u32) {
    let scale = |v: u32| ((f64::from(v) * MONITOR_FRACTION).round() as u32).max(1);
    (scale(monitor.0), scale(monitor.1))
}

/// The top-left position that centres a `window`-sized window on a monitor
/// at `origin` of size `monitor`.
pub(crate) fn centred(origin: (i32, i32), monitor: (u32, u32), window: (u32, u32)) -> (i32, i32) {
    let offset = |m: u32, w: u32| (i64::from(m) - i64::from(w)) / 2;
    (
        (i64::from(origin.0) + offset(monitor.0, window.0)) as i32,
        (i64::from(origin.1) + offset(monitor.1, window.1)) as i32,
    )
}

/// The attributes of the game window: maximised, and sized and centred for
/// `monitor` once it no longer is.
pub(crate) fn attributes(monitor: Option<&MonitorHandle>) -> winit::window::WindowAttributes {
    let attributes = winit::window::Window::default_attributes()
        .with_title("Starstrata")
        .with_maximized(true);
    let Some(monitor) = monitor else {
        return attributes.with_inner_size(LogicalSize::new(FALLBACK_SIZE.0, FALLBACK_SIZE.1));
    };
    let screen = monitor.size();
    let size = size_for_monitor((screen.width, screen.height));
    let origin = monitor.position();
    let (x, y) = centred((origin.x, origin.y), (screen.width, screen.height), size);
    attributes
        .with_inner_size(PhysicalSize::new(size.0, size.1))
        .with_position(PhysicalPosition::new(x, y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_is_85_percent_of_the_monitor() {
        assert_eq!(size_for_monitor((1920, 1080)), (1632, 918));
        assert_eq!(size_for_monitor((2560, 1440)), (2176, 1224));
    }

    #[test]
    fn a_tiny_monitor_still_gets_a_window() {
        assert_eq!(size_for_monitor((0, 1)), (1, 1));
    }

    #[test]
    fn window_is_centred_on_its_monitor() {
        assert_eq!(centred((0, 0), (1920, 1080), (1632, 918)), (144, 81));
        // A second monitor to the left of the first.
        assert_eq!(
            centred((-2560, 0), (2560, 1440), (2176, 1224)),
            (-2368, 108)
        );
    }
}
