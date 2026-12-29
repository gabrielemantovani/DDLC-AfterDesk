//! Resolving the character's [`Look`] to sprite files, with graceful fallbacks.
//!
//! The original threw (and crashed the app) if a sprite was missing, e.g. when an error
//! story showed Monika in another character's casual outfit. Missing sprites now fall back
//! to the normal outfit / default expression and are logged once.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::character::Character;
use crate::character::outfits::NORMAL;
use crate::character::profile::{
    DEFAULT_EXPRESSION, DEFAULT_POSE, WHOLE_POSE, leaning_sprite, tapping_sprite, turned_head,
};
use crate::controller::Look;
use crate::controller::life::Prop;
use crate::render::frame::{EyeBox, Layer, LidPath, Lids, SHUT};

/// How far Natsuki's head moves to sit on her crossed-arms body.
const CROSSED_ARMS_HEAD: (i64, i64) = (18, 22);

pub struct CharacterSprites {
    /// Stacked from the bottom up.
    pub layers: Vec<Layer>,
    /// To close her eyes with, if they are open and drawings of closed ones fit.
    pub lids: Option<Lids>,
}

/// Faces of the same head with closed eyes, and the parts to take from them for a blink of
/// `face`, checked one by one. Empty where the eyes are closed already or nothing fits: with
/// tears, wild or angry eyes, heads turned aside, and all of Natsuki's.
fn closed_eyes(character: Character, face: &str) -> &'static [(&'static str, &'static [EyeBox])] {
    const MONIKA: &[EyeBox] = &[[403, 258, 466, 306], [492, 258, 556, 306]];
    const SAYORI: &[EyeBox] = &[[402, 288, 446, 338], [480, 278, 560, 334]];
    match (character, face) {
        (Character::Monika, "a" | "b" | "c" | "d" | "e" | "f" | "g" | "h" | "i" | "m" | "n" | "o" | "p") => {
            &[("q", MONIKA)]
        }
        (Character::Yuri, "a" | "b" | "e" | "f" | "hisui" | "y1" | "y3" | "y4" | "y5" | "y6") => {
            &[("k", &[[362, 221, 414, 262], [446, 213, 508, 258]])]
        }
        (Character::Yuri, "g" | "h" | "i" | "j") => {
            &[("k", &[[362, 225, 414, 262], [446, 221, 508, 258]])]
        }
        // Her brows are lower here: only the lids' upper edge is from the first.
        (Character::Yuri, "n" | "o" | "p" | "q" | "s" | "t" | "u" | "v") => &[
            ("k", &[[362, 223, 414, 250], [446, 216, 508, 246]]),
            ("w", &[[362, 236, 414, 262], [446, 232, 508, 258]]),
        ],
        (Character::Yuri, "y2") => &[
            ("k", &[[362, 221, 414, 250], [446, 212, 508, 246]]),
            ("w", &[[362, 236, 414, 262], [446, 232, 508, 258]]),
        ],
        (Character::Sayori, "e" | "y") => &[("s", SAYORI)],
        (
            Character::Sayori,
            "a" | "b" | "c" | "d" | "f" | "g" | "h" | "i" | "j" | "k" | "l" | "m" | "n" | "o" | "x",
        ) => &[("q", SAYORI)],
        _ => &[],
    }
}

/// How her lids come down on the way there, where that has been drawn and checked. The others'
/// are shut at once.
fn lid_paths(character: Character, face: &str) -> Option<&'static [LidPath]> {
    const SHUT: [[(f32, f32); 3]; 2] =
        [[(418.0, 287.0), (434.0, 292.0), (455.0, 285.0)], [(499.0, 284.5), (522.0, 291.0), (541.0, 286.0)]];
    const WIDE: &[LidPath] = &[
        LidPath { open: [(412.0, 284.0), (434.0, 270.0), (456.0, 281.0)], shut: SHUT[0] },
        LidPath { open: [(502.0, 280.0), (524.0, 270.0), (547.0, 285.0)], shut: SHUT[1] },
    ];
    const LOW: &[LidPath] = &[
        LidPath { open: [(412.0, 288.0), (434.0, 274.0), (456.0, 285.0)], shut: SHUT[0] },
        LidPath { open: [(502.0, 284.0), (524.0, 274.0), (547.0, 289.0)], shut: SHUT[1] },
    ];
    match (character, face) {
        (Character::Monika, "m" | "n" | "o" | "p") => Some(LOW),
        (Character::Monika, _) => Some(WIDE),
        _ => None,
    }
}

