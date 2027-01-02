//! What she does between lines: blinking, breathing, changing her face softly, reacting to
//! the right mouse button, and small habits of her own. None of it asks the AI anything; the
//! next reply only hears that it happened.

use std::collections::VecDeque;
use std::f32::consts::PI;
use std::ops::Range;
use std::time::{Duration, Instant};

use chrono::Timelike;

use super::habits::{HABITS, Habit};
use super::touch::{Zone, answers, zone_at};
use super::{Controller, Look, Menu, Typewriter, user_is_free};
use crate::character::Character;
use crate::render::frame::{FINE, SHUT};
use crate::util::random_below;

/// Who closes her eyes little by little and moves by parts of a pixel. The others need lid
/// lines of their own in `closed_eyes` first.
const SMOOTH: &[Character] = &[Character::Monika];
/// Her lids come down, stay shut and go up again, in seconds.
const LIDS: [f32; 3] = [0.10, 0.06, 0.16];
const SOFT_FADE: Duration = Duration::from_millis(240);
/// How long a walking figure is exposed for, like by a camera, in seconds.
const SHUTTER: f32 = 0.012;

const FRAME: Duration = Duration::from_millis(16);
const FADE: Duration = Duration::from_millis(160);
/// The others' are shut at once: half-faded lids show a second, ghostly pair of eyes.
const EYES_CLOSED: Duration = Duration::from_millis(180);
/// From one blink to the next, in milliseconds, and in how many of 100 a second follows at once.
const BETWEEN_BLINKS: Range<u64> = 4000..8000;
const DOUBLE_BLINKS: u64 = 1;
const BEFORE_SECOND_BLINK: Duration = Duration::from_millis(140);
const NUDGE: Duration = Duration::from_millis(450);
/// In and out: out takes a little longer.
const BREATH_IN: f32 = 3.0;
const BREATH_SECONDS: f32 = 7.0;
/// How far she sinks between breaths, in window sizes. Only down: moved up, there would be a
/// gap below her.
const BREATH_DEPTH: f32 = 0.003;
/// How often to look whether a full-screen app has gone, or the user has come back.
const RECHECK: Duration = Duration::from_secs(3);
/// Touched again sooner than this, she only moves: her line can be read first.
const BETWEEN_LINES: Duration = Duration::from_millis(1500);
/// How long she keeps the coffee or the glasses.
const PROP_FOR: Duration = Duration::from_secs(15 * 60);
const HABITS_A_DAY: u32 = 2;
/// She doesn't start one this soon after anything was said.
const PAUSE_BEFORE_HABIT: Duration = Duration::from_secs(4 * 60);

fn habit_delay() -> Duration {
    Duration::from_secs(40 * 60 + random_below(80 * 60))
}

/// Something in her hands or on her face, where there is a drawing of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prop {
    Coffee,
    Glasses,
}

struct Body {
    /// As she is shown now, with the face of a reaction.
    look: Look,
    before: Option<(Look, Instant)>,
    blink_at: Instant,
    closed_until: Option<Instant>,
    blinked_twice: bool,
    nudge: Option<(Zone, Instant)>,
}

