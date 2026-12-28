//! What each kind of alert is called and how it behaves (`alerts.ron`).

use serde::{Deserialize, Serialize};

use super::Defs;

/// What an alert is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AlertKind {
    Fire,
    ReactorFault,
    LowFuel,
    Vacuum,
    LowOxygen,
    HighCo2,
    LowFood,
    Hunger,
    /// Someone may break down soon.
    NearBreakdown,
    Breakdown,
    Hostiles,
    RaidComing,
    /// Micrometeoroids are about to hit.
    Meteoroids,
    CrewDown,
    /// Something planned is to be of what there is too little of.
    NoMaterials,
    /// One of the crew's dead has no drawer to go to.
    MorgueFull,
}

impl AlertKind {
    pub const ALL: [AlertKind; 16] = [
        Self::Fire,
        Self::ReactorFault,
        Self::LowFuel,
        Self::Vacuum,
        Self::LowOxygen,
        Self::HighCo2,
        Self::LowFood,
        Self::Hunger,
        Self::NearBreakdown,
        Self::Breakdown,
        Self::Hostiles,
        Self::RaidComing,
        Self::Meteoroids,
        Self::CrewDown,
        Self::NoMaterials,
        Self::MorgueFull,
    ];
}

/// One kind of alert: see `alerts.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertDef {
    pub kind: AlertKind,
    pub name: String,
    pub deadly: bool,
    pub slows: bool,
    /// In seconds.
    pub again: u32,
    pub advice: String,
}

impl Defs {
    /// What `kind` is called and how it behaves.
    pub fn alert(&self, kind: AlertKind) -> &AlertDef {
        &self.alerts[self.alert_rank(kind)]
    }

    /// How far up `kind` is shown, from 0: its place in `alerts.ron`.
    pub fn alert_rank(&self, kind: AlertKind) -> usize {
        let mut all = self.alerts.iter();
        all.position(|a| a.kind == kind)
            .expect("validated definitions cover every alert")
    }

    /// Check `alerts.ron`: every kind once.
    pub(super) fn validate_alerts(&self) -> Result<(), String> {
        for kind in AlertKind::ALL {
            if self.alerts.iter().filter(|a| a.kind == kind).count() != 1 {
                return Err(format!("alerts.ron: {kind:?} needs exactly 1 entry"));
            }
        }
        Ok(())
    }
}
