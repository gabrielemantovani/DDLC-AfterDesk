//! A small piano, played with the mouse or the keyboard, or by Monika.

use std::time::{Duration, Instant};

use super::tunes::{self, TUNES, Tune};
use super::{Board, Seat, Shape, fill, ink, middle, random, rect, text};
use crate::render::Rgba;
use crate::ui::layout::Rect;

/// From C4 to E5: the note above C4, and the key on the keyboard.
const WHITE: [(u8, char); 10] = [
    (0, 'a'), (2, 's'), (4, 'd'), (5, 'f'), (7, 'g'), (9, 'h'), (11, 'j'), (12, 'k'), (14, 'l'), (16, ';'),
];
/// The same, and after which white key it sits.
const BLACK: [(u8, char, usize); 7] =
    [(1, 'w', 0), (3, 'e', 1), (6, 't', 3), (8, 'y', 4), (10, 'u', 5), (13, 'o', 7), (15, 'p', 8)];
const C4: u8 = 60;
const LEFT: f32 = 0.05;
const TOP: f32 = 0.44;
const WIDTH: f32 = 0.09;
const GLOW: f32 = 0.25;
/// Fewer isn't playing her something.
const ENOUGH: usize = 8;
/// The same for a recording.
const LONG_ENOUGH: Duration = Duration::from_secs(10);

#[derive(Default)]
pub struct Piano {
    played: Vec<u8>,
    sounding: Vec<u8>,
    glow: Vec<(u8, f32)>,
    /// What she plays now, and which piece is next.
    performance: Option<Performance>,
    next_tune: Option<usize>,
    /// The recording that sounds, and since when.
    recording: Option<(&'static str, Instant)>,
    /// What she has played, as far as it could be recognised.
    performed: Vec<&'static str>,
}

struct Performance {
    tune: Tune,
    clock: f32,
    /// How many of its notes have sounded.
    done: usize,
}

impl Piano {
    fn play(&mut self, step: u8) {
        self.played.push(step);
        self.sound(step as i8);
    }

    /// Notes beyond the keys on screen are heard but not seen.
    fn sound(&mut self, step: i8) {
        self.sounding.push(C4.saturating_add_signed(step));
        if let Ok(step) = u8::try_from(step) {
            self.glow.retain(|(s, _)| *s != step);
            self.glow.push((step, GLOW));
        }
    }

    fn carry_on(&mut self, dt: f32) {
        let Some(mut now) = self.performance.take() else { return };
        now.clock += dt;
        while let Some((at, step)) = now.tune.notes.get(now.done).copied()
            && at <= now.clock
        {
            self.sound(step);
            now.done += 1;
            if now.done == ENOUGH && !self.performed.contains(&now.tune.name) {
                self.performed.push(now.tune.name);
            }
        }
        if now.done < now.tune.notes.len() {
            self.performance = Some(now);
        }
    }

    fn white(i: usize) -> Rect {
        rect(LEFT + i as f32 * WIDTH, TOP, WIDTH - 0.004, 0.23)
    }

    fn black(after: usize) -> Rect {
        rect(LEFT + (after + 1) as f32 * WIDTH - 0.03, TOP, 0.056, 0.13)
    }
}

impl Board for Piano {
    fn shapes(&self) -> Vec<Shape> {
        let lit = |step: u8| self.glow.iter().any(|(s, _)| *s == step);
        let mut shapes = vec![fill(rect(LEFT - 0.01, TOP - 0.02, 0.916, 0.26), ink::DARK)];
        for (i, (step, key)) in WHITE.into_iter().enumerate() {
            let area = Self::white(i);
            shapes.push(fill(area, if lit(step) { ink::PINK } else { Rgba::WHITE }));
            shapes.push(text(key.to_uppercase().to_string(), (middle(area).0, 0.645), 2.4, ink::DEEP));
        }
        for (step, key, after) in BLACK {
            let area = Self::black(after);
            shapes.push(fill(area, if lit(step) { ink::DEEP } else { Rgba::BLACK }));
            shapes.push(text(key.to_uppercase().to_string(), (middle(area).0, 0.55), 2.0, ink::PINK));
        }
        shapes
    }

    fn spots(&self) -> Vec<(Rect, usize)> {
        // The black ones lie on top.
        let black = BLACK.into_iter().map(|(step, _, after)| (Self::black(after), step.into()));
        let white = WHITE.into_iter().enumerate().map(|(i, (step, _))| (Self::white(i), step.into()));
        black.chain(white).collect()
    }

