//! Every opening that has a name: the lichess.org collection (public domain, CC0,
//! <https://github.com/lichess-org/chess-openings>), as "ECO code, name, moves".

use std::collections::HashMap;
use std::sync::OnceLock;

use super::{Position, line_moves};

const LIST: &str = include_str!("openings.tsv");

type Opening = (&'static str, &'static str);

/// Every position on the way to a named one, with the code and name if it has one itself.
/// Known by the position, it doesn't matter in which order the moves were made.
fn book() -> &'static HashMap<Position, Option<Opening>> {
    static BOOK: OnceLock<HashMap<Position, Option<Opening>>> = OnceLock::new();
    BOOK.get_or_init(|| {
        let mut book = HashMap::new();
        for line in LIST.lines() {
            let mut parts = line.split('\t');
            let (Some(code), Some(name), Some(moves)) = (parts.next(), parts.next(), parts.next()) else {
                continue;
            };
            let mut position = Position::start();
            for m in line_moves(moves) {
                position = position.after(m);
                book.entry(position).or_insert(None);
            }
            book.insert(position, Some((code, name)));
        }
        book
    })
}

pub(super) fn is_theory(position: &Position) -> bool {
    book().contains_key(position)
}

/// The code and name of the opening of a game: the last position in it that has one.
pub(super) fn opening(seen: &[Position]) -> Option<Opening> {
    seen.iter().rev().find_map(|position| *book().get(position)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_book_is_legal_and_found() {
        let named = |line: &str| {
            let mut seen = vec![Position::start()];
            for m in line_moves(line) {
                let position = seen[seen.len() - 1];
                assert!(position.moves().contains(&m), "{line}");
                seen.push(position.after(m));
            }
            opening(&seen)
        };
        assert!(LIST.lines().count() > 3800);
        for line in LIST.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            assert!(named(parts[2]).is_some(), "{line}");
        }
        assert_eq!(named(""), None);
        assert_eq!(named("e2e4 c7c5 g1f3 d7d6 d2d4 c5d4 f3d4 g8f6 b1c3 a7a6 h2h4").unwrap().1, "Sicilian Defense: Najdorf Variation");
        // The Queen's Gambit Declined by another road.
        assert_eq!(named("c2c4 e7e6 d2d4 d7d5"), named("d2d4 d7d5 c2c4 e7e6"));
    }
}
