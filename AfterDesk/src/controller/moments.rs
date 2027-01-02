//! Small touches: how much she says, what day it is, and very rarely a wink at the game.

use std::collections::{HashMap, HashSet};

use chrono::{Datelike, NaiveDate, NaiveDateTime, Timelike};

use crate::ai::Interaction;
use crate::character::Character;
use crate::history::{Away, ChatEntry, HistoryRepository, said_by_user};

/// One message in this many gets a wink.
const WINK_ODDS: u64 = 30;
/// One in this many has her notice something small.
const NOTICE_ODDS: u64 = 4;
/// A phrase is worn out once it is in this many of her last replies.
const WORN: usize = 3;
const LAST_REPLIES: usize = 40;

/// How many interactions suit a reply, before her mood has a say in it. `group` is how many
/// others are there, and `game` whether they play something by talking.
pub fn length(
    character: Character,
    interaction: &Interaction,
    group: usize,
    game: bool,
) -> (usize, usize) {
    let (from, to) = match character {
        Character::Monika => (8, 14),
        Character::Yuri => (7, 14),
        Character::Natsuki => (6, 11),
        Character::Sayori => (7, 12),
    };
    let (from, to) = match interaction {
        Interaction::GroupTalk(_) => return (4, 8),
        Interaction::Activity { brief: false, .. } => (12, 22),
        Interaction::Activity { .. } => (3, 7),
        _ if game => (2, 6),
        Interaction::Visit(_) => (10, 16),
        Interaction::WindowOpen | Interaction::Song => (4, 7),
        Interaction::CustomMessage(text) | Interaction::ChoiceMade { text, .. } => {
            match text.chars().count() {
                0..=12 => return (2, if character == Character::Natsuki { 4 } else { 5 }),
                13..=60 => (from, to),
                61..=200 => (from + 3, to + 5),
                _ => (from + 6, to + 10),
            }
        }
        _ => (from, to),
    };
    (from + group, to + group * 2)
}

fn day_of(entry: &ChatEntry) -> Option<NaiveDate> {
    time_of(entry).map(|time| time.date())
}

/// When it was for the user; the history is in UTC.
fn time_of(entry: &ChatEntry) -> Option<NaiveDateTime> {
    let (ChatEntry::UserAction { timestamp, .. } | ChatEntry::CharacterResponse { timestamp, .. }) =
        entry;
    crate::util::local_time(timestamp)
}

/// How often `what` happened on `today`.
pub fn times_today(entries: &[ChatEntry], today: NaiveDate, what: &str) -> usize {
    let todays = entries.iter().rev().take_while(|entry| day_of(entry) == Some(today));
    todays.filter(|e| matches!(e, ChatEntry::UserAction { action, .. } if action.contains(what))).count()
}

fn holiday(date: NaiveDate) -> Option<&'static str> {
    Some(match (date.month(), date.day()) {
        (1, 1) => "New Year's Day",
        (2, 14) => "Valentine's Day",
        (9, 22) => "Monika's birthday, and the day the game came out in 2017",
        (10, 31) => "Halloween",
        (12, 24) => "Christmas Eve",
        (12, 25) => "Christmas Day",
        (12, 31) => "New Year's Eve",
        _ => return None,
    })
}

/// What she wore, latest first, with the day.
fn worn(entries: &[ChatEntry], character: Character) -> impl Iterator<Item = (NaiveDate, &'static str)> {
    entries.iter().rev().filter_map(move |entry| match entry {
        ChatEntry::CharacterResponse { style, .. } => {
            Some((crate::util::waking_day(time_of(entry)?), character.outfit(style)?))
        }
        ChatEntry::UserAction { .. } => None,
    })
}

/// What she has on, and whether she chose it today.
pub fn outfit(entries: &[ChatEntry], character: Character, now: NaiveDateTime) -> Option<(&'static str, bool)> {
    let (day, outfit) = worn(entries, character).next()?;
    Some((outfit, day == crate::util::waking_day(now)))
}

