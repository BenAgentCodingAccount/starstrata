//! Atmosphere overlay colours and overlay-mode state.
//!
//! Pure functions with no windowing or graphics dependencies, so they can be
//! tested without a window. The actual alpha-blended drawing lives in the
//! graphics renderer (`softbuffer_renderer.rs`).

use crate::game::world::{TileKind, TileState};

/// The mode of the F5 atmosphere overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AtmosOverlayMode {
    #[default]
    Off,
    Pressure,
    Temperature,
}

impl AtmosOverlayMode {
    /// Cycle Off → Pressure → Temperature → Off.
    pub fn cycle(&mut self) {
        *self = match *self {
            AtmosOverlayMode::Off => AtmosOverlayMode::Pressure,
            AtmosOverlayMode::Pressure => AtmosOverlayMode::Temperature,
            AtmosOverlayMode::Temperature => AtmosOverlayMode::Off,
        };
    }

    /// Show `mode`, or nothing when it already shows.
    pub fn toggle(&mut self, mode: AtmosOverlayMode) {
        *self = if *self == mode {
            AtmosOverlayMode::Off
        } else {
            mode
        };
    }
}

/// Alpha used for the atmosphere overlay tint, as an 8-bit value (110/255).
pub const OVERLAY_ALPHA: u8 = 110;

/// Pressure colour for the F5 pressure overlay.
///
/// - ≥ 90 kPa: blue `#2E86C1`
/// - 90 kPa down to 20 kPa: a straight blend from blue to red `#C0392B`
/// - below 20 kPa: red
/// - exactly 0 (no air): dark `#0C0C14`
pub fn pressure_color(pressure_pa: u32) -> (u8, u8, u8) {
    if pressure_pa == 0 {
        return (0x0C, 0x0C, 0x14);
    }
    if pressure_pa >= 90_000 {
        return (0x2E, 0x86, 0xC1);
    }
    if pressure_pa < 20_000 {
        return (0xC0, 0x39, 0x2B);
    }
    // Blend blue → red. `fraction` is 0 at 90 kPa (pure blue) and 1 at 20 kPa (pure red).
    let fraction = (90_000 - pressure_pa) as f32 / 70_000.0;
    let r = (0x2E as f32 + fraction * (0xC0 - 0x2E) as f32) as u8;
    let g = (0x86 as f32 + fraction * (0x39 - 0x86) as f32) as u8;
    let b = (0xC1 as f32 + fraction * (0x2B - 0xC1) as f32) as u8;
    (r, g, b)
}

/// Temperature colour for the F5 temperature overlay.
///
/// Temperatures are in hundredths of a kelvin.
///
/// - ≤ 0 °C: blue `#2E86C1`
/// - 0 → 20 °C: blue to green `#5CBF4E`
/// - 20 → 60 °C: green to red `#C0392B`
/// - ≥ 60 °C: red
pub fn temperature_color(temperature_ck: u32) -> (u8, u8, u8) {
    let temp_c = temperature_ck as f32 / 100.0 - 273.15;
    if temp_c <= 0.0 {
        return (0x2E, 0x86, 0xC1);
    }
    if temp_c >= 60.0 {
        return (0xC0, 0x39, 0x2B);
    }
    if temp_c <= 20.0 {
        // Blue → green, 0 → 20 °C.
        let fraction = temp_c / 20.0;
        let r = (0x2E as f32 + fraction * (0x5C - 0x2E) as f32) as u8;
        let g = (0x86 as f32 + fraction * (0xBF - 0x86) as f32) as u8;
        let b = (0xC1 as f32 + fraction * (0x4E - 0xC1) as f32) as u8;
        return (r, g, b);
    }
    // Green → red, 20 → 60 °C.
    let fraction = (temp_c - 20.0) / 40.0;
    let r = (0x5C as f32 + fraction * (0xC0 - 0x5C) as f32) as u8;
    let g = (0xBF as f32 + fraction * (0x39 - 0xBF) as f32) as u8;
    let b = (0x4E as f32 + fraction * (0x2B - 0x4E) as f32) as u8;
    (r, g, b)
}

/// Number of colour bands each overlay scale is cut into (bands `0..=15`).
pub const OVERLAY_BANDS: u8 = 16;

/// The band for "vacuum / empty": a tile that holds no air, or a Space tile,
/// under the pressure overlay. It sits after the 16 scale bands.
pub const VACUUM_BAND: u8 = OVERLAY_BANDS;

/// Number of band slots per overlay mode: the 16 scale bands plus
/// [`VACUUM_BAND`].
pub const BAND_SLOTS: usize = OVERLAY_BANDS as usize + 1;

