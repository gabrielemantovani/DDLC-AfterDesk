//! NOU, Monika After Story's name for the card game where the last card in hand wins. The
//! user plays against one to four of the girls.

use super::{Board, PANEL, Shape, Turn, fill, ink, middle, panel, rect, shuffle, text};
use crate::character::Character;
use crate::render::Rgba;
use crate::ui::layout::Rect;

const HAND: usize = 7;
const COLORS: [Rgba; 4] = [
    Rgba::new(0.85, 0.25, 0.3, 1.0),
    Rgba::new(0.9, 0.68, 0.15, 1.0),
    Rgba::new(0.25, 0.62, 0.35, 1.0),
    Rgba::new(0.25, 0.45, 0.82, 1.0),
];
const BLACK: u8 = 4;
const SKIP: u8 = 10;
const REVERSE: u8 = 11;
const DRAW_TWO: u8 = 12;
const WILD: u8 = 13;
const WILD_FOUR: u8 = 14;
/// Time she takes over a card.
const THINK: f32 = 1.0;
const PILE: usize = 1000;
const COLOR: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Card {
    /// `BLACK` for wild cards.
    color: u8,
    kind: u8,
}

impl Card {
    fn label(self) -> String {
        match self.kind {
            SKIP => "Skip".into(),
            REVERSE => "Rev".into(),
            DRAW_TWO => "+2".into(),
            WILD => "Wild".into(),
            WILD_FOUR => "+4".into(),
            number => number.to_string(),
        }
    }
}

pub struct Nou {
    deck: Vec<Card>,
    pile: Vec<Card>,
    /// The colour to follow: a wild card's is chosen.
    color: u8,
    /// The user's first, then those of the `girls`.
    hands: Vec<Vec<Card>>,
    girls: Vec<Character>,
    /// Whose turn it is, as a number in `hands`.
    up: usize,
    backwards: bool,
    /// The girl who did something last, or had it done to her.
    who: Character,
    /// The user drew this turn and may still play or pass.
    drew: bool,
    choosing: bool,
    wait: f32,
    said: String,
    turn: Option<Turn>,
}

fn full_deck() -> Vec<Card> {
    let mut deck = Vec::with_capacity(108);
    for color in 0..4 {
        for kind in 0..=DRAW_TWO {
            deck.push(Card { color, kind });
            if kind > 0 {
                deck.push(Card { color, kind });
            }
        }
        deck.push(Card { color: BLACK, kind: WILD });
        deck.push(Card { color: BLACK, kind: WILD_FOUR });
    }
    deck
}

impl Nou {
    pub fn new(girls: &[Character]) -> Self {
        let mut deck = full_deck();
        shuffle(&mut deck);
        let hands = (0..=girls.len()).map(|_| deck.split_off(deck.len() - HAND)).collect();
        // It starts with a plain number.
        let first = deck.iter().position(|card| card.kind < SKIP).unwrap_or(0);
        let first = deck.remove(first);
        Self {
            deck,
            pile: vec![first],
            color: first.color,
            hands,
            girls: girls.to_vec(),
            up: 0,
            backwards: false,
            who: girls[0],
            drew: false,
            choosing: false,
            wait: 0.0,
            said: "You start.".into(),
            turn: None,
        }
    }

    fn top(&self) -> Card {
        self.pile[self.pile.len() - 1]
    }

    fn fits(&self, card: Card) -> bool {
        card.color == BLACK || card.color == self.color || card.kind == self.top().kind
    }

    /// Who comes after `player`.
    fn next(&self, player: usize) -> usize {
        let count = self.hands.len();
        (player + if self.backwards { count - 1 } else { 1 }) % count
    }

    fn is_group(&self) -> bool {
        self.girls.len() > 1
    }

