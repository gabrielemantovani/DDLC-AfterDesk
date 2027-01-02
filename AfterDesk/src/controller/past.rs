//! The History page: what was said before.

use super::{Controller, Menu, SettingsPage};
use crate::ai::response::tidy_saying;
use crate::character::Character;
use crate::history::ChatEntry;

/// Entries scrolled by one press of a button or notch of the wheel.
pub const STEP: isize = 3;

/// About as many as fill the page, so it can't be scrolled up to nothing.
const FIRST_PAGE: usize = 8;

pub struct Log {
    lines: Vec<String>,
    /// The last line shown is the one before this.
    end: usize,
}

/// What the user did, without what only the model needs to know.
fn shorten(action: &str) -> String {
    let action = action.split(" (Playing on ").next().unwrap_or(action);
    match action.find(": \"") {
        Some(_) => action.split("\" (Choice ").next().map_or(String::new(), |said| {
            if said.len() < action.len() { format!("{said}\"") } else { said.to_string() }
        }),
        None => action.split_inclusive(". ").next().unwrap_or(action).trim_end().to_string(),
    }
}

fn lines(entries: &[ChatEntry], character: Character) -> Vec<String> {
    let mut lines = Vec::new();
    let mut day = String::new();
    for entry in entries {
        let (ChatEntry::UserAction { timestamp, .. }
        | ChatEntry::CharacterResponse { timestamp, .. }) = entry;
        let date = crate::util::local_time(timestamp).map(|time| time.date().to_string());
        if let Some(date) = date.filter(|date| *date != day) {
            lines.push(format!("~ {date} ~"));
            day = date;
        }
        match entry {
            ChatEntry::UserAction { action, .. } => lines.push(shorten(action)),
            ChatEntry::CharacterResponse { sayings, .. } => {
                for saying in sayings.iter().flat_map(|saying| tidy_saying(saying, character)) {
                    lines.push(match saying.split_once(" says: ") {
                        Some((name, said)) if Character::ALL.iter().any(|c| c.name() == name) => {
                            format!("{name}: {said}")
                        }
                        // Narration names her itself.
                        _ if !saying.starts_with('"') => saying,
                        _ => format!("{character}: {saying}"),
                    });
                }
            }
        }
    }
    lines
}

impl Controller {
    /// What the History page shows, newest last: the lines up to where it is scrolled.
    pub fn log(&self) -> Option<&[String]> {
        let open = self.menu == Menu::Settings(SettingsPage::History);
        self.log.as_ref().filter(|_| open).map(|log| &log.lines[..log.end])
    }

    pub(super) fn open_log(&mut self) {
        let character = self.config.character;
        let lines = lines(self.services.history.entries(character), character);
        self.log = Some(Log { end: lines.len(), lines });
    }

    /// Scrolls the History page: forward if positive. Returns whether it is open.
    pub fn scroll_log(&mut self, steps: isize) -> bool {
        if self.log().is_none() {
            return false;
        }
        if let Some(log) = &mut self.log {
            let first = log.lines.len().min(FIRST_PAGE);
            log.end = log.end.saturating_add_signed(steps * STEP).clamp(first, log.lines.len());
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_like_a_script() {
        let entries = [
            ChatEntry::UserAction { timestamp: "2026-12-25 10:00:00".into(), action: "Max: \"Hi\" (Choice 2) (Playing on Max's computer: X.)".into() },
            ChatEntry::CharacterResponse {
                timestamp: "2026-12-25 10:00:05".into(),
                sayings: vec!["\"Oh!\"".into(), "Yuri smiles.".into(), "Natsuki says: \"Hey.\"".into()],
                expression: String::new(),
                pose: String::new(),
                style: String::new(),
                actions: Vec::new(),
            },
        ];
        assert_eq!(
            lines(&entries, Character::Yuri),
            ["~ 2026-12-25 ~", "Max: \"Hi\"", "Yuri: \"Oh!\"", "Yuri smiles.", "Natsuki: \"Hey.\""]
        );
    }
}
