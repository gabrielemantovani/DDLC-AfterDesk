//! Presentation state owned by the controller: what the character looks like, what text
//! is being "typed" into the textbox, and where the window is. Pure data, no rendering.

use super::life::Prop;
use crate::platform::Area;
use crate::character::Character;
use crate::character::profile::{DEFAULT_EXPRESSION, DEFAULT_POSE};

/// The "typewriter" effect for dialogue text.
#[derive(Debug, Clone)]
pub struct Typewriter {
    target: String,
    /// Number of `char`s currently revealed.
    shown: usize,
    total: usize,
    timer: f32,
    chars_per_second: f32,
    typing: bool,
    /// For looping text (the "thinking" dots): how many `char`s stay shown when it
    /// starts over. `None` for normal text, which stops once fully typed.
    loop_from: Option<usize>,
}

impl Default for Typewriter {
    fn default() -> Self {
        Self {
            target: String::new(),
            shown: 0,
            total: 0,
            timer: 0.0,
            chars_per_second: 50.0,
            typing: false,
            loop_from: None,
        }
    }
}

impl Typewriter {
    pub fn set_speed(&mut self, chars_per_second: f32) {
        self.chars_per_second = chars_per_second.max(0.1);
    }

    /// Starts typing `text` from the beginning.
    pub fn say(&mut self, text: &str) {
        self.target = text.to_string();
        self.total = self.target.chars().count();
        self.shown = 0;
        self.timer = 0.0;
        self.typing = true;
        self.loop_from = None;
    }

    /// Shows `prefix` at once, types `text` after it, and keeps typing `text` again from
    /// the start of it until something else is said. Used for "thinking" indicators like
    /// `"... "` or `"Checking for updates... "`.
    pub fn say_looping(&mut self, prefix: &str, text: &str) {
        self.say(&format!("{prefix}{text}"));
        let start = prefix.chars().count();
        self.shown = start;
        self.loop_from = Some(start);
    }

    /// Shows `text` fully, without the typing effect.
    pub fn say_immediately(&mut self, text: &str) {
        if self.target != text {
            self.target = text.to_string();
            self.total = self.target.chars().count();
        }
        self.shown = self.total;
        self.timer = 0.0;
        self.typing = false;
        self.loop_from = None;
    }

    /// Skips to the end of the current text (looping text starts over on the next tick).
    pub fn finish(&mut self) {
        self.shown = self.total;
        self.timer = 0.0;
        self.typing = false;
    }

    pub fn clear(&mut self) {
        self.say_immediately("");
    }

    pub fn tick(&mut self, dt: f32) {
        if self.shown < self.total {
            self.timer += dt;
            let per_char = 1.0 / self.chars_per_second;
            while self.timer >= per_char && self.shown < self.total {
                self.timer -= per_char;
                self.shown += 1;
            }
        } else if let Some(start) = self.loop_from {
            self.shown = start;
            self.timer = 0.0;
            self.typing = true;
        } else {
            self.typing = false;
        }
    }

    pub fn is_typing(&self) -> bool {
        self.typing
    }

    /// Whether there is any text at all (even if none is revealed yet).
    pub fn has_text(&self) -> bool {
        !self.target.is_empty()
    }

    /// The currently revealed part of the text.
    pub fn visible(&self) -> &str {
        match self.target.char_indices().nth(self.shown) {
            Some((byte, _)) => &self.target[..byte],
            None => &self.target,
        }
    }
}

/// Which sprites make up the character right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    pub character: Character,
    pub expression: String,
    pub pose_left: String,
    pub pose_right: String,
    /// One of [`Character::outfits`].
    pub outfit: &'static str,
    pub prop: Option<Prop>,
}

impl Look {
    pub fn new(character: Character) -> Self {
        Self {
            character,
            expression: DEFAULT_EXPRESSION.into(),
            pose_left: DEFAULT_POSE.into(),
            pose_right: DEFAULT_POSE.into(),
            outfit: crate::character::outfits::NORMAL,
            prop: None,
        }
    }
}

