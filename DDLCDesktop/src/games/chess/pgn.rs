//! The game as a PGN file, which chess sites and programs can read.

use super::{Chess, End, KING, Move, PAWN, Position, opening};
use crate::games::Record;

/// How the move `m` is written down, e.g. "Nbd7" or "exd8=Q#".
pub(super) fn notation(position: &Position, m: Move) -> String {
    let square = |s: usize| format!("{}{}", char::from(b'a' + (s % 8) as u8), s / 8 + 1);
    let letter = |piece: i8| [' ', ' ', 'N', 'B', 'R', 'Q', 'K'][piece.unsigned_abs() as usize];
    let piece = position.squares[m.from];
    let mut text = String::new();
    if piece.abs() == KING && m.from.abs_diff(m.to) == 2 {
        text.push_str(if m.to > m.from { "O-O" } else { "O-O-O" });
    } else {
        // A pawn that changes file takes something, even if it stood elsewhere.
        let takes = position.squares[m.to] != 0 || piece.abs() == PAWN && m.from % 8 != m.to % 8;
        let from = square(m.from);
        if piece.abs() == PAWN {
            text.push_str(if takes { &from[..1] } else { "" });
        } else {
            text.push(letter(piece));
            // Others of its kind that could go there too: by file, else by rank, else both.
            let others: Vec<usize> = position
                .moves()
                .iter()
                .filter(|o| o.to == m.to && o.from != m.from && position.squares[o.from] == piece)
                .map(|o| o.from)
                .collect();
            if !others.is_empty() {
                let file = others.iter().any(|o| o % 8 == m.from % 8);
                let rank = others.iter().any(|o| o / 8 == m.from / 8);
                text.push_str(match (file, rank) {
                    (false, _) => &from[..1],
                    (true, false) => &from[1..],
                    (true, true) => &from,
                });
            }
        }
        if takes {
            text.push('x');
        }
        text.push_str(&square(m.to));
        if m.promote != 0 {
            text.push('=');
            text.push(letter(m.promote));
        }
    }
    let next = position.after(m);
    if next.in_check(next.side) {
        text.push(if next.moves().is_empty() { '#' } else { '+' });
    }
    text
}

impl Chess {
    pub(super) fn pgn(&self, user: &str) -> Record {
        let result = match self.end {
            Some(End::Draw(_)) => "1/2-1/2",
            None => "*",
            // Whether white won.
            Some(end) if (self.user > 0) == matches!(end, End::UserWins | End::SheResigns) => "1-0",
            Some(_) => "0-1",
        };
        let date = self.started.format("%Y.%m.%d").to_string();
        let time = self.started.format("%H:%M:%S").to_string();
        let her = self.character.name();
        let user = self.rival.as_ref().map_or(user, |rival| rival.character.name());
        let (white, black) = if self.user > 0 { (user, her) } else { (her, user) };
        let (event, round) = self.event.as_ref().map_or(("DDLC AfterDesk", "-"), |(e, r)| (e, r));
        let mut tags = vec![
            ("Event", event),
            ("Site", "?"),
            ("Date", &date),
            ("Round", round),
            ("White", white),
            ("Black", black),
            ("Result", result),
            ("Time", &time),
        ];
        if let Some((eco, name)) = opening(&self.seen) {
            tags.extend([("ECO", eco), ("Opening", name)]);
        }
        let mut text = String::new();
        for (tag, value) in tags {
            let value = value.replace('\\', "\\\\").replace('"', "\\\"");
            text.push_str(&format!("[{tag} \"{value}\"]\n"));
        }

        let mut words = Vec::new();
        for (i, (position, m)) in self.seen.iter().zip(&self.played).enumerate() {
            if i % 2 == 0 {
                words.push(format!("{}.", i / 2 + 1));
            }
            words.push(notation(position, *m));
        }
        words.push(result.into());
        // Lines stay under 80 characters.
        let mut width = 80;
        for word in words {
            let fits = width + word.len() < 79;
            text.push(if fits { ' ' } else { '\n' });
            width = if fits { width + 1 } else { 0 } + word.len();
            text.push_str(&word);
        }
        text.push('\n');
        let who = if self.rival.is_some() { format!("{white} vs {black}") } else { format!("vs {her}") };
        let name = format!("{} {who}.pgn", self.started.format("%Y-%m-%d %H.%M.%S"));
        Record { name, text }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::from_fen;
    use super::super::line_moves;
    use super::*;
    use crate::character::Character;

    /// Morphy's "Opera Game" (Paris, 1858), as every collection has it.
    #[test]
    fn writes_a_famous_game_as_the_books_do() {
        let line = "e2e4 e7e5 g1f3 d7d6 d2d4 c8g4 d4e5 g4f3 d1f3 d6e5 f1c4 g8f6 f3b3 d8e7 b1c3 c7c6 \
                    c1g5 b7b5 c3b5 c6b5 c4b5 b8d7 e1c1 a8d8 d1d7 d8d7 h1d1 e7e6 b5d7 f6d7 b3b8 d7b8 d1d8";
        let mut chess = Chess::new(Character::Monika);
        for m in line_moves(line) {
            assert!(chess.position.moves().contains(&m));
            chess.play(m);
            chess.thinking = None;
        }
        let pgn = chess.pgn("Max \"M\"").text;
        let (tags, moves) = pgn.split_once("\n\n").unwrap();
        assert_eq!(
            moves.split_whitespace().collect::<Vec<_>>().join(" "),
            "1. e4 e5 2. Nf3 d6 3. d4 Bg4 4. dxe5 Bxf3 5. Qxf3 dxe5 6. Bc4 Nf6 7. Qb3 Qe7 8. Nc3 c6 \
             9. Bg5 b5 10. Nxb5 cxb5 11. Bxb5+ Nbd7 12. O-O-O Rd8 13. Rxd7 Rxd7 14. Rd1 Qe6 \
             15. Bxd7+ Nxd7 16. Qb8+ Nxb8 17. Rd8# 1-0"
        );
        assert!(tags.contains("[White \"Max \\\"M\\\"\"]\n[Black \"Monika\"]\n[Result \"1-0\"]"));
        assert!(moves.lines().all(|line| line.len() < 80 && !line.starts_with(' ')));
    }

    #[test]
    fn writes_the_rarer_moves() {
        let written = |fen: &str, line: &str, promote: i8| {
            let m = Move { promote, ..line_moves(line).next().unwrap() };
            notation(&from_fen(fen), m)
        };
        assert_eq!(written("3r3k/4P3/8/8/8/8/8/K7 w -", "e7d8", 5), "exd8=Q+");
        assert_eq!(written("7k/8/8/8/8/R7/8/R5K1 w -", "a1a2", 0), "R1a2");
        assert_eq!(written("7k/8/8/8/Q6Q/8/8/K6Q w -", "h4e4", 0), "Qh4e4+");
        assert_eq!(written("4k2r/8/8/8/8/8/8/4K3 b k", "e8g8", 0), "O-O");
        let mut position = from_fen("7k/8/8/3pP3/8/8/8/K7 w -");
        position.jumped = Some(43);
        assert_eq!(notation(&position, line_moves("e5d6").next().unwrap()), "exd6");
    }
}