/// Once a day she chooses what to wear; after that she is told what she has on.
pub fn wardrobe(entries: &[ChatEntry], character: Character, now: NaiveDateTime) -> String {
    let name = character.name();
    if let Some((outfit, true)) = outfit(entries, character, now) {
        return format!("{name} is wearing \"{outfit}\" today, so that is the style, unless this message asks her to change.");
    }
    let mut lately: Vec<&str> = Vec::new();
    for (_, outfit) in worn(entries, character).take(LAST_REPLIES) {
        if !lately.contains(&outfit) && lately.len() < 3 {
            lately.push(outfit);
        }
    }
    let holiday = holiday(now.date()).map(|day| format!(", {day}")).unwrap_or_default();
    let mut hint = format!(
        "{name} hasn't dressed for today yet: the style of this reply is what she chooses, and she \
         keeps it on all day. It is {}, {}{holiday}. She goes by the season and likely weather, \
         whether it is a school day, what she has planned or talked about with the user, what they \
         like on her, her mood and her own taste. She may mention it in passing, or not at all.",
        now.format("%A %-d %B"),
        crate::util::part_of_day(now),
    );
    if !lately.is_empty() {
        hint.push_str(&format!(" Lately she wore \"{}\"; she likes a change.", lately.join("\", \"")));
    }
    hint
}

/// Goes with the first message of a day only, so she can't go on about it.
pub fn first_of_day(entries: &[ChatEntry], now: NaiveDateTime) -> Option<String> {
    if entries.last().and_then(day_of) == Some(now.date()) {
        return None;
    }
    let part = crate::util::part_of_day(now);
    let mut hint = format!("It is {}, {part}", now.format("%A %-d %B"));
    if let Some(holiday) = holiday(now.date()) {
        hint.push_str(&format!(", {holiday}"));
    }
    hint.push_str(
        ". She may touch on that once, lightly, or on something she remembers that was planned for \
         about now. If nothing fits, she leaves it.",
    );
    Some(hint)
}

/// The day of the user's birthday, if she was told.
fn birthday(facts: &[String]) -> Option<(u32, u32)> {
    const MONTHS: [&str; 12] =
        ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let fact = facts.iter().rev().map(|fact| fact.to_lowercase());
    let mut own = fact.filter(|fact| fact.contains("the user's birthday"));
    own.find_map(|fact| {
        let (_, date) = fact.split_once("birthday")?;
        let mut words = date.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty());
        let words: Vec<&str> = words.by_ref().collect();
        let month = words.iter().find_map(|word| MONTHS.iter().position(|m| word.starts_with(m)))?;
        let number = |word: &&str| word.trim_end_matches(char::is_alphabetic).parse().ok();
        let day = words.iter().find_map(number).filter(|day| (1..=31).contains(day))?;
        Some((month as u32 + 1, day))
    })
}

/// A day worth celebrating between the last conversation and `today`. `met` is when they
/// first talked.
pub fn anniversary(
    met: NaiveDate,
    last: Option<NaiveDate>,
    facts: &[String],
    today: NaiveDate,
) -> Option<String> {
    let birthday = birthday(facts);
    let event = |day: NaiveDate| {
        let known = (day - met).num_days();
        let years = day.year() - met.year();
        if birthday == Some((day.month(), day.day())) {
            Some("the user's birthday".to_string())
        } else if years > 0 && (day.month(), day.day()) == (met.month(), met.day()) {
            Some(format!("{years} year{} since the two of them first talked", if years > 1 { "s" } else { "" }))
        } else if [7, 30, 100, 200, 500].contains(&known) || known > 0 && known % 1000 == 0 {
            Some(format!("{known} days since the two of them first talked"))
        } else {
            None
        }
    };
    // One that passed while the user was away isn't forgotten, for two weeks.
    let missed = last.map_or(0, |last| (today - last).num_days() - 1).clamp(0, 14);
    (0..=missed).find_map(|ago| {
        let what = event(today - chrono::Days::new(ago as u64))?;
        Some(match ago {
            0 => format!(
                "Today is special: it is {what}. She has been looking forward to it and makes \
                 something of it, in her own way."
            ),
            _ => format!(
                "{ago} day{} ago was special: {what}. The user wasn't here, so she brings it up now, \
                 gladly and without a reproach.",
                if ago > 1 { "s" } else { "" }
            ),
        })
    })
}

/// The day of the last thing that happened.
pub fn last_day(entries: &[ChatEntry]) -> Option<NaiveDate> {
    entries.last().and_then(day_of)
}

