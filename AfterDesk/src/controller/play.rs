//! What she and the user do together besides talking: the menus of the "•••" row, board
//! games, games played by talking, scenes with the group, and studying side by side.

use std::cmp::Ordering::{Equal, Greater, Less};
use std::time::{Duration, Instant};

use super::choice::ChoicePurpose;
use super::input::InputField;
use super::scene::{ease, glide};
use super::{Controller, Look, Phase, ShellCommand};
use crate::ai::Interaction;
use crate::character::{Character, prompts};
use crate::games::chess::{Chess, championship::{Championship, Verdict}};
use crate::games::{Board, Game, Record, Seat, Shape, Turn};
use crate::history::{Away, Rivalry};
use crate::ui::layout::{self, Rect};
use crate::words;

/// "Your Reality" in the soundtrack.
const HER_SONG: &str = "credits.ogg";
const NEVER_MIND: &str = "Never mind";
const EVERYONE: &str = "Everyone";
const PLAY: &str = "Play a game";
const CHAMPIONSHIP: &str = "Championship";
const WATCH: &str = "Watch two of them play";

/// A menu of things to do, shown as choice buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activities {
    Games,
    Chess,
    /// Which two of them play chess: the one with white has been picked, or not yet.
    Watch(Option<Character>),
    Poem,
    Scenes,
    Study,
    /// Who of a group plays.
    Players(Game),
    /// The user goes to do something else.
    Off,
}

/// What the user may be off to: the button, and how it goes on after "off".
const ERRANDS: [(&str, &str); 6] = [
    ("Sleep", "to sleep"),
    ("Eat", "to eat"),
    ("Work or school", "to work or school"),
    ("Play a game", "to play a video game"),
    ("Go out", "to go out"),
    ("Shower", "to take a shower"),
];

pub struct ActiveGame {
    game: Game,
    pub board: Box<dyn Board>,
    /// Which of the girls play, the first against the user. The others watch.
    players: Vec<Character>,
    /// It counts for the championship of the club, and how the match stands after it.
    championship: bool,
    verdict: Option<Verdict>,
    /// The scoreboard is in the place of the board.
    scores: bool,
    /// Her last remark on it.
    remark: String,
    /// The game written down, as last saved.
    record: Option<Record>,
    /// Her expression from before the game.
    expression: String,
    /// The others from before the game.
    guests: Vec<Look>,
    /// The background music stopped for the piano and comes back after it.
    pub paused_music: bool,
    /// Her song is sounding.
    reciting: bool,
}

/// She keeps quiet until it is over.
pub struct Study {
    ends_at: Instant,
    minutes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TalkKind {
    TwentyQuestions,
    TruthOrDare,
    Story,
}

/// A game played by talking. Its rules go along with every message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TalkGame {
    pub kind: TalkKind,
    /// 20 Questions: what she thought of. Picked here, so she can't change her mind.
    secret: &'static str,
    asked: u32,
    /// The reply being written is the last one of the game.
    pub finished: bool,
}

const QUESTIONS: u32 = 20;

/// One word each, or whatever the user types would hardly match.
#[rustfmt::skip]
const SECRETS: [&str; 96] = [
    "cat", "elephant", "penguin", "butterfly", "shark", "giraffe", "owl", "octopus", "hedgehog", "dolphin",
    "spider", "horse", "piano", "guitar", "violin", "drum", "book", "pencil", "umbrella", "clock",
    "mirror", "candle", "lamp", "scissors", "key", "bicycle", "train", "aeroplane", "submarine", "rocket",
    "boat", "moon", "sun", "rainbow", "volcano", "island", "desert", "waterfall", "snowman", "cloud",
    "pizza", "cupcake", "chocolate", "apple", "banana", "strawberry", "pancake", "sushi", "cheese", "honey",
    "coffee", "tea", "ice", "popcorn", "egg", "bread", "computer", "keyboard", "telephone", "camera",
    "television", "robot", "satellite", "telescope", "microscope", "battery", "magnet", "compass", "map", "castle",
    "library", "school", "lighthouse", "bridge", "pyramid", "museum", "hospital", "cinema", "scarf", "shoe",
    "hat", "glasses", "ring", "crown", "pillow", "blanket", "teddy", "kite", "balloon", "chess",
    "dice", "football", "snowflake", "ghost", "dragon", "unicorn",
];

impl TalkGame {
    /// How the `others` of a group take part.
    fn group_rules(&self, name: &str, others: &str) -> String {
        match self.kind {
            TalkKind::TwentyQuestions => format!(
                " {others} guess along with the user and don't know the word: at most one of them \
                 asks one yes-or-no question of her own per reply, which {name} answers. They may \
                 guess wrong things, but leave the word itself to the user."
            ),
            TalkKind::TruthOrDare => format!(
                " {others} play as well: anybody may ask anybody, everybody gets a turn, and the \
                 user is asked at least every other reply."
            ),
            TalkKind::Story => format!(
                " {others} tell it as well: each adds a part of her own in her own style, they build \
                 on each other's, and the user always gets the next one."
            ),
        }
    }

    fn new(kind: TalkKind) -> Self {
        let secret = SECRETS[crate::util::random_below(SECRETS.len() as u64) as usize];
        Self { kind, secret, asked: 0, finished: false }
    }

    /// The user said something: counts it, and notices the right answer.
    fn hear(&mut self, said: &str) {
        if self.kind == TalkKind::TwentyQuestions {
            self.asked += 1;
            self.finished = self.is_guessed(said) || self.asked >= QUESTIONS;
        }
    }

    fn is_guessed(&self, said: &str) -> bool {
        let plural = format!("{}s", self.secret);
        said.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| word == self.secret || word == plural)
    }

    /// The message didn't get through.
    pub fn unhear(&mut self) {
        self.asked = self.asked.saturating_sub(1);
        self.finished = false;
    }

    /// `said` is the user's last message.
    fn rules(&self, name: &str, said: &str) -> String {
        match self.kind {
            TalkKind::TwentyQuestions => {
                let Self { secret, asked, .. } = self;
                let now = if self.is_guessed(said) {
                    format!("The user just said the word: they win after {asked} questions. She reacts to that.")
                } else if self.finished {
                    "That was the last question and the user hasn't got it. She answers it, says the \
                     game is over and tells them the word."
                        .into()
                } else {
                    format!(
                        "They have asked {asked} of {QUESTIONS} questions. She answers a yes-or-no \
                         question with yes, no or \"sort of\", always truthfully, and now and then \
                         with a small hint. She never says, spells or changes the word."
                    )
                };
                format!("They are playing 20 Questions. {name} thought of: {secret}. {now}")
            }
            TalkKind::TruthOrDare => format!(
                "They are playing Truth or Dare, taking turns. {name} asks \"truth or dare?\" or \
                 answers when it is her turn, honestly and in character. Dares are harmless, legal, \
                 free and can be done at a desk right now; hers happen on the desktop. A user who \
                 doesn't want to may pass."
            ),
            TalkKind::Story => format!(
                "They are making up a story together, taking turns. {name} carries on from the \
                 user's last part with a few narrated sentences in her own style, leaves the \
                 story open at an interesting point and hands over. She never writes the user's \
                 part, and keeps names and events as they are."
            ),
        }
    }
}

