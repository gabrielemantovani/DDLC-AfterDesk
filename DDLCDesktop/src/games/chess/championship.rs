//! The club's championship, a small one of the kind Fischer played in 1971 and 1972: first the
//! matches of the candidates, then one for the title, in which a tie is enough for the champion.
//! Colours change after every game, and a game that is left is adjourned.

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

use super::super::{PANEL, Shape, fill, ink, panel, rect, text};
use crate::character::Character;

/// Whom the user has to beat. The last one holds the title at first.
const ROAD: [Character; 4] = [Character::Sayori, Character::Natsuki, Character::Yuri, Character::Monika];
/// In half points: what wins a candidates' match (if it is more than the other has), what the
/// challenger needs for the title, and what the champion needs to keep it.
const TO_WIN: u32 = 3;
const TO_TAKE: u32 = 5;
const TO_KEEP: u32 = 4;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Championship {
    /// The user holds the title, and defends it.
    pub champion: bool,
    /// How often they have won a match for it.
    pub titles: u32,
    /// How many of the candidates they have beaten.
    round: usize,
    /// Half points in this match.
    user: u32,
    her: u32,
    /// When the unfinished game began, and its moves.
    pub adjourned: Option<(DateTime<Local>, String)>,
    /// Every game: which match it belonged to, and the user's half points in it.
    games: Vec<(usize, u32)>,
    /// They are of a championship that has ended, kept to be looked at until the next one.
    over: bool,
}

/// How a match stands after a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    /// For the user to read.
    pub text: String,
    /// The championship has ended for them, one way or the other.
    pub over: bool,
}

/// "2½"
fn points(halves: u32) -> String {
    match (halves / 2, halves % 2) {
        (0, 1) => "½".into(),
        (whole, 0) => whole.to_string(),
        (whole, _) => format!("{whole}½"),
    }
}

impl Championship {
    fn is_final(&self) -> bool {
        self.champion || self.round >= ROAD.len() - 1
    }

    /// Before a game: makes room for a new championship if the last one is over.
    pub fn begin(&mut self) {
        if std::mem::take(&mut self.over) {
            self.games.clear();
        }
    }

    /// The scoreboard: every match, game by game, as the papers printed it in 1972.
    pub fn shapes(&self, user: &str) -> Vec<Shape> {
        const LAST: usize = ROAD.len() - 1;
        /// More games than this have to be squeezed out at the front.
        const COLUMNS: usize = 6;
        const NAMES_X: f32 = 0.14;
        const POINTS_X: f32 = 0.605;
        let column = |i: usize| (0.275 + i as f32 * 0.052, 2.4);
        let user: String = user.chars().take(12).collect();
        let mut shapes = panel();
        let center = (PANEL.left + PANEL.right) / 2.0;
        shapes.push(text("Literature Club Championship", (center, 0.06), 3.0, ink::DEEP));

        let defends = self.games.first().map_or(self.champion, |(round, _)| *round == LAST);
        for (row, round) in (if defends { LAST } else { 0 }..ROAD.len()).enumerate() {
            let y = 0.115 + row as f32 * 0.14;
            let now = !self.over && round == if self.is_final() { LAST } else { self.round };
            let mut games: Vec<Option<u32>> =
                self.games.iter().filter(|(of, _)| *of == round).map(|(_, half)| Some(*half)).collect();
            let mut score =
                games.iter().flatten().fold((0, 0), |(mine, hers), half| (mine + half, hers + 2 - half));
            if now {
                score = (self.user, self.her);
                // Games from before the scoreboard are only known by the points.
                let unknown = ((self.user + self.her) as usize / 2).saturating_sub(games.len());
                games.splice(0..0, vec![None; unknown]);
            }
            let title = if round == LAST { "Title match".into() } else { format!("Candidates {}", round + 1) };
            shapes.push(text(title, (NAMES_X, y), 2.2, ink::DEEP));
            shapes.push(text("Points", (POINTS_X, y), 2.2, ink::DEEP));
            let first = games.len().saturating_sub(COLUMNS);
            for i in 0..COLUMNS {
                shapes.push(text((first + i + 1).to_string(), (column(i).0, y), 2.0, ink::FAINT));
            }
            let ended = !now && !games.is_empty();
            for (line, name) in [user.as_str(), ROAD[round].name()].into_iter().enumerate() {
                let y = y + 0.04 + line as f32 * 0.042;
                shapes.push(fill(rect(PANEL.left + 0.015, y - 0.021, 0.61, 0.002), ink::PINK));
                let (mine, theirs) = if line == 0 { score } else { (score.1, score.0) };
                // A tie in the match for the title is the champion's.
                let holder = if self.over { self.champion } else { defends };
                let won = ended && (mine > theirs || mine == theirs && (line == 0) == holder);
                let color = if won { ink::DEEP } else { ink::DARK };
                shapes.push(text(name, (NAMES_X, y), 2.6, color));
                for (i, half) in games[first..].iter().enumerate() {
                    let half = half.map(|half| if line == 0 { half } else { 2 - half });
                    shapes.push(text(half.map_or("?".into(), points), (column(i).0, y), column(i).1, color));
                }
                if now || ended {
                    shapes.push(text(points(mine), (POINTS_X, y), 2.8, color));
                }
            }
        }
        shapes
    }