/// The day they first talked, as far as the history goes back.
pub fn first_day(entries: &[ChatEntry]) -> Option<NaiveDate> {
    entries.iter().find_map(day_of)
}

/// This soon the user hasn't really left.
const LEAVING: chrono::TimeDelta = chrono::TimeDelta::minutes(5);

pub fn has_left(away: &Away, now: NaiveDateTime) -> bool {
    now - away.since >= LEAVING
}

/// What she makes of the user being here although they said they would be `away`.
pub fn back(away: &Away, now: NaiveDateTime) -> String {
    let Away { what, since } = away;
    if !has_left(away, now) {
        return format!("The user is about to leave {what}. She doesn't keep them.");
    }
    let minutes = (now - *since).num_minutes();
    let gone = match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} minutes"),
        (h @ 1..48, m) => format!("{h} h {m:02} min"),
        (h, _) => format!("{} days", h / 24),
    };
    format!(
        "The user is back. They had left {what} at {}, {gone} ago. She greets them with that in \
         mind (how was it, and whether the time fits what they said), then goes on to what they \
         say now. Leaving was fine: no guilt, no complaint about being alone.",
        since.format("%H:%M on %A")
    )
}

/// Phrases she can't let go of: in at least three of her last replies.
pub fn worn_out(entries: &[ChatEntry]) -> Vec<String> {
    #[rustfmt::skip]
    const PLAIN: [&str; 62] = [
        "a", "about", "all", "am", "an", "and", "are", "as", "at", "be", "but", "by", "can", "do", "don't",
        "for", "from", "have", "her", "here", "how", "i", "i'll", "i'm", "i've", "if", "in", "is", "it", "it's",
        "just", "like", "me", "my", "no", "not", "of", "on", "one", "or", "out", "she", "so", "some", "that",
        "that's", "the", "there", "this", "to", "up", "was", "we", "what", "when", "with", "would", "you", "you're", "your",
        "his", "him",
    ];
    let mut replies: HashMap<String, (HashSet<usize>, usize)> = HashMap::new();
    let hers = entries.iter().rev().filter_map(|entry| match entry {
        ChatEntry::CharacterResponse { sayings, .. } => Some(sayings),
        _ => None,
    });
    for (reply, sayings) in hers.take(LAST_REPLIES).enumerate() {
        for saying in sayings {
            let words: Vec<&str> = saying
                .split_whitespace()
                .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
                .filter(|word| !word.is_empty())
                .collect();
            for length in 2..=5 {
                for (at, phrase) in words.windows(length).enumerate() {
                    let capital = |word: &&str| word.starts_with(char::is_uppercase);
                    // Two words are only a habit if they are a name for the user.
                    let named = at > 0 && phrase.iter().all(capital) && !PLAIN.contains(&phrase[0].to_lowercase().as_str());
                    let text = phrase.join(" ").to_lowercase();
                    let club = text == "literature club" || Character::ALL.iter().any(|c| phrase.contains(&c.name()));
                    let plain = text.split(' ').filter(|word| !PLAIN.contains(word)).count() == 0;
                    if if length == 2 { named && !club } else { !plain } {
                        replies.entry(text).or_insert_with(|| (HashSet::new(), length)).0.insert(reply);
                    }
                }
            }
        }
    }
    let mut worn: Vec<(String, usize, usize)> = replies
        .into_iter()
        .filter(|(_, (replies, _))| replies.len() >= WORN)
        .map(|(phrase, (replies, length))| (phrase, replies.len(), length))
        .collect();
    worn.sort_by(|a, b| (b.1 * b.2, &a.0).cmp(&(a.1 * a.2, &b.0)));
    let mut kept: Vec<String> = Vec::new();
    for (phrase, ..) in worn {
        if !kept.iter().any(|k| k.contains(&phrase) || phrase.contains(k.as_str())) {
            kept.push(phrase);
        }
    }
    kept.truncate(8);
    kept
}