/// `from` a little closer to `to`, fast at first; there once it is within `near`.
pub fn ease(from: f32, to: f32, near: f32, dt: f32) -> f32 {
    let next = to + (from - to) * (-12.0 * dt).exp();
    if (next - to).abs() <= near { to } else { next }
}

/// `from` a little closer to `to`, slow at both ends, and how fast it is then (it was `speed`).
pub fn glide(from: f32, to: f32, speed: f32, dt: f32) -> (f32, f32) {
    const RATE: f32 = 14.0;
    let left = from - to;
    let push = (speed + RATE * left) * dt;
    let fade = (-RATE * dt).exp();
    (to + (left + push) * fade, (speed - RATE * push) * fade)
}

/// Window geometry in physical pixels. What is drawn is laid out in a square of `size`, as in
/// the original; `margin` is room for more people on either side of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stage {
    pub x: i32,
    pub y: i32,
    pub size: u32,
    pub margin: u32,
    /// The usable area of the monitor she is on.
    pub area: Area,
    /// Width of the main display, which text outlines are scaled to.
    pub display_width: i32,
    /// The width asked for by [`Stage::make_room`], in squares.
    room: f32,
    /// Where the window was before it grew, and where it went then.
    home: Option<((i32, i32), (i32, i32))>,
    /// Where the window is sliding to.
    going_to: Option<i32>,
}

pub const DEFAULT_SIZE: u32 = 600;
const DEFAULT_RIGHT_MARGIN: i32 = 100;

impl Stage {
    pub fn new(area: Area) -> Self {
        let mut stage = Self {
            x: 0,
            y: 0,
            size: DEFAULT_SIZE,
            area,
            display_width: area.width,
            margin: 0,
            room: 1.0,
            home: None,
            going_to: None,
        };
        stage.reset();
        stage
    }

    /// The largest size that isn't cut off at any side.
    fn max_size(&self) -> i32 {
        self.area.width.min(self.area.height).max(1)
    }

    /// Default size, bottom-right of the screen.
    pub fn reset(&mut self) {
        let center = self.area.left + self.area.width
            - DEFAULT_SIZE as i32 / 2
            - DEFAULT_RIGHT_MARGIN;
        self.place_bottom(center, DEFAULT_SIZE);
    }

    /// Given size, horizontally centred at `center_x`, standing on the bottom of the screen
    /// (on the taskbar, which would cover her buttons).
    pub fn place_bottom(&mut self, center_x: i32, size: u32) {
        let size = (size as i32).min(self.max_size());
        self.size = size as u32;
        (self.margin, self.room) = (0, 1.0);
        self.stand_at(center_x - size / 2);
    }

    /// Stands on the bottom of the screen at `x`, fully inside it.
    fn stand_at(&mut self, x: i32) {
        let (area, size) = (self.area, self.size as i32);
        self.x = self.inside(x);
        (self.home, self.going_to) = (None, None);
        self.y = area.top + area.height - size;
    }

    pub fn room(&self) -> f32 {
        self.room
    }

    pub fn width(&self) -> u32 {
        self.size + self.margin * 2
    }

    fn margin_for(&self, room: f32) -> u32 {
        let spare = (self.area.width.max(0) as u32).saturating_sub(self.size);
        ((self.size as f32 * (room - 1.0)) as u32).min(spare) / 2
    }

    /// `x` for the window, or the nearest place where it isn't cut off.
    fn inside(&self, x: i32) -> i32 {
        x.min(self.area.left + self.area.width - self.width() as i32).max(self.area.left)
    }

    /// From the middle of the square to either side of the window, in squares, once there is
    /// `room`.
    pub fn reach(&self, room: f32) -> f32 {
        0.5 + self.margin_for(room) as f32 / self.size.max(1) as f32
    }

