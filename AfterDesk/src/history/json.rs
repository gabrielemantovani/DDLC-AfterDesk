//! JSON-file backed history, compatible with the original `data/chat_sessions.json`
//! (format version 2).

use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

use serde_json::{Value, json};

use super::{ChatEntry, HistoryRepository};
use crate::character::Character;
use crate::util::{read_if_exists, set_aside, write_private_json};

pub const FORMAT_VERSION: i64 = 2;
/// How many messages collect before the main file is rewritten.
const JOURNAL_LIMIT: usize = 200;

pub struct JsonHistoryRepository {
    path: PathBuf,
    channels: BTreeMap<i64, Vec<ChatEntry>>,
    /// Off if the file holds something unusable that couldn't be moved out of the way.
    writable: bool,
    /// Entries in the journal, not yet in the main file.
    journaled: usize,
}

impl JsonHistoryRepository {
    /// Opens the history file, creating it if it is missing. One from an incompatible
    /// version, or that can't be read, is set aside first.
    pub fn open(path: PathBuf) -> Self {
        let mut repo = Self {
            path,
            channels: BTreeMap::new(),
            writable: true,
            journaled: 0,
        };

        let loaded = match read_if_exists(&repo.path) {
            Ok(None) => {
                repo.replay();
                repo.save();
                return repo;
            }
            Ok(Some(text)) => serde_json::from_str::<Value>(&text)
                .map_err(|e| e.to_string())
                .and_then(|value| repo.load(&value)),
            Err(e) => Err(e.to_string()),
        };
        if let Err(reason) = loaded {
            repo.writable = set_aside(&repo.path, &reason);
            // It belongs to the file that was set aside.
            if repo.writable && repo.journal().exists() {
                set_aside(&repo.journal(), &reason);
            }
            repo.save();
        } else {
            repo.replay();
        }
        repo
    }

    fn load(&mut self, value: &Value) -> Result<(), String> {
        let version = value.get("version").and_then(Value::as_i64).unwrap_or(-1);
        if version != FORMAT_VERSION {
            return Err(format!("version {version}, not {FORMAT_VERSION}"));
        }

        let channels = value.get("channels").and_then(Value::as_array);
        for channel in channels.into_iter().flatten() {
            let Some(id) = channel.get("id").and_then(Value::as_i64) else {
                continue;
            };
            let entries = channel
                .get("entries")
                .and_then(Value::as_array)
                .map(|list| list.iter().filter_map(entry_from_json).collect())
                .unwrap_or_default();
            self.channels.insert(id, entries);
        }
        Ok(())
    }

    fn journal(&self) -> PathBuf {
        self.path.with_extension("journal")
    }

    /// Adds the newest entry to the journal, so that the whole history isn't rewritten for
    /// every message.
    fn journal_last(&mut self, id: i64) {
        if !self.writable {
            return;
        }
        let Some(entries) = self.channels.get(&id) else { return };
        let Some(entry) = entries.last() else { return };
        let line = json!({ "id": id, "at": entries.len() - 1, "entry": entry_to_json(entry) });
        let line = if crate::vault::on() {
            crate::vault::seal(line.to_string().as_bytes())
        } else {
            Ok(line.to_string())
        };
        let written = line.and_then(|line| OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.journal())
            // The leading newline ends a line that a crash may have left half written.
            .and_then(|mut file| file.write_all(format!("\n{line}").as_bytes())));
        self.journaled += 1;
        if written.is_err() || self.journaled >= JOURNAL_LIMIT {
            self.save();
        }
    }

    /// Adds what the journal holds and the main file doesn't yet.
    fn replay(&mut self) {
        let Ok(Some(text)) = read_if_exists(&self.journal()) else { return };
        for line in text.lines() {
            let Ok(line) = crate::vault::unseal(line.into()) else {
                // Sealed by another Windows account: kept, not thrown away.
                set_aside(&self.journal(), "sealed by another account");
                break;
            };
            let Ok(value) = serde_json::from_slice::<Value>(&line) else { continue };
            let (Some(id), Some(at)) = (value["id"].as_i64(), value["at"].as_u64()) else {
                continue;
            };
            let entries = self.channels.entry(id).or_default();
            // Any other position is already in the main file.
            if entries.len() as u64 == at
                && let Some(entry) = entry_from_json(&value["entry"])
            {
                entries.push(entry);
            }
        }
        self.save();
    }

    /// Rewrites the main file and empties the journal.
    fn save(&mut self) {
        if !self.writable {
            return;
        }
        let channels: Vec<Value> = self
            .channels
            .iter()
            .map(|(id, entries)| {
                json!({
                    "id": id,
                    "entries": entries.iter().map(entry_to_json).collect::<Vec<_>>(),
                })
            })
            .collect();
        let doc = json!({ "version": FORMAT_VERSION, "channels": channels });
        if let Err(e) = write_private_json(&self.path, &doc) {
            log::error!(
                "Failed to save chat history to {}: {e}",
                self.path.display()
            );
            return;
        }
        let _ = std::fs::remove_file(self.journal());
        self.journaled = 0;
    }
}

