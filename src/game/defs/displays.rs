//! What signs and screens can say (`displays.ron`): the names stations
//! are given, the departments and the pictures.

use serde::{Deserialize, Serialize};

use super::Defs;
use crate::game::world::Shows;

/// A department's number (`id` in `displays.ron`), as saves store it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DepartmentId(pub u16);

/// A picture's number (`id` in `displays.ron`), as saves store it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PictureId(pub u16);

/// A part of a station, as signs name it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepartmentDef {
    pub id: DepartmentId,
    pub name: String,
    /// The colour it is known by.
    pub color: (u8, u8, u8),
    /// The emblem of `paint.ron` it goes by.
    pub emblem: super::EmblemId,
}

/// A picture to look at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureDef {
    pub id: PictureId,
    pub name: String,
    /// Its key, under `assets/sprites/`.
    pub sprite: String,
}

/// All of `displays.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplaysDef {
    /// What a new game's station may be called.
    pub station_names: Vec<String>,
    pub departments: Vec<DepartmentDef>,
    pub pictures: Vec<PictureDef>,
}

impl DisplaysDef {
    pub fn department(&self, id: DepartmentId) -> Option<&DepartmentDef> {
        self.departments.iter().find(|d| d.id == id)
    }

    pub fn picture(&self, id: PictureId) -> Option<&PictureDef> {
        self.pictures.iter().find(|d| d.id == id)
    }

    /// Whether what a screen `shows` is there to show.
    pub fn knows(&self, shows: Shows) -> bool {
        match shows {
            Shows::Department(id) => self.department(id).is_some(),
            Shows::Picture(id) => self.picture(id).is_some(),
            _ => true,
        }
    }

    /// A station's name: which of them, by any number.
    pub fn station_name(&self, by: u64) -> &str {
        let n = self.station_names.len().max(1) as u64;
        let name = self.station_names.get((by % n) as usize);
        name.map_or("Station", String::as_str)
    }

    /// Everything a screen can show, in the order it is offered.
    pub fn all_shows(&self) -> Vec<Shows> {
        use Shows::*;
        let departments = self.departments.iter().map(|d| Department(d.id));
        [Name, Clock, Power, Fuel, Alerts, Crew, Machines]
            .into_iter()
            .chain(departments)
            .chain(self.pictures.iter().map(|p| Picture(p.id)))
            .collect()
    }
}

impl Defs {
    /// Check `displays.ron`: numbers used once, emblems that there are.
    pub(super) fn validate_displays(&self) -> Result<(), String> {
        let DisplaysDef {
            station_names,
            departments,
            pictures,
        } = &self.displays;
        if station_names.is_empty() {
            return Err("displays.ron: no station names".into());
        }
        for (i, def) in departments.iter().enumerate() {
            if departments[..i].iter().any(|d| d.id == def.id) {
                return Err(format!("displays.ron: department {} twice", def.id.0));
            }
            if self.paint.emblem(def.emblem).is_none() {
                return Err(format!("displays.ron: {} has no emblem", def.name));
            }
        }
        for (i, def) in pictures.iter().enumerate() {
            if pictures[..i].iter().any(|d| d.id == def.id) {
                return Err(format!("displays.ron: picture {} twice", def.id.0));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_go_round_and_a_number_used_twice_is_refused() {
        let mut defs = Defs::builtin().clone();
        let names = defs.displays.station_names.len() as u64;
        assert!(names >= 30);
        let of = |by| defs.displays.station_name(by).to_string();
        assert_eq!(of(3), of(3 + names));
        assert_ne!(of(3), of(4));
        defs.displays.departments[1].id = defs.displays.departments[0].id;
        assert!(defs.validate_displays().is_err());
    }

    #[test]
    fn station_names_fit_a_button() {
        for name in &Defs::builtin().displays.station_names {
            assert!((4..=18).contains(&name.chars().count()), "{name}");
        }
    }
}