struct Reaction {
    who: Character,
    face: &'static str,
    /// Shown in place of whatever the textbox holds, which comes back after it.
    line: Option<Typewriter>,
    since: Instant,
    until: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Event {
    Touch(Character, Zone),
    Habit(&'static str),
}

#[derive(Default)]
pub struct Life {
    bodies: Vec<Body>,
    /// How long they have been breathing, without the pauses.
    breath: Duration,
    ticked: Option<Instant>,
    /// Whether the user can see her, and when that was found out.
    free: Option<(bool, Instant)>,
    wake: Option<Instant>,
    /// Pixels everybody has sunk by; each breathes a little out of step.
    sunk: Vec<(Character, f32)>,
    reaction: Option<Reaction>,
    /// Whom the right mouse button is down on, and where.
    held: Option<(Character, Zone)>,
    /// The last lines, so that they don't come again soon.
    recent: VecDeque<&'static str>,
    touches: Vec<(Character, usize)>,
    /// What the next reply is to hear of, and what the one being written was told.
    events: Vec<Event>,
    told: Vec<Event>,
    habit_at: Option<Instant>,
    prop: Option<(Prop, Instant)>,
}

/// Somebody on screen, ready to be drawn.
pub struct Figure<'a> {
    pub look: &'a Look,
    pub x: f32,
    /// The look before, and how much of it still shows.
    pub before: Option<(&'a Look, f32)>,
    /// How far her lids are down: 0 to [`SHUT`].
    pub lids: u8,
    /// Pixels to the right and down.
    pub nudge: (f32, f32),
    /// See [`crate::render::SpriteItem::smear`].
    pub smear: f32,
}

/// Whether she moves by parts of a pixel.
pub(super) fn is_smooth(character: Character) -> bool {
    SMOOTH.contains(&character)
}

/// From 0 to 1, slow at both ends.
fn eased(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

fn blink_time(character: Character) -> Duration {
    if is_smooth(character) { Duration::from_secs_f32(LIDS.iter().sum()) } else { EYES_CLOSED }
}

/// How far her lids are down with so much of the blink to go.
fn lids_down(character: Character, left: Duration) -> u8 {
    if !is_smooth(character) {
        return SHUT;
    }
    let [down, _, up] = LIDS;
    let left = left.as_secs_f32();
    let into = LIDS.iter().sum::<f32>() - left;
    (eased((into / down).min(left / up)) * SHUT as f32).round() as u8
}

fn sunk_by(breath: f32, character: Character, size: u32) -> f32 {
    let out_of_step = character as usize as f32 * 0.23;
    let depth = (size as f32 * BREATH_DEPTH).round();
    let into = (breath / BREATH_SECONDS + out_of_step).fract() * BREATH_SECONDS;
    let up = if into < BREATH_IN {
        into / BREATH_IN
    } else {
        1.0 - (into - BREATH_IN) / (BREATH_SECONDS - BREATH_IN)
    };
    let fine = if is_smooth(character) { FINE as f32 } else { 1.0 };
    (depth * (1.0 + (PI * up).cos()) / 2.0 * fine).round() / fine
}

/// Until she is to be drawn lower or higher.
fn next_breath(breath: f32, character: Character, size: u32) -> Duration {
    let now = sunk_by(breath, character, size);
    let steps = (BREATH_SECONDS / 0.02) as u32;
    let after = (1..steps).map(|i| i as f32 * 0.02);
    let next = after.into_iter().find(|t| sunk_by(breath + t, character, size) != now);
    Duration::from_secs_f32(next.unwrap_or(BREATH_SECONDS))
}

/// Where a touch moves her, in window sizes.
fn nudged(who: Character, zone: Zone, for_: Duration) -> (f32, f32) {
    let there_and_back = (PI * (for_.as_secs_f32() / NUDGE.as_secs_f32()).min(1.0)).sin();
    let there_and_back = if is_smooth(who) { eased(there_and_back) } else { there_and_back };
    let (x, y) = match zone {
        Zone::Head => (0.0, 0.012),
        Zone::Nose => (0.007, 0.004),
        Zone::Hand => (-0.005, 0.0),
        Zone::Shoulder => (0.005, 0.002),
    };
    (x * there_and_back, y * there_and_back)
}

impl Controller {
    /// Everybody on screen, as they are to be drawn.
    pub fn figures(&self) -> Vec<Figure<'_>> {
        let now = Instant::now();
        let size = self.stage.size as f32;
        let mut figures = Vec::new();
        for (plain, x) in self.people() {
            let who = plain.character;
            let Some(body) = self.life.bodies.iter().find(|b| b.look.character == who) else {
                // She has only just come in.
                figures.push(Figure { look: plain, x, before: None, lids: 0, nudge: (0.0, 0.0), smear: 0.0 });
                continue;
            };
            let smooth = is_smooth(who) && self.config.animations;
            let share = |since: Instant| {
                let past = now.saturating_duration_since(since).as_secs_f32();
                if smooth { 1.0 - eased(past / SOFT_FADE.as_secs_f32()) } else { 1.0 - past / FADE.as_secs_f32() }
            };
            let before = body.before.as_ref().map(|(look, since)| (look, share(*since)));
            let (dx, dy) = body.nudge.map_or((0.0, 0.0), |(zone, since)| {
                nudged(who, zone, now.saturating_duration_since(since))
            });
            let sunk = self.life.sunk.iter().find(|(c, _)| *c == who).map_or(0.0, |(_, by)| *by);
            let (dx, dy) = (dx * size, dy * size);
            let walking = self.pace.iter().find(|(c, _)| *c == who).map_or(0.0, |(_, by)| by.abs());
            let moves = smooth && (dx != 0.0 || walking > 0.0);
            figures.push(Figure {
                look: &body.look,
                x,
                before: before.filter(|(_, share)| *share > 0.0),
                lids: body.closed_until.map_or(0, |at| lids_down(who, at.saturating_duration_since(now))),
                nudge: if smooth { (dx, dy + sunk) } else { (dx.round(), dy.round() + sunk) },
                smear: if moves { (walking * size * SHUTTER).max(1.0) } else { 0.0 },
            });
        }
        figures
    }

    /// Her line about a touch or a habit, shown in place of the rest of the textbox.
    pub fn aside(&self) -> Option<&Typewriter> {
        self.life.reaction.as_ref()?.line.as_ref()
    }

    pub(super) fn is_saying_aside(&self) -> bool {
        self.aside().is_some_and(Typewriter::is_typing)
    }

    /// Who the aside is from.
    pub(super) fn aside_by(&self) -> Option<Character> {
        self.life.reaction.as_ref().filter(|r| r.line.is_some()).map(|r| r.who)
    }

    pub(super) fn end_aside(&mut self) {
        self.life.reaction = None;
    }

    /// How long until something moves by itself.
    pub fn next_motion(&self) -> Option<Duration> {
        self.life.wake.map(|at| at.saturating_duration_since(Instant::now()))
    }

    pub(super) fn tick_life(&mut self, dt: f32, now: Instant) {
        let quiet = !self.can_start_turn();
        let life = &mut self.life;
        if !self.window_visible {
            life.held = None;
        }
        if let Some(reaction) = &mut life.reaction {
            if life.held.is_some_and(|(_, zone)| zone == Zone::Hand) {
                reaction.until = reaction.until.max(now + Duration::from_millis(500));
            }
            if quiet {
                reaction.line = None; // Something else is being said, or the user is typing.
            }
            if let Some(line) = &mut reaction.line {
                line.tick(dt);
            }
        }
        life.reaction.take_if(|reaction| now >= reaction.until);
        life.prop.take_if(|(_, until)| now >= *until);

        let animated = self.config.animations && self.window_visible;
        if animated && life.free.is_none_or(|(_, at)| now >= at + RECHECK) {
            life.free = Some((user_is_free(), now));
        }
        let moving = animated && self.popup.is_none() && self.life.free.is_some_and(|(free, _)| free);
        self.dress_bodies(moving, now);

        let size = self.stage.size;
        let breathing = moving && self.board().is_none();
        let life = &mut self.life;
        if breathing && let Some(before) = life.ticked {
            // After a pause it goes on from where it was.
            life.breath += now.saturating_duration_since(before).min(Duration::from_secs(1));
        }
        life.ticked = Some(now).filter(|_| breathing);
        let breath = life.breath.as_secs_f32();
        let everybody = life.bodies.iter().map(|b| b.look.character);
        life.sunk = if self.config.animations {
            everybody.clone().map(|c| (c, sunk_by(breath, c, size))).collect()
        } else {
            Vec::new()
        };

        let mut wake: Vec<Instant> = life.reaction.iter().map(|r| r.until).collect();
        if breathing {
            wake.extend(everybody.map(|c| now + next_breath(breath, c, size)));
        }
        if animated {
            wake.push(now + RECHECK);
        }
        for body in &life.bodies {
            let blinks = body.closed_until.is_some() && is_smooth(body.look.character);
            if body.before.is_some() || body.nudge.is_some() || blinks {
                wake.push(now + FRAME);
            } else if moving {
                wake.push(body.closed_until.unwrap_or(body.blink_at));
            }
        }
        life.wake = wake.into_iter().min().filter(|_| self.window_visible);
    }

    /// Fades to new looks, and opens and closes eyes.
    fn dress_bodies(&mut self, moving: bool, now: Instant) {
        let main = self.config.character;
        let mut looks: Vec<Look> = self.people().into_iter().map(|(look, _)| look.clone()).collect();
        let life = &mut self.life;
        for look in &mut looks {
            if let Some(reaction) = life.reaction.as_ref().filter(|r| r.who == look.character) {
                look.expression = reaction.face.into();
            }
            if look.character == main {
                look.prop = life.prop.map(|(prop, _)| prop);
            }
        }
        life.bodies.retain(|body| looks.iter().any(|look| look.character == body.look.character));
        let next_blink = || {
            let Range { start, end } = BETWEEN_BLINKS;
            Duration::from_millis(start + random_below(end - start))
        };
        for look in looks {
            let Some(body) = life.bodies.iter_mut().find(|b| b.look.character == look.character) else {
                life.bodies.push(Body {
                    look,
                    before: None,
                    blink_at: now + next_blink(),
                    closed_until: None,
                    blinked_twice: false,
                    nudge: None,
                });
                continue;
            };
            if body.look != look {
                let before = std::mem::replace(&mut body.look, look);
                body.before = moving.then_some((before, now));
                body.closed_until = None;
            }
            let who = body.look.character;
            let fade = if is_smooth(who) { SOFT_FADE } else { FADE };
            body.before.take_if(|(_, since)| !moving || now >= *since + fade);
            body.nudge.take_if(|(_, since)| !moving || now >= *since + NUDGE);
            if !moving {
                body.closed_until = None;
            } else if body.closed_until.is_some_and(|until| now >= until) {
                body.closed_until = None;
                body.blinked_twice = !body.blinked_twice && random_below(100) < DOUBLE_BLINKS;
                body.blink_at = now
                    + if body.blinked_twice { BEFORE_SECOND_BLINK } else { next_blink() };
            } else if body.closed_until.is_none() && body.before.is_none() && now >= body.blink_at {
                body.closed_until = Some(now + blink_time(who));
            }
        }
    }

    // ----------------------------------------------------------------------------------
    // The right mouse button
    // ----------------------------------------------------------------------------------

    /// Whom of the two who mind it, and where, a touch at `point` (in window sizes) is on.
    fn touched(&self, point: (f32, f32)) -> Option<(Character, Zone)> {
        let ready = self.config.touch
            && self.popup.is_none()
            && self.menu == Menu::Main
            && !self.is_occupied()
            && !self.in_disclaimer
            && !self.recovering_from_error;
        // The one who talks is in front of the others.
        let mut people = self.people();
        people.sort_by_key(|(look, _)| !self.has_the_word(look.character));
        people
            .into_iter()
            .filter(|_| ready)
            .find_map(|(look, x)| Some((look.character, zone_at(look, (point.0 - x, point.1))?)))
            .and_then(|(who, zone)| Some((who, zone?)))
    }

    /// The right button went down at `point`.
    pub fn touch(&mut self, point: (f32, f32)) {
        let Some((who, zone)) = self.touched(point) else {
            return;
        };
        let now = Instant::now();
        self.life.held = Some((who, zone));
        self.nudge(who, zone, now);
        self.life.events.push(Event::Touch(who, zone));
        self.last_activity = now;
        let life = &mut self.life;
        if life.reaction.as_ref().is_some_and(|r| r.who == who && now < r.since + BETWEEN_LINES) {
            return;
        }
        let known = life.touches.iter().position(|(c, _)| *c == who);
        let known = known.unwrap_or_else(|| {
            life.touches.push((who, 0));
            life.touches.len() - 1
        });
        let times = life.touches[known].1;
        life.touches[known].1 += 1;
        let answers = answers(who, zone, times);
        let line = self.fresh_line(answers.iter().map(|(line, _)| *line));
        let face = answers.iter().find(|(l, _)| *l == line).map_or("a", |(_, face)| face);
        self.react(who, face, line, now);
    }

    /// The pointer moved with the right button down: stroking her hair goes on.
    pub fn stroke(&mut self, point: (f32, f32)) {
        let now = Instant::now();
        if let Some((who, Zone::Head)) = self.life.held
            && self.touched(point) == Some((who, Zone::Head))
            && self.life.bodies.iter().all(|body| body.nudge.is_none())
        {
            self.nudge(who, Zone::Head, now);
        }
    }

    pub fn let_go(&mut self) {
        self.life.held = None;
    }

    fn nudge(&mut self, who: Character, zone: Zone, now: Instant) {
        if let Some(body) = self.life.bodies.iter_mut().find(|b| b.look.character == who) {
            body.nudge = Some((zone, now)).filter(|_| self.config.animations);
        }
    }

    /// One of `lines` that hasn't been said lately, or the one said longest ago.
    fn fresh_line(&mut self, lines: impl Iterator<Item = &'static str>) -> &'static str {
        let recent = &mut self.life.recent;
        let age = |line: &&str| recent.iter().rev().position(|r| r == line).unwrap_or(usize::MAX);
        let mut lines: Vec<&'static str> = lines.collect();
        let oldest = lines.iter().map(age).max().unwrap_or(0);
        lines.retain(|line| age(line) == oldest);
        let line = lines[random_below(lines.len() as u64) as usize];
        recent.push_back(line);
        if recent.len() > 60 {
            recent.pop_front();
        }
        line
    }

    fn react(&mut self, who: Character, face: &'static str, line: &'static str, now: Instant) {
        let mut until = Duration::from_secs(3);
        // Never over something she is saying or the user is writing.
        let line = self.can_start_turn().then(|| {
            until += Duration::from_millis(65 * line.chars().count() as u64);
            let mut aside = Typewriter::default();
            aside.say(line);
            aside
        });
        self.life.reaction = Some(Reaction { who, face, line, since: now, until: now + until });
    }

    // ----------------------------------------------------------------------------------
    // Her own habits
    // ----------------------------------------------------------------------------------

    pub(super) fn maybe_habit(&mut self) {
        let now = Instant::now();
        let at = *self.life.habit_at.get_or_insert_with(|| now + habit_delay());
        if now < at
            || !self.config.animations
            || !self.may_speak_up()
            || !self.window_visible
            || self.talk_game.is_some()
            || self.last_activity.elapsed() < PAUSE_BEFORE_HABIT
            || !self.can_start_turn()
            || !user_is_free()
        {
            return;
        }
        self.life.habit_at = Some(now + habit_delay());
        let clock = chrono::Local::now().naive_local();
        let main = self.config.character;
        let fitting = |h: &&Habit| h.who == main && h.hours.contains(&clock.hour());
        let habits: Vec<&'static Habit> = HABITS.iter().filter(fitting).collect();
        if habits.is_empty() || !self.services.keepsakes.count_habit(clock.date(), HABITS_A_DAY) {
            return;
        }
        let line = self.fresh_line(habits.iter().flat_map(|h| h.lines).copied());
        if let Some(habit) = habits.into_iter().find(|h| h.lines.contains(&line)) {
            self.start_habit(habit, line, now);
        }
    }

    fn start_habit(&mut self, habit: &'static Habit, line: &'static str, now: Instant) {
        log::info!("A habit: {}", habit.what);
        (self.look.pose_left, self.look.pose_right) = (habit.pose.0.into(), habit.pose.1.into());
        self.life.prop = habit.prop.map(|prop| (prop, now + PROP_FOR));
        self.life.events.push(Event::Habit(habit.what));
        self.react(habit.who, habit.face, line, now);
    }

    // ----------------------------------------------------------------------------------
    // What the next reply hears of it
    // ----------------------------------------------------------------------------------

    pub(super) fn what_happened(&mut self) -> Option<String> {
        let life = &mut self.life;
        life.told.append(&mut life.events);
        let user = self.config.display_user_name();
        let mut happened: Vec<(Event, usize)> = Vec::new();
        for event in &life.told {
            match happened.iter_mut().find(|(known, _)| known == event) {
                Some((_, times)) => *times += 1,
                None => happened.push((*event, 1)),
            }
        }
        if happened.is_empty() {
            return None;
        }
        let events: Vec<String> = happened
            .into_iter()
            .map(|(event, times)| match event {
                Event::Habit(what) => what.to_string(),
                Event::Touch(who, zone) => {
                    let often = if times > 1 { format!(" {times} times") } else { String::new() };
                    format!("{user} {}{often}", zone.done_to(who))
                }
            })
            .collect();
        Some(format!(
            "Since the last reply, on screen: {}. She has already reacted to that, so it is only \
             mentioned if it fits.",
            events.join("; ")
        ))
    }

    /// The reply that was told of it is in.
    pub(super) fn has_heard(&mut self) {
        self.life.told.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::controller;
    use super::super::{ButtonAction, Phase};
    use super::*;
    use crate::ai::Interaction;

    const HEAD: (f32, f32) = (0.45, 0.15); // Yuri's

    fn later(c: &mut Controller, now: &mut Instant, ms: u64) {
        *now += Duration::from_millis(ms);
        c.tick_life(0.02, *now);
    }

    #[test]
    fn she_blinks_now_and_then_and_only_when_seen() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        let mut now = Instant::now();
        let mut blinks = 0;
        let mut depths = std::collections::BTreeSet::new();
        let mut closed = false;
        for _ in 0..3000 {
            later(&mut c, &mut now, 20); // A minute
            let is_closed = c.life.bodies[0].closed_until.is_some();
            blinks += usize::from(is_closed && !closed);
            closed = is_closed;
            depths.insert(c.life.sunk[0].1 as i32);
            assert_eq!(c.life.sunk[0].1.fract(), 0.0);
            assert!(c.life.wake.unwrap() > now);
        }
        assert!((6..=16).contains(&blinks), "{blinks}");
        assert_eq!(depths.into_iter().collect::<Vec<_>>(), [0, 1, 2]);

        c.window_visible = false;
        later(&mut c, &mut now, 10_000);
        assert!(c.life.wake.is_none() && c.life.bodies[0].closed_until.is_none());
        c.window_visible = true;
        c.press(ButtonAction::ToggleAnimations);
        later(&mut c, &mut now, 10_000);
        assert!(c.life.wake.is_none() && c.life.sunk.is_empty(), "nothing wakes the app");
        c.look.expression = "n".into();
        later(&mut c, &mut now, 10);
        assert!(c.life.bodies[0].before.is_none() && c.figures()[0].look.expression == "n");
    }

    #[test]
    fn monika_moves_smoothly() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        c.config.character = Character::Monika;
        c.look = Look::new(Character::Monika);
        let mut now = Instant::now();
        let mut depths = std::collections::BTreeSet::new();
        for _ in 0..400 {
            later(&mut c, &mut now, 20);
            depths.insert((c.life.sunk[0].1 * 100.0) as i32);
        }
        assert_eq!(depths.into_iter().collect::<Vec<_>>(), [0, 25, 50, 75, 100, 125, 150, 175, 200]);

        let blink = blink_time(Character::Monika);
        let lids: Vec<u8> = (0..=320u64)
            .step_by(16)
            .map(|ms| lids_down(Character::Monika, blink.saturating_sub(Duration::from_millis(ms))))
            .collect();
        assert_eq!((lids[0], lids[8], lids[20]), (0, SHUT, 0));
        let shut = lids.iter().position(|down| *down == SHUT).unwrap();
        assert!(lids[..shut].is_sorted() && lids[shut..].iter().rev().is_sorted() && shut >= 4, "{lids:?}");
        assert_eq!(lids_down(Character::Yuri, Duration::from_millis(1)), SHUT, "at once");

        // To a new place: slowly off, slowly there, and never past it.
        c.tick_seating(0.0);
        c.spots[0].1 = -0.5;
        let mut path = vec![-0.5];
        while path.len() < 200 && *path.last().unwrap() != 0.0 {
            c.tick_seating(0.016);
            path.push(c.spots[0].1);
        }
        let steps: Vec<f32> = path.windows(2).map(|p| p[1] - p[0]).collect();
        let fastest = steps.iter().cloned().fold(0.0, f32::max);
        assert!(steps[0] < fastest / 3.0 && steps.iter().all(|step| *step >= 0.0), "{path:?}");
        assert!(path.len() < 80 && !c.taking_seats && c.pace.is_empty(), "{}", path.len());
    }

    #[test]
    fn looks_fade_into_each_other() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        let mut now = Instant::now();
        later(&mut c, &mut now, 0);
        c.look.expression = "d".into();
        later(&mut c, &mut now, 1);
        let body = &c.life.bodies[0];
        assert_eq!((&*body.look.expression, &*body.before.as_ref().unwrap().0.expression), ("d", "a"));
        later(&mut c, &mut now, 200);
        assert!(c.life.bodies[0].before.is_none());
    }

    #[test]
    fn a_touch_changes_nothing_but_the_moment() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        c.tick(0.0);
        c.touch(HEAD);
        assert!(c.aside().is_some() && c.phase == Phase::AwaitingInput && c.pending_reply.is_none());
        c.let_go();
        c.click();
        assert!(c.aside().is_none(), "a click puts it away");
        assert_eq!(c.phase, Phase::AwaitingInput, "and does what it always did");

        // Typing goes first.
        c.touch(HEAD);
        c.chat_input.set_text("Hello");
        c.tick(0.0);
        assert!(c.aside().is_none());
        // While she talks she only moves and looks.
        c.chat_input.set_text("");
        c.life.reaction = None;
        c.phase = Phase::Talking;
        c.dialogue.say("\"So, that book...\"");
        c.touch(HEAD);
        c.tick(0.0);
        assert!(c.aside().is_none() && c.life.reaction.is_some() && c.dialogue.is_typing());

        c.display_current_line();
        assert!(c.life.reaction.is_none(), "the next line comes with its own face");

        // The next reply hears of it once, unless it never comes.
        let hint = c.what_happened().unwrap();
        assert!(hint.contains("patted Yuri's head 3 times"), "{hint}");
        assert!(c.what_happened().is_some());
        c.has_heard();
        assert!(c.what_happened().is_none());

        c.press(ButtonAction::ToggleTouch);
        c.life.reaction = None;
        c.touch(HEAD);
        assert!(c.life.reaction.is_none());
    }

