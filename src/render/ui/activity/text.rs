//! Fitting an entry's text into the panel.

use crate::render::ui::widgets::text_width;

/// `text` broken between words into lines at most `room` pixels wide.
pub fn wrap(text: &str, size: u32, room: i32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split(' ') {
        let line = lines.last_mut().expect("never empty");
        let longer = match line.is_empty() {
            true => word.to_string(),
            false => format!("{line} {word}"),
        };
        if line.is_empty() || text_width(&longer, size) <= room {
            *line = longer;
        } else {
            lines.push(word.to_string());
        }
    }
    lines
}

/// `text`, cut short with "…" if it is wider than `room` pixels.
pub fn shorten(text: &str, size: u32, room: i32) -> String {
    if text_width(text, size) <= room {
        return text.to_string();
    }
    let mut kept = text.to_string();
    while !kept.is_empty() && text_width(&kept, size) + text_width("…", size) > room {
        kept.pop();
    }
    format!("{}…", kept.trim_end())
}