    /// Makes the window `room` squares wide. Nothing on it changes size or moves, unless it
    /// has to slide away from the edge of the screen; it slides back when the room is given up.
    pub fn make_room(&mut self, room: f32) {
        if room == self.room {
            return;
        }
        let at = (self.going_to.unwrap_or(self.x), self.y);
        let home = match self.home {
            _ if self.room == 1.0 => Some((at.0 + self.margin as i32, at.1)),
            Some((home, went)) if went == at => Some(home),
            _ => None, // The user moved her since.
        };
        self.room = room;
        let before = self.margin as i32;
        self.margin = self.margin_for(room);
        let wider = self.margin as i32 - before;
        self.x -= wider;
        let to = match home {
            Some(home) if home.1 == self.y => self.inside(home.0 - self.margin as i32),
            _ => self.inside(at.0 - wider),
        };
        // Exactly where the user had her, even if that was partly off the screen.
        let to = home.filter(|_| room == 1.0).map_or(to, |home| home.0);
        self.home = home.filter(|_| room != 1.0).map(|home| (home, (to, self.y)));
        self.going_to = (to != self.x).then_some(to);
    }

    /// The window is at `x`, `y` now. If that isn't our doing, the user is dragging it.
    pub fn moved(&mut self, x: i32, y: i32) {
        if (x, y) != (self.x, self.y) {
            self.going_to = None;
        }
        (self.x, self.y) = (x, y);
    }

    pub fn is_sliding(&self) -> bool {
        self.going_to.is_some()
    }

    pub fn tick(&mut self, dt: f32) {
        if let Some(to) = self.going_to {
            // Rounded towards the end, or it would never quite get there.
            self.x = to - ease((to - self.x) as f32, 0.0, 1.0, dt) as i32;
            self.going_to = (to != self.x).then_some(to);
        }
    }

    /// Large and centred, used for scripted scenes.
    pub fn place_center_large(&mut self) {
        self.place_bottom(self.area.left + self.area.width / 2, 1000);
    }

    /// Lets the AI move her to `x` (0-100, left to right) and resize her (1-10). With
    /// neither she stays exactly where she is, which may be where the user put her.
    pub fn move_to(&mut self, x: Option<i32>, scale: Option<i32>) {
        if x.is_none() && scale.is_none() {
            return;
        }
        if let Some(scale) = scale {
            let max = (self.area.height as f32 * 0.95).min(self.max_size() as f32);
            let min = (self.area.height as f32 * 0.5).min(max);
            let t = (scale.clamp(1, 10) - 1) as f32 / 9.0;
            let middle = self.x + self.width() as i32 / 2;
            self.size = (min + t * (max - min)).max(1.0) as u32;
            self.margin = self.margin_for(self.room);
            if self.margin > 0 {
                self.x = middle - self.width() as i32 / 2;
            }
        }
        let x = x.map_or(self.x, |percent| {
            self.area.left + (percent.clamp(0, 100) as f32 / 100.0 * self.area.width as f32) as i32
                - self.margin as i32
        });
        self.stand_at(x);
    }

