//! Chess against her. The rules and her moves are worked out here, not by a language model.
//! She knows a few openings, has a taste of her own, takes her time and overlooks things. What
//! a person would play in her place comes from a small neural network (see [`maia`]).

pub mod championship;
mod engine;
pub mod maia;
mod openings;
mod pgn;

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use engine::Engine;
use maia::Maia;
use openings::{is_theory, opening};

use super::{Board, KNOCK, Match, PANEL, Record, Shape, Turn, fill, ink, middle, panel, random, rect};
use crate::character::Character;
use crate::render::Rgba;
use crate::ui::layout::Rect;

const PAWN: i8 = 1;
const KNIGHT: i8 = 2;
const BISHOP: i8 = 3;
const ROOK: i8 = 4;
const QUEEN: i8 = 5;
const KING: i8 = 6;
const VALUE: [i32; 7] = [0, 100, 320, 330, 500, 900, 0];
const MATE: i32 = 100_000;
/// A change in how she stands (in hundredths of a pawn) that a person would notice.
const NOTICEABLE: i32 = 150;

/// What each of them likes to play: both sides' moves.
const REPERTOIRE: [(Character, &str); 12] = [
    (Character::Monika, "e2e4 c7c5 g1f3 d7d6 d2d4 c5d4 f3d4 g8f6 b1c3 a7a6"),
    (Character::Monika, "e2e4 e7e5 g1f3 b8c6 f1b5 a7a6 b5a4 g8f6"),
    (Character::Monika, "d2d4 d7d5 c2c4 e7e6 b1c3 g8f6 c1g5 f8e7"),
    (Character::Yuri, "e2e4 e7e6 d2d4 d7d5 b1c3 g8f6"),
    (Character::Yuri, "e2e4 c7c6 d2d4 d7d5 b1c3 d5e4 c3e4 c8f5"),
    (Character::Yuri, "d2d4 g8f6 c2c4 e7e6 b1c3 f8b4"),
    (Character::Natsuki, "e2e4 d7d5 e4d5 d8d5 b1c3 d5a5"),
    (Character::Natsuki, "d2d4 g8f6 c2c4 g7g6 b1c3 f8g7 e2e4 d7d6"),
    (Character::Sayori, "e2e4 e7e5 g1f3 b8c6 f1c4 f8c5"),
    (Character::Sayori, "e2e4 e7e5 g1f3 b8c6 b1c3 g8f6"),
    (Character::Sayori, "d2d4 d7d5 c2c4 d5c4"),
    (Character::Natsuki, "e2e4 e7e5 g1f3 b8c6 f1c4 g8f6"),
];
/// How long she looks for the best moves at most.
const SEARCH: Duration = Duration::from_millis(1500);
/// What a pawn can become, in the order it is offered.
const PROMOTIONS: [i8; 4] = [QUEEN, KNIGHT, ROOK, BISHOP];

const KNIGHT_STEPS: [(i8, i8); 8] =
    [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];
/// Rooks move along the first four, bishops along the others.
const LINES: [(i8, i8); 8] =
    [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Move {
    from: usize,
    to: usize,
    /// What a pawn becomes, or 0.
    promote: i8,
}

/// White pieces are positive, black ones negative; square 0 is a1 and 63 is h8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Position {
    squares: [i8; 64],
    /// 1 for white, -1 for black.
    side: i8,
    /// White king's side, white queen's side, then black's.
    castle: [bool; 4],
    /// The square a pawn has just jumped over, if another stands ready to take it there.
    jumped: Option<usize>,
}

/// The square `(file, rank)` away from `from`, if it is on the board.
fn step(from: usize, (file, rank): (i8, i8)) -> Option<usize> {
    let (f, r) = ((from % 8) as i8 + file, (from / 8) as i8 + rank);
    ((0..8).contains(&f) && (0..8).contains(&r)).then_some((r * 8 + f) as usize)
}

impl Position {
    fn start() -> Self {
        let back = [ROOK, KNIGHT, BISHOP, QUEEN, KING, BISHOP, KNIGHT, ROOK];
        let mut squares = [0; 64];
        for (file, piece) in back.into_iter().enumerate() {
            squares[file] = piece;
            squares[8 + file] = PAWN;
            squares[48 + file] = -PAWN;
            squares[56 + file] = -piece;
        }
        Self { squares, side: 1, castle: [true; 4], jumped: None }
    }

    fn attacked(&self, square: usize, by: i8) -> bool {
        let is = |at: Option<usize>, piece: i8| at.is_some_and(|s| self.squares[s] == piece * by);
        if is(step(square, (1, -by)), PAWN)
            || is(step(square, (-1, -by)), PAWN)
            || KNIGHT_STEPS.iter().any(|d| is(step(square, *d), KNIGHT))
            || LINES.iter().any(|d| is(step(square, *d), KING))
        {
            return true;
        }
        LINES.iter().enumerate().any(|(i, d)| {
            let slider = if i < 4 { ROOK } else { BISHOP };
            let mut at = step(square, *d);
            while let Some(s) = at {
                match self.squares[s] * by {
                    0 => at = step(s, *d),
                    piece => return piece == slider || piece == QUEEN,
                }
            }
            false
        })
    }

    fn in_check(&self, side: i8) -> bool {
        let king = self.squares.iter().position(|p| *p == KING * side);
        king.is_some_and(|square| self.attacked(square, -side))
    }

    fn after(&self, m: Move) -> Self {
        let mut next = *self;
        let piece = self.squares[m.from];
        next.squares[m.from] = 0;
        next.squares[m.to] = if m.promote == 0 { piece } else { m.promote * self.side };
        next.jumped = None;
        if piece.abs() == PAWN {
            if self.jumped == Some(m.to) {
                next.squares[(m.to as i8 - 8 * self.side) as usize] = 0;
            }
            let ready = |file| step(m.to, (file, 0)).is_some_and(|s| self.squares[s] == -piece);
            if m.from.abs_diff(m.to) == 16 && (ready(-1) || ready(1)) {
                next.jumped = Some((m.from + m.to) / 2);
            }
        }
        if piece.abs() == KING && m.from.abs_diff(m.to) == 2 {
            let (rook, to) = if m.to > m.from { (m.to + 1, m.to - 1) } else { (m.to - 2, m.to + 1) };
            next.squares[to] = next.squares[rook];
            next.squares[rook] = 0;
        }
        for (i, corner) in [7, 0, 63, 56].into_iter().enumerate() {
            let king = if i < 2 { 4 } else { 60 };
            if [m.from, m.to].iter().any(|s| *s == corner || *s == king) {
                next.castle[i] = false;
            }
        }
        next.side = -self.side;
        next
    }

    /// Every legal move.
    fn moves(&self) -> Vec<Move> {
        let mut found = self.pseudo();
        found.retain(|m| !self.after(*m).in_check(self.side));
        found
    }