/// What she says about a turn of a game: no model could keep up with those. `{}` is the name
/// of the opening.
fn remarks(character: Character, turn: Turn) -> [&'static str; 3] {
    match (character, turn) {
        (Character::Monika, Turn::Good) => [
            "\"Ahaha, that went rather well!\"",
            "\"I did plan that. Mostly.\"",
            "\"Every day, imagine a future where you saw that coming~\"",
        ],
        (Character::Monika, Turn::Bad) => [
            "\"Oh! You're better than I expected.\"",
            "\"Hmm. I'll have to think harder.\"",
            "\"And no, I won't change the code to undo that.\"",
        ],
        (Character::Yuri, Turn::Good) => [
            "\"Ah... that worked. I'm relieved.\"",
            "\"P-please don't hold that against me...\"",
            "\"I quite enjoy this kind of tension.\"",
        ],
        (Character::Yuri, Turn::Bad) => [
            "\"Oh... I didn't foresee that at all.\"",
            "\"T-that was beautifully done.\"",
            "\"I should have been more careful...\"",
        ],
        (Character::Natsuki, Turn::Good) => [
            "\"Ha! Did you see that?\"",
            "\"Too easy. Try harder, dummy!\"",
            "\"That's what you get for underestimating me!\"",
        ],
        (Character::Natsuki, Turn::Bad) => [
            "\"Hey! That was just luck!\"",
            "\"Ugh, I totally let you have that one.\"",
            "\"W-whatever! I'm only warming up!\"",
        ],
        (Character::Sayori, Turn::Good) => [
            "\"Ehehe, I did it!\"",
            "\"Wait, was that good? That was good, right?\"",
            "\"Yay! Do I get a cookie?\"",
        ],
        (Character::Sayori, Turn::Bad) => [
            "\"Ehhh? No fair!\"",
            "\"Uwaa, you're really good at this!\"",
            "\"I wasn't looking! ...Okay, I was.\"",
        ],
        (_, Turn::Quiet) => [""; 3],
        (Character::Monika, Turn::OffersDraw) => [
            "\"I think neither of us is getting anywhere. Draw?\"",
            "\"What do you say we share the point?\"",
            "\"Let's call it a draw. I like us being even~\"",
        ],
        (Character::Monika, Turn::TakesDraw) => [
            "\"Deal. A draw it is.\"",
            "\"Agreed. That was a good fight.\"",
            "\"Half a point each. I can live with that~\"",
        ],
        (Character::Monika, Turn::RefusesDraw) => [
            "\"Tempting, but no. I like my position.\"",
            "\"Not yet. Let's see where this goes.\"",
            "\"Ahaha, nice try. Keep playing!\"",
        ],
        (Character::Monika, Turn::GivesUp) => [
            "\"All right, I resign. Well played, really.\"",
            "\"There's nothing left for me here. You win.\"",
            "\"I know when I'm beaten. That was beautiful.\"",
        ],
        (Character::Monika, Turn::UserGaveUp) => [
            "\"You're resigning? Okay. You gave me a real game.\"",
            "\"No shame in it. Shall we look at where it turned?\"",
            "\"I'll take it. Next time will be closer~\"",
        ],
        (Character::Yuri, Turn::OffersDraw) => [
            "\"Would you... consider a draw?\"",
            "\"Perhaps we could leave it undecided. I'd like that.\"",
            "\"I believe this is balanced. A draw?\"",
        ],
        (Character::Yuri, Turn::TakesDraw) => [
            "\"Yes. That feels like the right ending.\"",
            "\"I accept, gladly.\"",
            "\"A draw... thank you for the game.\"",
        ],
        (Character::Yuri, Turn::RefusesDraw) => [
            "\"F-forgive me, I would like to play on.\"",
            "\"Not just yet... I see something here.\"",
            "\"I'm sorry. I'd rather find out how it ends.\"",
        ],
        (Character::Yuri, Turn::GivesUp) => [
            "\"I resign. You played wonderfully.\"",
            "\"There is no way out for me... I concede.\"",
            "\"I lay down my king. It was an honour.\"",
        ],
        (Character::Yuri, Turn::UserGaveUp) => [
            "\"Oh... are you sure? Then thank you for the game.\"",
            "\"You fought well. I mean that.\"",
            "\"I-I wasn't certain I could win it until now.\"",
        ],
        (Character::Natsuki, Turn::OffersDraw) => [
            "\"Ugh, fine. Truce?\"",
            "\"Draw? And don't you dare tell anyone I asked!\"",
            "\"This is going nowhere. Call it even?\"",
        ],
        (Character::Natsuki, Turn::TakesDraw) => [
            "\"Fine! But I would've won.\"",
            "\"Draw. You got lucky.\"",
            "\"Okay, okay. We're even. For now.\"",
        ],
        (Character::Natsuki, Turn::RefusesDraw) => [
            "\"A draw? No way! Fight me!\"",
            "\"Hah, scared? Keep playing!\"",
            "\"Nope. Somebody's losing today, and it's not me.\"",
        ],
        (Character::Natsuki, Turn::GivesUp) => [
            "\"Ugh! Fine! You win! Happy now?\"",
            "\"I quit! Your stupid pieces are everywhere!\"",
            "\"Okay, I give up. ...Good game, I guess.\"",
        ],
        (Character::Natsuki, Turn::UserGaveUp) => [
            "\"Ha! That's right, bow down!\"",
            "\"Giving up already? I was just getting started!\"",
            "\"I win! Obviously.\"",
        ],
        (Character::Sayori, Turn::OffersDraw) => [
            "\"Can we both win? Like, a draw?\"",
            "\"Let's be even! Then nobody's sad!\"",
            "\"My tummy says it's draw time. Deal?\"",
        ],
        (Character::Sayori, Turn::TakesDraw) => [
            "\"Yay! We both win!\"",
            "\"Deal! High five!\"",
            "\"A draw! That's like a hug, but chess!\"",
        ],
        (Character::Sayori, Turn::RefusesDraw) => [
            "\"Aww, but I'm having so much fun!\"",
            "\"Not yet! I have a plan! ...I think!\"",
            "\"Nuh-uh! I'm actually doing good for once!\"",
        ],
        (Character::Sayori, Turn::GivesUp) => [
            "\"Okay, you got me! You win!\"",
            "\"My king wants to go home now. You win!\"",
            "\"I give up! You're way too good!\"",
        ],
        (Character::Sayori, Turn::UserGaveUp) => [
            "\"Wait, I won?! Really?!\"",
            "\"Aww, don't be sad! You were super good!\"",
            "\"Ehehe, I won! Snacks are on me!\"",
        ],
        (Character::Monika, Turn::Thinking) => [
            "\"Hmm... give me a moment. This one is interesting.\"",
            "\"Let me think. No, I'm not reading your mind. I could, though~\"",
            "\"There's more going on here than it looks...\"",
        ],
        (Character::Monika, Turn::Noticed) => [
            "\"Oh? Are you sure about that one?\"",
            "\"I was hoping you'd go there.\"",
            "\"Mmm. I think you've left something open~\"",
        ],
        (Character::Monika, Turn::Caught) => [
            "\"Wait. I completely missed that.\"",
            "\"Oh... oh, that's clever.\"",
            "\"And here I thought I had everything under control.\"",
        ],
        (Character::Monika, Turn::Check) => [
            "\"Check~\"",
            "\"Check. Mind your king!\"",
            "\"Check. Don't take it personally, okay?\"",
        ],
        (Character::Monika, Turn::Fork) => [
            "\"Two at once. Which one do you want to keep?\"",
            "\"A fork! I love it when that works.\"",
            "\"You can't save them both. Sorry~\"",
        ],
        (Character::Monika, Turn::Opening(_)) => [
            "\"The {}! I've been reading up on this one.\"",
            "\"Ah, the {}. You know your openings!\"",
            "\"The {}. This is where it gets fun.\"",
        ],
        (Character::Monika, Turn::TookBack) => [
            "\"Go ahead, take it back. I won't tell anyone.\"",
            "\"Rewinding time? That's usually my thing.\"",
            "\"Okay, but only because it's you~\"",
        ],
        (Character::Yuri, Turn::Thinking) => [
            "\"Please, let me consider this for a moment...\"",
            "\"There are so many paths from here...\"",
            "\"F-forgive me, I want to get this right.\"",
        ],
        (Character::Yuri, Turn::Noticed) => [
            "\"Um... are you certain that was wise?\"",
            "\"Oh. I believe I see something...\"",
            "\"I almost feel bad about this...\"",
        ],
        (Character::Yuri, Turn::Caught) => [
            "\"I... I didn't see that. How careless of me.\"",
            "\"Oh! That was hidden so well...\"",
            "\"My heart is racing. You saw further than I did.\"",
        ],
        (Character::Yuri, Turn::Check) => [
            "\"C-check.\"",
            "\"Check. I hope that isn't too forward...\"",
            "\"Your king is in check.\"",
        ],
        (Character::Yuri, Turn::Fork) => [
            "\"Both of them, with a single piece... it's rather elegant.\"",
            "\"I'm afraid you have to choose.\"",
            "\"Two threats at once. Like a good plot twist.\"",
        ],
        (Character::Yuri, Turn::Opening(_)) => [
            "\"The {}... there is such depth to it.\"",
            "\"Ah, the {}. I once read a whole book about it.\"",
            "\"The {}. It suits a quiet afternoon.\"",
        ],
        (Character::Yuri, Turn::TookBack) => [
            "\"Of course. Everyone deserves a second thought.\"",
            "\"I don't mind at all. Take your time.\"",
            "\"Please, go ahead. I would want the same.\"",
        ],
        (Character::Natsuki, Turn::Thinking) => [
            "\"Shut up, I'm thinking!\"",
            "\"Hold on. Don't rush me!\"",
            "\"Ugh, why is this so annoying...\"",
        ],
        (Character::Natsuki, Turn::Noticed) => [
            "\"Pfft. Really? That's your move?\"",
            "\"Oh, you're gonna regret that one.\"",
            "\"Did you even look at the board?\"",
        ],
        (Character::Natsuki, Turn::Caught) => [
            "\"Wha- hey! Where did that come from?!\"",
            "\"I saw that! I just... forgot about it!\"",
            "\"No no no, wait!\"",
        ],
        (Character::Natsuki, Turn::Check) => [
            "\"Check! Run, little king!\"",
            "\"Check! What now, huh?\"",
            "\"Ha, check!\"",
        ],
        (Character::Natsuki, Turn::Fork) => [
            "\"Two for one! Beat that!\"",
            "\"Bam! Pick which one you wanna lose.\"",
            "\"Hehe, you walked right into it!\"",
        ],
        (Character::Natsuki, Turn::Opening(_)) => [
            "\"The {}. Yeah, I know what it's called. Surprised?\"",
            "\"Hah, the {}! I've got this.\"",
            "\"The {}? Fine by me!\"",
        ],
        (Character::Natsuki, Turn::TookBack) => [
            "\"Seriously? Fine. But you owe me a cupcake.\"",
            "\"Taking it back? Baby.\"",
            "\"Just this once! ...Okay, whatever.\"",
        ],
        (Character::Sayori, Turn::Thinking) => [
            "\"Ummm... which one was the horsey again?\"",
            "\"Hmmmm... my brain is getting hungry.\"",
            "\"Wait wait, I almost have it!\"",
        ],
        (Character::Sayori, Turn::Noticed) => [
            "\"Ooh, is that for me?\"",
            "\"Hey, you left that all alone!\"",
            "\"Wait, can I... I think I can!\"",
        ],
        (Character::Sayori, Turn::Caught) => [
            "\"Oh nooo, I forgot about that one!\"",
            "\"Ehh? When did that get there?\"",
            "\"Oopsie...\"",
        ],
        (Character::Sayori, Turn::Check) => [
            "\"Check! I said it! I got to say it!\"",
            "\"Check! Hi, Mister King!\"",
            "\"Ehehe, check!\"",
        ],
        (Character::Sayori, Turn::Fork) => [
            "\"Whoa, I'm bugging two of them at once!\"",
            "\"Look, look! It can get both!\"",
            "\"I totally meant to do that! Maybe!\"",
        ],
        (Character::Sayori, Turn::Opening(_)) => [
            "\"Hey, this is the {}! Monika taught me!\"",
            "\"The {}! ...Did I say it right?\"",
            "\"I know this one! It's the {}!\"",
        ],
        (Character::Sayori, Turn::TookBack) => [
            "\"Sure! I do that all the time!\"",
            "\"It's okay, no harm done!\"",
            "\"Yay, do-overs for everyone!\"",
        ],
    }
}

