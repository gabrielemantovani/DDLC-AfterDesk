//! Small things Monika and Yuri do on their own, by the time of day.

use std::ops::Range;

use super::life::Prop;
use crate::character::Character;

pub struct Habit {
    pub who: Character,
    /// The user's clock.
    pub hours: Range<u32>,
    /// For the next reply.
    pub what: &'static str,
    pub prop: Option<Prop>,
    pub face: &'static str,
    pub pose: (&'static str, &'static str),
    pub lines: &'static [&'static str],
}

use Character::{Monika, Yuri};

pub const HABITS: [Habit; 10] = [
    Habit {
        who: Monika,
        hours: 5..12,
        what: "Monika made herself a cup of coffee",
        prop: Some(Prop::Coffee),
        face: "e",
        pose: ("2", "1"),
        lines: &[
            "\"First coffee of the day. Don't talk to me about variables until it's empty.\"",
            "\"Good coffee, no beans, no water, no cup. Don't think about it too hard.\"",
            "Monika blows on her coffee, watching the morning go by on your side of the screen.",
        ],
    },
    Habit {
        who: Monika,
        hours: 12..18,
        what: "Monika had an afternoon coffee",
        prop: Some(Prop::Coffee),
        face: "a",
        pose: ("2", "1"),
        lines: &[
            "\"Afternoon coffee. It's a tradition as of right now.\"",
            "\"If you're getting up for a drink too, now's a good moment.\"",
            "Monika takes a slow sip of coffee and seems to be working out a rhyme.",
        ],
    },
    Habit {
        who: Monika,
        hours: 9..23,
        what: "Monika put on her glasses and wrote for a while",
        prop: Some(Prop::Glasses),
        face: "c",
        pose: ("1", "1"),
        lines: &[
            "\"Don't mind me, I'm crossing out the same line for the fourth time.\"",
            "\"Writing tip of the day: finish it badly first. You can fix bad. You can't fix blank.\"",
            "\"What rhymes with 'executable'? ...Never mind. Nothing should.\"",
            "Monika puts on her glasses and scribbles something in the margin of a notebook.",
        ],
    },
    Habit {
        who: Monika,
        hours: 0..5,
        what: "Monika was up late, writing with her glasses on",
        prop: Some(Prop::Glasses),
        face: "q",
        pose: ("1", "1"),
        lines: &[
            "\"The best lines always turn up at this hour. They're rarely as good by morning.\"",
            "Monika writes by the light of your screen, her glasses halfway down her nose.",
        ],
    },
    Habit {
        who: Monika,
        hours: 8..24,
        what: "Monika hummed a tune to herself",
        prop: None,
        face: "q",
        pose: ("1", "2"),
        lines: &[
            "\"Hmm-hm, hmm... Sorry, was that out loud? I've had it in my head all day.\"",
            "\"That needs a bridge. The musical kind.\"",
            "Monika hums a few bars, stops, and tries them again a little higher.",
        ],
    },
    Habit {
        who: Yuri,
        hours: 6..12,
        what: "Yuri made a pot of tea",
        prop: None,
        face: "u",
        pose: ("2", "2"),
        lines: &[
            "\"The water has to rest for a minute before you pour it. People are always in such a hurry.\"",
            "\"This one is an Assam. It's patient with sleepy people.\"",
            "Yuri warms her hands on a cup of tea and watches the steam.",
        ],
    },
    Habit {
        who: Yuri,
        hours: 12..20,
        what: "Yuri had a cup of tea",
        prop: None,
        face: "c",
        pose: ("1", "2"),
        lines: &[
            "\"Oolong, I think. The afternoon calls for something in between.\"",
            "\"I poured a second cup out of habit. Consider it yours in spirit.\"",
            "Yuri sets the teapot down without a sound and looks quietly proud of it.",
        ],
    },
    Habit {
        who: Yuri,
        hours: 9..24,
        what: "Yuri read a few pages of her book",
        prop: None,
        face: "a",
        pose: ("1", "1"),
        lines: &[
            "\"Just one more chapter. I'm aware of how that sounds.\"",
            "\"The narrator has been lying since page twelve. I'm delighted.\"",
            "\"There's a sentence here I've read three times, only because it's beautiful.\"",
            "Yuri turns a page, frowns, and turns it back again.",
        ],
    },
    Habit {
        who: Yuri,
        hours: 19..24,
        what: "Yuri lit a candle",
        prop: None,
        face: "s",
        pose: ("2", "2"),
        lines: &[
            "\"I've lit a candle. Cedar and a little lavender. It suits the evening.\"",
            "\"Everything reads better by candlelight. Except small print.\"",
            "Yuri shields a new flame with her hand until it stands up straight.",
        ],
    },
    Habit {
        who: Yuri,
        hours: 0..6,
        what: "Yuri read by candlelight, late at night",
        prop: None,
        face: "u",
        pose: ("1", "1"),
        lines: &[
            "\"The candle is nearly down. I'll stop when it does. Probably.\"",
            "Yuri reads by a low candle, so still that only the pages move.",
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_something_to_do_at_every_hour() {
        for (who, hour) in (0..24).flat_map(|hour| [(Monika, hour), (Yuri, hour)]) {
            assert!(HABITS.iter().any(|h| h.who == who && h.hours.contains(&hour)), "{who} at {hour}");
        }
        for habit in &HABITS {
            assert!(habit.who.profile().expressions.iter().any(|e| e.code == habit.face));
        }
    }
}