impl HistoryRepository for JsonHistoryRepository {
    fn entries(&self, channel: Character) -> &[ChatEntry] {
        self.channels
            .get(&channel.channel_id())
            .map_or(&[], Vec::as_slice)
    }

    fn append(&mut self, channel: Character, entry: ChatEntry) {
        let id = channel.channel_id();
        self.channels.entry(id).or_default().push(entry);
        self.journal_last(id);
    }

    fn remove_last(&mut self, channel: Character) {
        if let Some(entries) = self.channels.get_mut(&channel.channel_id()) {
            entries.pop();
            self.save();
        }
    }

    fn flush(&mut self) {
        self.save();
    }

    fn clear_channel(&mut self, channel: Character) {
        self.channels.remove(&channel.channel_id());
        self.save();
    }

}

fn str_field(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn str_list(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

fn entry_from_json(v: &Value) -> Option<ChatEntry> {
    let timestamp = str_field(v, "timestamp");
    match v.get("type").and_then(Value::as_str)? {
        "user_action" => Some(ChatEntry::UserAction {
            timestamp,
            action: str_field(v, "action"),
        }),
        "character_response" => Some(ChatEntry::CharacterResponse {
            timestamp,
            sayings: str_list(v, "sayings"),
            expression: str_field(v, "expression"),
            pose: str_field(v, "pose"),
            style: str_field(v, "style"),
            actions: str_list(v, "actions"),
        }),
        _ => None,
    }
}

fn entry_to_json(entry: &ChatEntry) -> Value {
    match entry {
        ChatEntry::UserAction { timestamp, action } => json!({
            "timestamp": timestamp,
            "type": "user_action",
            "action": action,
        }),
        ChatEntry::CharacterResponse {
            timestamp,
            sayings,
            expression,
            pose,
            style,
            actions,
        } => json!({
            "timestamp": timestamp,
            "type": "character_response",
            "sayings": sayings,
            "expression": expression,
            "pose": pose,
            "style": style,
            "actions": actions,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unusable_file_is_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("chat_sessions.json");
        let backup = dir.path().join("chat_sessions.json.bak");
        for bad in [&b"\xff\xfe"[..], b"{oops", br#"{"version":99,"channels":[]}"#] {
            std::fs::write(&path, bad).unwrap();
            let mut repo = JsonHistoryRepository::open(path.clone());
            assert_eq!(std::fs::read(&backup).unwrap(), bad);
            repo.append(Character::Yuri, ChatEntry::user_action("Hi"));
            let entries = JsonHistoryRepository::open(path.clone());
            assert_eq!(entries.entries(Character::Yuri).len(), 1);
        }

        // It can't be moved (a folder is in the way): then nothing is written at all.
        std::fs::write(&path, "{oops").unwrap();
        std::fs::remove_file(&backup).unwrap();
        std::fs::create_dir_all(backup.join("full")).unwrap();
        let mut repo = JsonHistoryRepository::open(path.clone());
        repo.append(Character::Yuri, ChatEntry::user_action("Hi"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{oops");
    }

    #[test]
    fn persists_and_reloads() {
        let dir = std::env::temp_dir().join(format!("afterdesk-history-{}", std::process::id()));
        let path = dir.join("chat_sessions.json");
        let _ = std::fs::remove_dir_all(&dir);

        let mut repo = JsonHistoryRepository::open(path.clone());
        repo.append(Character::Yuri, ChatEntry::user_action("hello"));
        repo.append(
            Character::Yuri,
            ChatEntry::CharacterResponse {
                timestamp: "t".into(),
                sayings: vec!["hi".into()],
                expression: "smile".into(),
                pose: "neutral".into(),
                style: "normal".into(),
                actions: vec!["wave".into()],
            },
        );

        let reloaded = JsonHistoryRepository::open(path);
        assert_eq!(
            reloaded.entries(Character::Yuri),
            repo.entries(Character::Yuri)
        );
        assert!(reloaded.entries(Character::Monika).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_journal_survives_a_restart_and_a_half_written_line() {
        use super::*;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("chat_sessions.json");
        let said = |text: &str| ChatEntry::UserAction { timestamp: "t".into(), action: text.into() };
        let journal = path.with_extension("journal");
        let mut repo = JsonHistoryRepository::open(path.clone());
        let empty = std::fs::read_to_string(&path).unwrap();
        repo.append(Character::Monika, said("one"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), empty, "not rewritten");
        let pending = std::fs::read_to_string(&journal).unwrap();
        std::fs::write(&journal, format!("{pending}\n{{\"id\":")).unwrap();
        let repo = JsonHistoryRepository::open(path.clone());
        assert_eq!(repo.entries(Character::Monika), [said("one")]);
        assert!(!journal.exists());
        // Merged but not yet removed, as after a crash: nothing is added twice.
        std::fs::write(&journal, pending).unwrap();
        let mut repo = JsonHistoryRepository::open(path);
        assert_eq!(repo.entries(Character::Monika).len(), 1);
        repo.append(Character::Monika, said("two"));
        repo.clear_channel(Character::Monika);
        assert!(!journal.exists());
    }
}