/// What she says before another game of chess, knowing how the others went.
fn rematch(character: Character, rivalry: &Rivalry) -> String {
    let Rivalry { user, her, draws, habits, .. } = rivalry;
    let line = match (character, user.cmp(her)) {
        (Character::Monika, Less) => "Another one? I'm ahead, so no pressure~",
        (Character::Monika, Greater) => "You're ahead of me. I've been thinking about that.",
        (Character::Monika, Equal) => "We're even. Let's settle it!",
        (Character::Yuri, Less) => "I'm ahead, somehow... Please don't go easy on me.",
        (Character::Yuri, Greater) => "You are ahead. I have thought about our last games a great deal.",
        (Character::Yuri, Equal) => "We are perfectly balanced. I almost don't want to change that.",
        (Character::Natsuki, Less) => "Back for more? I'm winning, just so you know!",
        (Character::Natsuki, Greater) => "You're only ahead because I let you. Not today!",
        (Character::Natsuki, Equal) => "A tie? No way it stays like that.",
        (Character::Sayori, Less) => "Wait, I'm winning?! Don't tell me how!",
        (Character::Sayori, Greater) => "You always win... but today's my day, I can feel it!",
        (Character::Sayori, Equal) => "We're the same! That's so us.",
    };
    let score = format!("You {user}, {} {her}", character.name());
    let drawn = if *draws > 0 { format!(", {draws} drawn") } else { String::new() };
    let lost = habits.iter().find_map(|(slip, _)| slip.strip_prefix("left a ")?.split(' ').next());
    let hint = lost.map_or(String::new(), |piece| format!(" And watch your {piece}s this time."));
    format!("({score}{drawn}.) \"{line}{hint}\"")
}

