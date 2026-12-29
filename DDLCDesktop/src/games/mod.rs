//! The games she plays with the user. Each is a [`Board`]: rules plus a plain description of
//! what to draw, so nothing in here knows about windows or models.

pub mod chess;
pub mod hangman;
pub mod nou;
pub mod piano;
pub mod poem;
pub mod pong;
mod tunes;

use crate::character::Character;
use crate::render::Rgba;
use crate::ui::layout::Rect;

/// Something to draw, in normalised window coordinates.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Rect { area: Rect, color: Rgba },
    /// `size` is in hundredths of the window. An outline keeps it readable on any ground.
    Text { text: String, center: (f32, f32), size: f32, color: Rgba, outline: Option<Rgba> },
    /// An image of the game's, by its path below `assets`.
    Image { path: &'static str, area: Rect },
}

/// How something in a game went for her.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Good,
    Bad,
    /// Nothing to say; what she said before is done with.
    Quiet,
    /// She needs a while.
    Thinking,
    /// The user made a mistake, and she sees it.
    Noticed,
    /// The user found something she had overlooked.
    Caught,
    Check,
    /// She attacks two pieces at once.
    Fork,
    /// She knows how this game began.
    Opening(&'static str),
    /// The user took a move back.
    TookBack,
    OffersDraw,
    TakesDraw,
    RefusesDraw,
    /// She resigns.
    GivesUp,
    UserGaveUp,
}

/// Where she stands while a game is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seat {
    Middle,
    /// Next to the board.
    Aside,
    /// The board takes the whole window.
    Hidden,
}

/// A game written down, to be kept as a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The file's name, the same for as long as the game goes on.
    pub name: String,
    pub text: String,
}

/// A finished game, for her to remember.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Match {
    /// When it began.
    pub id: String,
    /// `None`: a draw.
    pub user_won: Option<bool>,
    /// The user's first move.
    pub first: String,
    /// What the user did wrong.
    pub slips: Vec<String>,
}

pub trait Board {
    fn shapes(&self) -> Vec<Shape>;
    /// What can be clicked, with a number for [`Board::click`].
    fn spots(&self) -> Vec<(Rect, usize)>;
    fn click(&mut self, spot: usize);
    fn key(&mut self, _key: char) {}
    fn tick(&mut self, _dt: f32, _pointer: Option<(f32, f32)>) {}
    /// Whether it needs ticks without the user doing anything.
    fn is_moving(&self) -> bool {
        false
    }
    /// A line on how the game stands, for the textbox.
    fn status(&self) -> String;
    /// Where the pointer has to stay for now: the window is small, and easily left in the
    /// heat of a game.
    fn holds_pointer(&self) -> Option<Rect> {
        None
    }
    /// Lets go of the pointer.
    fn pause(&mut self) {}
    /// Once the game is over: how it ended, in words for the model.
    fn result(&self) -> Option<String>;
    fn seat(&self) -> Seat {
        Seat::Aside
    }
    /// Something worth a remark of hers since the last call.
    fn take_turn(&mut self) -> Option<Turn> {
        None
    }
    /// She has a go on her own: plays a piece on the piano, or the named recording sounds.
    fn perform(&mut self, _recording: Option<&'static str>) {}
    /// The recording is over.
    fn recording_ended(&mut self) {}
    /// The game so far, if there is something new to keep. `user` is their name.
    fn take_record(&mut self, _user: &str) -> Option<Record> {
        None
    }
    /// How the game ended, if she keeps count.
    fn outcome(&self) -> Option<Match> {
        None
    }
    /// Whether the user's last move can be undone.
    fn can_take_back(&self) -> bool {
        false
    }
    fn take_back(&mut self) {}
    fn can_resign(&self) -> bool {
        false
    }
    fn resign(&mut self) {}
    /// She offers a draw.
    fn draw_offered(&self) -> bool {
        false
    }
    fn can_offer_draw(&self) -> bool {
        false
    }
    /// The user offers a draw, or takes hers.
    fn draw(&mut self) {}
    fn decline_draw(&mut self) {}
    /// A championship game that isn't over: when it began, and its moves.
    fn adjourned(&self) -> Option<(chrono::DateTime<chrono::Local>, String)> {
        None
    }
    /// Which of the girls did something last, when several play.
    fn who(&self) -> Option<Character> {
        None
    }
    /// Notes to sound (MIDI numbers, or [`KNOCK`]) since the last call.
    fn take_notes(&mut self) -> Vec<u8> {
        Vec::new()
    }
}

/// A game to pick from the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Game {
    Poem,
    Chess,
    Pong,
    Hangman,
    Nou,
    Piano,
}

impl Game {
    pub fn name(self) -> &'static str {
        match self {
            Game::Poem => "the poem game",
            Game::Chess => "chess",
            Game::Pong => "Pong",
            Game::Hangman => "hangman",
            Game::Nou => "NOU",
            Game::Piano => "the piano",
        }
    }

    /// Whether everybody in a group plays, instead of watching.
    pub fn is_for_all(self) -> bool {
        matches!(self, Game::Nou | Game::Hangman)
    }

    /// `here` is everybody who plays, the main character first. Two at chess play each other.
    pub fn start(self, here: &[Character]) -> Box<dyn Board> {
        let character = here[0];
        match self {
            Game::Poem => Box::new(poem::Poem::new()),
            Game::Chess => Box::new(match here {
                [white, black] => chess::Chess::between(*white, *black),
                _ => chess::Chess::new(character),
            }),
            Game::Pong => Box::new(pong::Pong::new(character)),
            Game::Hangman => Box::new(hangman::Hangman::new(here)),
            Game::Nou => Box::new(nou::Nou::new(here)),
            Game::Piano => Box::new(piano::Piano::default()),
        }
    }
}

/// Among the notes: a wooden piece set down on a board.
pub const KNOCK: u8 = 0;

/// The panel of the games she sits next to.
pub const PANEL: Rect = Rect { left: 0.02, top: 0.03, right: 0.66, bottom: 0.67 };

mod ink {
    use crate::render::Rgba;

    pub const DARK: Rgba = Rgba::new(0.314, 0.184, 0.247, 1.0);
    pub const PAPER: Rgba = Rgba::new(1.0, 0.94, 0.97, 0.97);
    pub const PINK: Rgba = Rgba::new(1.0, 0.74, 0.88, 1.0);
    pub const DEEP: Rgba = Rgba::new(0.73, 0.33, 0.6, 1.0);
    pub const FAINT: Rgba = Rgba::new(0.314, 0.184, 0.247, 0.3);
}

fn rect(left: f32, top: f32, width: f32, height: f32) -> Rect {
    Rect { left, top, right: left + width, bottom: top + height }
}

fn fill(area: Rect, color: Rgba) -> Shape {
    Shape::Rect { area, color }
}

fn text(text: impl Into<String>, center: (f32, f32), size: f32, color: Rgba) -> Shape {
    Shape::Text { text: text.into(), center, size, color, outline: None }
}

fn middle(area: Rect) -> (f32, f32) {
    ((area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0)
}

/// [`PANEL`], empty.
fn panel() -> Vec<Shape> {
    let border = rect(PANEL.left - 0.006, PANEL.top - 0.006, 0.652, 0.652);
    vec![fill(border, ink::PINK), fill(PANEL, ink::PAPER)]
}

fn random(below: usize) -> usize {
    crate::util::random_below(below as u64) as usize
}

fn shuffle<T>(items: &mut [T]) {
    for i in (1..items.len()).rev() {
        items.swap(i, random(i + 1));
    }
}