    /// "She" is clear while there is only one.
    fn name(&self, player: usize) -> &'static str {
        if self.is_group() { self.girls[player - 1].name() } else { "She" }
    }

    /// Who goes on, for the group.
    fn call(&self) -> String {
        if self.up == 0 { "Your turn.".into() } else { format!("{} is next.", self.name(self.up)) }
    }

    fn draw(&mut self, player: usize, count: usize) {
        for _ in 0..count {
            if self.deck.is_empty() {
                let top = self.top();
                self.deck = std::mem::replace(&mut self.pile, vec![top]);
                self.deck.pop();
                shuffle(&mut self.deck);
            }
            let Some(card) = self.deck.pop() else { return };
            self.hands[player].push(card);
        }
    }

    fn is_over(&self) -> bool {
        self.hands.iter().any(Vec::is_empty)
    }

    /// Puts down card `i`. A wild card's colour is chosen before the turn ends.
    fn play(&mut self, player: usize, i: usize) {
        let card = self.hands[player].remove(i);
        self.pile.push(card);
        if card.color != BLACK {
            self.color = card.color;
        }
        self.drew = false;
        if self.is_over() {
            return;
        }
        if player == 0 && card.color == BLACK {
            self.choosing = true;
            self.said = "Pick a colour.".into();
        } else {
            self.finish_card(player, card);
        }
    }

    /// What the card does to the next one. With two players, reversing skips.
    fn finish_card(&mut self, player: usize, card: Card) {
        let count = match card.kind {
            DRAW_TWO => 2,
            WILD_FOUR => 4,
            _ => 0,
        };
        let turns_round = card.kind == REVERSE && self.is_group();
        self.backwards ^= turns_round;
        let victim = self.next(player);
        self.draw(victim, count);
        if player > 0 {
            self.who = self.girls[player - 1];
        }
        if count > 0 {
            self.turn = Some(if player == 0 { Turn::Bad } else { Turn::Good });
            if player == 0 {
                self.who = self.girls[victim - 1];
            }
        }
        let skips = count > 0 || card.kind == SKIP || card.kind == REVERSE && !turns_round;
        self.up = if skips { self.next(victim) } else { victim };
        self.wait = THINK;
        self.said = if self.is_group() {
            let mut said = match player {
                0 => String::new(),
                _ => format!("{} plays {}. ", self.name(player), card.label()),
            };
            match victim {
                _ if !skips => {}
                0 => said.push_str("You miss your turn. "),
                _ => said.push_str(&format!("{} misses her turn. ", self.name(victim))),
            }
            said + &self.call()
        } else {
            match (player == 0, skips) {
                (true, true) => "She misses her turn. Play again.".into(),
                (true, false) => "Her turn...".into(),
                (false, true) => format!("She plays {}. You miss your turn...", card.label()),
                (false, false) => format!("She plays {}. Your turn.", card.label()),
            }
        };
    }

    fn her_move(&mut self) {
        let player = self.up;
        let playable = |nou: &Self| {
            let cards = nou.hands[player].iter().enumerate().filter(|(_, card)| nou.fits(**card));
            // Mean cards when the next one is close to winning, wild ones last otherwise.
            let close = nou.hands[nou.next(player)].len() <= 2;
            let worth = |card: &Card| match card.kind {
                DRAW_TWO | WILD_FOUR if close => 3,
                WILD | WILD_FOUR => 0,
                SKIP..=DRAW_TWO => 2,
                _ => 1,
            };
            cards.max_by_key(|(_, card)| worth(card)).map(|(i, _)| i)
        };
        let mut choice = playable(self);
        if choice.is_none() {
            self.draw(player, 1);
            choice = playable(self);
        }
        let Some(i) = choice else {
            self.up = self.next(player);
            self.said = format!("{} draws a card. {}", self.name(player), self.call());
            return;
        };
        if self.hands[player][i].color == BLACK {
            // The colour she has most of.
            let count = |color: &u8| self.hands[player].iter().filter(|c| c.color == *color).count();
            self.color = (0..4).max_by_key(count).unwrap_or(0);
        }
        self.play(player, i);
    }

    fn slot(&self, i: usize) -> Rect {
        let per_row = self.hands[0].len().div_ceil(2).max(9);
        let step = 0.62 / per_row as f32;
        rect(PANEL.left + 0.01 + (i % per_row) as f32 * step, 0.44 + (i / per_row) as f32 * 0.115, step.min(0.069) - 0.005, 0.105)
    }
}

const DECK_AREA: Rect = Rect { left: 0.4, top: 0.2, right: 0.49, bottom: 0.33 };
const TOP_AREA: Rect = Rect { left: 0.24, top: 0.2, right: 0.33, bottom: 0.33 };