/// The face that goes with it.
fn face(character: Character, turn: Turn) -> &'static str {
    // Pleased, taken aback, thinking, curious, and at ease.
    let [pleased, struck, pensive, curious, calm] = match character {
        Character::Monika => ["joyful", "nervous_laugh", "serious", "neutral_raised", "smile"],
        Character::Yuri => ["warm_smile", "nervous", "serious", "ooh", "soft_smile"],
        Character::Natsuki => ["smartass", "flustered_open", "annoyed", "cool_smile_open", "smile"],
        Character::Sayori => ["joyful", "surprised", "hesitant", "amazed_ooh", "smile"],
    };
    match turn {
        Turn::Good | Turn::Check | Turn::Fork | Turn::UserGaveUp => pleased,
        Turn::Bad | Turn::Caught | Turn::GivesUp => struck,
        Turn::Thinking | Turn::RefusesDraw => pensive,
        Turn::Noticed | Turn::TookBack | Turn::OffersDraw => curious,
        Turn::Opening(_) | Turn::Quiet | Turn::TakesDraw => calm,
    }
}

impl ActiveGame {
    /// The one who did something last, or the only one who plays.
    pub fn who(&self) -> Option<Character> {
        self.board.who().or(match self.players[..] {
            // A poem and the piano are for everybody who is there.
            [only] if ![Game::Poem, Game::Piano].contains(&self.game) => Some(only),
            _ => None,
        })
    }

    pub fn is_championship_over(&self) -> bool {
        self.verdict.as_ref().is_some_and(|verdict| verdict.over)
    }

    pub fn is_watched(&self) -> bool {
        self.game == Game::Chess && self.players.len() == 2
    }

    pub fn is_championship(&self) -> bool {
        self.championship
    }
}

impl Controller {
    pub fn board(&self) -> Option<&dyn Board> {
        self.game.as_ref().map(|game| game.board.as_ref())
    }

    /// In a game, the one who did something last.
    fn player(&self) -> &Look {
        let who = self.game.as_ref().and_then(ActiveGame::who);
        self.guests.iter().find(|look| Some(look.character) == who).unwrap_or(&self.look)
    }

    /// The game's board, or the scoreboard in its place.
    pub fn board_shapes(&self) -> Vec<Shape> {
        match &self.game {
            Some(game) if game.scores => {
                self.services.keepsakes.championship().shapes(self.config.display_user_name())
            }
            Some(game) => game.board.shapes(),
            None => Vec::new(),
        }
    }

    pub fn board_spots(&self) -> Vec<(Rect, usize)> {
        self.game.as_ref().filter(|game| !game.scores).map_or(Vec::new(), |game| game.board.spots())
    }

    pub(super) fn shows_scores(&self) -> bool {
        self.game.as_ref().is_some_and(|game| game.scores)
    }

    pub(super) fn toggle_scores(&mut self) {
        if let Some(game) = &mut self.game {
            game.scores = !game.scores;
        }
    }

    /// Who is to be seen, from left to right. Next to a game there is only room for one of two,
    /// unless they play each other.
    fn lineup(&self) -> Vec<&Look> {
        let mut people: Vec<&Look> = self.guests.iter().collect();
        people.insert(people.len() / 2, &self.look);
        match self.seat() {
            Seat::Hidden => Vec::new(),
            Seat::Aside if people.len() < 3 && !self.is_watching() => vec![self.player()],
            _ => people,
        }
    }

    /// Two of them play chess, without the user.
    fn is_watching(&self) -> bool {
        self.game.as_ref().is_some_and(ActiveGame::is_watched)
    }

    /// Where everybody in the [`lineup`](Self::lineup) belongs, and the room that takes.
    fn seating(&self) -> (Vec<(Character, f32)>, f32) {
        let people = self.lineup();
        let around_game = self.seat() == Seat::Aside;
        let room = layout::room(people.len(), around_game);
        let reach = self.stage.reach(room);
        let places = if around_game {
            layout::places_around_game(people.len(), reach)
        } else {
            layout::places(people.len(), reach)
        };
        (people.iter().map(|look| look.character).zip(places).collect(), room)
    }

