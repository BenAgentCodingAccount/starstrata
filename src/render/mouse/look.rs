//! What the player sees of a tile: the hover tooltip, the detailed look
//! window ([`LookScreen`]) and the hover outline.

use super::*;
use crate::game::view::crafting::Seen;
use crate::render::ui::widgets::{plain_lines, Rich};
use crate::render::ui::{theme, Anchor, MenuLook, UiElement};

/// The hover tooltip's lines for `look`. A dark tile shows only "Too dark
/// to see" (unless `lit`, lighting off, makes everything visible). With
/// `debug` (F3) the air, temperature, light, power network, coordinates
/// and grid follow, dark or not.
pub fn tooltip_lines(look: &TileLook, debug: bool, lit: bool) -> Vec<String> {
    let mut lines = if look.dark() && !lit {
        vec!["Too dark to see".to_string()]
    } else {
        seen_lines(look, lit)
    };
    if debug {
        lines.extend(debug_lines(look));
    }
    lines
}

/// What the player sees on the tile ([`tile_lines`]), then one line for
/// each level seen through its floor: "Below: Floor, Engineer", "2 levels
/// down: ...", or that it is too dark there (unless `lit`).
fn seen_lines(look: &TileLook, lit: bool) -> Vec<String> {
    let mut lines = tile_lines(look);
    let mut below = look.below.as_deref();
    let mut depth = 1;
    while let Some(b) = below {
        let at = match depth {
            1 => "Below".to_string(),
            n => format!("{n} levels down"),
        };
        let what = if b.dark() && !lit {
            "too dark to see".to_string()
        } else {
            tile_lines(b).join(", ")
        };
        lines.push(format!("{at}: {what}"));
        below = b.below.as_deref();
        depth += 1;
    }
    lines
}

/// What the player sees on the tile itself: its name and state, power, a
/// site, the decoration, crew and items; only "Roof" for a room seen
/// through Space.
fn tile_lines(look: &TileLook) -> Vec<String> {
    if look.roof {
        return vec!["Roof".to_string()];
    }
    let mut lines = vec![look.tile_label()];
    match look.bad_air {
        Some(crate::game::look::BadAir::TooLittleOxygen) => {
            lines.push("Too little oxygen to breathe".to_string());
        }
        Some(crate::game::look::BadAir::TooMuchCarbonDioxide) => {
            lines.push("Stale air: too much carbon dioxide".to_string());
        }
        None => {}
    }
    use crate::game::mining::Status as Mining;
    let switched_off = matches!(look.state, Some(TileState::Machine { on: false }))
        || look
            .mining
            .as_ref()
            .is_some_and(|m| m.status == Mining::Off);
    if look.power_draw > 0 && !switched_off {
        lines.push(if look.powered { "Powered" } else { "No power" }.to_string());
    }
    if let Some(battery) = &look.battery {
        lines.push(battery.label());
    }
    // Without power the line above says so.
    let mining = look.mining.as_ref();
    let mining = mining.filter(|m| m.status != Mining::Unpowered);
    lines.extend(mining.map(|m| m.label.clone()));
    lines.extend(look.ores.clone());
    lines.extend(look.refining.clone());
    lines.extend(look.growing.clone());
    lines.extend(look.fabricating.clone());
    lines.extend(look.sensing.clone().filter(|_| look.powered));
    if let Some(site) = &look.site {
        lines.push(format!("Construction: {site}"));
    }
    for fixture in &look.fixtures {
        lines.push(fixture.label());
    }
    if let Some(deco) = &look.decoration {
        let faulty = if deco.faulty {
            " (faulty, leaking heat)"
        } else {
            ""
        };
        lines.push(format!("{}{faulty}", deco.name));
    }
    if look.player {
        lines.push("You".to_string());
    }
    for crew in &look.crew {
        lines.push(format!("{} ({})", crew.name, crew.role));
    }
    for item in &look.items {
        let mut line = item.name.clone();
        if item.count > 1 {
            line.push_str(&format!(" x{}", item.count));
        }
        if let Some(like) = &item.like {
            line.push_str(&format!(" ({like})"));
        }
        lines.push(line);
    }
    lines
}

