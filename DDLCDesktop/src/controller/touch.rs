//! Where she can be touched, and what she says to it.

use super::Look;
use crate::character::Character;
use crate::character::profile::WHOLE_POSE;
use crate::ui::layout::metrics::TEXTBOX_Y;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Head,
    Nose,
    Hand,
    Shoulder,
}

impl Zone {
    /// "patted Monika's head"
    pub fn done_to(self, who: Character) -> String {
        match self {
            Zone::Head => format!("patted {who}'s head"),
            Zone::Nose => format!("booped {who}'s nose"),
            Zone::Hand => format!("held {who}'s hand"),
            Zone::Shoulder => format!("touched {who}'s shoulder"),
        }
    }
}

/// Left, top, right and bottom in the pixels of the sprites.
type Area = (Zone, [f32; 4]);

/// The size of the sprites.
const SPRITE: f32 = 960.0;
/// Below the textbox she can be seen again.
const TEXTBOX_BOTTOM: f32 = 0.88;
/// About where anybody is, to know who is in front of whom.
const SOMEBODY: [f32; 4] = [330.0, 65.0, 640.0, 960.0];

/// What of her is at `point`, in window sizes from the corner of her sprite. `None`: she isn't
/// there at all. `Some(None)`: she is, but nothing happens.
pub fn zone_at(look: &Look, point: (f32, f32)) -> Option<Option<Zone>> {
    if (TEXTBOX_Y..TEXTBOX_BOTTOM).contains(&point.1) {
        return None;
    }
    let (x, y) = (point.0 * SPRITE, point.1 * SPRITE);
    let inside = |[l, t, r, b]: [f32; 4]| x >= l && x < r && y >= t && y < b;
    let zone = areas(look).into_iter().find(|(_, area)| inside(*area)).map(|(zone, _)| zone);
    (zone.is_some() || inside(SOMEBODY)).then_some(zone)
}

/// Monika's clothes that nobody has drawn her leaning forward in: she stands instead.
pub const ONLY_STANDING: [&str; 5] = ["blue_top", "tunic", "cardigan", "blouse", "jumper"];

/// The first one that fits counts.
pub fn areas(look: &Look) -> Vec<Area> {
    use Zone::*;
    let whole = look.pose_left == WHOLE_POSE;
    let turned = whole || matches!(&*look.expression, "a2" | "b2" | "c2" | "d2" | "e2");
    let raised = |pose: &str| pose == "2";
    match look.character {
        Character::Monika if whole && !ONLY_STANDING.contains(&look.outfit) => vec![
            (Nose, [265.0, 322.0, 365.0, 390.0]),
            (Head, [200.0, 75.0, 480.0, 322.0]),
            (Shoulder, [385.0, 385.0, 510.0, 520.0]),
            (Hand, [430.0, 520.0, 570.0, 640.0]),
        ],
        Character::Monika => vec![
            (Nose, [425.0, 295.0, 530.0, 365.0]),
            (Head, [365.0, 65.0, 595.0, 295.0]),
            if raised(&look.pose_left) {
                (Hand, [160.0, 365.0, 300.0, 495.0])
            } else {
                (Hand, [280.0, 540.0, 395.0, 672.0])
            },
            if raised(&look.pose_right) {
                (Hand, [570.0, 560.0, 740.0, 672.0])
            } else {
                (Hand, [580.0, 540.0, 680.0, 672.0])
            },
            // Lowered, her hands are below the textbox.
            (Hand, [235.0, 845.0, 320.0, 960.0]),
            (Hand, [635.0, 845.0, 725.0, 960.0]),
            (Shoulder, [325.0, 405.0, 425.0, 540.0]),
            (Shoulder, [535.0, 405.0, 640.0, 540.0]),
        ],
        Character::Yuri if turned => vec![
            (Nose, [325.0, 262.0, 420.0, 335.0]),
            (Head, [320.0, 60.0, 590.0, 262.0]),
            (Hand, [320.0, 560.0, 500.0, 672.0]),
            (Shoulder, [320.0, 370.0, 415.0, 490.0]),
            (Shoulder, [530.0, 370.0, 635.0, 490.0]),
        ],
        Character::Yuri => {
            let mut areas = vec![
                (Nose, [370.0, 262.0, 475.0, 330.0]),
                (Head, [330.0, 60.0, 590.0, 262.0]),
            ];
            areas.push(if raised(&look.pose_right) {
                (Hand, [330.0, 390.0, 460.0, 550.0])
            } else {
                (Hand, [545.0, 510.0, 640.0, 672.0])
            });
            areas.push((Shoulder, [335.0, 380.0, 420.0, 500.0]));
            areas.push((Shoulder, [535.0, 380.0, 640.0, 510.0]));
            areas
        }
        Character::Natsuki | Character::Sayori => Vec::new(),
    }
}