    /// Everybody on screen and how far from the middle she is at the moment.
    pub fn people(&self) -> Vec<(&Look, f32)> {
        let place = |(look, (character, place))| {
            let now = self.spots.iter().find(|(who, _)| *who == character);
            (look, now.map_or(place, |(_, x)| *x))
        };
        self.lineup().into_iter().zip(self.seating().0).map(place).collect()
    }

    /// Everybody walks to her place, in a window that is wide enough for it.
    pub(super) fn tick_seating(&mut self, dt: f32) {
        let (seating, room) = self.seating();
        let pace = std::mem::take(&mut self.pace);
        let spots: Vec<_> = seating
            .iter()
            .map(|&(who, to)| {
                let from = self.spots.iter().find(|(c, _)| *c == who).map_or(to, |(_, x)| *x);
                if !self.config.animations || !super::life::is_smooth(who) {
                    return (who, ease(from, to, 0.002, dt));
                }
                let speed = pace.iter().find(|(c, _)| *c == who).map_or(0.0, |(_, by)| *by);
                let (at, speed) = glide(from, to, speed, dt);
                if (at - to).abs() <= 0.0005 && speed.abs() < 0.02 {
                    return (who, to);
                }
                self.pace.push((who, speed));
                (who, at)
            })
            .collect();
        self.taking_seats = spots != seating;
        self.spots = spots;
        if room > self.stage.room() || !self.taking_seats {
            self.stage.make_room(room);
        }
        self.stage.tick(dt);
    }

    /// Where she stands at the moment.
    fn seat(&self) -> Seat {
        self.board().map_or(Seat::Middle, Board::seat)
    }

    pub fn is_studying(&self) -> bool {
        self.study.is_some()
    }

    /// A game or studying has taken the conversation's place.
    pub(super) fn is_occupied(&self) -> bool {
        self.game.is_some() || self.study.is_some()
    }

    /// Everybody in the conversation, her first.
    fn everyone(&self) -> Vec<Character> {
        std::iter::once(self.config.character).chain(self.config.group.iter().copied()).collect()
    }

    /// Opens a menu of things to do.
    pub(super) fn open_activities(&mut self, menu: Activities) {
        if !self.can_start_turn() {
            return;
        }
        let (prompt, options) = match menu {
            Activities::Games => (
                "What should we play?",
                vec![
                    "Chess", "Pong", "Hangman", "NOU", "Piano", "20 Questions", "Truth or Dare",
                    "Make up a story",
                ],
            ),
            Activities::Poem => {
                ("How do you want to write your poem?", vec!["Pick words", "Write it myself"])
            }
            Activities::Study => (
                "How long do you want to study? She stays quiet until your break.",
                vec!["25 minutes", "50 minutes"],
            ),
            Activities::Chess => {
                ("Chess it is. And how?", vec![PLAY, CHAMPIONSHIP, WATCH])
            }
            Activities::Watch(white) => {
                let free = Character::ALL.iter().filter(|who| Some(**who) != white);
                let prompt = if white.is_none() { "Who plays white?" } else { "And who plays black?" };
                (prompt, free.map(|who| who.name()).collect())
            }
            Activities::Players(game) => {
                let mut options: Vec<&str> = self.everyone().iter().map(|who| who.name()).collect();
                if game.is_for_all() {
                    options.insert(0, EVERYONE);
                }
                ("Who do you want to play with?", options)
            }
            Activities::Off => {
                ("What are you off to?", ERRANDS.iter().map(|(label, _)| *label).collect())
            }
            Activities::Scenes => {
                let mut scenes = vec!["Club meeting", "Poem sharing", "Movie night"];
                let here = self.everyone();
                if here.contains(&Character::Yuri) && here.contains(&Character::Natsuki) {
                    scenes.push("Yuri and Natsuki argue");
                }
                ("What should happen?", scenes)
            }
        };
        // Coming from another of these menus, that is already known.
        let further = matches!(menu, Activities::Players(_) | Activities::Chess | Activities::Watch(_));
        if self.phase != Phase::AwaitingChoice || !further {
            self.interrupted_line = self.phase == Phase::Talking;
        }
        self.input_mode_switchable = false;
        self.phase = Phase::AwaitingChoice;
        let options = options.into_iter().chain([NEVER_MIND]).map(String::from).collect();
        self.open_choice(ChoicePurpose::Activity(menu), options, prompt.into(), true);
    }

    pub(super) fn pick_activity(&mut self, menu: Activities, picked: &str) {
        match (menu, picked) {
            (Activities::Games, "Chess") => self.open_activities(Activities::Chess),
            (Activities::Chess, PLAY) => self.pick_players(Game::Chess),
            (Activities::Chess, CHAMPIONSHIP) => self.play_championship(),
            (Activities::Chess, WATCH) => self.open_activities(Activities::Watch(None)),
            (Activities::Watch(white), name) if name != NEVER_MIND => {
                let picked = Character::ALL.into_iter().find(|who| who.name() == name);
                match (white, picked) {
                    (None, Some(_)) => self.open_activities(Activities::Watch(picked)),
                    (Some(white), Some(black)) => self.start_game(Game::Chess, vec![white, black]),
                    _ => self.resume_last_line(),
                }
            }
            (Activities::Games, "Pong") => self.pick_players(Game::Pong),
            (Activities::Games, "Hangman") => self.pick_players(Game::Hangman),
            (Activities::Games, "NOU") => self.pick_players(Game::Nou),
            (Activities::Games, "Piano") => self.start_game(Game::Piano, vec![self.config.character]),
            (Activities::Players(game), EVERYONE) => self.start_game(game, self.everyone()),
            (Activities::Players(game), name) if name != NEVER_MIND => {
                let players = self.everyone().into_iter().filter(|who| who.name() == name).collect();
                self.start_game(game, players);
            }
            (Activities::Games, "20 Questions") => self.start_talk_game(TalkKind::TwentyQuestions),
            (Activities::Games, "Truth or Dare") => self.start_talk_game(TalkKind::TruthOrDare),
            (Activities::Games, "Make up a story") => self.start_talk_game(TalkKind::Story),
            (Activities::Poem, "Pick words") => self.start_game(Game::Poem, vec![self.config.character]),
            (Activities::Poem, "Write it myself") => {
                let draft = self.poem_draft.clone();
                self.begin_text_input_with(InputField::Poem, &draft);
            }
            (Activities::Study, "25 minutes") => self.start_study(25),
            (Activities::Study, "50 minutes") => self.start_study(50),
            (Activities::Off, errand) if errand != NEVER_MIND => self.go_off(errand),
            (Activities::Scenes, scene) if scene != NEVER_MIND => self.start_scene(scene),
            _ => self.resume_last_line(),
        }
    }

