//! The words of the poem game and hangman, sorted by whose taste they are.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::character::Character;

fn list(character: Character) -> &'static str {
    match character {
        Character::Monika => include_str!("words/monika.txt"),
        Character::Yuri => include_str!("words/yuri.txt"),
        Character::Natsuki => include_str!("words/natsuki.txt"),
        Character::Sayori => include_str!("words/sayori.txt"),
    }
}

static TASTES: LazyLock<HashMap<&'static str, Character>> = LazyLock::new(|| {
    let of = |c: Character| list(c).split_whitespace().map(move |word| (word, c));
    Character::ALL.into_iter().flat_map(of).collect()
});

/// Who likes `word` most.
pub fn taste(word: &str) -> Option<Character> {
    TASTES.get(word).copied()
}

/// A random word that `character` likes.
pub fn random(character: Character) -> &'static str {
    let words: Vec<&str> = list(character).split_whitespace().collect();
    words[crate::util::random_below(words.len() as u64) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_is_somebodys() {
        let all: Vec<&str> =
            Character::ALL.into_iter().flat_map(|c| list(c).split_whitespace()).collect();
        assert!(all.len() > 2_000);
        assert_eq!(all.len(), TASTES.len(), "no word is in two lists");
        assert!(all.iter().all(|w| w.chars().all(|c| c.is_ascii_alphabetic())));
        assert_eq!(taste("cupcake"), Some(Character::Natsuki));
        assert_eq!(taste(random(Character::Yuri)), Some(Character::Yuri));
    }
}
