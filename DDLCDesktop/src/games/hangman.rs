//! Hangman with words of the poem game, and hearts instead of the gallows. A group guesses
//! together, one letter each.

use super::{Board, PANEL, Shape, Turn, ink, middle, panel, random, rect, text};
use crate::character::Character;
use crate::ui::layout::Rect;
use crate::words;

const HEARTS: usize = 7;
/// Time a girl takes over a letter.
const THINK: f32 = 1.5;
/// From the most to the least common.
const COMMON: &str = "ETAOINSRHLDCUMFPGWYBVKXJQZ";

pub struct Hangman {
    word: String,
    fan: Character,
    guessed: Vec<char>,
    turn: Option<Turn>,
    /// Those who guess as well: nobody unless there is a group.
    girls: Vec<Character>,
    /// Whose turn it is: the user's (0) or one of the girls'.
    up: usize,
    wait: f32,
    said: String,
    who: Option<Character>,
}

impl Hangman {
    pub fn new(here: &[Character]) -> Self {
        let fan = Character::ALL[random(4)];
        let word = loop {
            let word = words::random(fan).to_uppercase();
            if (4..=12).contains(&word.len()) {
                break word;
            }
        };
        let girls = if here.len() > 1 { here.to_vec() } else { Vec::new() };
        Self { word, fan, guessed: Vec::new(), turn: None, girls, up: 0, wait: 0.0, said: String::new(), who: None }
    }

    fn guess(&mut self, letter: char) {
        self.guessed.push(letter);
        // She roots for the user.
        self.turn = Some(if self.word.contains(letter) { Turn::Good } else { Turn::Bad });
        if self.girls.is_empty() {
            return;
        }
        self.said = match self.up {
            0 => String::new(),
            girl => format!("{} says {letter}. ", self.girls[girl - 1]),
        };
        let reacts = self.up.checked_sub(1).unwrap_or_else(|| random(self.girls.len()));
        self.who = Some(self.girls[reacts]);
        self.up = (self.up + 1) % (self.girls.len() + 1);
        self.wait = THINK;
    }

    /// The letter a girl comes up with. The better she is with words, the more she goes for
    /// common ones, and the sooner she sees the word.
    fn idea(&self, girl: Character) -> char {
        let (sees_it, range) = match girl {
            Character::Yuri => (80, 3),
            Character::Monika => (70, 3),
            Character::Natsuki => (50, 5),
            Character::Sayori => (35, 8),
        };
        let missing: Vec<char> = self.word.chars().filter(|c| !self.guessed.contains(c)).collect();
        if missing.len() * 2 <= self.word.len() && random(100) < sees_it {
            return missing[random(missing.len())];
        }
        let left: Vec<char> = COMMON.chars().filter(|c| !self.guessed.contains(c)).collect();
        left[random(range.min(left.len()))]
    }

    fn hearts(&self) -> usize {
        HEARTS - self.guessed.iter().filter(|c| !self.word.contains(**c)).count()
    }

    fn is_solved(&self) -> bool {
        self.word.chars().all(|c| self.guessed.contains(&c))
    }

    fn is_over(&self) -> bool {
        self.is_solved() || self.hearts() == 0
    }

    fn slot(i: usize) -> Rect {
        rect(PANEL.left + 0.05 + (i % 7) as f32 * 0.078, 0.36 + (i / 7) as f32 * 0.07, 0.07, 0.06)
    }
}

impl Board for Hangman {
    fn shapes(&self) -> Vec<Shape> {
        let mut shapes = panel();
        let x = (PANEL.left + PANEL.right) / 2.0;
        let hearts = "♥ ".repeat(self.hearts()) + &"♡ ".repeat(HEARTS - self.hearts());
        shapes.push(text(hearts.trim_end(), (x, 0.1), 4.5, ink::DEEP));
        let shown: Vec<String> = self
            .word
            .chars()
            .map(|c| if self.guessed.contains(&c) || self.is_over() { c } else { '_' }.to_string())
            .collect();
        shapes.push(text(shown.join(" "), (x, 0.2), 4.2, ink::DARK));
        shapes.push(text(format!("{} likes this word.", self.fan), (x, 0.29), 2.4, ink::DEEP));
        for (i, letter) in ('A'..='Z').enumerate() {
            let used = self.guessed.contains(&letter);
            shapes.push(super::fill(Self::slot(i), if used { ink::PAPER } else { ink::PINK }));
            let color = if used { ink::FAINT } else { ink::DARK };
            shapes.push(text(letter.to_string(), middle(Self::slot(i)), 3.0, color));
        }
        shapes
    }

