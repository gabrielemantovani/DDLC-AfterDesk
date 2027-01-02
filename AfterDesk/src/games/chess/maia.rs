//! What a person would play: Maia (<https://github.com/CSSLab/maia-chess>, GPL-3.0), small
//! neural networks that learnt from millions of games between people of about one rating.
//! The networks are files in `assets/chess`; this only runs them. Without them she plays the
//! way she did before.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::{KNIGHT, Move, Position, QUEEN};

/// Where the networks are. Unset in tests.
static FOLDER: OnceLock<PathBuf> = OnceLock::new();

pub fn set_folder(folder: PathBuf) {
    let _ = FOLDER.set(folder);
}

/// What the network sees: eight positions of 13 planes and 8 more.
const INPUTS: usize = 112;
const POSITIONS: usize = 8;
/// Policy planes: 56 queen moves, 8 knight moves and 9 promotions (the rest is unused).
const MOVE_PLANES: usize = 80;

type Plane = [f32; 64];

/// The fields of a protobuf message. Only what these files use.
struct Fields<'a>(&'a [u8]);

impl<'a> Fields<'a> {
    fn number(&mut self) -> Option<usize> {
        let mut value = 0;
        for shift in (0..56).step_by(7) {
            let (byte, rest) = self.0.split_first()?;
            self.0 = rest;
            value |= usize::from(byte & 127) << shift;
            if *byte < 128 {
                return Some(value);
            }
        }
        None
    }

    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(taken)
    }
}

impl<'a> Iterator for Fields<'a> {
    type Item = (usize, &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        let key = self.number()?;
        let content = match key & 7 {
            0 => {
                self.number()?;
                &[]
            }
            1 => self.take(8)?,
            2 => {
                let length = self.number()?;
                self.take(length)?
            }
            5 => self.take(4)?,
            _ => return None,
        };
        Some((key >> 3, content))
    }
}

fn field(message: &[u8], number: usize) -> Option<&[u8]> {
    Fields(message).find(|(n, _)| *n == number).map(|(_, content)| content)
}

/// Numbers squeezed into 16 bits each, between a smallest and a largest one.
fn numbers(message: &[u8], number: usize) -> Option<Vec<f32>> {
    let layer = field(message, number)?;
    let float = |n| Some(f32::from_le_bytes(field(layer, n)?.try_into().ok()?));
    let (low, high) = (float(1).unwrap_or(0.0), float(2).unwrap_or(0.0));
    let steps = field(layer, 3)?.chunks_exact(2);
    Some(steps.map(|b| low + (high - low) * f32::from(u16::from_le_bytes([b[0], b[1]])) / 65535.0).collect())
}

/// A 3x3 convolution.
struct Filter {
    weights: Vec<f32>,
    bias: Vec<f32>,
}

impl Filter {
    fn read(message: &[u8], inputs: usize, outputs: usize) -> Option<Self> {
        let mut weights = numbers(message, 1)?;
        let mut bias = numbers(message, 2).unwrap_or_else(|| vec![0.0; outputs]);
        if let (Some(mean), Some(variance)) = (numbers(message, 3), numbers(message, 4)) {
            // The normalisation after it is the same for every position: fold it in.
            let (gamma, beta) = (numbers(message, 5)?, numbers(message, 6)?);
            if [&mean, &variance, &gamma, &beta].iter().any(|n| n.len() != outputs) {
                return None;
            }
            for (o, weights) in weights.chunks_mut(inputs * 9).enumerate().take(outputs) {
                let scale = gamma[o] / (variance[o] + 1e-5).sqrt();
                weights.iter_mut().for_each(|w| *w *= scale);
                bias[o] = beta[o] - mean[o] * scale;
            }
        }
        (weights.len() == inputs * outputs * 9 && bias.len() == outputs).then_some(Self { weights, bias })
    }

    fn apply(&self, input: &[Plane]) -> Vec<Plane> {
        // With an empty edge around the board, no square is a special case.
        let mut framed = vec![[0.0f32; 100]; input.len()];
        for (frame, plane) in framed.iter_mut().zip(input) {
            for (y, row) in plane.chunks_exact(8).enumerate() {
                frame[y * 10 + 11..y * 10 + 19].copy_from_slice(row);
            }
        }
        self.weights
            .chunks_exact(input.len() * 9)
            .zip(&self.bias)
            .map(|(weights, bias)| {
                let mut out = [*bias; 64];
                for (frame, kernel) in framed.iter().zip(weights.chunks_exact(9)) {
                    for (k, weight) in kernel.iter().enumerate() {
                        let corner = k / 3 * 10 + k % 3;
                        for (y, row) in out.chunks_exact_mut(8).enumerate() {
                            let from = &frame[corner + y * 10..corner + y * 10 + 8];
                            row.iter_mut().zip(from).for_each(|(o, i)| *o += weight * i);
                        }
                    }
                }
                out
            })
            .collect()
    }
}

