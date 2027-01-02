//! What lasts besides the chat and the remembered facts: when she first met the user, their
//! chess games, where they said they were off to, and which changes to her program Monika
//! knows about.

use std::collections::BTreeMap;
use std::path::PathBuf;

use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};

use crate::character::Character;
use crate::games::Match;
use crate::games::chess::championship::Championship;
use crate::util::{read_if_exists, set_aside, write_private_json};

/// Games beyond this are no longer counted.
const MAX_MATCHES: usize = 500;
/// The mistakes in this many games are the user's habits.
const RECENT_MATCHES: usize = 10;

/// The user has gone to do something else.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Away {
    /// "to sleep"
    pub what: String,
    /// The user's time.
    pub since: NaiveDateTime,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    met: BTreeMap<String, NaiveDate>,
    chess: BTreeMap<String, Vec<Match>>,
    championship: Championship,
    away: Option<Away>,
    changes_seen: Option<usize>,
    /// The day of her last habit, and how many she had on it.
    habits: Option<(NaiveDate, u32)>,
}

pub struct Keepsakes {
    path: PathBuf,
    kept: Kept,
    /// Off if the file holds something unusable that couldn't be moved out of the way.
    writable: bool,
}

/// How the games of chess between the user and her went.
#[derive(Debug, Default, PartialEq)]
pub struct Rivalry {
    pub user: usize,
    pub her: usize,
    pub draws: usize,
    /// What the user got wrong at least three times lately, most often first.
    pub habits: Vec<(String, usize)>,
    /// The first move they nearly always make.
    pub first: Option<String>,
}

impl Keepsakes {
    pub fn open(path: PathBuf) -> Self {
        let read = read_if_exists(&path).map_err(|e| e.to_string());
        let parsed = read.and_then(|text| match text {
            Some(text) => serde_json::from_str(&text).map_err(|e| e.to_string()),
            None => Ok(Kept::default()),
        });
        let (kept, writable) = match parsed {
            Ok(kept) => (kept, true),
            Err(reason) => (Kept::default(), set_aside(&path, &reason)),
        };
        Self { path, kept, writable }
    }

    /// The day they first talked; `day` if it isn't known yet.
    pub fn met(&mut self, character: Character, day: NaiveDate) -> NaiveDate {
        if let Some(met) = self.kept.met.get(character.key()) {
            return *met;
        }
        self.kept.met.insert(character.key().into(), day);
        self.save();
        day
    }

    /// Counts one more of her habits on `day`, unless there were `most` already.
    pub fn count_habit(&mut self, day: NaiveDate, most: u32) -> bool {
        let today = self.kept.habits.filter(|(last, _)| *last == day).map_or(0, |(_, n)| n);
        if today >= most {
            return false;
        }
        self.kept.habits = Some((day, today + 1));
        self.save();
        true
    }

    pub fn add_match(&mut self, character: Character, game: Match) {
        let games = self.kept.chess.entry(character.key().into()).or_default();
        // Taken back and finished again, it is still one game.
        if games.last().is_some_and(|last| last.id == game.id) {
            games.pop();
        }
        games.push(game);
        let excess = games.len().saturating_sub(MAX_MATCHES);
        games.drain(..excess);
        self.save();
    }

    pub fn championship(&self) -> &Championship {
        &self.kept.championship
    }

    pub fn play_championship<T>(&mut self, change: impl FnOnce(&mut Championship) -> T) -> T {
        let result = change(&mut self.kept.championship);
        self.save();
        result
    }

    /// `None` before their first game.
    pub fn rivalry(&self, character: Character) -> Option<Rivalry> {
        let games = self.kept.chess.get(character.key()).filter(|games| !games.is_empty())?;
        let count = |won| games.iter().filter(|game| game.user_won == won).count();
        let recent = &games[games.len().saturating_sub(RECENT_MATCHES)..];
        let mut habits = BTreeMap::new();
        for slip in recent.iter().flat_map(|game| &game.slips) {
            *habits.entry(slip.clone()).or_insert(0) += 1;
        }
        let mut habits: Vec<_> = habits.into_iter().filter(|(_, times)| *times >= 3).collect();
        habits.sort_by_key(|(_, times)| std::cmp::Reverse(*times));
        let first = &recent[recent.len() - 1].first;
        // With black there is no first move of theirs.
        let usual = recent.iter().filter(|game| !first.is_empty() && game.first == *first).count();
        Some(Rivalry {
            user: count(Some(true)),
            her: count(Some(false)),
            draws: count(None),
            habits,
            first: (usual >= 3 && usual * 4 >= recent.len() * 3).then(|| first.clone()),
        })
    }