fn color_area(i: usize) -> Rect {
    rect(0.13 + i as f32 * 0.11, 0.36, 0.09, 0.06)
}

impl Board for Nou {
    fn shapes(&self) -> Vec<Shape> {
        let mut shapes = panel();
        let color = |card: Card| COLORS.get(usize::from(card.color)).copied().unwrap_or(ink::DARK);
        let mut put = |area: Rect, back: Rgba, label: String, size: f32| {
            shapes.push(fill(area, back));
            shapes.push(text(label, middle(area), size, Rgba::WHITE));
        };
        // One of them has the top to herself; several share it, each with her name.
        let width = 0.62 / self.girls.len() as f32;
        for (i, girl) in self.girls.iter().enumerate() {
            let (cards, left) = (self.hands[i + 1].len(), PANEL.left + 0.01 + i as f32 * width);
            let (most, y, height) = if self.is_group() { (0.022, 0.095, 0.06) } else { (0.06, 0.05, 0.09) };
            if self.is_group() {
                let back = if self.up == i + 1 { ink::DEEP } else { ink::DARK };
                put(rect(left + 0.004, 0.04, width - 0.008, 0.045), back, format!("{girl} {cards}"), 2.2);
            }
            let step = ((width - 0.02) / cards.max(1) as f32).min(most);
            for card in 0..cards {
                put(rect(left + 0.01 + card as f32 * step, y, step - 0.005, height), ink::DEEP, String::new(), 1.0);
            }
        }
        // Framed in the colour to follow.
        let frame = Rect { left: 0.23, top: 0.19, right: 0.34, bottom: 0.34 };
        put(frame, COLORS[usize::from(self.color.min(3))], String::new(), 1.0);
        put(TOP_AREA, color(self.top()), self.top().label(), 3.4);
        let label = if self.drew { "Pass" } else { "Draw" };
        put(DECK_AREA, ink::DEEP, label.into(), 2.6);
        for (i, card) in self.hands[0].iter().enumerate() {
            put(self.slot(i), color(*card), card.label(), 2.3);
        }
        if self.choosing {
            for (i, color) in COLORS.into_iter().enumerate() {
                put(color_area(i), color, String::new(), 1.0);
            }
        }
        shapes
    }

    fn spots(&self) -> Vec<(Rect, usize)> {
        if self.up != 0 || self.is_over() {
            return Vec::new();
        }
        if self.choosing {
            return (0..4).map(|i| (color_area(i), COLOR + i)).collect();
        }
        let cards = (0..self.hands[0].len()).map(|i| (self.slot(i), i));
        cards.chain([(DECK_AREA, PILE)]).collect()
    }

    fn click(&mut self, spot: usize) {
        if self.up != 0 || self.is_over() {
            return;
        }
        if self.choosing {
            if let Some(color) = spot.checked_sub(COLOR).filter(|c| *c < 4) {
                self.color = color as u8;
                self.choosing = false;
                self.finish_card(0, self.top());
            }
        } else if spot == PILE {
            if self.drew {
                self.drew = false;
                self.up = self.next(0);
                self.wait = THINK;
                self.said = if self.is_group() { self.call() } else { "Her turn...".into() };
            } else {
                self.draw(0, 1);
                self.drew = true;
                self.said = "You draw a card. Play it if it fits, or pass.".into();
            }
        } else if let Some(card) = self.hands[0].get(spot).copied() {
            // After drawing only the new card may be played.
            if self.fits(card) && (!self.drew || spot + 1 == self.hands[0].len()) {
                self.play(0, spot);
            } else {
                self.said = "That one can't be played now.".into();
            }
        }
    }

    fn tick(&mut self, dt: f32, _: Option<(f32, f32)>) {
        if !self.is_moving() {
            return;
        }
        self.wait -= dt;
        if self.wait <= 0.0 {
            self.wait = THINK;
            self.her_move();
        }
    }

    fn is_moving(&self) -> bool {
        self.up != 0 && !self.is_over()
    }

    fn status(&self) -> String {
        match self.hands.iter().position(Vec::is_empty) {
            Some(0) => "NOU! You win!".into(),
            Some(winner) => format!("{} plays her last card and wins.", self.name(winner)),
            None => self.said.clone(),
        }
    }