/// Now and then she notices something small, each in her own way.
pub fn notice(
    entries: &[ChatEntry],
    character: Character,
    now: NaiveDateTime,
    draw: impl Fn(u64) -> u64,
) -> Option<String> {
    if draw(NOTICE_ODDS) != 0 {
        return None;
    }
    let mut seen = Vec::new();
    let night = |time: &NaiveDateTime| time.hour() < 5;
    if night(&now) {
        let nights: HashSet<NaiveDate> = entries
            .iter()
            .rev()
            .filter_map(time_of)
            .take_while(|time| now - *time < chrono::TimeDelta::days(7))
            .filter(night)
            .map(|time| time.date())
            .chain([now.date()])
            .collect();
        if nights.len() >= 3 {
            seen.push(format!("this is the {} night in a week that the user is up this late", nth(nights.len())));
        }
    }
    let lengths: Vec<usize> =
        entries.iter().rev().filter_map(said_by_user).map(|said| said.chars().count()).take(33).collect();
    if let Some((last, before)) = lengths.split_at_checked(3).filter(|(_, before)| before.len() >= 10) {
        let mean = |n: &[usize]| n.iter().sum::<usize>() / n.len();
        if mean(before) >= 40 && mean(last) * 3 <= mean(before) {
            seen.push("the user has been writing much shorter messages than they usually do".into());
        } else if mean(last) >= 60 && mean(last) >= mean(before) * 3 {
            seen.push("the user has much more to say than usual".into());
        }
    }
    let pick = draw(seen.len() as u64 * 2 + 1) as usize;
    if let Some(what) = seen.get(pick) {
        return Some(format!("She has noticed something: {what}. She may bring it up once, gently."));
    }
    let how = match character {
        Character::Monika => {
            "the one word in the user's message that gives away more than they meant, or how it fits \
             something they said before"
        }
        Character::Yuri => {
            "a nuance others would miss, such as the choice of a word, a hesitation, or a mood \
             beneath what the user says"
        }
        Character::Natsuki => {
            "something the user let slip or got a little wrong. She points at it bluntly, so nobody \
             thinks that she was paying attention"
        }
        Character::Sayori => {
            "how the user seems to feel behind what they say, or a tiny happy thing in it that they \
             passed over"
        }
    };
    Some(format!(
        "If the user's message offers it, she picks up one small, concrete detail: {how}. In passing, \
         and nothing is made up."
    ))
}

fn nth(n: usize) -> String {
    match n {
        3 => "third".into(),
        4 => "fourth".into(),
        5 => "fifth".into(),
        n => format!("{n}th"),
    }
}

/// Something the user said days ago, for her to come back to when she speaks up.
pub fn old_remark(entries: &[ChatEntry], now: NaiveDateTime, draw: impl Fn(u64) -> u64) -> Option<String> {
    let old = entries.iter().rev().take(2000).filter_map(|entry| {
        let said = said_by_user(entry).filter(|said| said.chars().count() >= 40)?;
        let time = time_of(entry).filter(|time| now - *time >= chrono::TimeDelta::days(2))?;
        Some((time, said))
    });
    let old: Vec<_> = old.collect();
    let (time, said) = old.get(draw(old.len().max(1) as u64) as usize)?;
    let said: String = said.chars().take(200).collect();
    Some(format!(
        "What the user said on {} comes back to her: \"{said}\". If it is still of interest, she asks \
         how it went on or says what she has thought about it since.",
        time.format("%A %-d %B")
    ))
}