    fn spots(&self) -> Vec<(Rect, usize)> {
        (0..26).map(|i| (Self::slot(i), i)).collect()
    }

    fn click(&mut self, spot: usize) {
        self.key((b'A' + spot.min(25) as u8) as char);
    }

    fn key(&mut self, key: char) {
        let letter = key.to_ascii_uppercase();
        if self.up != 0 || self.is_over() || !letter.is_ascii_uppercase() || self.guessed.contains(&letter) {
            return;
        }
        self.guess(letter);
    }

    fn tick(&mut self, dt: f32, _: Option<(f32, f32)>) {
        if !self.is_moving() {
            return;
        }
        self.wait -= dt;
        if self.wait <= 0.0 {
            self.guess(self.idea(self.girls[self.up - 1]));
        }
    }

    fn is_moving(&self) -> bool {
        self.up != 0 && !self.is_over()
    }

    fn who(&self) -> Option<Character> {
        self.who
    }

    fn status(&self) -> String {
        if self.is_solved() {
            format!("{}You got it!", self.said)
        } else if self.hearts() == 0 {
            format!("{}Out of hearts. It was \"{}\".", self.said, self.word.to_lowercase())
        } else if self.up != 0 {
            format!("{}{} is thinking of a letter...", self.said, self.girls[self.up - 1])
        } else {
            format!("{}Guess a letter: click it or type it.", self.said)
        }
    }

    fn result(&self) -> Option<String> {
        let word = self.word.to_lowercase();
        self.is_over().then(|| {
            if !self.girls.is_empty() {
                let end = if self.is_solved() { "got it" } else { "ran out of guesses" };
                format!("they all guessed together, a letter each, and {end}; the word was \"{word}\"")
            } else if self.is_solved() {
                format!("the user guessed the word \"{word}\" with {} hearts left", self.hearts())
            } else {
                format!("the user ran out of guesses; the word was \"{word}\"")
            }
        })
    }

    fn take_turn(&mut self) -> Option<Turn> {
        self.turn.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wins_and_loses() {
        let game = || Hangman {
            word: "TEA".into(),
            fan: Character::Yuri,
            guessed: Vec::new(),
            ..Hangman::new(&[Character::Yuri])
        };
        let mut won = game();
        "tteaz1".chars().for_each(|c| won.key(c));
        assert!(won.is_solved() && won.hearts() == HEARTS, "repeats and extras don't count");
        assert!(won.result().unwrap().contains("guessed the word \"tea\""));

        let mut lost = game();
        "bcdfghj".chars().for_each(|c| lost.key(c));
        assert!(lost.result().unwrap().contains("ran out"));
        assert!((4..=12).contains(&Hangman::new(&[Character::Yuri]).word.len()));
    }

    #[test]
    fn a_group_guesses_in_turns() {
        for _ in 0..100 {
            let mut game = Hangman::new(&Character::ALL);
            let mut letters = 'A'..='Z';
            while !game.is_over() {
                let (up, before) = (game.up, game.guessed.len());
                if up == 0 {
                    assert!(!game.is_moving());
                    game.key(letters.next().expect("letters are left"));
                } else {
                    game.key('Q');
                    assert_eq!(game.guessed.len(), before, "it isn't the user's turn");
                    game.tick(THINK + 0.1, None);
                    assert_eq!((game.guessed.len(), game.who()), (before + 1, Some(Character::ALL[up - 1])));
                }
                let moved_on = game.guessed.len() == before || game.up == (up + 1) % 5;
                assert!(moved_on, "everybody has a go");
            }
            let mut once = game.guessed.clone();
            once.sort_unstable();
            once.dedup();
            assert_eq!(once.len(), game.guessed.len(), "no letter twice");
            assert!(game.result().unwrap().starts_with("they all guessed together"));
        }
    }
}
