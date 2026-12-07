// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Deterministic fixed-point sine and cosine for grid transforms.
//!
//! Angles are binary angles: a `u16` where 65536 steps make one full turn,
//! clockwise (with y pointing down, the usual screen rotation). Results are
//! in 2.30 fixed point: `1 << 30` is 1.0.
//!
//! The values come from one quarter-wave table built at compile time with
//! integer maths only (a Taylor series in `i128`), so every machine and
//! every build gets the same bits. Floating-point `sin` is not guaranteed to
//! round the same everywhere, which would break replays and saves.

/// One in 2.30 fixed point.
pub const ONE_Q30: i32 = 1 << 30;

/// Binary-angle steps in a quarter turn.
pub const QUARTER_TURN: u16 = 1 << 14;

/// pi / 2 in 2.62 fixed point.
const HALF_PI_Q62: i128 = 7_244_019_458_077_122_842;

/// `sin(i / 16384 * pi / 2)` in 2.30 fixed point, rounded to nearest.
const fn quarter_sine(i: u32) -> i32 {
    const ONE_Q62: i128 = 1 << 62;
    // x in 2.62, in [0, pi/2].
    let x = HALF_PI_Q62 * i as i128 / QUARTER_TURN as i128;
    let x2 = x * x / ONE_Q62;
    // sin x = x - x^3/3! + x^5/5! - ...; each term from the last.
    let mut term = x;
    let mut sum = x;
    let mut n: i128 = 1;
    while n < 24 {
        term = -term * x2 / ONE_Q62 / ((n + 1) * (n + 2));
        sum += term;
        n += 2;
    }
    // 2.62 to 2.30, rounding half up.
    ((sum + (1 << 31)) >> 32) as i32
}

const fn build_quarter_table() -> [i32; QUARTER_TURN as usize + 1] {
    let mut table = [0i32; QUARTER_TURN as usize + 1];
    let mut i = 0;
    while i <= QUARTER_TURN as usize {
        table[i] = quarter_sine(i as u32);
        i += 1;
    }
    table
}

/// `sin` over one quarter turn, both ends included.
static QUARTER_SINE: [i32; QUARTER_TURN as usize + 1] = build_quarter_table();

/// Sine of a binary angle, in 2.30 fixed point.
pub fn sin_q30(angle: u16) -> i32 {
    let quadrant = angle >> 14;
    let step = (angle & (QUARTER_TURN - 1)) as usize;
    let q = QUARTER_TURN as usize;
    match quadrant {
        0 => QUARTER_SINE[step],
        1 => QUARTER_SINE[q - step],
        2 => -QUARTER_SINE[step],
        _ => -QUARTER_SINE[q - step],
    }
}

/// Cosine of a binary angle, in 2.30 fixed point.
pub fn cos_q30(angle: u16) -> i32 {
    sin_q30(angle.wrapping_add(QUARTER_TURN))
}

/// The signed shortest turn from `from` to `to`, in binary-angle steps.
///
/// Half a turn either way is ambiguous; it comes out as -32768.
pub fn angle_delta(from: u16, to: u16) -> i16 {
    to.wrapping_sub(from) as i16
}

/// Rotate the fixed-point vector `(x, y)` by `angle` (clockwise, y down).
///
/// `x` and `y` are in any fixed-point unit; the result is in the same unit,
/// rounded to nearest (halves up). Products are taken in `i128`, so any
/// `i64` input is safe.
pub fn rotate(x: i64, y: i64, angle: u16) -> (i64, i64) {
    let (c, s) = (cos_q30(angle) as i128, sin_q30(angle) as i128);
    let (x, y) = (x as i128, y as i128);
    let half = 1i128 << 29;
    let rx = (c * x - s * y + half) >> 30;
    let ry = (s * x + c * y + half) >> 30;
    (rx as i64, ry as i64)
}

/// An angle in radians, for drawing only (never for simulation).
pub fn angle_radians(angle: u16) -> f32 {
    angle as f32 * (std::f32::consts::TAU / 65536.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quarter_turns_are_exact() {
        assert_eq!(sin_q30(0), 0);
        assert_eq!(sin_q30(0x4000), ONE_Q30);
        assert_eq!(sin_q30(0x8000), 0);
        assert_eq!(sin_q30(0xC000), -ONE_Q30);
        assert_eq!(cos_q30(0), ONE_Q30);
        assert_eq!(cos_q30(0x4000), 0);
        assert_eq!(cos_q30(0x8000), -ONE_Q30);
        assert_eq!(rotate(5 << 16, 2 << 16, 0x4000), (-(2 << 16), 5 << 16));
    }

    #[test]
    fn table_matches_floating_point_within_one_step() {
        for angle in (0..=u16::MAX).step_by(97) {
            let radians = angle as f64 * std::f64::consts::TAU / 65536.0;
            let exact = radians.sin() * ONE_Q30 as f64;
            let got = sin_q30(angle) as f64;
            assert!(
                (got - exact).abs() <= 1.0,
                "sin({angle}) = {got}, expected about {exact}"
            );
        }
    }

    #[test]
    fn sine_and_cosine_stay_on_the_unit_circle() {
        for angle in (0..=u16::MAX).step_by(131) {
            let (s, c) = (sin_q30(angle) as i128, cos_q30(angle) as i128);
            let r2 = s * s + c * c;
            let one = (ONE_Q30 as i128) * (ONE_Q30 as i128);
            assert!((r2 - one).abs() < one >> 28, "angle {angle}");
        }
    }

    #[test]
    fn symmetric_quadrants() {
        for a in [1u16, 1000, 5000, 16000] {
            assert_eq!(sin_q30(a), sin_q30(0x8000 - a));
            assert_eq!(sin_q30(a), -sin_q30(a.wrapping_neg()));
        }
    }

    #[test]
    fn angle_delta_takes_the_short_way_round() {
        assert_eq!(angle_delta(10, 20), 10);
        assert_eq!(angle_delta(65530, 4), 10);
        assert_eq!(angle_delta(4, 65530), -10);
        assert_eq!(angle_delta(0, 0x8000), i16::MIN);
    }
}
