//! DDLC's poem game: twenty words, ten to choose from each time, and whoever likes the
//! word hops.

use super::{Board, Seat, Shape, middle, rect, shuffle, text};
use crate::character::Character;
use crate::render::Rgba;
use crate::ui::layout::Rect;
use crate::words;

const ROUNDS: usize = 20;
const HOP: f32 = 0.45;

pub struct Poem {
    options: Vec<&'static str>,
    picked: Vec<&'static str>,
    /// Who hops, and for how much longer.
    hop: Option<(Character, f32)>,
}

impl Poem {
    pub fn new() -> Self {
        let mut poem = Self { options: Vec::new(), picked: Vec::new(), hop: None };
        poem.turn_page();
        poem
    }

    /// At least two words for everybody.
    fn turn_page(&mut self) {
        self.options.clear();
        let mut tastes = Character::ALL.repeat(3);
        shuffle(&mut tastes[8..]);
        for taste in &tastes[..10] {
            loop {
                let word = words::random(*taste);
                if !self.options.contains(&word) && !self.picked.contains(&word) {
                    self.options.push(word);
                    break;
                }
            }
        }
        shuffle(&mut self.options);
    }

    fn slot(i: usize) -> Rect {
        // On the lines of the notebook.
        rect(0.24 + (i / 5) as f32 * 0.29, 0.138 + (i % 5) as f32 * 0.0578, 0.28, 0.055)
    }
}

impl Board for Poem {
    fn shapes(&self) -> Vec<Shape> {
        // The notebook is wider than the window: only its middle is seen.
        let page = rect(-0.31, 0.0, 1.62, 0.91);
        let mut shapes = vec![Shape::Image { path: "images/bg/notebook.png", area: page }];
        let count = format!("{}/{ROUNDS}", (self.picked.len() + 1).min(ROUNDS));
        shapes.push(text(count, (0.76, 0.05), 3.0, Rgba::BLACK));
        for (i, word) in self.options.iter().enumerate() {
            shapes.push(text(*word, middle(Self::slot(i)), 3.4, Rgba::BLACK));
        }
        for (i, girl) in Character::ALL.into_iter().enumerate() {
            let left = self.hop.filter(|(c, _)| *c == girl).map(|(_, left)| left);
            let up = left.map_or(0.0, |left| (left / HOP * std::f32::consts::PI).sin() * 0.05);
            let path = match (girl, left.is_some()) {
                (Character::Monika, false) => "gui/poemgame/m_sticker_1.png",
                (Character::Monika, true) => "gui/poemgame/m_sticker_2.png",
                (Character::Yuri, false) => "gui/poemgame/y_sticker_1.png",
                (Character::Yuri, true) => "gui/poemgame/y_sticker_2.png",
                (Character::Natsuki, false) => "gui/poemgame/n_sticker_1.png",
                (Character::Natsuki, true) => "gui/poemgame/n_sticker_2.png",
                (Character::Sayori, false) => "gui/poemgame/s_sticker_1.png",
                (Character::Sayori, true) => "gui/poemgame/s_sticker_2.png",
            };
            let area = rect(0.235 + i as f32 * 0.147, 0.51 - up, 0.13, 0.17);
            shapes.push(Shape::Image { path, area });
        }
        shapes
    }

    fn spots(&self) -> Vec<(Rect, usize)> {
        (0..self.options.len()).map(|i| (Self::slot(i), i)).collect()
    }

    fn click(&mut self, spot: usize) {
        let Some(word) = self.options.get(spot).copied() else { return };
        self.picked.push(word);
        self.hop = words::taste(word).map(|girl| (girl, HOP));
        if self.picked.len() < ROUNDS {
            self.turn_page();
        } else {
            self.options.clear();
        }
    }

    fn tick(&mut self, dt: f32, _: Option<(f32, f32)>) {
        self.hop = self.hop.map(|(c, left)| (c, left - dt)).filter(|(_, left)| *left > 0.0);
    }

    fn is_moving(&self) -> bool {
        self.hop.is_some()
    }

    fn status(&self) -> String {
        "Which words suit your poem?".into()
    }

    /// The words, separated by commas.
    fn result(&self) -> Option<String> {
        (self.picked.len() == ROUNDS).then(|| self.picked.join(", "))
    }

    fn seat(&self) -> Seat {
        Seat::Hidden
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twenty_different_words_make_a_poem() {
        let mut poem = Poem::new();
        for i in 0..ROUNDS {
            assert!(poem.result().is_none());
            assert_eq!(poem.spots().len(), 10);
            for girl in Character::ALL {
                let hers = poem.options.iter().filter(|w| words::taste(w) == Some(girl));
                assert!(hers.count() >= 2, "{girl} has something to like");
            }
            poem.click(i % 10);
            assert!(poem.is_moving());
        }
        let mut words: Vec<_> = poem.picked.clone();
        words.sort();
        words.dedup();
        assert_eq!(words.len(), ROUNDS);
        assert!(poem.result().is_some());
        poem.click(0); // Nothing left to click.
        poem.tick(1.0, None);
        assert!(!poem.is_moving());
    }
}