    // ---- board games ---------------------------------------------------------------------

    /// In a group the user chooses whom to play with.
    fn pick_players(&mut self, game: Game) {
        if self.config.group.is_empty() {
            self.start_game(game, vec![self.config.character]);
        } else {
            self.open_activities(Activities::Players(game));
        }
    }

    fn start_game(&mut self, game: Game, players: Vec<Character>) {
        if players.is_empty() {
            return self.resume_last_line();
        }
        let rivalry = self.services.keepsakes.rivalry(players[0]).filter(|_| game == Game::Chess && players.len() == 1);
        let remark = rivalry.map_or(String::new(), |r| rematch(players[0], &r));
        self.set_up(game, game.start(&players), players, remark, false);
    }

    /// The next game of the championship: the opponent comes over if she isn't there.
    fn play_championship(&mut self) {
        self.services.keepsakes.play_championship(Championship::begin);
        let championship = self.services.keepsakes.championship();
        let (board, opponent) = (Box::new(Chess::of(championship)), championship.opponent());
        let remark = championship.announce();
        self.set_up(Game::Chess, board, vec![opponent], remark, true);
    }

    fn set_up(
        &mut self,
        game: Game,
        board: Box<dyn Board>,
        players: Vec<Character>,
        remark: String,
        championship: bool,
    ) {
        self.phase = Phase::Idle;
        self.dialogue.set_speed(50.0);
        let paused_music = game == Game::Piano && self.is_music_playing();
        if paused_music {
            self.services.music.pause();
        }
        let (expression, guests) = match self.game.take() {
            Some(before) => (before.expression, before.guests),
            None => (self.look.expression.clone(), self.guests.clone()),
        };
        self.guests.clone_from(&guests);
        self.dismiss_visitors(); // They would only stand there.
        self.look.expression.clone_from(&expression);
        let missing = |who: &&Character| {
            **who != self.look.character && self.guests.iter().all(|look| look.character != **who)
        };
        let newcomers: Vec<Look> = players.iter().filter(missing).map(|who| self.dressed(*who)).collect();
        self.guests.extend(newcomers);
        self.game = Some(ActiveGame {
            game,
            board,
            players,
            championship,
            verdict: None,
            scores: false,
            remark,
            record: None,
            expression,
            guests,
            paused_music,
            reciting: false,
        });
        self.after_move();
    }

    pub(super) fn restart_game(&mut self) {
        match &self.game {
            Some(active) if active.championship => self.play_championship(),
            Some(active) => {
                let mut players = active.players.clone();
                if active.is_watched() {
                    players.reverse(); // The other one gets white.
                }
                self.start_game(active.game, players);
            }
            None => {}
        }
    }

    /// The user is done with the game: she talks about one that was played to the end.
    fn leave_game(&mut self) {
        let Some(mut active) = self.game.take() else { return };
        active.board.recording_ended();
        self.close_piano(active.paused_music);
        self.look.expression = std::mem::take(&mut active.expression);
        self.guests = std::mem::take(&mut active.guests);
        let Some(result) = active.board.result() else {
            self.resume_last_line();
            if active.championship {
                self.show_message("The game is adjourned. The championship goes on from here next time.");
            }
            return;
        };
        let user = self.config.display_user_name();
        let host = self.config.character.name();
        let name = active.players[0].name();
        let here = self.everyone();
        // Those who only watched: everybody else, if there is a group.
        let watched: Vec<Character> = here.iter().copied().filter(|who| !active.players.contains(who)).collect();
        let others = if self.config.group.is_empty() { String::new() } else { prompts::names(&watched) };
        let mut text = match active.game {
            Game::Poem => self.poem_action(&result),
            Game::Piano => format!(
                "{user} and {name} were at a piano on the desktop: {}. She talks about that: how \
                 {user}'s playing sounded to her, if they played, and what a piece she played \
                 herself means to her.",
                result.replace("the user", user)
            ),
            _ if active.is_watched() => format!(
                "{} have just finished a game of chess while {user} watched: {result}. Whoever is \
                 there reacts to how it went, in character and to each other. {user} didn't play.",
                prompts::names(&active.players)
            ),
            game if active.players.len() > 1 => format!(
                "{user}, {} have just finished a game of {}: {}. They react to how it went, in \
                 character and to each other.",
                prompts::names(&active.players),
                game.name(),
                result.replace("the user", user)
            ),
            game => {
                let rivalry = self.services.keepsakes.rivalry(active.players[0]);
                let rivalry = rivalry.filter(|_| game == Game::Chess);
                format!(
                    "{user} and {name} have just finished a game of {}: {}. {} {host} reacts to how \
                     it went, in character.",
                    game.name(),
                    result.replace("the user", user),
                    rivalry.map_or(String::new(), |r| r.describe(user, name))
                )
            }
        };
        if let Some(verdict) = active.verdict {
            text.push_str(&format!(
                " It was a game of the club's chess championship, played in matches like those of \
                 Fischer and Spassky in 1972: Sayori, Natsuki and Yuri are the candidates, and the \
                 title is Monika's or {user}'s. The board said to {user}, their points first: \"{}\"",
                verdict.text
            ));
        }
        if !others.is_empty() && active.game != Game::Poem {
            text.push_str(&format!(" {others} watched and have something to say about it as well."));
        }
        let brief = active.game != Game::Poem;
        self.begin_think(Interaction::Activity { text, brief });
    }

    /// The poem of picked `words`: everybody present reads it and has words of her own taste.
    fn poem_action(&self, words: &str) -> String {
        let user = self.config.display_user_name();
        let here = self.everyone();
        let mut text = format!(
            "{user} wrote a poem for the club, as in the poem game, around these words: {words}."
        );
        for girl in &here {
            let hers: Vec<&str> =
                words.split(", ").filter(|word| words::taste(word) == Some(*girl)).collect();
            text.push_str(&match hers.as_slice() {
                [] => format!(" None of them are to {girl}'s taste."),
                hers => format!(" {girl} likes: {}.", hers.join(", ")),
            });
        }
        text.push_str(&crate::ai::read_poem(&here));
        text
    }