/// What she may say, with the face that goes with it, the `times`-th time she is touched
/// since the program was started. Monika teases; Yuri needs a while to get used to it.
#[rustfmt::skip]
pub fn answers(who: Character, zone: Zone, times: usize) -> &'static [(&'static str, &'static str)] {
    if who == Character::Monika {
        return match zone {
            Zone::Head => &[
                ("\"Ahaha, careful with the bow. It took me ages to tie. Well, it took somebody ages to draw.\"", "k"),
                ("\"A headpat from a mouse cursor. I've had stranger days.\"", "j"),
                ("\"Mmm. The club president approves of this motion.\"", "q"),
                ("\"You know I'm supposed to be the one looking after everybody, right?\"", "b"),
                ("\"If you mess up my ponytail, I'm editing your wallpaper. Kidding. Mostly.\"", "a"),
                ("\"That's nice. I felt about forty pixels of it.\"", "e"),
                ("\"Is this what the right mouse button is for? I always wondered.\"", "b"),
                ("Monika tilts her head into the touch, looking rather pleased with herself.", "j"),
            ],
            Zone::Nose => &[
                ("\"Boop yourself! ...I can't reach. That's hardly fair.\"", "l"),
                ("\"Hey! Personal space! Which is about six hundred pixels, in my case.\"", "n"),
                ("\"Did you just boop the president of the Literature Club?\"", "g"),
                ("\"I saw that cursor coming, you know. I let you.\"", "a"),
                ("\"That's not a button. Although I suppose it is now.\"", "b"),
                ("\"Ahaha! Okay, okay. One point to you.\"", "k"),
                ("\"If I sneeze, the whole window moves. You've been warned.\"", "f"),
                ("Monika scrunches up her nose and tries very hard not to laugh.", "l"),
            ],
            Zone::Hand => &[
                ("\"Oh. Hi there. Your cursor is warmer than I expected.\"", "e"),
                ("\"A hand on your side, a hand on mine, and one sheet of glass. Not bad.\"", "j"),
                ("\"Careful, these fingers play piano.\"", "a"),
                ("\"Somebody wrote a click handler for this. I think that's sweet.\"", "b"),
                ("\"Shall we shake on it? I don't know on what. We'll think of something.\"", "k"),
                ("\"I've read about this in poems. They left out the mouse.\"", "r"),
                ("\"You can let go whenever you need the mouse back. I know how it is.\"", "e"),
                ("Monika gives your cursor a small squeeze.", "j"),
            ],
            Zone::Shoulder => &[
                ("\"Yes? You have my attention.\"", "b"),
                ("\"Tapping on the shoulder from the front. Bold.\"", "a"),
                ("\"I'm right here. I'm on your desktop, where else would I go?\"", "l"),
                ("\"Hm? Did you want something, or were you just checking that I'm solid?\"", "g"),
                ("\"That's the good shoulder. It carries the whole club.\"", "k"),
                ("\"You could also just left-click, you know. But this is friendlier.\"", "e"),
                ("\"Is there lint on me? Please say it isn't a dead pixel.\"", "p"),
                ("Monika looks at your cursor on her shoulder, then up at you, one eyebrow raised.", "f"),
            ],
        };
    }
    match (zone, times) {
        (Zone::Head, 0..3) => &[
            ("\"W-wha... my hair? Is there something in it?\"", "n"),
            ("\"Ah! You startled me. I was somewhere else entirely...\"", "p"),
            ("\"U-um... I'm not used to that. It's fine! It's just... sudden.\"", "q"),
            ("\"Oh... I... should I be doing something? With my hands?\"", "o"),
            ("Yuri goes very still, her eyes wide, like a cat deciding what to think.", "t"),
        ],
        (Zone::Head, 3..8) => &[
            ("\"Again...? N-no, I didn't say to stop.\"", "o"),
            ("\"It's a little embarrassing. But not unpleasant.\"", "s"),
            ("\"You're gentle about it. Thank you for that.\"", "u"),
            ("\"I lost my place on the page. That's all right, I know this chapter.\"", "s"),
            ("Yuri lowers her eyes, but she leans a little closer.", "l"),
        ],
        (Zone::Head, _) => &[
            ("\"Mm. That's calming, like rain on a window.\"", "k"),
            ("\"I've stopped jumping when you do that. Have you noticed?\"", "a"),
            ("\"It's peaceful. I could read like this.\"", "c"),
            ("\"My shoulders have come down from my ears. I think that's your doing.\"", "m"),
            ("\"Nobody warns you how nice a quiet moment can be.\"", "u"),
            ("Yuri closes her eyes and lets out a slow breath.", "w"),
        ],
        (Zone::Nose, 0..3) => &[
            ("\"Eep! M-my nose?\"", "p"),
            ("\"What was that for? I... have I got ink on my face?\"", "n"),
            ("\"I didn't see that coming at all...\"", "t"),
            ("\"Th-that's not in any of the etiquette books I've read.\"", "q"),
            ("Yuri covers her nose with both hands and blinks at you.", "o"),
        ],
        (Zone::Nose, 3..8) => &[
            ("\"Y-you did it again. I should have seen the signs.\"", "q"),
            ("\"Is there a proper response to this? I'd like to look it up.\"", "s"),
            ("\"I was braced for it this time. It didn't help.\"", "o"),
            ("\"Hehe... you're being silly.\"", "u"),
            ("Yuri wrinkles her nose, trying to keep a serious face. It doesn't last.", "s"),
        ],
        (Zone::Nose, _) => &[
            ("\"Hehe. I had a feeling you were about to.\"", "d"),
            ("\"In a novel, this would be foreshadowing.\"", "b"),
            ("\"I've come to expect it. It's like punctuation.\"", "c"),
            ("\"Very well. You may have that one.\"", "a"),
            ("\"I would return the gesture, but I'd have to find your nose first.\"", "m"),
            ("Yuri laughs softly and doesn't even flinch.", "d"),
        ],
        (Zone::Hand, 0..3) => &[
            ("\"Oh...! M-my hands are cold, I'm sorry...\"", "n"),
            ("\"Ah... I... you're holding... yes. All right.\"", "q"),
            ("\"I never know what to do with my hands. I suppose this is... something.\"", "o"),
            ("\"P-please don't mind if they shake a little.\"", "v"),
            ("Yuri looks at her hand, then away, her cheeks turning pink.", "o"),
        ],
        (Zone::Hand, 3..8) => &[
            ("\"They're not shaking as much this time.\"", "s"),
            ("\"Your hand is steady. It helps.\"", "u"),
            ("\"I don't mind this. I wanted you to know that.\"", "s"),
            ("\"It's easier than talking, sometimes.\"", "l"),
            ("Yuri's fingers relax, one after the other.", "u"),
        ],
        (Zone::Hand, _) => &[
            ("\"This is comfortable. There's no need to say anything.\"", "c"),
            ("\"My hands are warm for once. How unusual.\"", "a"),
            ("\"I can turn the pages with the other one, so take your time.\"", "m"),
            ("\"It feels ordinary now. I mean that as high praise.\"", "u"),
            ("\"Thank you. That's a kind thing to do.\"", "c"),
            ("Yuri gives a small, sure squeeze back.", "m"),
        ],
        (Zone::Shoulder, 0..3) => &[
            ("\"Y-yes? I'm sorry, was I in the way?\"", "n"),
            ("\"Ah! I didn't hear you. I get so absorbed...\"", "p"),
            ("\"Did you need me? I-I'm listening.\"", "v"),
            ("\"Oh, it's only you. I mean... not only. I mean, hello.\"", "q"),
            ("Yuri jumps a little and straightens her back.", "t"),
        ],
        (Zone::Shoulder, 3..8) => &[
            ("\"Hm? Oh. Hello again.\"", "s"),
            ("\"I only jumped a little that time.\"", "q"),
            ("\"You could say my name, too. But this is all right.\"", "u"),
            ("\"Yes? I was only thinking. It can wait.\"", "a"),
            ("Yuri glances at her shoulder and smiles to herself.", "u"),
        ],
        (Zone::Shoulder, _) => &[
            ("\"I knew it was you.\"", "a"),
            ("\"I'm here. Just daydreaming, in complete sentences.\"", "c"),
            ("\"Hello. You've a light touch, you know.\"", "u"),
            ("\"Is it time to stretch? You're probably right.\"", "b"),
            ("\"Mm? Go on. You have all my attention.\"", "a"),
            ("Yuri turns towards you without a trace of surprise.", "c"),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touches_follow_the_pose_and_miss_the_rest() {
        let mut look = Look::new(Character::Monika);
        let at = |look: &Look, x: f32, y: f32| zone_at(look, (x / SPRITE, y / SPRITE));
        assert_eq!(at(&look, 476.0, 150.0), Some(Some(Zone::Head)));
        assert_eq!(at(&look, 476.0, 325.0), Some(Some(Zone::Nose)));
        assert_eq!(at(&look, 476.0, 600.0), Some(None), "her waistcoat");
        assert_eq!(at(&look, 230.0, 430.0), None, "beside her");
        assert_eq!(at(&look, 476.0, 700.0), None, "the textbox");
        assert_eq!(at(&look, 280.0, 900.0), Some(Some(Zone::Hand)), "below the textbox");
        look.pose_left = "2".into();
        assert_eq!(at(&look, 230.0, 430.0), Some(Some(Zone::Hand)));
        (look.pose_left, look.pose_right) = (WHOLE_POSE.into(), WHOLE_POSE.into());
        assert_eq!(at(&look, 310.0, 350.0), Some(Some(Zone::Nose)));
        assert_eq!(at(&Look::new(Character::Sayori), 476.0, 150.0), Some(None));
    }

    #[test]
    fn every_answer_has_a_face_of_hers() {
        for who in [Character::Monika, Character::Yuri] {
            let faces = who.profile().expressions;
            for zone in [Zone::Head, Zone::Nose, Zone::Hand, Zone::Shoulder] {
                for (line, face) in [0, 3, 8].iter().flat_map(|times| answers(who, zone, *times)) {
                    assert!(faces.iter().any(|e| e.code == *face), "{face}: {line}");
                    assert!(line.chars().count() <= 100, "too long to read in passing: {line}");
                }
            }
        }
    }
}
