//! How the player's body changes what they see (`Vision`), worked out from
//! their health view for the GPU's post pass to draw: the screen's edges
//! darken and redden as they are hurt, a heartbeat throbs there when they
//! are critical, colour drains as they lose blood, the edges close in
//! while they cannot breathe, sight blurs as their eyes hurt and goes
//! almost dark when they fail. Drawing only; the CPU draws none of it.

use crate::game::medical::Stage;
use crate::game::view::{HealthStatus, HealthView};

/// Health, as a share of the most, below which the edges start to
/// darken, in thousandths.
pub const HURT_FROM_PERMILLE: i32 = 600;

/// What the player's body does to their sight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Vision {
    /// How hurt: 0 at [`HURT_FROM_PERMILLE`] of their health and up, 1000
    /// at none left.
    pub hurt_permille: u16,
    /// Critical (or dead): the heartbeat throbs.
    pub critical: bool,
    /// Low on blood: colour drains.
    pub pale: bool,
    /// No good breath: the edges close in.
    pub breathless: bool,
    /// Eyes hurt: sight blurs.
    pub blurred: bool,
    /// Eyes failed: almost dark.
    pub blind: bool,
    /// Knocked down (or worse): the picture dims.
    pub down: bool,
}

impl Vision {
    /// What `view`'s body does to sight.
    pub fn of(view: &HealthView) -> Vision {
        let has = |s: HealthStatus| view.statuses.contains(&s);
        let max = i64::from(view.max.max(1));
        let share = (i64::from(view.health) * 1000 / max) as i32;
        let hurt = (HURT_FROM_PERMILLE - share.max(0)) * 1000 / HURT_FROM_PERMILLE;
        let critical = matches!(view.stage, Stage::Critical | Stage::Dead);
        Vision {
            hurt_permille: hurt.clamp(0, 1000) as u16,
            critical,
            pale: has(HealthStatus::Pale),
            breathless: has(HealthStatus::NoBreath),
            blurred: has(HealthStatus::Blurred),
            blind: has(HealthStatus::Blind),
            down: critical || has(HealthStatus::KnockedDown),
        }
    }

    /// Whether sight is untouched.
    pub fn is_clear(&self) -> bool {
        *self == Vision::default()
    }

    /// Whether it changes with time (the heartbeat).
    pub fn moves(&self) -> bool {
        self.critical
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(health: i32, stage: Stage, statuses: Vec<HealthStatus>) -> HealthView {
        HealthView {
            health,
            max: 10_000,
            stage,
            parts: Vec::new(),
            statuses,
            tank_permille: None,
        }
    }

    #[test]
    fn a_healthy_body_sees_clearly() {
        let v = Vision::of(&view(10_000, Stage::Fine, vec![]));
        assert!(v.is_clear());
        assert!(
            Vision::of(&view(6_000, Stage::Hurt, vec![])).is_clear(),
            "not yet"
        );
    }

    #[test]
    fn hurt_grows_as_health_falls_and_tops_out_at_none() {
        assert_eq!(
            Vision::of(&view(3_000, Stage::Hurt, vec![])).hurt_permille,
            500
        );
        let gone = Vision::of(&view(-2_000, Stage::Critical, vec![]));
        assert_eq!(gone.hurt_permille, 1000);
        assert!(gone.critical && gone.down && gone.moves());
    }

    #[test]
    fn statuses_change_sight() {
        let statuses = vec![
            HealthStatus::KnockedDown,
            HealthStatus::Pale,
            HealthStatus::NoBreath,
            HealthStatus::Blurred,
        ];
        let v = Vision::of(&view(10_000, Stage::Fine, statuses));
        assert!(v.down && v.pale && v.breathless && v.blurred && !v.blind && !v.critical);
        let blind = Vision::of(&view(10_000, Stage::Fine, vec![HealthStatus::Blind]));
        assert!(blind.blind && !blind.moves());
    }
}
