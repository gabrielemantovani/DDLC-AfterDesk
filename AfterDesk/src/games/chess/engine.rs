//! Finds the best moves: an alpha-beta search that goes deeper step by step until its time is
//! up, remembers positions it has seen, and follows captures to their end.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use super::{KING, MATE, Move, PAWN, Position, VALUE};

const INFINITE: i32 = 2 * MATE;
/// Positions remembered.
const TABLE: usize = 1 << 18;
const MAX_PLY: usize = 64;
/// The sooner the mate, the better, by more than her whims.
const PER_PLY: i32 = 100;

#[derive(Clone, Copy, PartialEq)]
enum Bound {
    Exact,
    AtLeast,
    AtMost,
}

#[derive(Clone, Copy)]
struct Entry {
    key: u64,
    depth: i32,
    score: i32,
    bound: Bound,
    best: Option<Move>,
}

pub(super) struct Engine {
    table: Vec<Option<Entry>>,
    /// Quiet moves that refuted something at the same distance from the start.
    killers: [[Option<Move>; 2]; MAX_PLY],
    /// How often a quiet move from and to these squares refuted something.
    history: Vec<i32>,
    /// The positions that led here: one of them again is a draw.
    path: Vec<u64>,
    deadline: Instant,
    nodes: u64,
    stopped: bool,
}