    pub fn opponent(&self) -> Character {
        if self.is_final() { ROAD[ROAD.len() - 1] } else { ROAD[self.round] }
    }

    /// The champion begins the match for the title with white, as Spassky did.
    pub fn user_is_white(&self) -> bool {
        let first = !self.is_final() || self.champion;
        ((self.user + self.her) / 2).is_multiple_of(2) == first
    }

    /// What it is and which round, for the record of a game.
    pub fn event(&self) -> (String, String) {
        let what = if self.is_final() { "title match" } else { "candidates" };
        let round = if self.is_final() { ROAD.len() } else { self.round + 1 };
        (format!("Literature Club Championship, {what}"), format!("{round}.{}", (self.user + self.her) / 2 + 1))
    }

    /// Before a game.
    pub fn announce(&self) -> String {
        let her = self.opponent();
        let score = format!("you {}, {her} {}", points(self.user), points(self.her));
        let text = match (self.is_final(), self.champion) {
            (false, _) => format!("Candidates, match {} of 3: {score}. {} points win it.", self.round + 1, points(TO_WIN)),
            (true, false) => format!("The title match: {score}. You need {} points.", points(TO_TAKE)),
            (true, true) => format!("You defend your title: {score}. {} points keep it.", points(TO_KEEP)),
        };
        if self.adjourned.is_some() { format!("{text} The adjourned game goes on.") } else { text }
    }