    /// The user wrote a poem of their own, or thought better of it.
    pub(super) fn finish_poem(&mut self, submitted: bool, poem: String) {
        self.poem_draft = poem;
        let poem = self.poem_draft.trim();
        if !submitted || poem.is_empty() {
            self.resume_last_line();
            return;
        }
        let user = self.config.display_user_name();
        let reading = crate::ai::read_poem(&self.everyone());
        let text = format!("{user} wrote this poem and shows it (/ is a new line): \"{poem}\"{reading}");
        self.begin_think(Interaction::Activity { text, brief: false });
    }

    /// The "Stop" button of whatever is going on.
    pub(super) fn stop_activity(&mut self) {
        if self.game.is_some() {
            self.leave_game();
        } else if self.study.is_some() {
            self.stop_study();
        } else {
            self.talk_game = None;
        }
    }

    pub(super) fn take_back(&mut self) {
        if let Some(active) = &mut self.game {
            active.board.take_back();
            self.after_move();
        }
    }

    /// The user offers a draw, or takes hers.
    pub(super) fn draw(&mut self) {
        if let Some(active) = &mut self.game {
            active.board.draw();
            self.after_move();
        }
    }

    pub(super) fn decline_draw(&mut self) {
        if let Some(active) = &mut self.game {
            active.board.decline_draw();
            self.after_move();
        }
    }

    pub(super) fn resign(&mut self) {
        if let Some(active) = &mut self.game {
            active.board.resign();
            self.after_move();
        }
    }

    pub(super) fn has_record(&self) -> bool {
        self.game.as_ref().is_some_and(|active| active.record.is_some())
    }

    /// Copies the game, to paste it on a chess site, and shows its file.
    pub(super) fn show_record(&mut self) {
        if let Some(record) = self.game.as_ref().and_then(|active| active.record.as_ref()) {
            crate::services::set_clipboard_text(&record.text);
            self.commands.push(ShellCommand::ShowGames);
        }
    }

    /// Only Monika plays the piano.
    pub(super) fn can_perform(&self) -> bool {
        self.config.character == Character::Monika
            && self.game.as_ref().is_some_and(|active| active.game == Game::Piano)
    }

    pub(super) fn perform(&mut self) {
        self.services.music.stop_performing();
        if let Some(active) = &mut self.game {
            active.board.perform(None);
            self.after_move();
        }
    }

    pub(super) fn has_her_song(&self) -> bool {
        self.services.music.has(HER_SONG)
    }

    /// Her song from the game, as she plays it there.
    pub(super) fn perform_her_song(&mut self) {
        if let Some(active) = &mut self.game
            && self.services.music.perform(HER_SONG)
        {
            active.board.perform(Some("Your Reality"));
            active.reciting = true;
            self.after_move();
        }
    }

    pub(super) fn tick_recital(&mut self) {
        if let Some(active) = &mut self.game
            && active.reciting
            && !self.services.music.is_performing()
        {
            active.reciting = false;
            active.board.recording_ended();
            self.after_move();
        }
    }

    /// The piano falls silent and the background music comes back.
    pub(super) fn close_piano(&mut self, paused_music: bool) {
        self.services.music.stop_performing();
        if paused_music {
            self.services.music.play();
        }
    }

    pub fn click_board(&mut self, spot: usize) {
        if self.popup.is_none()
            && let Some(active) = &mut self.game
        {
            active.board.click(spot);
            self.after_move();
        }
    }

    /// Where the pointer has to stay for now, if anywhere.
    pub fn holds_pointer(&self) -> Option<Rect> {
        let free = self.popup.is_some() || !self.window_visible;
        self.board().filter(|_| !free)?.holds_pointer()
    }

    pub fn pause_board(&mut self) {
        if self.holds_pointer().is_some()
            && let Some(active) = &mut self.game
        {
            active.board.pause();
            self.after_move();
        }
    }

    pub fn type_in_game(&mut self, text: &str) {
        if self.popup.is_none()
            && let Some(active) = &mut self.game
        {
            text.chars().for_each(|c| active.board.key(c));
            self.after_move();
        }
    }

    pub(super) fn tick_game(&mut self, dt: f32) {
        if let Some(active) = &mut self.game {
            active.board.tick(dt, self.pointer);
            self.after_move();
        }
    }

    /// Passes on whatever the board has to show or play.
    fn after_move(&mut self) {
        let character = self.config.character;
        let Some(active) = &mut self.game else { return };
        self.commands.extend(active.board.take_notes().into_iter().map(ShellCommand::Note));
        let record = active.board.take_record(self.config.display_user_name());
        if let Some(record) = record {
            active.record = Some(record.clone());
            self.commands.push(ShellCommand::SaveGame(record));
            let outcome = active.board.outcome();
            if active.championship {
                let game = active.board.adjourned();
                let user_won = outcome.as_ref().map(|outcome| outcome.user_won);
                active.verdict = self.services.keepsakes.play_championship(|championship| match user_won {
                    Some(user_won) => Some(championship.finish(user_won)),
                    None => {
                        championship.adjourned = game;
                        None
                    }
                });
            }
            if let Some(outcome) = outcome {
                self.services.keepsakes.add_match(active.players[0], outcome);
            }
        }
        if let Some(turn) = active.board.take_turn() {
            // Every letter of hangman would be too much.
            if active.game != Game::Hangman || crate::util::random_below(3) == 0 {
                let choice = crate::util::random_below(3) as usize;
                let name = if let Turn::Opening(name) = turn { name } else { "" };
                let who = active.who().unwrap_or(character);
                active.remark = remarks(who, turn)[choice].replace("{}", name);
                let alone = self.config.group.is_empty() && active.players == [character];
                if !alone && !active.remark.is_empty() {
                    active.remark.insert_str(0, &format!("{who}: "));
                }
                let look = self.guests.iter_mut().find(|look| look.character == who);
                look.unwrap_or(&mut self.look).expression =
                    who.profile().expression_code(face(who, turn)).into();
            }
        }
        // In a group the next one's turn ends the last one's remark.
        if let Some(who) = active.board.who().filter(|_| !self.config.group.is_empty())
            && !active.remark.starts_with(who.name())
        {
            active.remark.clear();
        }
        let standing = active.verdict.as_ref().map_or(String::new(), |verdict| format!(" {}", verdict.text));
        let text = format!("{}{standing}\n{}", active.board.status(), active.remark);
        self.dialogue.say_immediately(text.trim_end());
        // Reading starts when the last sticker has landed.
        if active.game == Game::Poem && !active.board.is_moving() && active.board.result().is_some()
        {
            self.leave_game();
        }
    }

    // ---- games by talking ----------------------------------------------------------------