pub struct SpriteResolver {
    images: PathBuf,
    gui: PathBuf,
    cache: HashMap<PathBuf, bool>,
}

impl SpriteResolver {
    pub fn new(images: PathBuf, gui: PathBuf) -> Self {
        Self {
            images,
            gui,
            cache: HashMap::new(),
        }
    }

    /// Any image of the game's, by its path below `assets`.
    pub fn asset(&self, path: &str) -> PathBuf {
        self.gui.with_file_name(path)
    }

    pub fn textbox(&self) -> PathBuf {
        self.gui.join("textbox.png")
    }

    pub fn popup_frame(&self) -> PathBuf {
        self.gui.join("frame.png")
    }

    /// Background of a choice-menu button.
    pub fn choice_button(&self, hovered: bool) -> PathBuf {
        let state = if hovered { "hover" } else { "idle" };
        self.gui
            .join("button")
            .join(format!("choice_{state}_background.png"))
    }

    /// For what an outfit may do without.
    fn has(&mut self, path: &Path) -> bool {
        *self.cache.entry(path.to_path_buf()).or_insert_with(|| path.is_file())
    }

    fn exists(&mut self, path: &Path) -> bool {
        let known = self.cache.contains_key(path);
        let exists = self.has(path);
        if !exists && !known {
            log::warn!("Sprite not found: {}", path.display());
        }
        exists
    }

    /// First candidate file that exists (or the last candidate if none do).
    fn first_existing(&mut self, candidates: Vec<PathBuf>) -> PathBuf {
        let last = candidates.last().cloned().unwrap_or_default();
        candidates
            .into_iter()
            .find(|p| self.exists(p))
            .unwrap_or(last)
    }

    pub fn character(&mut self, look: &Look) -> CharacterSprites {
        let mut layers = self.layers(look);
        let stem = |path: &Path| path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        // Only some of Monika's clothes have a coffee cup.
        if look.prop == Some(Prop::Coffee) {
            for (path, _) in &mut layers {
                let cup = path.with_file_name(format!("{} cup.png", stem(path)));
                if self.has(&cup) {
                    *path = cup;
                }
            }
        }
        let glasses = (look.prop == Some(Prop::Glasses)).then(|| {
            let name = if layers.len() == 1 { "glasses leaning.png" } else { "glasses.png" };
            self.images.join(look.character.key()).join(name)
        });
        let glasses = glasses.filter(|path| self.has(path));
        layers.extend(glasses.clone().map(|path| (path, (0, 0))));

        let lids = layers.iter().find_map(|(face, _)| {
            let cuts = closed_eyes(look.character, &stem(face)).iter();
            let cuts: Vec<_> =
                cuts.map(|(name, boxes)| (face.with_file_name(format!("{name}.png")), *boxes)).collect();
            let open = lid_paths(look.character, &stem(face)).map(|paths| (face.clone(), paths));
            (!cuts.is_empty()).then_some((cuts, open))
        });
        let lids = lids.filter(|(cuts, _)| cuts.iter().all(|(path, _)| self.has(path)));
        CharacterSprites { layers, lids: lids.map(|(cuts, open)| Lids { cuts, glasses, open, down: SHUT }) }
    }

    fn layers(&mut self, look: &Look) -> Vec<Layer> {
        let dir = self.images.join(look.character.key());
        let casual = look.outfit != NORMAL;
        // Fan art is in folders of its own, under the names of the game's files. The others'
        // casual clothes are the game's.
        let outfit = match (look.character, look.outfit) {
            (_, NORMAL) => dir.clone(),
            (Character::Yuri | Character::Natsuki | Character::Sayori, "casual") => dir.clone(),
            (_, outfit) => dir.join(outfit),
        };
        if let Some(layers) = self.whole_body(&outfit, look, casual) {
            return layers;
        }

        let expression = match look.expression.strip_prefix("2t") {
            Some(face) if casual => format!("2bt{face}"), // Natsuki's turned heads show her collar
            _ => look.expression.clone(),
        };
        let head = self.first_existing(vec![
            dir.join(format!("{expression}.png")),
            dir.join(format!("{DEFAULT_EXPRESSION}.png")),
        ]);

        let mut body = |pose: &str, side: &str| {
            let pose = match pose {
                // Not every outfit of Sayori's has it; her raised hands come closest.
                WHOLE_POSE if look.character == Character::Sayori => "2",
                WHOLE_POSE => DEFAULT_POSE,
                pose => pose,
            };
            let mut candidates = Vec::new();
            if outfit != dir {
                candidates.push(outfit.join(format!("{pose}{side}.png")));
                candidates.push(outfit.join(format!("{DEFAULT_POSE}{side}.png")));
            } else if casual {
                candidates.push(dir.join(format!("{pose}b{side}.png")));
                candidates.push(dir.join(format!("{DEFAULT_POSE}b{side}.png")));
            }
            candidates.push(dir.join(format!("{pose}{side}.png")));
            candidates.push(dir.join(format!("{DEFAULT_POSE}{side}.png")));
            self.first_existing(candidates)
        };
        let body_left = body(&look.pose_left, "l");
        let body_right = body(&look.pose_right, "r");

        // Head first: the collar of Yuri's jumper goes over her neck. An outfit can bring its
        // own heads, with hair that falls over it, or something to wear on the game's.
        let own_head = outfit.join(format!("{expression}.png"));
        let clip = outfit.join("clip.png");
        let files = if outfit != dir && self.has(&own_head) {
            vec![body_left, body_right, own_head]
        } else if outfit != dir && self.has(&clip) {
            vec![head, body_left, body_right, clip]
        } else {
            vec![head, body_left, body_right]
        };
        files.into_iter().map(|file| (file, (0, 0))).collect()
    }