/// Now and then something for those who know the game, or a hint that she noticed whom the
/// user has been spending time with.
pub fn wink(
    history: &dyn HistoryRepository,
    character: Character,
    today: NaiveDate,
    draw: impl Fn(u64) -> u64,
) -> Option<String> {
    if draw(WINK_ODDS) != 0 {
        return None;
    }
    let last_seen = |c: Character| history.entries(c).last().and_then(day_of);
    let days = |c| last_seen(c).map(|day| (today - day).num_days());
    let rival = Character::ALL.into_iter().filter(|c| *c != character).min_by_key(|c| days(*c).unwrap_or(i64::MAX));
    if days(character).is_some_and(|n| n >= 3)
        && let Some(rival) = rival.filter(|c| days(*c).is_some_and(|n| n <= 1))
    {
        return Some(format!(
            "She has noticed that the user spent the last days with {rival}. One small tease or \
             sigh about it, then she lets it go."
        ));
    }
    let ideas = match character {
        Character::Monika => [
            "wonders in passing whether her character file is still where it was",
            "starts on a writing tip of the day and doesn't finish it",
            "looks straight at the user for a moment, as if through the screen",
        ],
        Character::Yuri => [
            "mentions that a certain book of hers seems to have more pages than last time",
            "has made one cup of tea too many, out of habit",
            "says a word she loves for its sound alone",
        ],
        Character::Natsuki => [
            "complains that someone has moved her manga to a higher shelf again",
            "claims a cupcake is missing and looks at the user",
            "insists, unasked, that she is not cute",
        ],
        Character::Sayori => [
            "almost tells the user about a rain cloud and says something cheerful instead",
            "has the taste of a biscuit that wasn't hers on her lips",
            "says that for a second she remembered knowing everything, and laughs it off",
        ],
    };
    let idea = ideas[draw(3) as usize % 3];
    Some(format!("In one short aside, only if it doesn't disturb the mood, she {idea}."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::JsonHistoryRepository;

    fn at(day: &str) -> ChatEntry {
        ChatEntry::UserAction { timestamp: format!("{day} 10:00:00"), action: "They talk.".into() }
    }

    #[test]
    fn length_follows_the_person_and_the_moment() {
        use Character::{Monika, Natsuki};
        let say = |n| Interaction::CustomMessage("x".repeat(n));
        let of = |c, n| length(c, &say(n), 0, false);
        assert!(of(Natsuki, 50).1 < of(Monika, 50).1);
        assert!(of(Monika, 5).1 < of(Monika, 50).0);
        assert!(of(Monika, 50).1 < of(Monika, 100).1 && of(Monika, 100).1 < of(Monika, 500).1);
        assert!(length(Monika, &say(50), 2, false).1 > of(Monika, 50).1);
        assert_eq!(length(Monika, &say(50), 0, true), (2, 6));
    }

    #[test]
    fn the_day_is_mentioned_once() {
        let now: NaiveDateTime = "2026-12-25T01:30:00".parse().unwrap();
        let hint = first_of_day(&[at("2026-12-24")], now).unwrap();
        assert!(hint.contains("Friday 25 December, the middle of the night, Christmas Day"));
        assert!(first_of_day(&[], now).is_some());
        assert!(first_of_day(&[at("2026-12-24"), at("2026-12-25")], now).is_none());
        let entries = [at("2026-12-24"), at("2026-12-25"), at("2026-12-25")];
        assert_eq!(times_today(&entries, now.date(), "They talk"), 2);
    }

    fn reply(sayings: &[&str]) -> ChatEntry {
        ChatEntry::CharacterResponse {
            timestamp: "2026-12-20 10:00:00".into(),
            sayings: sayings.iter().map(|s| s.to_string()).collect(),
            expression: String::new(),
            pose: String::new(),
            style: String::new(),
            actions: Vec::new(),
        }
    }

    #[test]
    fn she_dresses_once_a_day() {
        let wore = |time: &str, outfit: &str| {
            let mut entry = reply(&["Hi."]);
            if let ChatEntry::CharacterResponse { timestamp, style, .. } = &mut entry {
                (*timestamp, *style) = (time.into(), outfit.into());
            }
            entry
        };
        let now = crate::util::local_time("2026-12-28 18:00:00").unwrap();
        let of = |entries: &[ChatEntry]| outfit(entries, Character::Monika, now);
        assert_eq!(of(&[]), None);
        let mut entries = vec![wore("2026-12-27 18:00:00", "plaid")];
        assert_eq!(of(&entries), Some(("plaid", false)));
        let choice = wardrobe(&entries, Character::Monika, now);
        assert!(choice.contains("chooses") && choice.contains("Lately she wore \"plaid\""));
        // One without an outfit doesn't count.
        entries.push(wore("2026-12-28 17:00:00", ""));
        assert_eq!(of(&entries), Some(("plaid", false)));
        entries.push(wore("2026-12-28 17:30:00", "cardigan"));
        assert_eq!(of(&entries), Some(("cardigan", true)));
        assert!(wardrobe(&entries, Character::Monika, now).starts_with("Monika is wearing \"cardigan\" today"));
    }

    #[test]
    fn worn_out_phrases_are_found() {
        let entries = [
            reply(&["\"And right on cue, a new song. You're so like you, Mr. President.\""]),
            reply(&["\"Hello there. And right on cue: rain! I think that it's what you do.\""]),
            reply(&["\"And right on cue... Well, Mr. President?\"", "The Literature Club waits for Yuri."]),
            reply(&["\"Good evening, Mr. President. I think that it's what you want.\""]),
            reply(&["\"I think that it's what we need.\"", "The Literature Club waits."]),
        ];
        let worn = worn_out(&entries);
        assert!(worn.contains(&"and right on cue".to_string()), "{worn:?}");
        assert!(worn.contains(&"mr president".to_string()), "{worn:?}");
        assert!(!worn.iter().any(|phrase| phrase == "literature club" || phrase == "right on cue"));
        assert!(worn_out(&entries[..2]).is_empty(), "twice isn't a habit");
    }

    #[test]
    fn special_days_are_kept_even_if_missed() {
        let day = |day: &str| day.parse::<NaiveDate>().unwrap();
        let met = day("2026-09-18");
        let of = |last, facts: &[String], today| anniversary(met, Some(day(last)), facts, day(today));
        assert!(of("2026-12-26", &[], "2026-12-27").unwrap().contains("Today is special: it is 100 days"));
        assert!(of("2026-12-27", &[], "2026-12-28").is_none());
        assert!(of("2026-12-20", &[], "2026-12-29").unwrap().contains("2 days ago was special: 100 days"));
        assert!(of("2027-09-17", &[], "2027-09-18").unwrap().contains("1 year since"));
        let facts = |text: &str| [text.to_string()];
        let on = |text: &str| of("2027-05-04", &facts(text), "2027-05-05");
        assert!(on("The user's birthday is 5 May.").unwrap().contains("the user's birthday"));
        assert!(on("The user's birthday is May 5th, 1999.").is_some());
        assert!(on("His sister's birthday is 5 May.").is_none());
        assert!(on("The user's birthday is soon.").is_none());
    }

    #[test]
    fn coming_back_is_met_with_what_was_said() {
        let away = Away { what: "to sleep".into(), since: "2026-12-26T23:10:00".parse().unwrap() };
        let at = |time: &str| time.parse::<NaiveDateTime>().unwrap();
        assert!(back(&away, at("2026-12-26T23:12:00")).contains("about to leave to sleep"));
        let morning = back(&away, at("2026-12-27T07:15:00"));
        assert!(morning.contains("to sleep at 23:10 on Saturday, 8 h 05 min ago"), "{morning}");
        assert!(back(&away, at("2026-12-30T07:15:00")).contains("3 days ago"));
    }

    #[test]
    fn she_notices_what_is_really_there() {
        let say = |day: u32, hour: u32, length: usize| ChatEntry::UserAction {
            timestamp: format!("2026-12-{day:02} {hour:02}:00:00"),
            action: format!("Max: \"{}\"", "x".repeat(length)),
        };
        let noon: NaiveDateTime = "2026-12-25T12:00:00".parse().unwrap();
        let first = |entries: &[ChatEntry], now| notice(entries, Character::Yuri, now, |_| 0).unwrap();
        assert!(notice(&[], Character::Yuri, noon, |_| 1).is_none());
        assert!(first(&[], noon).contains("nuance"));
        let mut entries: Vec<_> = (0..20).map(|_| say(20, 10, 90)).collect();
        assert!(first(&entries, noon).contains("nuance"));
        entries.extend((0..3).map(|_| say(24, 10, 5)));
        assert!(first(&entries, noon).contains("shorter messages"));
        let remark = old_remark(&entries, noon, |_| 0).unwrap();
        assert!(remark.contains("on Sunday 20 December") && old_remark(&entries[20..], noon, |_| 0).is_none());
    }

    #[test]
    fn winks_are_rare_and_know_who_was_there() {
        let dir = tempfile::tempdir().unwrap();
        let mut history = JsonHistoryRepository::open(dir.path().join("h.json"));
        let today = "2026-12-25".parse().unwrap();
        history.append(Character::Yuri, at("2026-12-20"));
        assert!(wink(&history, Character::Yuri, today, |_| 1).is_none());
        assert!(wink(&history, Character::Yuri, today, |_| 0).unwrap().contains("book"));
        history.append(Character::Natsuki, at("2026-12-24"));
        let tease = wink(&history, Character::Yuri, today, |_| 0).unwrap();
        assert!(tease.contains("with Natsuki"));
        assert!(!wink(&history, Character::Natsuki, today, |_| 0).unwrap().contains("Yuri"));
    }
}