/// The colour band (`0..=15`) for a pressure or temperature value.
///
/// Each scale is sampled at 16 evenly spaced points, from its blue end
/// (band 0) to its red end (band 15). A value falls in the band whose sample
/// point is nearest. So band 0 and band 15 are exactly the scale's end
/// colours, and each band's colour is the colour at the band's centre.
///
/// - **Pressure** (`value` in Pa): 90 kPa and above is band 0, and 20 kPa and
///   below is band 15. Exactly 0 Pa is [`VACUUM_BAND`].
/// - **Temperature** (`value` in hundredths of a kelvin): 0 °C and below is
///   band 0, and 60 °C and above is band 15. 20 °C (green) is band 5.
/// - **Off:** always band 0. Callers only ask for a band while the overlay
///   is on.
///
/// The band never goes down as pressure falls or as temperature rises.
pub fn overlay_band(mode: AtmosOverlayMode, value: u32) -> u8 {
    let top = u32::from(OVERLAY_BANDS - 1);
    match mode {
        AtmosOverlayMode::Off => 0,
        AtmosOverlayMode::Pressure => {
            if value == 0 {
                return VACUUM_BAND;
            }
            // 0 at 90 kPa (blue), 70_000 at 20 kPa (red).
            let along = 90_000u32.saturating_sub(value).min(70_000);
            ((along * top + 35_000) / 70_000) as u8
        }
        AtmosOverlayMode::Temperature => {
            // Hundredths of a degree Celsius above 0 °C, clamped to 0..=60 °C.
            let along = value.saturating_sub(27_315).min(6_000);
            ((along * top + 3_000) / 6_000) as u8
        }
    }
}

/// The colour of a band: the scale's colour at the band's centre.
/// [`VACUUM_BAND`] is the dark vacuum colour. Off is treated as pressure.
pub fn band_color(mode: AtmosOverlayMode, band: u8) -> (u8, u8, u8) {
    let top = u32::from(OVERLAY_BANDS - 1);
    let band = u32::from(band);
    match mode {
        AtmosOverlayMode::Temperature => temperature_color(27_315 + band.min(top) * 6_000 / top),
        AtmosOverlayMode::Off | AtmosOverlayMode::Pressure => {
            if band >= u32::from(VACUUM_BAND) {
                pressure_color(0)
            } else {
                pressure_color(90_000 - band * 70_000 / top)
            }
        }
    }
}

/// The overlay band for one tile, or `None` when the tile is not tinted.
///
/// - **Pressure:** a tile that holds air gets the band for its pressure, or
///   [`VACUUM_BAND`] when it is empty. A Space tile gets [`VACUUM_BAND`].
///   Walls, closed doors and sealed airlocks are not tinted.
/// - **Temperature:** only tiles that hold air are tinted.
/// - **Off:** nothing is tinted.
pub fn tile_overlay_band(
    mode: AtmosOverlayMode,
    kind: TileKind,
    state: Option<TileState>,
    pressure_pa: u32,
    temperature_ck: u32,
) -> Option<u8> {
    let holds = tile_holds_air(kind, state);
    match mode {
        AtmosOverlayMode::Off => None,
        AtmosOverlayMode::Pressure if holds => Some(overlay_band(mode, pressure_pa)),
        AtmosOverlayMode::Pressure if kind == TileKind::Space => Some(VACUUM_BAND),
        AtmosOverlayMode::Pressure => None,
        AtmosOverlayMode::Temperature if holds => Some(overlay_band(mode, temperature_ck)),
        AtmosOverlayMode::Temperature => None,
    }
}

/// Composite `overlay` over `base` with source-over alpha blending, assuming
/// `base` is fully opaque (alpha 255). `alpha` is 0..=255.
///
/// Matches `FrameBuffer::blend_rect` with an opaque destination:
///   out = (overlay * alpha + base * (255 - alpha)) / 255
pub fn blend_over_opaque(base: (u8, u8, u8), overlay: (u8, u8, u8), alpha: u8) -> (u8, u8, u8) {
    let inv = 255i32 - alpha as i32;
    let r = (overlay.0 as i32 * alpha as i32 + base.0 as i32 * inv) / 255;
    let g = (overlay.1 as i32 * alpha as i32 + base.1 as i32 * inv) / 255;
    let b = (overlay.2 as i32 * alpha as i32 + base.2 as i32 * inv) / 255;
    (r as u8, g as u8, b as u8)
}