    fn click(&mut self, spot: usize) {
        self.play(spot as u8);
    }

    fn key(&mut self, key: char) {
        let key = key.to_ascii_lowercase();
        let white = WHITE.into_iter().find(|(_, k)| *k == key).map(|(step, _)| step);
        let black = BLACK.into_iter().find(|(_, k, _)| *k == key).map(|(step, ..)| step);
        if let Some(step) = white.or(black) {
            self.play(step);
        }
    }

    fn tick(&mut self, dt: f32, _: Option<(f32, f32)>) {
        self.glow.iter_mut().for_each(|(_, left)| *left -= dt);
        self.glow.retain(|(_, left)| *left > 0.0);
        self.carry_on(dt);
    }

    fn perform(&mut self, recording: Option<&'static str>) {
        self.recording_ended();
        self.performance = None;
        if let Some(name) = recording {
            self.recording = Some((name, Instant::now()));
            return;
        }
        let i = self.next_tune.unwrap_or_else(|| random(TUNES));
        self.next_tune = Some((i + 1) % TUNES);
        self.performance = Some(Performance { tune: tunes::tune(i), clock: 0.0, done: 0 });
    }

    fn recording_ended(&mut self) {
        if let Some((name, since)) = self.recording.take()
            && since.elapsed() >= LONG_ENOUGH
            && !self.performed.contains(&name)
        {
            self.performed.push(name);
        }
    }

    fn is_moving(&self) -> bool {
        !self.glow.is_empty() || self.performance.is_some()
    }

    fn status(&self) -> String {
        if let Some(now) = &self.performance {
            format!("Monika plays {}.", now.tune.name)
        } else if let Some((name, _)) = self.recording {
            format!("Monika plays {name}.")
        } else if self.result().is_none() {
            "Play something: click the keys, or use the letters on them.".into()
        } else {
            "Press Done when you want to hear what she thinks.".into()
        }
    }

    fn result(&self) -> Option<String> {
        const NAMES: [&str; 12] =
            ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
        let names: Vec<&str> =
            self.played.iter().take(60).map(|step| NAMES[usize::from(step % 12)]).collect();
        let user = (self.played.len() >= ENOUGH).then(|| {
            format!("the user played {} notes, starting with {}", self.played.len(), names.join(" "))
        });
        let hers = (!self.performed.is_empty())
            .then(|| format!("she played {} for the user", self.performed.join(" and ")));
        let both: Vec<String> = user.into_iter().chain(hers).collect();
        (!both.is_empty()).then(|| both.join(", and "))
    }

    fn seat(&self) -> Seat {
        Seat::Middle
    }

    fn take_notes(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.sounding)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_clicks_sound() {
        let mut piano = Piano::default();
        "aw?".chars().for_each(|c| piano.key(c));
        piano.click(12);
        assert_eq!(piano.take_notes(), [60, 61, 72]);
        assert!(piano.take_notes().is_empty() && piano.result().is_none());
        "asdfg".chars().for_each(|c| piano.key(c));
        assert!(piano.result().unwrap().ends_with("C C# C C D E F G"));
        piano.tick(1.0, None);
        assert!(!piano.is_moving());
    }

    #[test]
    fn she_plays_every_piece_to_its_end() {
        let mut piano = Piano::default();
        for _ in 0..TUNES {
            piano.perform(None);
            assert!(piano.status().starts_with("Monika plays "));
            let (mut heard, mut time) = (0, 0.0);
            while piano.is_moving() {
                piano.tick(0.05, None);
                heard += piano.take_notes().len();
                time += 0.05;
                assert!(time < 60.0);
            }
            assert!(heard > 40);
        }
        let result = piano.result().unwrap();
        assert!(result.starts_with("she played ") && result.contains("Ode to Joy"));
        assert!(!result.contains("the user played"));

        piano.perform(Some("Your Reality"));
        assert_eq!(piano.status(), "Monika plays Your Reality.");
        piano.recording_ended();
        assert!(!piano.result().unwrap().contains("Your Reality"), "it hardly began");
        let begun = Instant::now().checked_sub(LONG_ENOUGH).unwrap();
        piano.recording = Some(("Your Reality", begun));
        piano.recording_ended();
        assert!(piano.result().unwrap().contains("Your Reality"));
    }
}
