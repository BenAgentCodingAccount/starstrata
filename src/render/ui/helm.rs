//! The flight controls read from held keys.

/// The helm controls `(forward, strafe, turn)` for the keys held: W/S
/// thrust forward and back, A/D strafe left and right, and the left and
/// right arrows turn. Opposite keys cancel. With Shift held the keys pan
/// the camera instead, so the controls are all zero.
pub fn helm_controls(held: &HelmKeys, shift: bool) -> (i8, i8, i8) {
    if shift {
        return (0, 0, 0);
    }
    let axis = |plus: bool, minus: bool| i8::from(plus) - i8::from(minus);
    (
        axis(held.forward, held.back),
        axis(held.right, held.left),
        axis(held.turn_right, held.turn_left),
    )
}

/// Which helm keys are held, for [`helm_controls`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HelmKeys {
    /// W.
    pub forward: bool,
    /// S.
    pub back: bool,
    /// A.
    pub left: bool,
    /// D.
    pub right: bool,
    /// Left arrow.
    pub turn_left: bool,
    /// Right arrow.
    pub turn_right: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helm_controls_from_held_keys() {
        let mut keys = HelmKeys::default();
        assert_eq!(helm_controls(&keys, false), (0, 0, 0));
        keys.forward = true;
        keys.left = true;
        keys.turn_right = true;
        assert_eq!(helm_controls(&keys, false), (1, -1, 1));
        keys.back = true; // cancels forward
        assert_eq!(helm_controls(&keys, false), (0, -1, 1));
        assert_eq!(helm_controls(&keys, true), (0, 0, 0), "shift pans instead");
    }
}