/// Whether a tile holds air, computed from tile kind and state for an
/// in-bounds tile. Mirrors `crate::game::atmosphere::holds_air` without
/// needing the `TileMap`:
/// - Space and Wall never hold air.
/// - A Door holds air only when open; an Airlock only when unsealed.
/// - Every other kind (Floor, Ground, Machine, Storage, Subfloor)
///   holds air.
pub fn tile_holds_air(kind: TileKind, state: Option<TileState>) -> bool {
    if kind == TileKind::Space || kind == TileKind::Wall {
        return false;
    }
    match kind {
        TileKind::Door => matches!(state, Some(TileState::Door { open: true })),
        TileKind::Airlock => matches!(state, Some(TileState::Airlock { sealed: false })),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_mode_cycles() {
        let mut m = AtmosOverlayMode::Off;
        m.cycle();
        assert_eq!(m, AtmosOverlayMode::Pressure);
        m.cycle();
        assert_eq!(m, AtmosOverlayMode::Temperature);
        m.cycle();
        assert_eq!(m, AtmosOverlayMode::Off);
    }

    #[test]
    fn pressure_color_expected() {
        // 101.3 kPa → blue
        assert_eq!(pressure_color(101_325), (0x2E, 0x86, 0xC1));
        // 90 kPa → blue
        assert_eq!(pressure_color(90_000), (0x2E, 0x86, 0xC1));
        // 55 kPa → halfway between blue and red (±2 per channel)
        let (r, g, b) = pressure_color(55_000);
        assert!((r as i32 - 0x77).abs() <= 2, "r={r}"); // 0x77 = 119
        assert!((g as i32 - 0x5F).abs() <= 2, "g={g}"); // ~95
        assert!((b as i32 - 0x76).abs() <= 2, "b={b}"); // 0x76 = 118
                                                        // 10 kPa → red
        assert_eq!(pressure_color(10_000), (0xC0, 0x39, 0x2B));
        // 0 → dark
        assert_eq!(pressure_color(0), (0x0C, 0x0C, 0x14));
    }

    #[test]
    fn temperature_color_expected() {
        // −10 °C → blue
        assert_eq!(temperature_color(26315), (0x2E, 0x86, 0xC1));
        // 10 °C → halfway between blue and green
        let (r, g, b) = temperature_color(28315);
        assert!((r as i32 - 0x45).abs() <= 2, "r={r}"); // 69
        assert!((g as i32 - 0xA3).abs() <= 2, "g={g}"); // ~162
        assert!((b as i32 - 0x87).abs() <= 2, "b={b}"); // ~135
                                                        // 20 °C → green
        assert_eq!(temperature_color(29315), (0x5C, 0xBF, 0x4E));
        // 40 °C → halfway between green and red
        let (r, g, b) = temperature_color(31315);
        assert!((r as i32 - 0x8E).abs() <= 2, "r={r}"); // 142
        assert!((g as i32 - 0x7C).abs() <= 2, "g={g}"); // 124
        assert!((b as i32 - 0x3C).abs() <= 2, "b={b}"); // ~60
                                                        // 80 °C → red
        assert_eq!(temperature_color(35315), (0xC0, 0x39, 0x2B));
    }

    #[test]
    fn blend_over_opaque_expected() {
        // Blend blue overlay over grey floor base at alpha 110.
        let base = (0xDC, 0xD7, 0xC8); // floor #DCD7C8
        let overlay = (0x2E, 0x86, 0xC1); // blue
        let (r, g, b) = blend_over_opaque(base, overlay, OVERLAY_ALPHA);
        // r = (0x2E*110 + 0xDC*145)/255 = (46*110 + 220*145)/255 = (5060+31900)/255 = 36960/255 = 144
        // g = (0x86*110 + 0xD7*145)/255 = (134*110 + 215*145)/255 = (14740+31175)/255 = 45915/255 = 180
        // b = (0xC1*110 + 0xC8*145)/255 = (193*110 + 200*145)/255 = (21230+29000)/255 = 50230/255 = 196
        assert_eq!((r, g, b), (144, 180, 196));
    }

    #[test]
    fn tile_holds_air_expected() {
        use crate::game::world::TileState;
        // Floor, Ground, Machine, Storage, Subfloor hold air.
        assert!(tile_holds_air(TileKind::Floor, None));
        assert!(tile_holds_air(TileKind::Ground, None));
        assert!(tile_holds_air(TileKind::Machine, None));
        assert!(tile_holds_air(TileKind::Storage, None));
        assert!(tile_holds_air(TileKind::Subfloor, None));
        // Space and Wall never hold air.
        assert!(!tile_holds_air(TileKind::Space, None));
        assert!(!tile_holds_air(TileKind::Wall, None));
        // Door holds air only when open.
        assert!(!tile_holds_air(
            TileKind::Door,
            Some(TileState::Door { open: false })
        ));
        assert!(tile_holds_air(
            TileKind::Door,
            Some(TileState::Door { open: true })
        ));
        // Door with no state counts as closed (sealed).
        assert!(!tile_holds_air(TileKind::Door, None));
        // Airlock holds air only when unsealed.
        assert!(!tile_holds_air(
            TileKind::Airlock,
            Some(TileState::Airlock { sealed: true })
        ));
        assert!(tile_holds_air(
            TileKind::Airlock,
            Some(TileState::Airlock { sealed: false })
        ));
        // Airlock with no state counts as sealed.
        assert!(!tile_holds_air(TileKind::Airlock, None));
    }

    #[test]
    fn overlay_band_pressure_ends_and_vacuum() {
        let p = AtmosOverlayMode::Pressure;
        assert_eq!(
            overlay_band(p, 101_325),
            0,
            "101.3 kPa is the blue-end band"
        );
        assert_eq!(overlay_band(p, 90_000), 0);
        assert_eq!(overlay_band(p, 10_000), 15, "10 kPa is the red-end band");
        assert_eq!(overlay_band(p, 20_000), 15);
        assert_eq!(overlay_band(p, 1), 15, "a trace of air is still red");
        assert_eq!(overlay_band(p, 0), VACUUM_BAND, "vacuum has its own band");
        assert_eq!(band_color(p, 0), (0x2E, 0x86, 0xC1));
        assert_eq!(band_color(p, 15), (0xC0, 0x39, 0x2B));
        assert_eq!(band_color(p, VACUUM_BAND), pressure_color(0));
    }

    #[test]
    fn overlay_band_temperature_ends_and_green() {
        let t = AtmosOverlayMode::Temperature;
        assert_eq!(overlay_band(t, 0), 0, "below 0 °C is the blue band");
        assert_eq!(overlay_band(t, 27_315), 0);
        assert_eq!(overlay_band(t, 29_315), 5, "20 °C is the green band");
        assert_eq!(band_color(t, 5), (0x5C, 0xBF, 0x4E));
        assert_eq!(overlay_band(t, 27_315 + 6_000), 15);
        assert_eq!(overlay_band(t, 50_000), 15);
        assert_eq!(band_color(t, 0), (0x2E, 0x86, 0xC1));
        assert_eq!(band_color(t, 15), (0xC0, 0x39, 0x2B));
    }

    #[test]
    fn overlay_band_is_monotonic() {
        let p = AtmosOverlayMode::Pressure;
        let mut last = 0;
        for pa in (1..=120_000u32).rev().step_by(97) {
            let band = overlay_band(p, pa);
            assert!(band >= last, "pressure band went down at {pa} Pa");
            assert!(band < OVERLAY_BANDS);
            last = band;
        }
        let t = AtmosOverlayMode::Temperature;
        let mut last = 0;
        for ck in (20_000..=40_000u32).step_by(13) {
            let band = overlay_band(t, ck);
            assert!(band >= last, "temperature band went down at {ck} cK");
            assert!(band < OVERLAY_BANDS);
            last = band;
        }
    }

    #[test]
    fn band_colour_is_the_scale_colour_at_the_band_centre() {
        // Every band's colour is a value the scale produces for a value in
        // that band, so the band holds its own colour.
        for band in 0..OVERLAY_BANDS {
            let pa = 90_000 - u32::from(band) * 70_000 / 15;
            assert_eq!(overlay_band(AtmosOverlayMode::Pressure, pa), band);
            assert_eq!(
                band_color(AtmosOverlayMode::Pressure, band),
                pressure_color(pa)
            );
            let ck = 27_315 + u32::from(band) * 400;
            assert_eq!(overlay_band(AtmosOverlayMode::Temperature, ck), band);
            assert_eq!(
                band_color(AtmosOverlayMode::Temperature, band),
                temperature_color(ck)
            );
        }
    }

    #[test]
    fn tile_overlay_band_picks_tiles() {
        let p = AtmosOverlayMode::Pressure;
        let t = AtmosOverlayMode::Temperature;
        assert_eq!(
            tile_overlay_band(p, TileKind::Floor, None, 101_325, 29_315),
            Some(0)
        );
        assert_eq!(
            tile_overlay_band(p, TileKind::Floor, None, 0, 0),
            Some(VACUUM_BAND)
        );
        assert_eq!(
            tile_overlay_band(p, TileKind::Space, None, 0, 0),
            Some(VACUUM_BAND)
        );
        assert_eq!(tile_overlay_band(p, TileKind::Wall, None, 0, 0), None);
        assert_eq!(tile_overlay_band(t, TileKind::Space, None, 0, 0), None);
        assert_eq!(
            tile_overlay_band(t, TileKind::Floor, None, 101_325, 29_315),
            Some(5)
        );
        assert_eq!(
            tile_overlay_band(
                AtmosOverlayMode::Off,
                TileKind::Floor,
                None,
                101_325,
                29_315
            ),
            None
        );
    }
}