    /// The layers of a pose drawn as one image, or `None` if it isn't one or doesn't go
    /// with this outfit or head.
    fn whole_body(&mut self, outfit: &Path, look: &Look, casual: bool) -> Option<Vec<Layer>> {
        let dir = self.images.join(look.character.key());
        let fan_art = outfit != dir;
        let expression = look.expression.as_str();
        let yuri_turned = look.character == Character::Yuri
            && matches!(expression, "a2" | "b2" | "c2" | "d2" | "e2");
        if look.pose_left != WHOLE_POSE && !yuri_turned {
            return None;
        }
        let body = if casual && !fan_art { "3b" } else { "3" };
        let layers = match look.character {
            Character::Monika => vec![(leaning_sprite(expression), (0, 0))],
            Character::Yuri => vec![(turned_head(expression), (0, 0)), (body, (0, 0))],
            Character::Natsuki if !expression.starts_with("2t") => {
                vec![(body, (0, 0)), (expression, CROSSED_ARMS_HEAD)]
            }
            Character::Sayori if !casual || fan_art => vec![(tapping_sprite(expression), (0, 0))],
            _ => return None,
        };
        let layers: Vec<Layer> = layers
            .into_iter()
            .map(|(name, offset)| {
                // Only what she wears is in the outfit's folder, unless face and all are one.
                let clothes = name == body || matches!(look.character, Character::Monika | Character::Sayori);
                let dir = if clothes { outfit } else { &dir };
                (dir.join(format!("{name}.png")), offset)
            })
            .collect();
        layers
            .iter()
            .all(|(path, _)| if fan_art { self.has(path) } else { self.exists(path) })
            .then_some(layers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every look the model can ask for uses its own files, never a fallback.
    #[test]
    fn every_look_has_its_sprites() {
        let images = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/images");
        if !images.is_dir() {
            return; // the game's images aren't part of the source
        }
        let mut sprites = SpriteResolver::new(images, PathBuf::new());
        for character in Character::ALL {
            let profile = character.profile();
            for outfit in character.outfits() {
                for e in profile.expressions {
                    for p in profile.poses {
                        let mut look = Look::new(character);
                        look.expression = e.code.into();
                        (look.pose_left, look.pose_right) = (p.left.into(), p.right.into());
                        look.outfit = outfit.key;
                        sprites.character(&look);
                    }
                }
            }
        }
        // Where she can be touched depends on whether she leans.
        for outfit in Character::Monika.outfits() {
            let mut look = Look { outfit: outfit.key, ..Look::new(Character::Monika) };
            (look.pose_left, look.pose_right) = (WHOLE_POSE.into(), WHOLE_POSE.into());
            let leans = sprites.character(&look).layers.len() == 1;
            assert_eq!(leans, !crate::controller::touch::ONLY_STANDING.contains(&outfit.key));
        }
        // Fan art can lack the poses drawn as one, own heads and a clip, but not the halves.
        let optional = |path: &Path| {
            let folder = path.parent().and_then(Path::file_name).and_then(|name| name.to_str());
            let file = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
            let halves = ["1l.png", "1r.png", "2l.png", "2r.png"];
            Character::ALL.iter().all(|c| Some(c.key()) != folder) && !halves.contains(&file)
        };
        let missing = sprites.cache.iter().filter(|(path, exists)| !**exists && !optional(path));
        let missing: Vec<_> = missing.collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
}