/// The F3 extras.
fn debug_lines(look: &TileLook) -> Vec<String> {
    let mut lines = Vec::new();
    match (look.pressure_pa, look.temperature_ck) {
        (Some(pa), Some(ck)) => {
            lines.push(format!(
                "Air {:.1} kPa, {:.1} K",
                pa as f64 / 1000.0,
                f64::from(ck) / 100.0
            ));
            if let Some((o2, co2)) = look.breath_pa {
                lines.push(format!(
                    "O2 {:.1} kPa, CO2 {:.2} kPa",
                    o2 as f64 / 1000.0,
                    co2 as f64 / 1000.0
                ));
            }
        }
        _ => lines.push("No air".to_string()),
    }
    lines.push(format!("Light {}/15", look.light));
    if let Some(net) = look.network {
        let stored = match net.storage {
            0 => String::new(),
            most => format!(", stored {}/{most}", net.stored),
        };
        lines.push(format!(
            "Power network {}: supply {}, demand {}{stored}",
            net.index + 1,
            net.supply,
            net.demand
        ));
    }
    if look.power_draw > 0 {
        lines.push(format!("Draw {}", look.power_draw));
    }
    lines.push(format!(
        "Tile ({}, {}) on grid {}",
        look.x, look.y, look.grid.0
    ));
    lines
}

/// The detailed look (or crew inspect) window: a larger panel in the middle
/// of the screen. Esc, Enter or a click closes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookScreen {
    /// The window's title.
    pub title: String,
    /// Its lines.
    pub lines: Vec<Rich>,
}

impl LookScreen {
    /// The detailed look at a tile: what the tooltip says, plus what a left
    /// click does there.
    pub fn detailed(look: &TileLook) -> Self {
        if look.dark() {
            return Self {
                title: "Detailed look".to_string(),
                lines: vec!["Too dark to see".into()],
            };
        }
        let mut lines = seen_lines(look, false);
        let title = lines.remove(0);
        if let Some(parts) = &look.parts {
            lines.extend(parts.lines(Seen::Closely));
        }
        if let Some(label) = use_label(look) {
            lines.push(format!("Left click: {label}"));
        }
        if lines.is_empty() {
            lines.push("Nothing else to see".to_string());
        }
        Self {
            title,
            lines: plain_lines(lines),
        }
    }

    /// Inspect the crew member `id` on the tile: passive, they are not
    /// disturbed. ("Talk" comes later.)
    pub fn inspect(look: &TileLook, id: u64) -> Self {
        match look.crew.iter().find(|c| c.id == id) {
            Some(crew) if !look.dark() => Self {
                title: crew.name.clone(),
                lines: [
                    format!("Role: {}", crew.role),
                    format!("Now: {}", crew.doing),
                ]
                .into_iter()
                .chain(
                    crew.injuries
                        .iter()
                        .flat_map(crate::render::medical_text::injury_lines),
                )
                .chain(gear_lines(&crew.gear))
                .map(Rich::from)
                .collect(),
            },
            Some(_) => Self {
                title: "Inspect".to_string(),
                lines: vec!["Too dark to see".into()],
            },
            None => Self::detailed(look),
        }
    }

    /// A health analyzer's readout of `scan`, titled `title`.
    pub fn scan(
        defs: &crate::game::defs::Defs,
        scan: &crate::game::view::ScanView,
        title: String,
    ) -> Self {
        Self {
            title,
            lines: crate::render::medical_text::scan_lines(defs, scan),
        }
    }

    /// A key: Esc or Enter closes.
    pub fn handle(&mut self, input: StarstrataInput) -> MenuEffect {
        match input {
            StarstrataInput::Back | StarstrataInput::Confirm => MenuEffect::Close,
            _ => MenuEffect::None,
        }
    }

    /// The window's element.
    pub fn element(&self, win_w: u32, win_h: u32) -> UiElement {
        UiElement::Menu {
            anchor: Anchor::Center,
            x: (win_w / 2) as i32,
            y: win_h / 2,
            title: self.title.clone(),
            rows: self.lines.clone(),
            dimmed: vec![false; self.lines.len()],
            selected: None,
            size: 1800,
            closable: true,
            look: MenuLook::Text,
            hint: "Esc: close".to_string(),
        }
    }
}

/// The look window's lines for a crew member's gear: "Wearing:" and one
/// "  Slot: Item" line per filled slot, or nothing for none.
fn gear_lines(gear: &[(String, String)]) -> Vec<String> {
    if gear.is_empty() {
        return Vec::new();
    }
    let worn = gear.iter().map(|(slot, item)| format!("  {slot}: {item}"));
    std::iter::once("Wearing:".to_string())
        .chain(worn)
        .collect()
}

/// The tooltip element: a text block in the bottom-right corner.
pub fn tooltip_element(lines: Vec<String>, win_w: u32, win_h: u32) -> UiElement {
    UiElement::TextBlock {
        anchor: Anchor::BottomRight,
        x: win_w.saturating_sub(theme::SCREEN_MARGIN as u32) as i32,
        y: win_h.saturating_sub(10),
        lines: plain_lines(lines),
        size: 1600,
    }
}

/// The hover outline element for view-grid tile `(x, y)`.
pub fn outline_element(x: u16, y: u16) -> UiElement {
    UiElement::TileOutline {
        x: u32::from(x),
        y: u32::from(y),
        color: (255, 230, 120, 230),
    }
}