    pub fn away(&self) -> Option<&Away> {
        self.kept.away.as_ref()
    }

    pub fn set_away(&mut self, away: Option<Away>) {
        if self.kept.away != away {
            self.kept.away = away;
            self.save();
        }
    }

    /// How many of the changes Monika has noticed. `None` until that is first set.
    pub fn changes_seen(&self) -> Option<usize> {
        self.kept.changes_seen
    }

    pub fn see_changes(&mut self, seen: usize) {
        if self.kept.changes_seen != Some(seen) {
            self.kept.changes_seen = Some(seen);
            self.save();
        }
    }

    /// Everything that is about the user.
    pub fn clear(&mut self) {
        self.kept = Kept { changes_seen: self.kept.changes_seen, ..Kept::default() };
        self.save();
    }

    fn save(&self) {
        if !self.writable {
            return;
        }
        if let Err(e) = write_private_json(&self.path, &self.kept) {
            log::error!("Failed to save keepsakes to {}: {e}", self.path.display());
        }
    }
}

impl Rivalry {
    /// For the model, after a game.
    pub fn describe(&self, user: &str, name: &str) -> String {
        let Self { user: won, her, draws, habits, first } = self;
        let mut text =
            format!("In all their games of chess {user} has won {won} and {name} {her}, with {draws} drawn.");
        if let Some((slip, times)) = habits.first() {
            text.push_str(&format!(" {name} knows {user}'s weak spot: lately they {slip} {times} times."));
        }
        if let Some(first) = first {
            text.push_str(&format!(" They nearly always begin with {first}."));
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn games_are_counted_once_and_outlast_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("keepsakes.json");
        let mut kept = Keepsakes::open(path.clone());
        assert_eq!(kept.rivalry(Character::Yuri), None);
        let game = |id: usize, user_won, slip: &str| Match {
            id: id.to_string(),
            user_won,
            first: "e4".into(),
            slips: vec![slip.into()],
        };
        let knight = "left a knight where it could be taken";
        kept.add_match(Character::Yuri, game(1, Some(false), knight));
        kept.add_match(Character::Yuri, game(1, Some(true), knight));
        kept.add_match(Character::Yuri, game(2, None, knight));
        kept.add_match(Character::Yuri, game(3, Some(false), "missed a fork"));
        kept.add_match(Character::Yuri, game(4, Some(false), knight));

        let kept = Keepsakes::open(path.clone());
        let rivalry = kept.rivalry(Character::Yuri).unwrap();
        assert_eq!((rivalry.user, rivalry.her, rivalry.draws), (1, 2, 1));
        assert_eq!(rivalry.habits, [(knight.to_string(), 3)]);
        assert_eq!(rivalry.first.as_deref(), Some("e4"));
        assert!(rivalry.describe("Max", "Yuri").contains("Max has won 1 and Yuri 2, with 1 drawn."));
        assert_eq!(kept.rivalry(Character::Monika), None);

        std::fs::write(&path, "[oops").unwrap();
        assert_eq!(Keepsakes::open(path).rivalry(Character::Yuri), None);
        assert!(dir.path().join("keepsakes.json.bak").is_file());
    }

    #[test]
    fn the_first_day_stays() {
        let dir = tempfile::tempdir().unwrap();
        let day = |day: &str| day.parse::<NaiveDate>().unwrap();
        let mut kept = Keepsakes::open(dir.path().join("k.json"));
        assert_eq!(kept.met(Character::Yuri, day("2026-09-20")), day("2026-09-20"));
        assert_eq!(kept.met(Character::Yuri, day("2026-12-27")), day("2026-09-20"));
        kept.see_changes(3);
        kept.clear();
        assert_eq!(kept.met(Character::Yuri, day("2026-12-27")), day("2026-12-27"));
        assert_eq!(kept.changes_seen(), Some(3), "that isn't about the user");
    }
}