/// A number for the position, the same however it came about.
fn key(position: &Position) -> u64 {
    static NUMBERS: OnceLock<Vec<u64>> = OnceLock::new();
    let numbers = NUMBERS.get_or_init(|| {
        // SplitMix64
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let next = |_| {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let z = (state ^ (state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        (0..64 * 13 + 64 + 5).map(next).collect()
    });
    let mut key = 0;
    for (square, piece) in position.squares.iter().enumerate().filter(|(_, p)| **p != 0) {
        key ^= numbers[square * 13 + (piece + 6) as usize];
    }
    for (i, _) in position.castle.iter().enumerate().filter(|(_, can)| **can) {
        key ^= numbers[64 * 13 + 64 + i];
    }
    if position.side < 0 {
        key ^= numbers[64 * 13 + 64 + 4];
    }
    position.jumped.map_or(key, |square| key ^ numbers[64 * 13 + square])
}

impl Engine {
    /// `seen` is the game so far.
    pub fn new(seen: &[Position], time: Duration) -> Self {
        Self {
            table: vec![None; TABLE],
            killers: [[None; 2]; MAX_PLY],
            history: vec![0; 64 * 64],
            path: seen.iter().map(key).collect(),
            deadline: Instant::now() + time,
            nodes: 0,
            stopped: false,
        }
    }

    /// The moves that are at most `margin` worse than the best one, best first, with what they
    /// are worth, looking up to `depth` half moves ahead.
    pub fn candidates(&mut self, position: &Position, depth: u32, margin: i32) -> Vec<(Move, i32)> {
        let mut order = position.moves();
        self.sort(position, &mut order, None, 0);
        let mut found: Vec<(Move, i32)> = Vec::new();
        for depth in 1..=depth as i32 {
            let mut now: Vec<(Move, i32)> = Vec::new();
            let mut top = -INFINITE;
            for m in &order {
                let floor = (top - margin).max(-INFINITE);
                let score = -self.search(&position.after(*m), depth - 1, 1, -INFINITE, -floor, true);
                if self.stopped {
                    break;
                }
                if score > floor {
                    now.push((*m, score));
                    top = top.max(score);
                }
            }
            // A round cut short doesn't count, unless there is nothing else.
            if self.stopped && !found.is_empty() {
                break;
            }
            now.retain(|(_, score)| *score > top - margin);
            now.sort_by_key(|(_, score)| -score);
            found = now;
            if self.stopped || top.abs() > MATE / 2 {
                break;
            }
            order.sort_by_key(|m| found.iter().position(|(f, _)| f == m).unwrap_or(usize::MAX));
        }
        found
    }

    /// What is taken by the least valuable piece first, then what has proved good elsewhere.
    fn sort(&self, position: &Position, moves: &mut [Move], first: Option<Move>, ply: usize) {
        moves.sort_by_cached_key(|m| {
            if Some(*m) == first {
                return i32::MIN;
            }
            let gain = position.captured(*m);
            let own = VALUE[position.squares[m.from].unsigned_abs() as usize];
            -if gain > 0 || m.promote != 0 {
                1_000_000 + gain * 10 - own + VALUE[m.promote as usize] * 10
            } else if self.killers[ply].contains(&Some(*m)) {
                900_000
            } else {
                self.history[m.from * 64 + m.to].min(800_000)
            }
        });
    }

    fn search(&mut self, now: &Position, mut depth: i32, ply: usize, mut low: i32, high: i32, may_pass: bool) -> i32 {
        self.nodes += 1;
        if self.nodes.is_multiple_of(1024) && Instant::now() >= self.deadline {
            self.stopped = true;
        }
        if self.stopped {
            return 0;
        }
        let checked = now.in_check(now.side);
        depth += i32::from(checked);
        if depth <= 0 || ply >= MAX_PLY - 1 {
            return self.quiet(now, low, high);
        }
        let key = key(now);
        if self.path.contains(&key) {
            return 0;
        }
        // Mates are remembered by their distance from here, not from the start.
        let shift = |score: i32| if score.abs() > MATE / 2 { score.signum() * ply as i32 * PER_PLY } else { 0 };
        let slot = key as usize % TABLE;
        let known = self.table[slot].filter(|entry| entry.key == key);
        if let Some(entry) = known.filter(|entry| entry.depth >= depth) {
            let score = entry.score - shift(entry.score);
            if match entry.bound {
                Bound::Exact => true,
                Bound::AtLeast => score >= high,
                Bound::AtMost => score <= low,
            } {
                return score;
            }
        }

        self.path.push(key);
        let start = low;
        let (mut top, mut best, mut tried) = (-INFINITE, None, 0);
        // If even doing nothing is too good for the other side, so is the best move. That
        // doesn't hold in pawn endings.
        let pieces = |p: &&i8| (PAWN + 1..KING).contains(&(**p * now.side));
        if may_pass && !checked && depth >= 3 && high < MATE / 2
            && now.squares.iter().filter(pieces).count() > 1
            && now.worth() >= high
        {
            let pass = Position { side: -now.side, jumped: None, ..*now };
            let score = -self.search(&pass, depth - 3, ply + 1, -high, 1 - high, false);
            if score >= high && !self.stopped {
                self.path.pop();
                return high;
            }
        }

        let mut moves = now.pseudo();
        self.sort(now, &mut moves, known.and_then(|entry| entry.best), ply);
        for m in moves {
            let next = now.after(m);
            if next.in_check(now.side) {
                continue;
            }
            tried += 1;
            let calm = now.captured(m) == 0 && m.promote == 0;
            // Late quiet moves are looked at briefly first, and all but the first only to
            // see whether they are better at all.
            let less = i32::from(calm && !checked && depth >= 3 && tried > 3) + i32::from(calm && !checked && depth >= 5 && tried > 10);
            let mut score = -INFINITE;
            let mut again = tried == 1;
            if !again {
                score = -self.search(&next, depth - 1 - less, ply + 1, -low - 1, -low, true);
                if less > 0 && score > low {
                    score = -self.search(&next, depth - 1, ply + 1, -low - 1, -low, true);
                }
                again = score > low && score < high;
            }
            if again {
                score = -self.search(&next, depth - 1, ply + 1, -high, -low, true);
            }
            if self.stopped {
                break;
            }
            if score > top {
                (top, best) = (score, Some(m));
            }
            low = low.max(score);
            if low >= high {
                if calm {
                    let killers = &mut self.killers[ply];
                    if killers[0] != Some(m) {
                        *killers = [Some(m), killers[0]];
                    }
                    self.history[m.from * 64 + m.to] += depth * depth;
                }
                break;
            }
        }
        self.path.pop();
        if self.stopped {
            return 0;
        }
        if tried == 0 {
            return if checked { ply as i32 * PER_PLY - 2 * MATE + PER_PLY * MAX_PLY as i32 } else { 0 };
        }
        let bound = match top {
            _ if top >= high => Bound::AtLeast,
            _ if top > start => Bound::Exact,
            _ => Bound::AtMost,
        };
        self.table[slot] = Some(Entry { key, depth, score: top + shift(top), bound, best });
        top
    }

    /// Only captures and promotions, so that no exchange is judged halfway.
    fn quiet(&mut self, now: &Position, mut low: i32, high: i32) -> i32 {
        self.nodes += 1;
        let mut top = now.worth();
        low = low.max(top);
        if low >= high {
            return top;
        }
        let mut moves = now.pseudo();
        moves.retain(|m| now.captured(*m) > 0 || m.promote == super::QUEEN);
        self.sort(now, &mut moves, None, MAX_PLY - 1);
        for m in moves {
            let next = now.after(m);
            if next.in_check(now.side) {
                continue;
            }
            top = top.max(-self.quiet(&next, -high, -low));
            low = low.max(top);
            if low >= high {
                break;
            }
        }
        top
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::from_fen;
    use super::super::{Chess, line_moves};
    use super::*;

    fn best(fen: &str, depth: u32) -> (Move, i32) {
        let position = from_fen(fen);
        let seen = [position];
        Engine::new(&seen, Duration::from_secs(20)).candidates(&position, depth, 1)[0]
    }

    #[test]
    fn it_solves_what_is_known_to_be_solved() {
        for (fen, depth, line) in [
            // Mates in two and three.
            ("2bqkbn1/2pppp2/np2N3/r3P1p1/p2N2B1/5Q2/PPPPKPP1/RNB2r2 w KQkq", 4, "f3f7"),
            ("r1b1kb1r/pppp1ppp/5q2/4n3/3KP3/2N3PN/PPP4P/R1BQ1B1R b kq", 6, "f8c5"),
            // A queen given up for a mate by the rook, and a mate on the back rank.
            ("6k1/5ppp/8/8/8/8/1r3PPP/3RR1K1 w -", 4, "d1d8"),
            // The knight takes the pinned pawn with a fork: "Win at Chess" 1 and 3.
            ("2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w -", 6, "g3g6"),
            ("5rk1/1ppb3p/p1pb4/6q1/3P1p1r/2P1R2P/PP1BQ1P1/5RKN w -", 7, "e3g3"),
        ] {
            assert_eq!(best(fen, depth).0, line_moves(line).next().unwrap(), "{fen}");
        }
    }

    #[test]
    fn it_knows_draws_and_mates() {
        // Bishop against knight can't be won.
        assert_eq!(best("4k3/8/8/8/8/2n5/8/2B1K3 w -", 4).1, 0);
        // The sooner the mate, the better.
        let (one, two) = (best("6k1/5ppp/8/8/8/8/8/K2R4 w -", 5), best("7k/8/8/8/8/8/R7/1R5K w -", 5));
        assert!(one.1 > two.1 && two.1 > MATE / 2, "{one:?} {two:?}");
        // The same position reached by other moves is the same.
        let reach = |line| line_moves(line).fold(Position::start(), |p, m| p.after(m));
        assert_eq!(key(&reach("g1f3 g8f6 b1c3")), key(&reach("b1c3 g8f6 g1f3")));
        assert_ne!(key(&reach("e2e4")), key(&reach("e2e3")));
    }

    #[test]
    fn it_keeps_to_its_time() {
        let position = Chess::new(crate::character::Character::Monika).position;
        let start = Instant::now();
        let mut engine = Engine::new(&[position], Duration::from_millis(300));
        let found = engine.candidates(&position, 40, 60);
        println!("{} positions", engine.nodes);
        assert!(!found.is_empty() && start.elapsed() < Duration::from_millis(900));
    }
}
