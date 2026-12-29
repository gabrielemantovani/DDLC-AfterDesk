//! What Monika plays on the piano: old pieces that belong to everybody, and her own.

use super::random;

/// A piece as notes in order of time: seconds from its start, and semitones above C4.
pub struct Tune {
    pub name: &'static str,
    pub notes: Vec<(f32, i8)>,
}

pub const TUNES: usize = 4;
const REST: i8 = i8::MIN;

/// Number `i` of [`TUNES`].
pub fn tune(i: usize) -> Tune {
    let (name, tick, voices) = match i {
        0 => ("Bach's Prelude in C", 0.17, vec![prelude()]),
        1 => ("Beethoven's Ode to Joy", 0.24, ode()),
        2 => ("Beethoven's Für Elise", 0.19, elise()),
        _ => ("a melody of her own", 0.3, improvised()),
    };
    let mut notes = Vec::new();
    for voice in voices {
        let mut at = 0;
        for (step, length) in voice {
            if step != REST {
                notes.push((f32::from(at) * tick, step));
            }
            at += u16::from(length);
        }
    }
    notes.sort_by(|a, b| a.0.total_cmp(&b.0));
    Tune { name, notes }
}

/// Notes of one hand: which, and for how many ticks until the next.
type Voice = Vec<(i8, u8)>;

fn prelude() -> Voice {
    #[rustfmt::skip]
    const BARS: [[i8; 5]; 11] = [
        [0, 4, 7, 12, 16], [0, 2, 9, 14, 17], [-1, 2, 7, 14, 17], [0, 4, 7, 12, 16],
        [0, 4, 9, 16, 21], [0, 2, 6, 9, 14], [-1, 2, 7, 14, 19], [-1, 0, 4, 7, 12],
        [-3, 0, 4, 7, 12], [-10, -3, 2, 6, 12], [-5, -1, 2, 7, 11],
    ];
    let bar = |b: [i8; 5]| [0, 1, 2, 3, 4, 2, 3, 4].map(|i| (b[i], 1)).repeat(2);
    let end = [(-12, 2), (0, 2), (4, 2), (7, 2), (12, 4)];
    BARS.into_iter().flat_map(bar).chain(end).collect()
}

fn ode() -> Vec<Voice> {
    let start = [
        (4, 2), (4, 2), (5, 2), (7, 2), (7, 2), (5, 2), (4, 2), (2, 2), (0, 2), (0, 2), (2, 2), (4, 2),
    ];
    let open = [(4, 3), (2, 1), (2, 4)];
    let close = [(2, 3), (0, 1), (0, 4)];
    let middle = [
        (2, 2), (2, 2), (4, 2), (0, 2), (2, 2), (4, 1), (5, 1), (4, 2), (0, 2),
        (2, 2), (4, 1), (5, 1), (4, 2), (2, 2), (0, 2), (2, 2), (-5, 4),
    ];
    let right = [&start[..], &open, &start, &close, &middle, &start, &close].concat();
    let line = [-12, -5, -12, -17, -12, -5];
    let left = [
        &line[..], &[-17, -10], &line, &[-17, -12],
        &[-17, -12, -17, -12, -17, -8, -15, -17], &line, &[-17, -12],
    ];
    vec![right, left.concat().into_iter().map(|step| (step, 4)).collect()]
}

fn elise() -> Vec<Voice> {
    let theme = [(16, 1), (15, 1), (16, 1), (11, 1), (14, 1), (12, 1)];
    let answer = [(9, 3), (0, 1), (4, 1), (9, 1), (11, 3)];
    let again = [(4, 1), (8, 1), (11, 1), (12, 3), (4, 1), (16, 1), (15, 1)];
    let end = [(4, 1), (12, 1), (11, 1), (9, 4)];
    let verse = [&theme[..], &answer, &again, &theme, &answer, &end].concat();
    let right = [&[(16, 1), (15, 1)], &verse[..], &[(16, 1), (15, 1)], &verse].concat();

    let minor = [(-15, 1), (-8, 1), (-3, 4)];
    let major = [(-20, 1), (-8, 1), (-4, 4)];
    let silent = [(REST, 6)];
    let verse = [&silent[..], &minor, &major, &minor, &silent, &minor, &major, &minor].concat();
    vec![right, [&[(REST, 2)], &verse[..], &verse].concat()]
}

/// A slow tune over F, G, E minor and A minor that comes home to C, different every time.
fn improvised() -> Vec<Voice> {
    // The bass, and the notes above it that sound well.
    const CHORDS: [(i8, [i8; 4]); 4] = [
        (-7, [5, 9, 12, 16]),
        (-5, [7, 11, 14, 2]),
        (-8, [4, 7, 11, 14]),
        (-3, [9, 12, 16, 4]),
    ];
    const RHYTHMS: [&[u8]; 4] = [&[2, 2, 4], &[3, 1, 4], &[2, 2, 2, 2], &[4, 2, 2]];
    let (mut right, mut left) = (Voice::new(), Voice::new());
    let mut last = 9_i8;
    for bar in 0..12 {
        let (bass, above) = CHORDS[bar % 4];
        left.extend([(bass, 2), (bass + 7, 2), (bass + 12, 4)]);
        for length in RHYTHMS[random(RHYTHMS.len())] {
            // Close to the last note, as if sung, but never the same one.
            let mut near: Vec<i8> = above.into_iter().filter(|step| *step != last).collect();
            near.sort_by_key(|step| step.abs_diff(last));
            last = near[random(2)];
            right.push((last, *length));
        }
    }
    right.extend([(7, 2), (4, 2), (0, 4)]);
    left.extend([(-12, 2), (-5, 6)]);
    vec![right, left]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_hands_end_together_and_stay_on_the_piano() {
        for voices in [ode(), elise(), improvised()] {
            let length = |voice: &Voice| voice.iter().map(|(_, l)| u32::from(*l)).sum::<u32>();
            let (right, left) = (length(&voices[0]), length(&voices[1]));
            assert!(right.abs_diff(left) <= 2, "{right} and {left} ticks");
        }
        for i in 0..TUNES {
            let tune = tune(i);
            let end = tune.notes.last().unwrap().0;
            assert!((15.0..60.0).contains(&end), "{} takes {end} s", tune.name);
            assert!(tune.notes.iter().all(|(_, step)| (-24..=24).contains(step)));
        }
    }
}