/// Every output from every input.
struct Dense {
    weights: Vec<f32>,
    bias: Vec<f32>,
}

impl Dense {
    fn read(message: &[u8], number: usize, inputs: usize) -> Option<Self> {
        let (weights, bias) = (numbers(message, number)?, numbers(message, number + 1)?);
        (weights.len() == inputs * bias.len()).then_some(Self { weights, bias })
    }

    fn apply(&self, input: &[f32]) -> Vec<f32> {
        let rows = self.weights.chunks_exact(input.len()).zip(&self.bias);
        rows.map(|(row, bias)| bias + row.iter().zip(input).map(|(w, i)| w * i).sum::<f32>()).collect()
    }
}

struct Block {
    first: Filter,
    second: Filter,
    squeeze: Dense,
    excite: Dense,
}

pub struct Maia {
    input: Filter,
    blocks: Vec<Block>,
    policy: [Filter; 2],
}

fn rectify(planes: &mut [Plane]) {
    planes.iter_mut().flatten().for_each(|x| *x = x.max(0.0));
}

impl Maia {
    /// The network that plays like people rated `rating`, if it is there.
    pub fn of(rating: u32) -> Option<Self> {
        Self::open(&FOLDER.get()?.join(format!("maia-{rating}.pb")))
    }

    /// Whether the network of `rating` in `folder` is there and can be read.
    pub fn intact(folder: &Path, rating: u32) -> bool {
        Self::open(&folder.join(format!("maia-{rating}.pb"))).is_some()
    }

    fn open(path: &Path) -> Option<Self> {
        let maia = std::fs::read(path).ok().and_then(|bytes| Self::read(&bytes));
        if maia.is_none() {
            log::warn!("No usable chess network at {}", path.display());
        }
        maia
    }

    fn read(file: &[u8]) -> Option<Self> {
        let net = field(file, 10)?;
        let input = field(net, 1)?;
        let width = numbers(input, 1)?.len() / (INPUTS * 9);
        let block = |message| {
            let squeeze = field(message, 3)?;
            let small = numbers(squeeze, 2)?.len();
            Some(Block {
                first: Filter::read(field(message, 1)?, width, width)?,
                second: Filter::read(field(message, 2)?, width, width)?,
                squeeze: Dense::read(squeeze, 1, width)?,
                excite: Dense::read(squeeze, 3, small).filter(|d| d.bias.len() == width * 2)?,
            })
        };
        let blocks = Fields(net).filter(|(number, _)| *number == 2).map(|(_, message)| block(message));
        Some(Self {
            input: Filter::read(input, INPUTS, width)?,
            blocks: blocks.collect::<Option<_>>()?,
            policy: [
                Filter::read(field(net, 11)?, width, width)?,
                Filter::read(field(net, 3)?, width, MOVE_PLANES)?,
            ],
        })
    }

    fn think(&self, input: &[Plane]) -> Vec<Plane> {
        let mut now = self.input.apply(input);
        rectify(&mut now);
        for block in &self.blocks {
            let mut next = block.first.apply(&now);
            rectify(&mut next);
            next = block.second.apply(&next);
            let means: Vec<f32> = next.iter().map(|p| p.iter().sum::<f32>() / 64.0).collect();
            let mut small = block.squeeze.apply(&means);
            small.iter_mut().for_each(|x| *x = x.max(0.0));
            let excited = block.excite.apply(&small);
            let (scales, shifts) = excited.split_at(next.len());
            for (i, plane) in next.iter_mut().enumerate() {
                let scale = 1.0 / (1.0 + (-scales[i]).exp());
                for (x, before) in plane.iter_mut().zip(&now[i]) {
                    *x = (*x * scale + shifts[i] + before).max(0.0);
                }
            }
            now = next;
        }
        let mut now = self.policy[0].apply(&now);
        rectify(&mut now);
        self.policy[1].apply(&now)
    }

    /// The legal moves after the positions `seen`, with how likely such a person is to play
    /// each. `quiet` is the number of moves since a pawn moved or something was taken.
    pub(super) fn likely(&self, seen: &[Position], quiet: usize) -> Vec<(Move, f32)> {
        let Some(position) = seen.last() else { return Vec::new() };
        let policy = self.think(&planes(seen, quiet));
        let moves = position.moves();
        let score = |m: &Move| {
            let (plane, square) = place(*m, position.side);
            policy[plane][square]
        };
        let top = moves.iter().map(score).fold(f32::MIN, f32::max);
        let weights: Vec<f32> = moves.iter().map(|m| (score(m) - top).exp()).collect();
        let total: f32 = weights.iter().sum();
        moves.into_iter().zip(weights).map(|(m, w)| (m, w / total)).collect()
    }
}

