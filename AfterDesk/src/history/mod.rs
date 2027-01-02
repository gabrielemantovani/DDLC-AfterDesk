//! Per-character chat history.
//!
//! Each character has their own "channel" so switching characters never loses context.
//! Storage is behind the [`HistoryRepository`] trait so the backend can be swapped (e.g.
//! for SQLite) without touching the conversation logic.

mod json;
mod keepsakes;
mod memory;
mod recall;

pub use json::JsonHistoryRepository;
pub use keepsakes::{Away, Keepsakes, Rivalry};
pub use memory::MemoryStore;
pub use recall::{recall, said_by_user};

use crate::character::Character;

#[derive(Debug, Clone, PartialEq)]
pub enum ChatEntry {
    /// Something the user did ("Max clicked Monika.", a chat message, ...).
    UserAction { timestamp: String, action: String },
    /// A condensed record of one AI reply.
    CharacterResponse {
        timestamp: String,
        sayings: Vec<String>,
        expression: String,
        pose: String,
        style: String,
        actions: Vec<String>,
    },
}

impl ChatEntry {
    pub fn user_action(action: impl Into<String>) -> Self {
        ChatEntry::UserAction {
            timestamp: crate::util::timestamp_now(),
            action: action.into(),
        }
    }

    /// The same moment as `listener` remembers it, who was there too. In `teller`'s own
    /// history her lines are plain and everybody else's start with who says them.
    pub fn as_heard_by(&self, listener: Character, teller: Character) -> Self {
        let mut entry = self.clone();
        match &mut entry {
            ChatEntry::UserAction { action, .. } => {
                *action = format!("(Together with {teller}) {action}");
            }
            ChatEntry::CharacterResponse { sayings, expression, pose, style, actions, .. } => {
                for saying in sayings {
                    let own = format!("{listener} says: ");
                    let named = Character::ALL
                        .iter()
                        .any(|c| saying.starts_with(&format!("{c} says: ")));
                    if let Some(said) = saying.strip_prefix(&own) {
                        *saying = said.to_string();
                    } else if !named {
                        *saying = format!("{teller} says: {saying}");
                    }
                }
                *expression = "neutral".into();
                *pose = "neutral".into();
                style.clear(); // It is what the teller wore.
                actions.clear();
            }
        }
        entry
    }
}

pub trait HistoryRepository {
    fn entries(&self, channel: Character) -> &[ChatEntry];
    fn append(&mut self, channel: Character, entry: ChatEntry);
    /// Takes back the last entry (a message that never got through).
    fn remove_last(&mut self, channel: Character);
    fn clear_channel(&mut self, channel: Character);
    /// Puts everything into the main file.
    fn flush(&mut self);
}
