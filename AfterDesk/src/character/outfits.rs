//! What each of them can wear. "normal" and "casual" are the game's (except for Monika, who
//! has no casual clothes there); the others are fan art, in a folder of the outfit's name.

use chrono::{Datelike, NaiveDateTime, Timelike, Weekday};

use super::Character;

/// When an outfit makes sense.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Season {
    Any,
    Warm,
    Cold,
    Christmas,
}
use Season::{Any, Christmas, Cold, Warm};

pub struct Outfit {
    /// Its name for the model, in the history and on disk.
    pub key: &'static str,
    pub about: &'static str,
    season: Season,
}

const fn outfit(key: &'static str, season: Season, about: &'static str) -> Outfit {
    Outfit { key, about, season }
}

const UNIFORM: Outfit = outfit(NORMAL, Any, "the school uniform");
pub const NORMAL: &str = "normal";

const MONIKA: &[Outfit] = &[
    UNIFORM,
    outfit("casual", Cold, "a beige off-the-shoulder jumper and dark trousers"),
    outfit("summer", Warm, "a white summer dress with a bow at the neck and a blue flower hair clip"),
    outfit("plaid", Any, "a white checked top with a frilled white skirt"),
    outfit("polka_dots", Warm, "a white dress with blue dots, a black choker and light blue ribbons"),
    outfit("blue_top", Any, "a light blue one-shoulder top and dark green trousers"),
    outfit("sundress", Warm, "a long white sundress with black lacing and a grey belt"),
    outfit("tunic", Any, "a loose light grey dress with wide sleeves"),
    outfit("crop_top", Warm, "a short white top and jeans"),
    outfit("jeans", Any, "a plain white top and jeans"),
    outfit("cardigan", Cold, "a long beige cardigan over a cream top and skirt"),
    outfit("blouse", Any, "a white blouse with puffed sleeves and a high dark red skirt, rather elegant"),
    outfit("jumper", Cold, "a white knitted jumper and a black skirt, with shorter hair"),
];

const YURI: &[Outfit] = &[
    UNIFORM,
    outfit("casual", Cold, "a cream ribbed turtleneck jumper and black trousers"),
    outfit("blue_set", Any, "a blue top and long skirt with a dark cardigan and a necklace"),
    outfit("braces_skirt", Any, "a cream blouse with a bow and a purple skirt with braces, rather elegant"),
    outfit("gingham_dress", Warm, "a fifties dress in blue and white checks over a white top"),
    outfit("winter_coat", Cold, "a beige coat, a black scarf and gloves, for the cold or for going out"),
];

const NATSUKI: &[Outfit] = &[
    UNIFORM,
    outfit("casual", Any, "a white T-shirt with a pink rabbit and a frilled pink skirt"),
    outfit("pink_jacket", Cold, "a bright pink jacket over a pink shirt"),
    outfit("bow_dress", Warm, "a pale lilac dress with a pink bow"),
    outfit("fancy_dress", Any, "a pink dress with a wide brown sash, for something special"),
    outfit("sundress", Warm, "a yellow sundress"),
    outfit("cupcake_top", Warm, "a tank top with a cupcake on it and striped purple shorts"),
    outfit("cat_tee", Any, "a white T-shirt with a pink cat and a pink skirt"),
    outfit("dummy_tee", Any, "a black T-shirt that says \"I'm with the dummy\" and a blue skirt"),
    outfit("girl_power_tee", Any, "a yellow T-shirt that says \"Girl power\" and a coral skirt"),
    outfit("shrug_tee", Any, "a white T-shirt with a shrugging face and a purple skirt"),
    outfit("manga_tee", Any, "a red T-shirt that says \"Manga\" and a light blue skirt"),
    outfit("lover_jumper", Cold, "a baggy beige jumper that says \"Lover\" and a red skirt"),
    outfit("christmas_jumper", Christmas, "a green Christmas jumper with a very rude greeting on it"),
];

const SAYORI: &[Outfit] = &[
    UNIFORM,
    outfit("casual", Any, "a pink top and denim shorts"),
    outfit("cat_tee", Any, "a grey T-shirt with a cat on it and grey shorts"),
    outfit("black_cat_tee", Any, "a black T-shirt with a cat on it and denim shorts"),
    outfit("cinnamon", Cold, "a light brown jumper with a cinnamon roll on it and a brown skirt"),
    outfit("dark_sweater", Cold, "a long dark blue knitted dress with laced sleeves and a dark hair bow"),
    outfit("soft_sweater", Cold, "a loose, soft jumper in beige and grey, and dark trousers"),
    outfit("summer_dress", Warm, "a pale blue summer dress with an orange bow"),
];

impl Character {
    pub fn outfits(self) -> &'static [Outfit] {
        match self {
            Character::Monika => MONIKA,
            Character::Yuri => YURI,
            Character::Natsuki => NATSUKI,
            Character::Sayori => SAYORI,
        }
    }

    /// The key of the outfit that a model calls `name`.
    pub fn outfit(self, name: &str) -> Option<&'static str> {
        let name = name.trim();
        self.outfits().iter().map(|outfit| outfit.key).find(|key| key.eq_ignore_ascii_case(name))
    }

    /// What she wears when nobody asked her: for the ones who only drop by. The same all day.
    pub fn usual_outfit(self, now: NaiveDateTime) -> &'static str {
        let day = crate::util::waking_day(now);
        let weekend = matches!(day.weekday(), Weekday::Sat | Weekday::Sun);
        // shortcut: the seasons of the northern hemisphere, ask for a region if that matters.
        let suits = |season| match (season, day.month(), day.day()) {
            (Any, ..) => true,
            (Christmas, month, day) => month == 12 && day <= 26,
            (Warm, month, _) => (5..=9).contains(&month),
            (Cold, month, _) => !(4..=9).contains(&month),
        };
        // The uniform is for school days, up to the end of the club.
        if !weekend && (7..17).contains(&now.hour()) {
            return NORMAL;
        }
        let own = self.outfits().iter().filter(|o| o.key != NORMAL && suits(o.season));
        let own: Vec<_> = own.map(|outfit| outfit.key).collect();
        own[(day.num_days_from_ce() as usize + self.channel_id() as usize) % own.len()]
    }
}

/// The list for the system prompt.
pub fn list(character: Character) -> String {
    let line = |outfit: &Outfit| format!("\n   - \"{}\": {}", outfit.key, outfit.about);
    character.outfits().iter().map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_dresses_for_the_day() {
        let at = |time: &str| NaiveDateTime::parse_from_str(time, "%Y-%m-%d %H:%M").unwrap();
        for c in Character::ALL {
            assert_eq!(c.usual_outfit(at("2026-12-28 10:00")), NORMAL, "a Monday at school");
            for day in 1..=28 {
                let season = |month: u32| {
                    let key = c.usual_outfit(at(&format!("2026-{month:02}-{day:02} 20:00")));
                    c.outfits().iter().find(|outfit| outfit.key == key).unwrap().season
                };
                assert!(!matches!(season(1), Warm | Christmas) && !matches!(season(7), Cold | Christmas));
            }
            // The same before and after midnight.
            assert_eq!(c.usual_outfit(at("2026-12-26 23:50")), c.usual_outfit(at("2026-12-27 00:10")));
        }
        assert_eq!(Character::Yuri.outfit(" Casual "), Some("casual"));
        assert_eq!(Character::Yuri.outfit("plaid"), None);
    }
}
