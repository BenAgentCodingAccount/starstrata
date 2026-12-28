//! Which part of the station a window belongs to: a short tab on its top
//! edge has the colour that part's floors are painted in, so that windows
//! are told apart at a glance.

use super::theme::Rgba;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dept {
    /// Nowhere in particular: menus and settings.
    #[default]
    None,
    /// Flying, the map, alerts and the log.
    Command,
    /// Power, air, pipes and building.
    Engineering,
    /// Making, keeping and trading things.
    Cargo,
    Medical,
    /// Plants and food.
    Garden,
    /// Signals.
    Signals,
    /// People and what is theirs.
    Crew,
}

impl Dept {
    /// The one a console with `tag` ("PWR-1") is in.
    pub fn of_tag(tag: &str) -> Self {
        match tag.split('-').next().unwrap_or("") {
            "NAV" | "ALR" => Dept::Command,
            "IND" | "PRD" | "TRD" => Dept::Cargo,
            "MED" => Dept::Medical,
            "HYD" | "GAL" => Dept::Garden,
            "SIG" => Dept::Signals,
            "PWR" | "ENG" | "AIR" | "ENV" | "PIP" | "WAT" | "SUB" | "YRD" => Dept::Engineering,
            _ => Dept::None,
        }
    }

    /// Its paint (`assets/defs/paint.ron`).
    pub fn color(self) -> Rgba {
        match self {
            Dept::None => (140, 143, 152, 255),
            Dept::Command => (56, 130, 220, 255),
            Dept::Engineering => (232, 130, 45, 255),
            Dept::Cargo => (163, 158, 92, 255),
            Dept::Medical => (38, 176, 162, 255),
            Dept::Garden => (62, 163, 80, 255),
            Dept::Signals => (150, 82, 204, 255),
            Dept::Crew => (226, 233, 236, 255),
        }
    }
}