    #[test]
    fn no_line_comes_again_soon() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        let pool = || answers(Character::Yuri, Zone::Head, 100).iter().map(|(line, _)| *line);
        let said: Vec<_> = (0..pool().count() * 3).map(|_| c.fresh_line(pool())).collect();
        for some in said.windows(pool().count()) {
            assert_eq!(some.iter().collect::<std::collections::HashSet<_>>().len(), some.len());
        }
    }

    #[test]
    fn habits_are_rare_and_never_interrupt() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(dir.path(), String::new());
        let ago = |s| Instant::now().checked_sub(Duration::from_secs(s)).unwrap();
        let mut try_one = |change: fn(&mut Controller)| {
            c.life.reaction = None;
            c.life.habit_at = Some(ago(1));
            c.last_activity = ago(600);
            change(&mut c);
            c.maybe_habit();
            let started = c.aside().is_some();
            c.config.quiet_mode = false;
            c.config.animations = true;
            c.chat_input.set_text("");
            started
        };
        assert!(!try_one(|c| c.config.quiet_mode = true));
        assert!(!try_one(|c| c.config.animations = false));
        assert!(!try_one(|c| c.chat_input.set_text("Hm")));
        assert!(!try_one(|c| c.last_activity = Instant::now()));
        assert!(try_one(|_| ()) && try_one(|_| ()));
        assert!(!try_one(|_| ()), "twice a day at most");
        let hint = c.what_happened().unwrap();
        assert!(hint.contains("Yuri"), "{hint}");
        c.begin_think(Interaction::Click);
        c.tick(0.0);
        assert!(c.aside().is_none());
    }
}