    /// A game is over; `None` is a draw.
    pub fn finish(&mut self, user_won: Option<bool>) -> Verdict {
        self.adjourned = None;
        let (user, her) = match user_won {
            Some(true) => (2, 0),
            Some(false) => (0, 2),
            None => (1, 1),
        };
        self.begin();
        self.games.push((if self.is_final() { ROAD.len() - 1 } else { self.round }, user));
        self.user += user;
        self.her += her;
        let name = self.opponent();
        let score = format!("{}:{}", points(self.user), points(self.her));
        let (won, lost) = if self.is_final() {
            let (mine, hers) = if self.champion { (TO_KEEP, TO_TAKE) } else { (TO_TAKE, TO_KEEP) };
            (self.user >= mine, self.her >= hers)
        } else {
            let decided = self.user != self.her && self.user.max(self.her) >= TO_WIN;
            (decided && self.user > self.her, decided && self.her > self.user)
        };
        if !won && !lost {
            return Verdict { text: format!("The match against {name}: {score}."), over: false };
        }
        let tied = if self.user == self.her { " A tie is enough for the champion." } else { "" };
        let text = match (won, self.is_final(), self.champion) {
            (true, false, _) => format!("{score}: you beat {name}! Next: {}.", ROAD[self.round + 1]),
            (true, true, false) => format!("{score}: you are the new champion of the club!"),
            (true, true, true) => format!("{score}: you are still the champion!{tied}"),
            (false, false, _) => format!("{score}: {name} goes on, and you are out."),
            (false, true, false) => format!("{score}: {name} is still the champion.{tied}"),
            (false, true, true) => format!("{score}: {name} takes the title back."),
        };
        let over = lost || self.is_final();
        if won && self.is_final() {
            self.titles += 1;
        }
        self.champion = if self.is_final() { won } else { self.champion };
        self.round = if over { 0 } else { self.round + 1 };
        self.over = over;
        (self.user, self.her) = (0, 0);
        Verdict { text, over }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_road_to_the_title() {
        let mut c = Championship::default();
        for her in [Character::Sayori, Character::Natsuki, Character::Yuri] {
            assert_eq!((c.opponent(), c.user_is_white()), (her, true));
            assert!(!c.finish(Some(true)).over && !c.user_is_white());
            let verdict = c.finish(None);
            assert!(verdict.text.starts_with("1½:½: you beat") && !verdict.over, "{verdict:?}");
        }
        assert_eq!((c.opponent(), c.user_is_white()), (Character::Monika, false));
        assert_eq!(c.event().1, "4.1");
        // Two all: the title stays where it is.
        for won in [true, false, true] {
            assert!(!c.finish(Some(won)).over);
        }
        let verdict = c.finish(Some(false));
        assert!(verdict.over && verdict.text.contains("A tie is enough"), "{verdict:?}");
        // The whole of it stays on the scoreboard until the next one.
        assert_eq!(written(&c).iter().filter(|t| *t == "2").count(), 2 + 4, "columns and points");
        c.begin();
        assert_eq!(c, Championship::default(), "from the beginning");
    }

    fn written(c: &Championship) -> Vec<String> {
        let shapes = c.shapes("Somebody with a long name").into_iter();
        shapes.filter_map(|s| if let Shape::Text { text, .. } = s { Some(text) } else { None }).collect()
    }

    #[test]
    fn the_scoreboard() {
        let mut c = Championship::default();
        c.finish(None);
        let row = |c: &Championship, name: &str| {
            let written = written(c);
            let at = written.iter().position(|t| t == name).unwrap();
            written[at + 1..].iter().take_while(|t| t.len() < 4).cloned().collect::<Vec<_>>()
        };
        assert_eq!(row(&c, "Somebody wit"), ["½", "½"]);
        c.finish(Some(true));
        assert_eq!(row(&c, "Somebody wit"), ["½", "1", "1½"]);
        assert_eq!(row(&c, "Sayori"), ["½", "0", "½"]);
        assert_eq!(row(&c, "Natsuki"), ["0"], "the match to come");
        assert!(row(&c, "Monika").is_empty());
        // One that began before there was a scoreboard.
        let old = Championship { user: 2, her: 2, ..Championship::default() };
        assert_eq!(row(&old, "Sayori"), ["?", "?", "1"]);
        // The champion has only one match.
        let champion = Championship { champion: true, ..Championship::default() };
        assert!(!written(&champion).contains(&"Sayori".into()));
    }

    #[test]
    fn the_champion_defends() {
        let mut c = Championship { round: 3, ..Championship::default() };
        assert!(!c.finish(Some(true)).over && !c.finish(None).over);
        assert!(c.finish(Some(true)).text.contains("new champion"));
        assert!(c.champion && c.titles == 1 && c.opponent() == Character::Monika && c.user_is_white());
        assert!(c.announce().contains("2 points keep it"));
        (0..3).for_each(|_| assert!(!c.finish(None).over));
        assert!(c.finish(None).text.contains("A tie is enough"));
        assert!(c.champion && c.titles == 2);
        assert!(!c.finish(Some(false)).over && !c.finish(Some(false)).over);
        assert!(c.finish(None).text.contains("takes the title back"));
        assert_eq!((c.champion, c.titles, c.opponent()), (false, 2, Character::Sayori));
    }

    #[test]
    fn a_tied_match_goes_on() {
        let mut c = Championship::default();
        for won in [Some(true), Some(false), None] {
            assert!(!c.finish(won).over);
        }
        assert_eq!(c.opponent(), Character::Sayori, "1½ each decides nothing");
        assert!(c.finish(Some(false)).over);
    }
}