    /// The same with those that leave the king in check.
    fn pseudo(&self) -> Vec<Move> {
        let mut found = Vec::with_capacity(48);
        for from in 0..64 {
            let piece = self.squares[from] * self.side;
            let mut add = |to: usize| found.push(Move { from, to, promote: 0 });
            let theirs = |s: usize| self.squares[s] * self.side < 0;
            let free = |s: usize| self.squares[s] == 0;
            match piece {
                PAWN => {
                    let mut targets = Vec::new();
                    if let Some(one) = step(from, (0, self.side)).filter(|s| free(*s)) {
                        targets.push(one);
                        let home = if self.side > 0 { 1 } else { 6 };
                        let two = step(one, (0, self.side)).filter(|s| from / 8 == home && free(*s));
                        targets.extend(two);
                    }
                    for file in [-1, 1] {
                        let take = step(from, (file, self.side));
                        targets.extend(take.filter(|s| theirs(*s) || self.jumped == Some(*s)));
                    }
                    for to in targets {
                        if to / 8 == 0 || to / 8 == 7 {
                            found.extend(PROMOTIONS.map(|promote| Move { from, to, promote }));
                        } else {
                            found.push(Move { from, to, promote: 0 });
                        }
                    }
                }
                KNIGHT | KING => {
                    let steps = if piece == KNIGHT { &KNIGHT_STEPS } else { &LINES };
                    let to = steps.iter().filter_map(|d| step(from, *d));
                    to.filter(|s| free(*s) || theirs(*s)).for_each(&mut add);
                    if piece == KING {
                        let first = if self.side > 0 { 0 } else { 2 };
                        let safe = |s: usize| !self.attacked(s, -self.side);
                        if self.castle[first] && free(from + 1) && free(from + 2)
                            && safe(from) && safe(from + 1)
                        {
                            add(from + 2);
                        }
                        if self.castle[first + 1]
                            && (1..4).all(|i| free(from - i))
                            && safe(from) && safe(from - 1)
                        {
                            add(from - 2);
                        }
                    }
                }
                BISHOP | ROOK | QUEEN => {
                    let lines = match piece {
                        ROOK => &LINES[..4],
                        BISHOP => &LINES[4..],
                        _ => &LINES[..],
                    };
                    for d in lines {
                        let mut at = step(from, *d);
                        while let Some(s) = at {
                            if free(s) {
                                add(s);
                                at = step(s, *d);
                            } else {
                                if theirs(s) {
                                    add(s);
                                }
                                break;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        found
    }

    /// How good it is for the side to move: material, where the pieces stand, pawns and the
    /// safety of the kings.
    fn worth(&self) -> i32 {
        let us = |piece: i8| usize::from(piece < 0);
        let ahead_of = |side: usize, square: usize| {
            let rank = (square / 8) as i32;
            if side == 0 { rank } else { 7 - rank }
        };
        // Per side: pawns on each file, how far the other side's stand in their way, pieces
        // other than pawns, bishops, and the king.
        let mut pawns = [[0; 10]; 2];
        let mut blocks = [[-1; 10]; 2];
        let (mut pieces, mut bishops, mut kings) = ([0; 2], [0; 2], [0; 2]);
        for (square, piece) in self.squares.iter().enumerate().filter(|(_, p)| **p != 0) {
            let side = us(*piece);
            match piece.abs() {
                PAWN => {
                    let file = square % 8 + 1;
                    pawns[side][file] += 1;
                    let block = &mut blocks[1 - side][file];
                    *block = ahead_of(1 - side, square).max(*block);
                }
                KING => kings[side] = square,
                kind => {
                    pieces[side] += VALUE[kind as usize];
                    bishops[side] += i32::from(kind == BISHOP);
                }
            }
        }
        // A knight or a bishop alone never mates.
        if pawns == [[0; 10]; 2] && pieces.iter().all(|left| *left <= VALUE[BISHOP as usize]) {
            return 0;
        }
        let endgame = pieces[0] + pieces[1] <= 2600;
        let centre = |square: usize| {
            let (file, rank) = ((square % 8) as i32, (square / 8) as i32);
            6 - (2 * file - 7).abs() / 2 - (2 * rank - 7).abs() / 2
        };

        let mut total = 0;
        for (square, piece) in self.squares.iter().enumerate().filter(|(_, p)| **p != 0) {
            let (side, file) = (us(*piece), square % 8 + 1);
            let (ahead, centre) = (ahead_of(side, square), centre(square));
            let place = match piece.abs() {
                PAWN => {
                    let mut place = ahead * 6 + centre * 3;
                    if pawns[side][file] > 1 {
                        place -= 12;
                    }
                    if pawns[side][file - 1] + pawns[side][file + 1] == 0 {
                        place -= 12;
                    }
                    if blocks[side][file - 1..=file + 1].iter().all(|block| *block <= ahead) {
                        place += ahead * ahead * if endgame { 5 } else { 2 };
                    }
                    place
                }
                KNIGHT | BISHOP => centre * 7,
                ROOK if pawns[side][file] == 0 => centre * 2 + 20,
                KING if endgame => centre * 8,
                KING => {
                    let guards = (-1..=1).filter_map(|f| step(square, (f, piece.signum())));
                    let guards = guards.filter(|s| self.squares[*s] == PAWN * piece.signum());
                    guards.count() as i32 * 10 - centre * 5 - ahead * 12
                }
                _ => centre * 2,
            };
            total += i32::from(piece.signum()) * (VALUE[piece.unsigned_abs() as usize] + place);
        }
        for (side, sign) in [(0, 1), (1, -1)] {
            total += sign * i32::from(bishops[side] > 1) * 30;
            // A lone king is mated at the edge, with the other king's help.
            let alone = pieces[1 - side] == 0 && pawns[1 - side].iter().sum::<i32>() == 0;
            if alone && pieces[side] >= VALUE[ROOK as usize] {
                let [a, b] = kings.map(|k| ((k % 8) as i32, (k / 8) as i32));
                let apart = (a.0 - b.0).abs() + (a.1 - b.1).abs();
                total += sign * ((6 - centre(kings[1 - side])) * 20 - apart * 6);
            }
        }
        total * i32::from(self.side)
    }

    fn captured(&self, m: Move) -> i32 {
        VALUE[self.squares[m.to].unsigned_abs() as usize]
    }

    /// Her moves that are at most `margin` worse than the best one, with what they are worth.
    /// At depth 0 she doesn't even look at what could be taken back.
    fn candidates(&self, seen: &[Self], depth: u32, margin: i32) -> Vec<(Move, i32)> {
        if depth > 0 {
            return Engine::new(seen, SEARCH).candidates(self, depth, margin);
        }
        let mut found: Vec<_> = self.moves().into_iter().map(|m| (m, -self.after(m).worth())).collect();
        found.sort_by_key(|(_, score)| -score);
        let top = found.first().map_or(0, |(_, score)| *score);
        found.retain(|(_, score)| *score > top - margin);
        found
    }

    /// The piece that has just moved to `square` attacks two bigger ones, and is safe there.
    fn is_fork(&self, square: usize) -> bool {
        let before = Self { side: -self.side, ..*self };
        let own = VALUE[self.squares[square].unsigned_abs() as usize];
        let big = |m: &Move| {
            let target = self.squares[m.to].abs();
            m.from == square && (target == KING || VALUE[target as usize] > own.max(400))
        };
        !self.attacked(square, self.side) && before.moves().iter().filter(|m| big(m)).count() > 1
    }

    /// Neither side has enough left to give mate: at most one knight, or only bishops on
    /// squares of one colour.
    fn is_dead(&self) -> bool {
        let left = self.squares.iter().enumerate().filter(|(_, p)| ![0, KING].contains(&p.abs()));
        let left: Vec<(i8, usize)> = left.map(|(square, p)| (p.abs(), (square % 8 + square / 8) % 2)).collect();
        match left[..] {
            [] | [(KNIGHT, _)] => true,
            [first, ..] => first.0 == BISHOP && left.iter().all(|piece| *piece == first),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    UserWins,
    SheWins,
    UserResigns,
    SheResigns,
    Draw(&'static str),
}

/// How each of them plays.
#[derive(Debug, Clone, Copy)]
struct Habits {
    /// How many moves ahead she looks, and how many when she overlooks something.
    depth: u32,
    glance: u32,
    /// Out of 100, how often that happens.
    oversight: usize,
    /// How much worse (in hundredths of a pawn) a move may be that she plays on a whim.
    whim: f32,
    /// How long she takes, compared with Monika.
    pace: f32,
    /// Whose moves she plays: people's of about this rating.
    rating: u32,
    /// How much worse than the best a move of theirs may be before she sees what is wrong.
    slip: i32,
    /// How much she sticks to the likeliest of them. The lower, the more scatterbrained.
    focus: f32,
    /// The best she may stand and still agree to a draw.
    peace: i32,
    /// Where she sees no point in playing on.
    despair: i32,
}

impl Habits {
    fn of(character: Character) -> Self {
        let (depth, glance, oversight, whim, pace, rating, slip, focus, peace, despair) = match character {
            Character::Monika => (3, 2, 70, 10.0, 1.0, 1900, 200, 1.1, 20, -900),
            Character::Yuri => (2, 1, 55, 18.0, 1.3, 1500, 250, 1.0, 40, -700),
            // She'd rather lose than give in, and Sayori hopes to the end.
            Character::Natsuki => (2, 1, 70, 30.0, 0.6, 1300, 300, 0.9, -150, -1400),
            Character::Sayori => (1, 0, 80, 60.0, 0.8, 1100, 500, 0.8, 120, -1800),
        };
        Self { depth, glance, oversight, whim, pace, rating, slip, focus, peace, despair }
    }

    /// The same in a championship: a little more careful, but people blunder there as well.
    fn at_stake(character: Character) -> Self {
        let usual = Self::of(character);
        Self { oversight: usual.oversight * 4 / 5, focus: usual.focus * 1.1, ..usual }
    }

    /// What she likes to do, in the same measure as `whim`.
    fn taste(character: Character, position: &Position, m: Move) -> f32 {
        let piece = position.squares[m.from].abs();
        let castles = piece == KING && m.from.abs_diff(m.to) == 2;
        let checks = || position.after(m).in_check(-position.side);
        let takes = position.captured(m) > 0;
        match character {
            Character::Monika if castles || checks() => 20.0,
            Character::Yuri if castles => 40.0,
            Character::Yuri if !takes => 8.0,
            Character::Natsuki if takes || checks() => 40.0,
            Character::Sayori if piece == KNIGHT => 35.0,
            _ => 0.0,
        }
    }
}

/// What she has decided.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Thought {
    m: Move,
    /// How she thinks she stands. Unknown while she follows an opening.
    score: Option<i32>,
    /// How many seconds she takes over it.
    wait: f32,
    /// Another piece she thought of moving.
    other: Option<usize>,
}

impl Thought {
    fn new(
        character: Character,
        position: &Position,
        played: &[Move],
        seen: &[Position],
        maia: Option<&Maia>,
        habits: Habits,
    ) -> Option<Self> {
        let some = |seconds: f32| random(1000) as f32 / 1000.0 * seconds;
        if let Some(m) = from_opening(character, played) {
            return Some(Self { m, score: None, wait: habits.pace * (0.7 + some(0.9)), other: None });
        }
        // Nobody overlooks that something was just taken.
        let taken = played.last().filter(|_| {
            let [.., before, _] = seen else { return false };
            before.squares.iter().filter(|p| **p != 0).count()
                > position.squares.iter().filter(|p| **p != 0).count()
        });
        let overlooks = taken.is_none() && random(100) < habits.oversight;
        if let Some(maia) = maia {
            return Self::human(character, position, seen, maia, taken.map(|t| t.to), overlooks, habits);
        }
        let depth = if overlooks { habits.glance } else { habits.depth };
        let mut moves = position.candidates(seen, depth, (habits.whim * 4.0) as i32);
        let (best, top) = *moves.first()?;
        // Ahead, she doesn't go round in circles.
        let circles = |m: Move| seen.contains(&position.after(m));
        if top > 100 && moves.iter().any(|(m, _)| !circles(*m)) {
            moves.retain(|(m, _)| !circles(*m));
        }
        let likes: Vec<f32> = moves
            .iter()
            .map(|(m, score)| *score as f32 + Habits::taste(character, position, *m))
            .collect();
        let most = likes.iter().copied().fold(f32::MIN, f32::max);
        let weights: Vec<f32> = likes.iter().map(|l| ((l - most) / habits.whim).exp()).collect();
        let mut chance = some(weights.iter().sum());
        let chosen = weights.iter().position(|weight| {
            chance -= weight;
            chance < 0.0
        });
        // A mate is a mate.
        let m = if top > MATE / 2 { best } else { moves[chosen.unwrap_or(0)].0 };

        let close = moves.iter().filter(|(_, score)| *score > top - 40).count();
        let obvious = moves.len() == 1 || taken.is_some_and(|t| t.to == m.to);
        let wait = if obvious { 0.8 + some(0.7) } else { 1.2 + close.min(6) as f32 * 0.4 + some(1.6) };
        let other = moves.iter().map(|(m, _)| m.from).find(|from| *from != m.from);
        Some(Self { m, score: Some(top.clamp(-2000, 2000)), wait: wait * habits.pace, other })
    }

    /// What people of her strength play here, as far as it is to her taste and she doesn't
    /// see what is wrong with it. `taken` is where something of hers has just been taken.
    fn human(
        character: Character,
        position: &Position,
        seen: &[Position],
        maia: &Maia,
        taken: Option<usize>,
        overlooks: bool,
        habits: Habits,
    ) -> Option<Self> {
        let some = |seconds: f32| random(1000) as f32 / 1000.0 * seconds;
        // Only what she sees herself: a deeper look would take the mistakes and the traps out
        // of the game, which are what makes it human.
        let sound = position.candidates(seen, habits.depth, habits.slip);
        let (best, top) = *sound.first()?;
        // Everybody has learnt to mate a lone king, but the network hasn't.
        if position.squares.iter().filter(|p| **p * position.side < 0).count() == 1
            && let Some((m, _)) = position.candidates(seen, 8, 1).first()
        {
            return Some(Self { m: *m, score: Some(2000), wait: habits.pace * (0.8 + some(1.2)), other: None });
        }
        let circles = |m: Move| top > 100 && seen.contains(&position.after(m));
        let mut likely = maia.likely(seen, quiet_moves(seen));
        likely.sort_by(|a, b| b.1.total_cmp(&a.1));
        let surest = likely.first()?.1;
        let weights: Vec<f32> = likely
            .iter()
            .map(|(m, share)| {
                let fine = overlooks || sound.iter().any(|(s, _)| s == m) && !circles(*m);
                let liked = (Habits::taste(character, position, *m) / 80.0).exp();
                if fine { share.powf(habits.focus) * liked } else { 0.0 }
            })
            .collect();
        let mut chance = some(weights.iter().sum());
        let chosen = weights.iter().position(|weight| {
            chance -= weight;
            chance < 0.0
        });
        let m = match chosen {
            Some(chosen) if top <= MATE / 2 || overlooks => likely[chosen].0,
            _ => best,
        };
        // The less a move suggests itself, the longer she looks for it.
        let obvious = likely.len() == 1 || taken == Some(m.to);
        let wait = if obvious { 0.8 + some(0.7) } else { 0.9 + (1.0 - surest) * 3.0 + some(1.5) };
        let other = likely.iter().map(|(m, _)| m.from).find(|from| *from != m.from);
        Some(Self { m, score: Some(top.clamp(-2000, 2000)), wait: wait * habits.pace, other })
    }
}

/// Moves since a pawn moved or something was taken.
fn quiet_moves(seen: &[Position]) -> usize {
    let left = |p: &Position| {
        let pawns: Vec<usize> = (0..64).filter(|s| p.squares[*s].abs() == PAWN).collect();
        (pawns, p.squares.iter().filter(|p| **p != 0).count())
    };
    let Some(now) = seen.last().map(left) else { return 0 };
    seen.iter().rev().skip(1).take_while(|p| left(p) == now).count()
}

fn line_moves(line: &str) -> impl Iterator<Item = Move> {
    let square = |s: &[u8]| usize::from(s[1] - b'1') * 8 + usize::from(s[0] - b'a');
    // Anything else in a file somebody changed ends the game there.
    let valid = |m: &&str| {
        let m = m.as_bytes();
        let on = |s: &[u8]| (b'a'..=b'h').contains(&s[0]) && (b'1'..=b'8').contains(&s[1]);
        (4..=5).contains(&m.len()) && on(&m[..2]) && on(&m[2..4])
    };
    line.split_whitespace().take_while(valid).map(move |m| {
        let promote = m[4..].chars().next().and_then(|c| " .nbrq".find(c)).unwrap_or(0) as i8;
        let m = m.as_bytes();
        Move { from: square(&m[..2]), to: square(&m[2..]), promote }
    })
}

/// As in "e7e8q".
impl std::fmt::Display for Move {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        for square in [self.from, self.to] {
            write!(f, "{}{}", char::from(b'a' + (square % 8) as u8), square / 8 + 1)?;
        }
        f.write_str(["", "", "n", "b", "r", "q", ""][self.promote as usize])
    }
}

/// Her next move in something she likes to play, while the game follows it.
fn from_opening(character: Character, played: &[Move]) -> Option<Move> {
    let next: Vec<Move> = REPERTOIRE
        .iter()
        .filter(|(whose, _)| *whose == character)
        .filter(|(_, line)| line_moves(line).take(played.len()).eq(played.iter().copied()))
        .filter_map(|(_, line)| line_moves(line).nth(played.len()))
        .collect();
    (!next.is_empty()).then(|| next[random(next.len())])
}

/// The other one of two girls who play each other, while it isn't her turn.
struct Rival {
    character: Character,
    expected: Option<i32>,
    hopeless: u32,
    maia: Arc<OnceLock<Option<Maia>>>,
}

pub struct Chess {
    character: Character,
    /// The user's side: 1 for white, -1 for black.
    user: i8,
    /// The user only watches: whoever isn't to move takes their part, in turns.
    rival: Option<Rival>,
    /// Who said something last.
    speaker: Character,
    /// In a championship: what it is and which round, for the record.
    event: Option<(String, String)>,
    position: Position,
    /// Every position so far, to notice when one comes up for the third time.
    seen: Vec<Position>,
    played: Vec<Move>,
    selected: Option<usize>,
    /// The user's pawn has arrived, and what it becomes is to be picked.
    promoting: Option<Move>,
    /// She offers a draw. Playing on declines it.
    offer: bool,
    /// How long the game was when she last offered one, and when she last refused one.
    offered: usize,
    refused: Option<usize>,
    /// How many times in a row she has seen no way out.
    hopeless: u32,
    thinking: Option<Receiver<Option<Thought>>>,
    /// What she will play once `clock`, the seconds since the user's move, has come so far.
    thought: Option<Thought>,
    clock: f32,
    /// How she thought she stood after her last move.
    expected: Option<i32>,
    /// How far the last piece has slid, from 0 to 1.
    slide: f32,
    /// Whether it has been set down with a knock.
    knock: bool,
    end: Option<End>,
    turn: Option<Turn>,
    opening_named: bool,
    started: chrono::DateTime<chrono::Local>,
    /// The last move isn't in the file yet.
    unsaved: bool,
    /// What to remember of the game afterwards.
    moments: Vec<String>,
    /// The user's mistakes, for the next time.
    slips: Vec<String>,
    /// Read on her first move that isn't from a book.
    maia: Arc<OnceLock<Option<Maia>>>,
}

impl Chess {
    pub fn new(character: Character) -> Self {
        let position = Position::start();
        Self {
            character,
            user: 1,
            rival: None,
            speaker: character,
            event: None,
            position,
            seen: vec![position],
            played: Vec::new(),
            selected: None,
            promoting: None,
            offer: false,
            offered: 0,
            refused: None,
            hopeless: 0,
            thinking: None,
            thought: None,
            clock: 0.0,
            expected: None,
            slide: 1.0,
            knock: false,
            end: None,
            turn: None,
            opening_named: false,
            started: chrono::Local::now(),
            unsaved: false,
            moments: Vec::new(),
            slips: Vec::new(),
            maia: Arc::default(),
        }
    }

    /// Two of them play each other.
    pub fn between(white: Character, black: Character) -> Self {
        let mut chess = Self::new(white);
        chess.user = -1;
        chess.rival = Some(Rival { character: black, expected: None, hopeless: 0, maia: Arc::default() });
        chess.think();
        chess
    }

    /// The other one's turn, if two of them play.
    fn change_sides(&mut self) {
        let Some(rival) = &mut self.rival else { return };
        std::mem::swap(&mut self.character, &mut rival.character);
        std::mem::swap(&mut self.expected, &mut rival.expected);
        std::mem::swap(&mut self.hopeless, &mut rival.hopeless);
        std::mem::swap(&mut self.maia, &mut rival.maia);
        self.user = -self.user;
    }

    /// Whom she plays against.
    fn other(&self) -> &'static str {
        self.rival.as_ref().map_or("the user", |rival| rival.character.name())
    }

    fn say(&mut self, turn: Turn) {
        // While watching, a remark stays until there is another one.
        if self.rival.is_none() || turn != Turn::Quiet {
            (self.turn, self.speaker) = (Some(turn), self.character);
        }
    }

    /// The next game of a championship, or the adjourned one.
    pub fn of(championship: &championship::Championship) -> Self {
        let mut chess = Self::new(championship.opponent());
        chess.user = if championship.user_is_white() { 1 } else { -1 };
        chess.event = Some(championship.event());
        if let Some((started, moves)) = &championship.adjourned {
            chess.started = *started;
            // Only as far as they make sense: the file can be edited.
            for m in line_moves(moves) {
                if !chess.position.moves().contains(&m) {
                    break;
                }
                chess.position = chess.position.after(m);
                chess.seen.push(chess.position);
                chess.played.push(m);
            }
            chess.judge();
            chess.opening_named = opening(&chess.seen).is_some();
        }
        if chess.end.is_none() && chess.position.side != chess.user {
            chess.think();
        }
        chess
    }

    fn play(&mut self, m: Move) {
        let by_user = self.position.side == self.user;
        self.promoting = None;
        self.offer = false;
        self.position = self.position.after(m);
        self.selected = None;
        self.slide = 0.0;
        self.seen.push(self.position);
        self.played.push(m);
        self.judge();
        self.unsaved = true;
        match self.end {
            Some(End::UserWins | End::SheResigns) => self.say(Turn::Bad),
            Some(End::SheWins | End::UserResigns) => self.say(Turn::Good),
            Some(End::Draw(_)) => self.say(Turn::Quiet),
            None if by_user => self.think(),
            None if self.played.len() == 1 => {} // What was said before the game still stands.
            None => {
                let turn = self.her_turn(m);
                self.say(turn);
            }
        }
    }

    /// Whether the game is over.
    fn judge(&mut self) {
        let position = &self.position;
        self.end = if position.moves().is_empty() {
            Some(match (position.in_check(position.side), position.side != self.user) {
                (true, true) => End::UserWins,
                (true, false) => End::SheWins,
                (false, _) => End::Draw("stalemate"),
            })
        } else if position.is_dead() {
            Some(End::Draw("too few pieces left"))
        } else if quiet_moves(&self.seen) >= 100 {
            Some(End::Draw("fifty moves without progress"))
        } else if self.seen.iter().filter(|p| *p == position).count() >= 3 {
            Some(End::Draw("the same position three times"))
        } else {
            None
        };
    }

    /// It ends without another move.
    fn finish(&mut self, end: End, turn: Turn) {
        self.end = Some(end);
        self.say(turn);
        (self.thinking, self.thought, self.selected, self.promoting) = (None, None, None, None);
        self.offer = false;
        self.unsaved = true;
    }

    fn habits(&self) -> Habits {
        if self.event.is_some() { Habits::at_stake(self.character) } else { Habits::of(self.character) }
    }

    /// Whether she would share the point, standing as well as `score`.
    fn takes_draw(&self, score: i32) -> bool {
        let Habits { peace, .. } = self.habits();
        let dull = quiet_moves(&self.seen) >= 30 && score.abs() < 100;
        dull || score <= peace - 200 || score <= peace && self.played.len() >= 20
    }

    /// Whether she offers a draw with the move she has just made.
    fn wants_draw(&self, score: i32) -> bool {
        let Habits { peace, .. } = self.habits();
        let dull = quiet_moves(&self.seen) >= 40 && score.abs() < 60;
        let long = self.played.len() >= 50 && quiet_moves(&self.seen) >= 8;
        let since = self.played.len() - self.offered.min(self.played.len());
        since >= 20 && (dull || long && (peace - 250..=peace).contains(&score)) && random(3) == 0
    }

    /// What there is to say about the move `m` she has just made.
    fn her_turn(&mut self, m: Move) -> Turn {
        let before = self.seen[self.seen.len() - 2];
        let (kind, captured) = (before.squares[m.from].abs(), before.captured(m));
        let answers = self.played.iter().rev().nth(1).is_some_and(|last| last.to == m.to);
        if kind < QUEEN && self.position.is_fork(m.to) {
            self.remember("{name} attacked two pieces at once");
            return Turn::Fork;
        }
        if captured > VALUE[PAWN as usize] && !answers && self.expected.is_some_and(|e| e > 100) {
            return Turn::Good;
        }
        if self.position.in_check(self.user) {
            return Turn::Check;
        }
        // Once it has run its course: until then the name can still change.
        if !self.opening_named
            && (!is_theory(&self.position) || self.played.len() >= 12)
            && self.played.len() >= 4
            && let Some((_, name)) = opening(&self.seen)
        {
            self.opening_named = true;
            return Turn::Opening(name);
        }
        Turn::Quiet
    }

    fn remember(&mut self, what: &str) {
        let what = what.replace("{name}", self.character.name()).replace("the user", self.other());
        self.moments.push(format!("on move {} {what}", self.played.len().div_ceil(2)));
    }

    /// Works out her move in the background, so nothing freezes meanwhile.
    fn think(&mut self) {
        let (sender, receiver) = channel();
        let (character, position) = (self.character, self.position);
        let (played, seen) = (self.played.clone(), self.seen.clone());
        let (maia, habits) = (self.maia.clone(), self.habits());
        std::thread::spawn(move || {
            let maia = maia.get_or_init(|| Maia::of(habits.rating));
            let _ = sender.send(Thought::new(character, &position, &played, &seen, maia.as_ref(), habits));
        });
        self.thinking = Some(receiver);
        self.clock = 0.0;
    }

    /// She has seen what the user's move means, before she answers it.
    fn react(&mut self, mut thought: Thought) {
        let change = self.expected.zip(thought.score).map_or(0, |(old, new)| new - old);
        if change >= NOTICEABLE {
            self.say(Turn::Noticed);
            self.slips.extend(self.slip(&thought));
            self.remember("the user made a mistake and {name} saw it");
        } else if change <= -NOTICEABLE {
            self.say(Turn::Caught);
            thought.wait += 1.5;
            self.remember("the user found something {name} had overlooked");
        } else if thought.wait > 3.5 {
            self.say(Turn::Thinking);
        }
        let lost = thought.score.is_some_and(|score| score <= self.habits().despair);
        self.hopeless = if lost { self.hopeless + 1 } else { 0 };
        self.expected = thought.score;
        self.thought = Some(thought);
    }

    /// What was wrong with the user's last move, now that she has her answer.
    fn slip(&self, thought: &Thought) -> Option<String> {
        const NAMES: [&str; 7] = ["", "", "knight", "bishop", "rook", "queen", ""];
        let taken = NAMES[self.position.squares[thought.m.to].unsigned_abs() as usize];
        if thought.score.is_some_and(|score| score >= 2000) {
            Some("walked into a mate".into())
        } else if !taken.is_empty() {
            Some(format!("left a {taken} where it could be taken"))
        } else if self.position.after(thought.m).is_fork(thought.m.to) {
            Some("missed a fork".into())
        } else {
            None
        }
    }

    /// The piece she has her hand on: perhaps another one first, then the one she moves.
    fn touched(&self) -> Option<usize> {
        let thought = self.thought?;
        let part = self.clock / thought.wait;
        if thought.wait - self.clock < 0.45 {
            Some(thought.m.from)
        } else {
            thought.other.filter(|_| thought.wait > 3.0 && (0.45..0.7).contains(&part))
        }
    }

    /// Pieces on their way: what, from where and to where.
    fn sliding(&self) -> Vec<(i8, usize, usize)> {
        let (Some(m), true) = (self.played.last(), self.slide < 1.0) else { return Vec::new() };
        let before = &self.seen[self.seen.len() - 2];
        let mut sliding = vec![(before.squares[m.from], m.from, m.to)];
        if before.squares[m.from].abs() == KING && m.from.abs_diff(m.to) == 2 {
            let (from, to) = if m.to > m.from { (m.to + 1, m.to - 1) } else { (m.to - 2, m.to + 1) };
            sliding.push((before.squares[from], from, to));
        }
        sliding
    }

    /// What the user's pawn can become, and the squares where that is picked.
    fn promotions(&self) -> Vec<(i8, usize)> {
        let Some(m) = self.promoting else { return Vec::new() };
        let down = |i: usize| (m.to as i32 - 8 * i as i32 * i32::from(self.user)) as usize;
        PROMOTIONS.into_iter().enumerate().map(|(i, piece)| (piece, down(i))).collect()
    }

    /// Where a square is drawn: the user's side is always below.
    fn slot(&self, square: usize) -> Rect {
        let square = if self.user > 0 || self.rival.is_some() { square } else { 63 - square };
        let size = (PANEL.right - PANEL.left) / 8.0;
        rect(PANEL.left + (square % 8) as f32 * size, PANEL.top + (7 - square / 8) as f32 * size, size, size)
    }
}

impl Board for Chess {
    fn shapes(&self) -> Vec<Shape> {
        const LIGHT: Rgba = Rgba::new(1.0, 0.93, 0.96, 1.0);
        const DARK: Rgba = Rgba::new(0.87, 0.6, 0.74, 1.0);
        const MARK: Rgba = Rgba::new(0.98, 0.85, 0.4, 0.55);
        const CHECK: Rgba = Rgba::new(0.9, 0.2, 0.3, 0.6);
        const GLYPHS: [&str; 7] =
            ["", "♟\u{FE0E}", "♞\u{FE0E}", "♝\u{FE0E}", "♜\u{FE0E}", "♛\u{FE0E}", "♚\u{FE0E}"];
        let mut shapes = panel();
        let targets: Vec<usize> = self.selected.map_or(Vec::new(), |from| {
            self.position.moves().iter().filter(|m| m.from == from).map(|m| m.to).collect()
        });
        let glyph = |piece: i8, center: (f32, f32), size: f32| Shape::Text {
            text: GLYPHS[piece.unsigned_abs() as usize].into(),
            center,
            size,
            color: if piece > 0 { Rgba::WHITE } else { ink::DARK },
            outline: Some(if piece > 0 { ink::DARK } else { Rgba::WHITE }),
        };
        let (sliding, touched) = (self.sliding(), self.touched());
        let checked = self.position.in_check(self.position.side);
        for (square, mut piece) in self.position.squares.into_iter().enumerate() {
            let area = self.slot(square);
            let light = (square % 8 + square / 8) % 2 == 1;
            shapes.push(fill(area, if light { LIGHT } else { DARK }));
            let moved = self.played.last().is_some_and(|m| m.from == square || m.to == square);
            let held = self.selected == Some(square) || touched == Some(square);
            if checked && piece == KING * self.position.side {
                shapes.push(fill(area, CHECK));
            } else if moved || held {
                shapes.push(fill(area, MARK));
            }
            let (x, y) = middle(area);
            if sliding.iter().any(|(.., to)| *to == square) {
                // What is taken stands there until the other piece arrives.
                piece = self.seen[self.seen.len() - 2].squares[square];
            }
            if piece != 0 {
                shapes.push(glyph(piece, (x, if held { y - 0.008 } else { y }), if held { 7.2 } else { 6.4 }));
            }
            if targets.contains(&square) {
                shapes.push(fill(rect(x - 0.01, y - 0.01, 0.02, 0.02), ink::DEEP));
            }
        }
        for (piece, from, to) in sliding {
            let (a, b) = (middle(self.slot(from)), middle(self.slot(to)));
            // Quick at first, gentle at the end.
            let part = 1.0 - (1.0 - self.slide).powi(3);
            let at = (a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part);
            shapes.push(glyph(piece, at, 6.8));
        }
        for (piece, square) in self.promotions() {
            let area = self.slot(square);
            shapes.push(fill(area, ink::DEEP));
            shapes.push(fill(rect(area.left + 0.004, area.top + 0.004, 0.072, 0.072), ink::PAPER));
            shapes.push(glyph(piece * self.user, middle(area), 6.4));
        }
        shapes
    }

    fn spots(&self) -> Vec<(Rect, usize)> {
        (0..64).map(|square| (self.slot(square), square)).collect()
    }

    fn click(&mut self, spot: usize) {
        if self.end.is_some() || self.position.side != self.user {
            return;
        }
        if let Some(m) = self.promoting {
            let picked = self.promotions().into_iter().find(|(_, square)| *square == spot);
            self.promoting = None;
            if let Some((promote, _)) = picked {
                self.play(Move { promote, ..m });
            }
            return;
        }
        let moves = self.position.moves();
        let chosen = moves.iter().find(|m| Some(m.from) == self.selected && m.to == spot);
        if let Some(m) = chosen {
            if m.promote == 0 {
                self.play(*m);
            } else {
                self.promoting = Some(*m);
            }
        } else {
            let mine = self.position.squares.get(spot).is_some_and(|p| *p * self.user > 0);
            self.selected = Some(spot).filter(|_| mine);
        }
    }

    fn tick(&mut self, dt: f32, _: Option<(f32, f32)>) {
        if self.slide < 1.0 {
            // She sets hers down more slowly than a click does.
            let hers = self.position.side == self.user || self.rival.is_some();
            self.slide += dt / if hers { 0.45 } else { 0.25 };
            self.knock = self.slide >= 1.0;
        }
        self.clock += dt;
        let answer = self.thinking.as_ref().map_or(Err(TryRecvError::Empty), |thinking| thinking.try_recv());
        if answer != Err(TryRecvError::Empty) {
            self.thinking = None;
            // If something went wrong with her thinking, she still has to move.
            let any = || self.position.moves().first().map(|m| Thought { m: *m, score: None, wait: 1.0, other: None });
            if let Some(thought) = answer.ok().flatten().or_else(any) {
                self.react(thought);
            }
        }
        if let Some(thought) = self.thought.take_if(|thought| self.clock >= thought.wait) {
            if self.hopeless >= 3 {
                self.finish(End::SheResigns, Turn::GivesUp);
                return;
            }
            self.play(thought.m);
            if self.end.is_none() && thought.score.is_some_and(|score| self.wants_draw(score)) {
                self.offer = true;
                self.offered = self.played.len();
                self.say(Turn::OffersDraw);
            }
            if self.rival.is_some() && self.end.is_none() {
                self.change_sides();
                if std::mem::take(&mut self.offer) {
                    if self.takes_draw(self.expected.unwrap_or(0)) {
                        self.finish(End::Draw("by agreement"), Turn::TakesDraw);
                        return;
                    }
                    self.say(Turn::RefusesDraw);
                }
                self.think();
            }
        }
    }

    fn take_notes(&mut self) -> Vec<u8> {
        if std::mem::take(&mut self.knock) { vec![KNOCK] } else { Vec::new() }
    }

    fn take_record(&mut self, user: &str) -> Option<Record> {
        // A move or two aren't a game yet.
        let begun = self.played.len() >= 4 || self.end.is_some();
        (std::mem::take(&mut self.unsaved) && begun).then(|| self.pgn(user))
    }

    fn can_take_back(&self) -> bool {
        // In a championship it is moved, and nobody interferes with the games of others.
        let touched = self.event.is_some() || self.rival.is_some();
        !touched && !self.played.is_empty() && self.thinking.is_none() && self.thought.is_none()
    }

    /// Back to before the user's last move.
    fn take_back(&mut self) {
        while self.can_take_back() {
            self.played.pop();
            self.seen.pop();
            self.position = self.seen[self.seen.len() - 1];
            if self.position.side == self.user {
                break;
            }
        }
        (self.selected, self.expected, self.slide) = (None, None, 1.0);
        (self.promoting, self.offer, self.hopeless) = (None, false, 0);
        self.end = None;
        self.unsaved = true;
        self.say(Turn::TookBack);
        self.remember("the user took a move back, and {name} let them");
    }

    fn can_resign(&self) -> bool {
        self.end.is_none() && self.played.len() > 1 && self.rival.is_none()
    }

    fn resign(&mut self) {
        if self.can_resign() {
            self.finish(End::UserResigns, Turn::UserGaveUp);
        }
    }

    fn draw_offered(&self) -> bool {
        self.offer
    }

    fn can_offer_draw(&self) -> bool {
        self.can_resign()
            && !self.offer
            && self.position.side == self.user
            && self.refused.is_none_or(|refused| self.played.len() >= refused + 10)
    }

    /// The user offers a draw, or agrees to hers.
    fn draw(&mut self) {
        let agreed = self.offer || self.can_offer_draw() && {
            let look = || self.position.candidates(&self.seen, 3, 1).first().map_or(0, |(_, score)| -score);
            self.takes_draw(self.expected.unwrap_or_else(look))
        };
        if agreed {
            self.finish(End::Draw("by agreement"), Turn::TakesDraw);
        } else if self.can_offer_draw() {
            self.refused = Some(self.played.len());
            self.say(Turn::RefusesDraw);
        }
    }

    fn decline_draw(&mut self) {
        self.offer = false;
        self.say(Turn::Quiet);
    }

    fn adjourned(&self) -> Option<(chrono::DateTime<chrono::Local>, String)> {
        let moves: Vec<String> = self.played.iter().map(|m| m.to_string()).collect();
        (self.event.is_some() && self.end.is_none()).then(|| (self.started, moves.join(" ")))
    }

    fn is_moving(&self) -> bool {
        self.thinking.is_some() || self.thought.is_some() || self.slide < 1.0
    }

    fn who(&self) -> Option<Character> {
        self.rival.as_ref().map(|_| self.speaker)
    }

    fn status(&self) -> String {
        if let Some(Rival { character: other, .. }) = &self.rival {
            let her = self.character;
            return match self.end {
                Some(End::Draw(why)) => format!("A draw: {why}."),
                Some(End::SheResigns) => format!("{her} resigns. {other} wins!"),
                Some(_) => format!("Checkmate! {her} wins."),
                None => format!("{her} is thinking, with {}.", if self.user < 0 { "white" } else { "black" }),
            };
        }
        match self.end {
            Some(End::UserWins) => "Checkmate! You win!".into(),
            Some(End::SheWins) => "Checkmate. She wins.".into(),
            Some(End::UserResigns) => format!("You resign. {} wins.", self.character),
            Some(End::SheResigns) => format!("{} resigns. You win!", self.character),
            Some(End::Draw(why)) => format!("A draw: {why}."),
            None if self.offer => format!("{} offers a draw. Your move.", self.character),
            None if self.promoting.is_some() => "What should your pawn become?".into(),
            None if self.position.side != self.user => "She is thinking...".into(),
            None if self.position.in_check(self.user) => "Check! Look after your king.".into(),
            None => format!("Your move. You play {}.", if self.user > 0 { "white" } else { "black" }),
        }
    }

    fn result(&self) -> Option<String> {
        let moves = self.played.len().div_ceil(2);
        let (name, other) = (self.character.name(), self.other());
        let mut result = match self.end? {
            End::UserWins => format!("{other} checkmated {name} in {moves} moves"),
            End::SheWins => format!("{name} checkmated {other} in {moves} moves"),
            End::UserResigns => format!("{other} resigned to {name} after {moves} moves"),
            End::SheResigns => format!("{name} resigned to {other} after {moves} moves"),
            End::Draw(why) => format!("it was a draw after {moves} moves ({why})"),
        };
        if let Some((_, name)) = opening(&self.seen) {
            result.push_str(&format!("; the opening was the {name}"));
        }
        // The last few are what one still talks about.
        for moment in self.moments.iter().rev().take(4).rev() {
            result.push_str(&format!("; {moment}"));
        }
        Some(result)
    }

    fn take_turn(&mut self) -> Option<Turn> {
        self.turn.take()
    }

    fn outcome(&self) -> Option<Match> {
        if self.rival.is_some() {
            return None; // Nothing of the user's.
        }
        let user_won = match self.end? {
            End::UserWins | End::SheResigns => Some(true),
            End::SheWins | End::UserResigns => Some(false),
            End::Draw(_) => None,
        };
        Some(Match {
            id: self.started.format("%Y-%m-%d %H:%M:%S").to_string(),
            user_won,
            first: self.played.first().filter(|_| self.user > 0).map(|m| pgn::notation(&self.seen[0], *m)).unwrap_or_default(),
            slips: self.slips.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn from_fen(fen: &str) -> Position {
        let parts: Vec<&str> = fen.split(' ').collect();
        let mut squares = [0; 64];
        for (i, row) in parts[0].split('/').enumerate() {
            let mut file = 0;
            for c in row.chars() {
                if let Some(gap) = c.to_digit(10) {
                    file += gap as usize;
                } else {
                    let kind = " pnbrqk".find(c.to_ascii_lowercase()).unwrap() as i8;
                    squares[(7 - i) * 8 + file] = if c.is_uppercase() { kind } else { -kind };
                    file += 1;
                }
            }
        }
        Position {
            squares,
            side: if parts[1] == "w" { 1 } else { -1 },
            castle: ['K', 'Q', 'k', 'q'].map(|c| parts[2].contains(c)),
            jumped: None,
        }
    }

    fn count(position: &Position, depth: u32) -> usize {
        let moves = position.moves();
        if depth == 1 {
            return moves.len();
        }
        moves.iter().map(|m| count(&position.after(*m), depth - 1)).sum()
    }

    /// The known numbers of possible games, which any mistake in the rules would change.
    #[test]
    fn finds_exactly_the_legal_moves() {
        assert_eq!(count(&Position::start(), 3), 8_902);
        assert_eq!(count(&Position::start(), 4), 197_281);
        for (fen, depth, games) in [
            ("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq", 3, 97_862),
            ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w -", 4, 43_238),
            ("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq", 3, 9_467),
            ("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ", 3, 62_379),
        ] {
            assert_eq!(count(&from_fen(fen), depth), games, "{fen}");
        }
    }

    #[test]
    fn she_takes_what_is_offered_and_gives_mate() {
        let mate = from_fen("6k1/5ppp/8/8/8/8/8/K2R4 w -").candidates(&[], 3, 1)[0].0;
        assert_eq!((mate.from, mate.to), (3, 59));
        let queen = from_fen("k7/8/8/3q4/4P3/8/8/K7 w -").candidates(&[], 2, 1)[0].0;
        assert_eq!(queen.to, 35);
    }

    #[test]
    fn she_beats_someone_who_plays_anything() {
        let mut position = Position::start();
        for _ in 0..80 {
            let moves = position.moves();
            if moves.is_empty() {
                break;
            }
            position = position.after(moves[random(moves.len())]);
            let Some((m, _)) = position.candidates(&[], 2, 1).first().copied() else { break };
            position = position.after(m);
        }
        assert!(position.worth() * i32::from(position.side) < -500, "black is far ahead");
    }

    #[test]
    fn a_game_ends() {
        let mut chess = Chess::new(Character::Sayori);
        // Fool's mate, with her moves put in by hand.
        for (from, to) in [(13, 21), (52, 36), (14, 30), (59, 31)] {
            chess.play(Move { from, to, promote: 0 });
            chess.thinking = None;
        }
        assert_eq!(chess.end, Some(End::SheWins));
        assert_eq!(chess.take_turn(), Some(Turn::Good));
        assert!(chess.result().unwrap().contains("in 2 moves"));
        chess.click(12);
        assert!(chess.selected.is_none());
        chess.take_back();
        assert!(chess.end.is_none() && chess.played.len() == 2 && chess.position.side == 1);
        assert_eq!(chess.position, chess.seen[2]);
        assert!(from_fen("k7/8/8/8/8/8/8/KB6 w -").is_dead());
        assert!(!from_fen("k7/8/8/8/8/8/8/KR6 w -").is_dead());
    }

    #[test]
    fn she_knows_what_she_likes_to_play() {
        for (whose, line) in REPERTOIRE {
            let (mut seen, mut played) = (vec![Position::start()], Vec::new());
            for m in line_moves(line) {
                let position = seen[seen.len() - 1];
                assert!(position.moves().contains(&m), "{line}: {m:?}");
                assert!(from_opening(whose, &played).is_some(), "{line}, as either side");
                seen.push(position.after(m));
                played.push(m);
            }
            assert!(opening(&seen).is_some(), "{line}");
        }
    }

    #[test]
    fn draws_are_offered_taken_and_refused() {
        let game = |character, score| {
            let mut chess = Chess::new(character);
            chess.played = line_moves(&"g1f3 g8f6 f3g1 f6g8 ".repeat(6)).collect();
            chess.expected = Some(score);
            chess
        };
        let mut even = game(Character::Monika, 0);
        assert!(even.can_offer_draw());
        even.draw();
        assert_eq!((even.end, even.take_turn()), (Some(End::Draw("by agreement")), Some(Turn::TakesDraw)));
        assert_eq!(even.outcome().unwrap().user_won, None);
        // Not when she is ahead, and she isn't to be pestered.
        for (character, score) in [(Character::Monika, 300), (Character::Natsuki, 0)] {
            let mut ahead = game(character, score);
            ahead.draw();
            assert_eq!((ahead.end, ahead.take_turn()), (None, Some(Turn::RefusesDraw)));
            assert!(!ahead.can_offer_draw());
        }
        // Hers can be taken, declined, or played past.
        let mut hers = game(Character::Yuri, 300);
        hers.offer = true;
        assert!(hers.status().contains("Yuri offers a draw") && !hers.can_offer_draw());
        hers.decline_draw();
        assert!(!hers.draw_offered() && hers.end.is_none());
        hers.offer = true;
        hers.click(12);
        hers.click(28);
        assert!(!hers.draw_offered() && hers.thinking.is_some());
        let mut hers = game(Character::Yuri, 300);
        hers.offer = true;
        hers.draw();
        assert_eq!(hers.end, Some(End::Draw("by agreement")));
        // She makes one herself sooner or later when nothing happens.
        let mut dull = game(Character::Monika, 0);
        dull.seen = vec![Position::start(); 50];
        assert!((0..200).any(|_| dull.wants_draw(0)) && !(0..200).any(|_| dull.wants_draw(500)));
        dull.offered = 20;
        assert!(!(0..200).any(|_| dull.wants_draw(0)));
    }

    #[test]
    fn everybody_makes_mistakes_even_in_a_championship() {
        for character in [Character::Monika, Character::Yuri, Character::Natsuki, Character::Sayori] {
            let habits = Habits::at_stake(character);
            assert!(habits.oversight >= 40 && habits.depth <= 3 && habits.slip >= 200);
        }
    }

    #[test]
    fn two_of_them_play_each_other() {
        let mut chess = Chess::between(Character::Sayori, Character::Yuri);
        assert_eq!(chess.status(), "Sayori is thinking, with white.");
        let mut spoke = Vec::new();
        while chess.end.is_none() && chess.played.len() < 24 {
            std::thread::sleep(Duration::from_millis(1));
            chess.tick(1.0, None);
            chess.click(12); // The user can't move their pieces.
            assert!(!chess.can_resign() && !chess.can_offer_draw() && !chess.can_take_back());
            if chess.end.is_none() {
                let white = chess.character == Character::Sayori;
                assert_eq!(white, chess.position.side > 0);
            }
            spoke.extend(chess.take_turn().map(|_| chess.who().unwrap()));
        }
        assert!(chess.played.len() == 24 || chess.end.is_some());
        assert!(!spoke.is_empty() && chess.outcome().is_none());
        // The one to move has had enough.
        while chess.end.is_none() {
            chess.hopeless = 3;
            std::thread::sleep(Duration::from_millis(1));
            chess.tick(9.0, None);
        }
        let record = chess.take_record("User").unwrap();
        assert!(record.text.contains("[White \"Sayori\"]") && record.text.contains("[Black \"Yuri\"]"));
        assert!(record.name.contains("Sayori vs Yuri"));
        let result = chess.result().unwrap();
        assert!(result.contains("Sayori") && result.contains("Yuri") && !result.contains("the user"));
    }

    #[test]
    fn both_can_resign() {
        let mut chess = Chess::new(Character::Yuri);
        chess.resign();
        assert!(chess.end.is_none(), "there is nothing to resign yet");
        chess.play(line_moves("e2e4").next().unwrap());
        chess.play(line_moves("e7e5").next().unwrap());
        chess.play(line_moves("g1f3").next().unwrap());
        chess.resign();
        assert!(!chess.is_moving() || chess.slide < 1.0);
        assert_eq!((chess.end, chess.outcome().unwrap().user_won), (Some(End::UserResigns), Some(false)));
        assert!(chess.result().unwrap().contains("the user resigned to Yuri after 2 moves"));
        chess.take_back();
        assert!(chess.end.is_none() && chess.position.side == 1);

        // She does once she has seen no way out three times running.
        let m = line_moves("e7e5").next().unwrap();
        for score in [-2000, -2000, -100, -2000, -2000, -2000] {
            assert!(chess.end.is_none());
            chess.position.side = -1;
            chess.react(Thought { m, score: Some(score), wait: 0.0, other: None });
            if chess.hopeless < 3 {
                chess.thought = None;
            }
        }
        chess.tick(0.1, None);
        assert_eq!((chess.end, chess.outcome().unwrap().user_won), (Some(End::SheResigns), Some(true)));
        assert!(chess.status().contains("Yuri resigns"));
    }

    #[test]
    fn a_pawn_becomes_what_the_user_picks() {
        let mut chess = Chess::new(Character::Yuri);
        chess.position = from_fen("8/P6k/8/8/8/8/8/K7 w -");
        chess.click(48);
        chess.click(56);
        assert!(chess.promoting.is_some() && chess.status().contains("become"));
        chess.click(0); // Somewhere else: never mind.
        assert!(chess.promoting.is_none() && chess.played.is_empty());
        chess.click(48);
        chess.click(56);
        chess.shapes();
        chess.click(48); // Below the queen.
        assert_eq!(chess.position.squares[56], KNIGHT);
        assert_eq!(chess.played[0].to_string(), "a7a8n");
        assert_eq!(line_moves("a7a8n").next(), Some(chess.played[0]));
    }

    #[test]
    fn the_rarer_rules_of_draws() {
        assert!(!from_fen("k1b5/8/8/8/8/8/8/K1B5 w -").is_dead(), "one on light, one on dark squares");
        assert!(from_fen("k4b2/8/8/8/8/8/8/K1B5 w -").is_dead(), "both on dark squares");
        assert!(!from_fen("k1n5/8/8/8/8/8/8/K1N5 w -").is_dead());
        // Nobody can take the pawn in passing, so it is the same position later on.
        let after = |line| line_moves(line).fold(Position::start(), |p, m| p.after(m));
        assert_eq!(after("e2e4").jumped, None);
        assert_eq!(after("e2e4 a7a6 e4e5 d7d5").jumped, Some(43));
        assert_eq!(after("e2e4 g8f6 g1f3 f6g8 f3g1"), after("e2e4"));
    }

    #[test]
    fn the_user_can_play_black() {
        let mut championship = championship::Championship::default();
        championship.finish(None);
        let mut chess = Chess::of(&championship);
        assert!(chess.user == -1 && chess.thinking.is_some(), "she begins");
        while chess.is_moving() {
            std::thread::sleep(Duration::from_millis(5));
            chess.tick(0.05, None);
        }
        assert!(chess.position.side == -1 && chess.played.len() == 1 && !chess.can_take_back());
        assert!(chess.status().contains("You play black") && chess.take_turn().is_none());
        assert!(chess.slot(63).top > chess.slot(0).top, "their side is below");
        chess.click(52);
        chess.click(36);
        assert_eq!(chess.played.len(), 2);
        // It goes on where it was adjourned.
        championship.adjourned = chess.adjourned();
        let later = Chess::of(&championship);
        assert!(later.seen == chess.seen && later.started == chess.started && later.thinking.is_some());
        championship.adjourned = Some((chess.started, "e2e4 e7e5 e4e5 x".into()));
        assert_eq!(Chess::of(&championship).played.len(), 2, "what can't be is left out");
    }

    #[test]
    fn she_takes_her_time_and_every_girl_answers_legally() {
        for character in [Character::Monika, Character::Yuri, Character::Natsuki, Character::Sayori] {
            let mut chess = Chess::new(character);
            // Nothing from the book.
            chess.click(8);
            chess.click(16);
            chess.tick(0.1, None);
            assert!(chess.is_moving() && chess.position.side < 0 && !chess.can_take_back());
            let (mut time, mut knocks) = (0.1, 0);
            while chess.is_moving() {
                std::thread::sleep(std::time::Duration::from_millis(5));
                chess.tick(0.05, None);
                time += 0.05;
                knocks += chess.take_notes().len();
                chess.shapes();
                assert!(time < 200.0);
            }
            assert!(time > 0.7 && chess.played.len() == 2 && chess.position.side > 0);
            assert_eq!(knocks, 2, "each piece is set down once");
            assert!(chess.can_take_back());
            chess.take_back();
            assert!(chess.position == Position::start());
        }
    }

    #[test]
    fn she_notices_forks_and_mistakes() {
        // A knight on c2 attacks the king and a rook.
        assert!(from_fen("4k3/8/8/8/8/8/2n5/R3K3 w -").is_fork(10));
        assert!(!from_fen("4k3/8/8/8/8/8/2n5/4K3 w -").is_fork(10));
        let mut chess = Chess::new(Character::Monika);
        let thought = |score| Thought {
            m: Move { from: 52, to: 36, promote: 0 },
            score: Some(score),
            wait: 1.0,
            other: None,
        };
        chess.react(thought(0));
        assert_eq!(chess.take_turn(), None);
        chess.react(thought(300));
        assert_eq!(chess.take_turn(), Some(Turn::Noticed));
        chess.react(thought(0));
        assert_eq!(chess.take_turn(), Some(Turn::Caught));
        assert_eq!(chess.moments.len(), 2);
    }

    #[test]
    fn she_plays_like_a_person_but_sees_what_hangs() {
        let Some(maia) = maia::tests::installed(1900) else { return };
        // After 1. e4 e5 2. Bc4 Nc6 3. Qh5 black must meet the mate on f7.
        let mut chess = Chess::new(Character::Monika);
        for m in line_moves("e2e4 e7e5 f1c4 b8c6 d1h5") {
            chess.position = chess.position.after(m);
            chess.seen.push(chess.position);
            chess.played.push(m);
        }
        let sound = chess.position.candidates(&chess.seen, 2, 400);
        for _ in 0..3 {
            let Chess { position, seen, .. } = &chess;
            let thought = Thought::human(Character::Monika, position, seen, &maia, None, false, Habits::of(Character::Monika)).unwrap();
            assert!(sound.iter().any(|(m, _)| *m == thought.m), "{thought:?}");
            assert!((0.5..7.0).contains(&thought.wait));
        }
        // She saw the knight that was left hanging.
        chess.position = from_fen("4k3/8/8/3p4/4N3/8/8/4K3 b -");
        let m = line_moves("d5e4").next().unwrap();
        let slip = chess.slip(&Thought { m, score: Some(300), wait: 1.0, other: None });
        assert_eq!(slip.unwrap(), "left a knight where it could be taken");
    }

    #[test]
    fn a_rook_mates_a_lone_king() {
        let mut position = from_fen("8/8/8/3k4/8/8/8/K6R w -");
        let mut seen = Vec::new();
        for _ in 0..200 {
            if position.moves().is_empty() {
                break;
            }
            let moves = position.candidates(&seen, 4, 1);
            let fresh = moves.iter().find(|(m, _)| !seen.contains(&position.after(*m)));
            position = position.after(fresh.unwrap_or(&moves[0]).0);
            seen.push(position);
        }
        assert!(position.moves().is_empty() && position.in_check(-1));
    }
}