    fn result(&self) -> Option<String> {
        let winner = self.hands.iter().position(Vec::is_empty)?;
        let cards = |player: usize| self.hands[player].len();
        if !self.is_group() {
            return Some(match winner {
                0 => format!("the user won; she still had {} cards", cards(1)),
                _ => format!("the user lost with {} cards left", cards(0)),
            });
        }
        let name = |player: usize| if player == 0 { "the user" } else { self.name(player) };
        let others = (0..self.hands.len()).filter(|player| *player != winner);
        let left: Vec<String> = others.map(|p| format!("{} {}", name(p), cards(p))).collect();
        Some(format!("{} won; cards left: {}", name(winner), left.join(", ")))
    }

    fn who(&self) -> Option<Character> {
        Some(self.who)
    }

    fn take_turn(&mut self) -> Option<Turn> {
        self.turn.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_games_keep_every_card() {
        let count = |n: &Nou| n.deck.len() + n.pile.len() + n.hands.iter().map(Vec::len).sum::<usize>();
        for game in 0..200 {
            // One to four of them.
            let mut nou = Nou::new(&Character::ALL[..1 + game % 4]);
            for _ in 0..5_000 {
                if nou.is_over() {
                    break;
                }
                let spots = nou.spots();
                if spots.is_empty() {
                    assert!(nou.is_moving());
                    nou.tick(THINK + 0.1, None);
                } else {
                    let fits = |i: &usize| {
                        nou.hands[0].get(*i).is_some_and(|c| nou.fits(*c))
                            && (!nou.drew || *i + 1 == nou.hands[0].len())
                    };
                    let card = spots.iter().map(|(_, i)| *i).find(|i| nou.choosing || fits(i));
                    nou.click(card.unwrap_or(PILE));
                }
                assert_eq!(count(&nou), 108);
            }
            assert!(nou.result().is_some(), "it ends");
        }
    }

    #[test]
    fn cards_do_what_they_say() {
        let mut nou = Nou::new(&[Character::Yuri]);
        let red = |kind| Card { color: 0, kind };
        nou.pile = vec![red(5)];
        nou.color = 0;
        nou.hands[1] = vec![red(1), red(2)];
        nou.hands[0] = vec![red(DRAW_TWO), Card { color: 1, kind: 7 }, Card { color: BLACK, kind: WILD }];
        nou.click(1);
        assert_eq!(nou.hands[0].len(), 3, "a yellow 7 doesn't go on a red 5");
        nou.click(0);
        assert!(nou.up == 0 && nou.hands[1].len() == 4);
        nou.click(1);
        assert!(nou.choosing && nou.up == 0);
        nou.click(COLOR + 1);
        assert!(nou.up != 0 && nou.color == 1);
        nou.up = 0;
        nou.click(0);
        assert!(nou.result().unwrap().starts_with("the user won"));
    }

    #[test]
    fn a_group_takes_turns_both_ways_round() {
        use Character::{Monika, Natsuki, Sayori, Yuri};
        let red = |kind| Card { color: 0, kind };
        let mut nou = Nou::new(&[Monika, Yuri, Natsuki, Sayori]);
        nou.pile = vec![red(5)];
        nou.color = 0;
        nou.hands = vec![vec![red(REVERSE), red(SKIP), red(DRAW_TWO), red(1)], vec![red(2); 3], vec![red(3); 3], vec![red(4); 3], vec![red(6); 3]];
        nou.click(0);
        assert_eq!((nou.up, nou.status().as_str()), (4, "Sayori is next."), "the other way round");
        nou.tick(THINK + 0.1, None);
        assert_eq!((nou.up, nou.who(), nou.status().as_str()), (3, Some(Sayori), "Sayori plays 6. Natsuki is next."));
        nou.up = 0;
        nou.click(0);
        assert_eq!((nou.up, nou.status().as_str()), (3, "Sayori misses her turn. Natsuki is next."));
        nou.up = 0;
        nou.click(0);
        assert_eq!((nou.up, nou.hands[4].len(), nou.who()), (3, 4, Some(Sayori)), "she draws two");
        nou.up = 0;
        nou.click(0);
        assert_eq!(nou.result().unwrap(), "the user won; cards left: Monika 3, Yuri 3, Natsuki 3, Sayori 4");
    }
}