    /// The monitor she is on changed: another one, or its resolution or taskbar. Brings her
    /// back if she no longer fits or ended up off the screen.
    pub fn set_area(&mut self, area: Area) {
        if self.area == area {
            return;
        }
        let standing = self.y + self.size as i32 == self.area.top + self.area.height;
        self.area = area;
        self.size = self.size.min(self.max_size() as u32);
        self.margin = self.margin_for(self.room);
        (self.home, self.going_to) = (None, None);
        const VISIBLE: i32 = 40;
        let size = self.size as i32;
        let off_screen = self.x + (self.width() as i32) < area.left + VISIBLE
            || self.x > area.left + area.width - VISIBLE
            || self.y + size < area.top + VISIBLE
            || self.y > area.top + area.height - VISIBLE;
        if off_screen || standing {
            self.stand_at(self.x);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typewriter_reveals_over_time() {
        let mut t = Typewriter::default();
        t.set_speed(10.0);
        t.say("héllo");
        assert!(t.is_typing());
        assert_eq!(t.visible(), "");
        t.tick(0.25);
        assert_eq!(t.visible(), "hé");
        t.tick(1.0);
        assert_eq!(t.visible(), "héllo");
        t.tick(0.0);
        assert!(!t.is_typing());
    }

    #[test]
    fn looping_text_starts_over_after_prefix() {
        let mut t = Typewriter::default();
        t.set_speed(2.0);
        t.say_looping("Checking for updates", "..");
        assert_eq!(t.visible(), "Checking for updates");
        t.tick(0.5);
        assert_eq!(t.visible(), "Checking for updates.");
        t.tick(0.5);
        assert_eq!(t.visible(), "Checking for updates..");
        // Fully typed: the next tick starts the dots again.
        t.tick(0.0);
        assert_eq!(t.visible(), "Checking for updates");
        assert!(t.is_typing());
        t.tick(0.5);
        assert_eq!(t.visible(), "Checking for updates.");

        // Saying anything else stops the loop.
        t.say_immediately("Hi");
        t.tick(1.0);
        assert_eq!(t.visible(), "Hi");
        assert!(!t.is_typing());
    }

    #[test]
    fn stage_defaults_bottom_right() {
        let s = Stage::new(MAIN);
        // On top of the taskbar.
        assert_eq!((s.x, s.y, s.size), (1220, 440, 600));
    }

    const MAIN: Area = Area {
        left: 0,
        top: 0,
        width: 1920,
        height: 1040,
    };

    /// Whether the whole window is inside the monitor's area.
    fn fits(s: &Stage) -> bool {
        let (a, size) = (s.area, s.size as i32);
        s.x >= a.left
            && s.x + s.width() as i32 <= a.left + a.width
            && s.y >= a.top
            && s.y + size <= a.top + a.height
    }

    fn settle(s: &mut Stage) {
        for _ in 0..200 {
            s.tick(0.016);
        }
        assert!(!s.is_sliding());
    }

    #[test]
    fn a_crowd_gets_a_wider_window() {
        let middle = |s: &Stage| s.x + s.width() as i32 / 2;
        let mut s = Stage::new(MAIN);
        let before = s;
        s.make_room(1.0);
        assert_eq!(s, before);
        for (room, width) in [(1.5, 900), (2.0, 1200), (1.5, 900)] {
            let at = middle(&s);
            s.make_room(room);
            assert_eq!(middle(&s), at, "what is on it stays put at first");
            settle(&mut s);
            assert_eq!((s.width(), s.size, s.y), (width, 600, before.y), "wider, not larger");
            assert_eq!(s.x + width as i32, 1920, "only as far away from the edge as needed");
        }
        s.make_room(1.0);
        settle(&mut s);
        assert_eq!(s, before, "back to the pixel");

        // Moved by the user in the meantime, she stays there.
        s.make_room(2.0);
        settle(&mut s);
        s.moved(100, 50);
        s.make_room(1.0);
        settle(&mut s);
        assert_eq!((s.x, s.y, s.size), (400, 50, 600));

        // Taken hold of while it slides, it stops.
        s.moved(1300, 50);
        s.make_room(2.0);
        s.tick(0.016);
        s.moved(500, 60);
        assert!(!s.is_sliding() && s.x == 500);

        // Never wider than the screen, at any size.
        for scale in [1, 5, 10] {
            s.move_to(Some(90), Some(scale));
            assert!(fits(&s) && s.width() <= 1920 && s.margin > 0, "{s:?}");
        }
    }

    #[test]
    fn she_is_never_cut_off() {
        let portrait = Area {
            left: 3440,
            top: -266,
            width: 1200,
            height: 1872,
        };
        for area in [MAIN, portrait] {
            let mut s = Stage::new(area);
            assert!(fits(&s));
            for x in [0, 50, 100] {
                for scale in [None, Some(1), Some(10)] {
                    s.move_to(Some(x), scale);
                    assert!(fits(&s), "{s:?}");
                }
            }
            s.place_center_large();
            assert!(fits(&s));
        }
    }

    #[test]
    fn she_stays_where_the_user_put_her() {
        let mut s = Stage::new(MAIN);
        (s.x, s.y) = (300, 100);
        s.move_to(None, None);
        assert_eq!((s.x, s.y), (300, 100));

        // Her monitor is unplugged: back onto the one that is left.
        (s.x, s.y) = (4000, 200);
        s.set_area(Area { width: 1600, ..MAIN });
        assert!(fits(&s));
    }
}