    fn start_talk_game(&mut self, kind: TalkKind) {
        self.talk_game = Some(TalkGame::new(kind));
        let user = self.config.display_user_name();
        let name = self.config.character.name();
        let mut text = match kind {
            TalkKind::TwentyQuestions => format!(
                "{user} wants to play 20 Questions. {name} has thought of something and asks for \
                 the first question."
            ),
            TalkKind::TruthOrDare => {
                format!("{user} wants to play Truth or Dare. {name} asks them first.")
            }
            TalkKind::Story => format!(
                "{user} wants to make up a story together. {name} begins it with a few sentences \
                 and hands over."
            ),
        };
        if !self.config.group.is_empty() {
            text.push_str(&format!(" {} join in.", prompts::names(&self.config.group)));
        }
        self.begin_think(Interaction::Activity { text, brief: true });
    }

    /// The rules that go with `interaction` while such a game is on.
    pub(super) fn talk_rules(&mut self, interaction: &Interaction) -> String {
        let name = self.config.character.name();
        let Some(game) = &mut self.talk_game else {
            return String::new();
        };
        let mut rules = match interaction {
            Interaction::CustomMessage(said) | Interaction::ChoiceMade { text: said, .. } => {
                game.hear(said);
                game.rules(name, said)
            }
            _ => game.rules(name, ""),
        };
        if !self.config.group.is_empty() {
            rules.push_str(&game.group_rules(name, &prompts::names(&self.config.group)));
        }
        rules
    }

    // ---- scenes --------------------------------------------------------------------------

    /// The "Scenes" button on the group's page.
    pub(super) fn open_scenes(&mut self) {
        if self.back_to_talking() {
            self.open_activities(Activities::Scenes);
        } else {
            self.show_message("Let her finish first, then try again.");
        }
    }

    fn start_scene(&mut self, scene: &str) {
        let user = self.config.display_user_name();
        let here = self.everyone();
        let names = prompts::names(&here);
        let what = match scene {
            "Club meeting" => {
                "hold a meeting of the Literature Club on the desktop. There is something to decide \
                 or plan, not everyone agrees, and it wanders off the subject"
            }
            "Poem sharing" => {
                "share poems. Two of them each show a short new poem in their own style (a verse is \
                 one narration saying of at most 3 short lines) and the others say what they think"
            }
            "Movie night" => {
                "have a movie night on the desktop. They argue about what to watch, settle on \
                 something and comment on it as it goes"
            }
            _ => {
                "are together when Yuri and Natsuki start to argue about something small that means \
                 a lot to them. It gets heated but not cruel, the others get drawn in, and in the \
                 end there is a grudging peace"
            }
        };
        let text = format!(
            "{names} {what}. It is a whole scene of 15 to 25 interactions. {user} is there with them: \
             they turn to {user} at least once, and it ends open, so that {user} can join in."
        );
        self.begin_think(Interaction::Activity { text, brief: false });
    }

    // ---- being away --------------------------------------------------------------------

    /// The user says where they are off to: she says goodbye and keeps quiet until they are back.
    fn go_off(&mut self, errand: &str) {
        let Some((_, what)) = ERRANDS.iter().find(|(label, _)| *label == errand) else { return };
        let since = chrono::Local::now().naive_local();
        self.services.keepsakes.set_away(Some(Away { what: what.to_string(), since }));
        let user = self.config.display_user_name();
        let name = self.config.character.name();
        let text = format!(
            "{user} is off {what} and says goodbye for now. {name} sees them off in a line or two that \
             suit it and the time of day. She is fine with it: she doesn't hold them back, make them \
             feel guilty or start a new subject."
        );
        self.begin_think(Interaction::Activity { text, brief: true });
    }

    // ---- studying ------------------------------------------------------------------------

    fn start_study(&mut self, minutes: u64) {
        self.phase = Phase::Idle;
        self.dialogue.set_speed(50.0);
        self.study =
            Some(Study { ends_at: Instant::now() + Duration::from_secs(minutes * 60), minutes });
        self.tick_study();
    }

    #[cfg(test)]
    pub(super) fn end_study_now(&mut self) {
        self.study.as_mut().unwrap().ends_at = Instant::now();
    }

    fn stop_study(&mut self) {
        self.study = None;
        self.resume_last_line();
    }

    pub(super) fn tick_study(&mut self) {
        let Some(study) = &self.study else { return };
        let left = study.ends_at.saturating_duration_since(Instant::now()).as_secs_f32().ceil();
        let (name, left) = (self.config.character.name(), left as u64);
        if left > 0 {
            let text = format!(
                "Study time: {}:{:02} left.\n{name} keeps quiet until your break.",
                left / 60,
                left % 60
            );
            self.dialogue.say_immediately(&text);
            return;
        }
        let user = self.config.display_user_name();
        let text = format!(
            "{user} has just studied for {} minutes while {name} kept quiet beside them. Now it is \
             time for a short break: she tells them so, is glad for them and asks how it went.",
            study.minutes
        );
        self.study = None;
        if !self.window_visible {
            self.commands.push(ShellCommand::ShowWindow);
        }
        self.begin_think(Interaction::Activity { text, brief: true });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_face_exists() {
        for girl in [Character::Monika, Character::Yuri, Character::Natsuki, Character::Sayori] {
            for turn in [Turn::Good, Turn::Bad, Turn::Thinking, Turn::Noticed, Turn::Quiet] {
                assert!(girl.profile().expression_names().contains(&face(girl, turn)), "{girl} {turn:?}");
            }
            assert!(remarks(girl, Turn::Opening("")).iter().all(|remark| remark.contains("{}")));
        }
    }

    #[test]
    fn twenty_questions_keeps_count() {
        let mut game = TalkGame::new(TalkKind::TwentyQuestions);
        game.secret = "cat";
        game.hear("Is it a category of things?");
        assert!(!game.finished && game.rules("Yuri", "").contains("asked 1 of 20"));
        game.unhear();
        assert_eq!(game.asked, 0);
        game.hear("Is it a CAT?");
        assert!(game.finished && game.rules("Yuri", "Is it a CAT?").contains("they win after 1"));

        let mut lost = TalkGame::new(TalkKind::TwentyQuestions);
        (0..QUESTIONS).for_each(|_| lost.hear("Hm?"));
        assert!(lost.finished && lost.rules("Yuri", "Hm?").contains("tells them the word"));
        assert!(SECRETS.iter().all(|s| !s.contains(' ')));
    }
}
