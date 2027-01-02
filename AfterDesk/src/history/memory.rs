//! What each character remembers about the user for good: short facts the model asks to
//! keep in its replies. Unlike the chat history they are always in the prompt, so they
//! outlast it, and resetting a conversation doesn't clear them.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::character::Character;
use crate::util::{read_if_exists, set_aside, write_private_json};

/// The oldest facts make room beyond this: every one is sent with every message.
const MAX_FACTS: usize = 200;
const MAX_FACT_CHARS: usize = 200;
/// Those are kept as well, without being sent, so that nothing is lost for good.
const MAX_OLD_FACTS: usize = 2000;

/// Whether `new` says everything `old` does and more: "Has a dog." and "Has a dog named Rex."
fn covers(new: &str, old: &str) -> bool {
    let words = |text: &str| -> std::collections::BTreeSet<String> {
        let text = text.to_lowercase();
        text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
    };
    let old = words(old);
    old.len() > 2 && old.is_subset(&words(new))
}

pub struct MemoryStore {
    path: PathBuf,
    facts: BTreeMap<String, Vec<String>>,
    /// Off if the file holds something unusable that couldn't be moved out of the way.
    writable: bool,
}

impl MemoryStore {
    pub fn open(path: PathBuf) -> Self {
        let read = read_if_exists(&path).map_err(|e| e.to_string());
        let parsed = read.and_then(|text| match text {
            Some(text) => serde_json::from_str(&text).map_err(|e| e.to_string()),
            None => Ok(BTreeMap::new()),
        });
        let (facts, writable) = match parsed {
            Ok(facts) => (facts, true),
            Err(reason) => (BTreeMap::new(), set_aside(&path, &reason)),
        };
        Self { path, facts, writable }
    }

    pub fn facts(&self, character: Character) -> &[String] {
        self.facts.get(character.key()).map_or(&[], Vec::as_slice)
    }

    /// Drops the facts numbered (from 1) in `forget`, then adds the new ones.
    pub fn update(&mut self, character: Character, remember: &[String], forget: &[usize]) {
        let facts = self.facts.entry(character.key().into()).or_default();
        let before = facts.clone();
        let mut number = 0;
        facts.retain(|_| {
            number += 1;
            !forget.contains(&number)
        });
        for fact in remember {
            let fact: String = fact.trim().chars().take(MAX_FACT_CHARS).collect();
            if !fact.is_empty() && !facts.iter().any(|f| f.eq_ignore_ascii_case(&fact)) {
                facts.retain(|old| !covers(&fact, old));
                facts.push(fact);
            }
        }
        let excess = facts.len().saturating_sub(MAX_FACTS);
        let dropped: Vec<String> = facts.drain(..excess).collect();
        let changed = *facts != before;
        if !dropped.is_empty() {
            let old = self.facts.entry(format!("{} (old)", character.key())).or_default();
            old.extend(dropped);
            let excess = old.len().saturating_sub(MAX_OLD_FACTS);
            old.drain(..excess);
        }
        if changed {
            self.save();
        }
    }

    pub fn clear(&mut self) {
        self.facts.clear();
        self.save();
    }

    fn save(&self) {
        if !self.writable {
            return;
        }
        if let Err(e) = write_private_json(&self.path, &self.facts) {
            log::error!("Failed to save memories to {}: {e}", self.path.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fuller_fact_replaces_the_shorter_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("memories.json");
        let mut store = MemoryStore::open(path.clone());
        for fact in ["The user has a dog.", "His sister is Anna.", "The user has a dog named Rex.", "His brother is Anton."] {
            store.update(Character::Yuri, &[fact.to_string()], &[]);
        }
        let facts = ["His sister is Anna.", "The user has a dog named Rex.", "His brother is Anton."];
        assert_eq!(store.facts(Character::Yuri), facts);
        let many: Vec<String> = (0..MAX_FACTS).map(|i| format!("Fact {i}.")).collect();
        store.update(Character::Yuri, &many, &[]);
        assert_eq!(store.facts(Character::Yuri).len(), MAX_FACTS);
        assert_eq!(MemoryStore::open(path).facts["yuri (old)"], facts);
    }

    #[test]
    fn remembers_forgets_and_reloads() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("memories.json");
        let say = |facts: &[&str]| facts.iter().map(|f| f.to_string()).collect::<Vec<_>>();
        let mut store = MemoryStore::open(path.clone());
        store.update(Character::Yuri, &say(&["Likes tea.", " ", "Has a dog.", "likes TEA."]), &[]);
        assert_eq!(store.facts(Character::Yuri), ["Likes tea.", "Has a dog."]);
        store.update(Character::Yuri, &say(&["Has a cat."]), &[2, 9]);

        let mut store = MemoryStore::open(path.clone());
        assert_eq!(store.facts(Character::Yuri), ["Likes tea.", "Has a cat."]);
        assert!(store.facts(Character::Monika).is_empty());

        let many: Vec<String> = (0..300).map(|i| format!("Fact {i}.")).collect();
        store.update(Character::Yuri, &many, &[]);
        assert_eq!(store.facts(Character::Yuri).len(), MAX_FACTS);
        assert_eq!(store.facts(Character::Yuri).last().unwrap(), "Fact 299.");

        // A broken file is set aside, not lost.
        std::fs::write(&path, "{oops").unwrap();
        assert!(MemoryStore::open(path.clone()).facts(Character::Yuri).is_empty());
        assert!(dir.path().join("memories.json.bak").is_file());
        std::fs::write(&path, b"\xff\xfe not text").unwrap();
        MemoryStore::open(path).update(Character::Yuri, &say(&["New."]), &[]);
        assert_eq!(std::fs::read(dir.path().join("memories.json.bak")).unwrap()[0], 0xff);
    }
}