/// The board as the side to move sees it: its own pieces first, coming from below.
fn planes(seen: &[Position], quiet: usize) -> Vec<Plane> {
    let mut planes = vec![[0.0; 64]; INPUTS];
    let Some(now) = seen.last() else { return planes };
    let flip = if now.side > 0 { 0 } else { 56 };
    for (i, position) in seen.iter().rev().take(POSITIONS).enumerate() {
        for (square, piece) in position.squares.iter().enumerate().filter(|(_, p)| **p != 0) {
            let theirs = if piece * now.side > 0 { 0 } else { 6 };
            planes[i * 13 + theirs + piece.unsigned_abs() as usize - 1][square ^ flip] = 1.0;
        }
        if seen[..seen.len() - 1 - i].contains(position) {
            planes[i * 13 + 12] = [1.0; 64];
        }
    }
    let last = POSITIONS * 13;
    let own = if now.side > 0 { 0 } else { 2 };
    // Queen's side before king's side, hers before the other's.
    for (i, right) in [own + 1, own, 3 - own, 2 - own].into_iter().enumerate() {
        planes[last + i] = [f32::from(u8::from(now.castle[right])); 64];
    }
    planes[last + 4] = [f32::from(u8::from(now.side < 0)); 64];
    planes[last + 5] = [quiet as f32; 64];
    planes[last + 7] = [1.0; 64];
    planes
}

/// The plane and the square of the policy that stand for `m`.
fn place(m: Move, side: i8) -> (usize, usize) {
    let flip = if side > 0 { 0 } else { 56 };
    let (from, to) = (m.from ^ flip, m.to ^ flip);
    let file = (to % 8) as i32 - (from % 8) as i32;
    let rank = (to / 8) as i32 - (from / 8) as i32;
    const AROUND: [(i32, i32); 8] =
        [(0, 1), (1, 1), (1, 0), (1, -1), (0, -1), (-1, -1), (-1, 0), (-1, 1)];
    const KNIGHTS: [(i32, i32); 8] =
        [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];
    let index = |steps: &[(i32, i32)], step| steps.iter().position(|s| *s == step).unwrap_or(0);
    let plane = if m.promote != 0 && m.promote != KNIGHT {
        // Rook, bishop, queen; to the left, ahead, to the right.
        let piece = if m.promote == QUEEN { 2 } else { usize::from(m.promote == super::BISHOP) };
        64 + (file + 1) as usize * 3 + piece
    } else if file * rank != 0 && file.abs() != rank.abs() {
        56 + index(&KNIGHTS, (file, rank))
    } else {
        let steps = file.abs().max(rank.abs());
        index(&AROUND, (file.signum(), rank.signum())) * 7 + steps as usize - 1
    };
    (plane, from)
}

#[cfg(test)]
pub mod tests {
    use super::super::line_moves;
    use super::super::tests::from_fen;
    use super::*;

    /// The networks aren't part of the repository.
    pub fn installed(rating: u32) -> Option<Maia> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/chess");
        let path = folder.join(format!("maia-{rating}.pb"));
        path.is_file().then(|| Maia::open(&path).unwrap())
    }

    #[test]
    fn it_finds_the_moves_people_play() {
        let Some(maia) = installed(1900) else { return };
        let best = |seen: &[Position]| {
            let moves = maia.likely(seen, 0);
            moves.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0
        };
        // Morphy's "Opera Game", from the fourth move on.
        let mut seen = vec![Position::start()];
        let opera = "e2e4 e7e5 g1f3 d7d6 d2d4 c8g4 d4e5 g4f3 d1f3 d6e5 f1c4 g8f6 f3b3";
        let mut right = 0;
        for (i, m) in line_moves(opera).enumerate() {
            right += usize::from(i > 5 && best(&seen) == m);
            seen.push(seen.last().unwrap().after(m));
        }
        assert!(right >= 5, "{right} of 7");
        // Mates, captures and promotions, for either side.
        for (fen, before, expected) in [
            ("", "e2e4 e7e5 d1h5 g7g6", "h5e5"),
            ("", "e2e4 d7d5 e4d5", "d8d5"),
            ("", "e2e4 e7e5 f1c4 b8c6 d1h5 g8f6", "h5f7"),
            ("8/P7/8/8/8/7k/8/K7 w -", "a1b1 h3g3 b1c1 g3f3 c1d1 f3g3 d1c1 g3h3", "a7a8"),
            ("k7/8/7K/8/8/8/p7/8 b -", "a8b8 h6g6 b8c8 g6f6 c8d8 f6g6 d8c8 g6h6", "a2a1"),
        ] {
            let start = if fen.is_empty() { Position::start() } else { from_fen(fen) };
            let mut seen = vec![start];
            line_moves(before).for_each(|m| seen.push(seen.last().unwrap().after(m)));
            let (m, expected) = (best(&seen), line_moves(expected).next().unwrap());
            assert_eq!((m.from, m.to), (expected.from, expected.to), "{before}");
            assert!(m.promote == 0 || m.promote == QUEEN);
        }
    }

    #[test]
    fn a_broken_file_is_no_network() {
        for bytes in [&b""[..], b"hello", &[0x52, 0xff, 0xff, 0x7f]] {
            assert!(Maia::read(bytes).is_none());
        }
    }
}
