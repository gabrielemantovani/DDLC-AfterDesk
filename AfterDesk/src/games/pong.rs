//! Pong. The user's paddle, on the left, follows the pointer, which is held on the board
//! while the ball is in play. A click starts and pauses.

use super::{Board, PANEL, Shape, Turn, fill, ink, panel, random, rect, text};
use crate::character::Character;
use crate::ui::layout::Rect;

const GOAL: u32 = 5;
const PADDLE: (f32, f32) = (0.014, 0.12);
const BALL: f32 = 0.018;
const START_SPEED: f32 = 0.42;
const MAX_SPEED: f32 = 0.95;
/// Pause before each serve.
const SERVE: f32 = 0.9;
const MINE_X: f32 = PANEL.left + 0.025;
const HERS_X: f32 = PANEL.right - 0.025;

pub struct Pong {
    ball: (f32, f32),
    speed: (f32, f32),
    mine: f32,
    hers: f32,
    /// Where on her paddle she tries to meet the ball.
    aim: f32,
    reach: f32,
    score: (u32, u32),
    wait: f32,
    playing: bool,
    turn: Option<Turn>,
}

impl Pong {
    pub fn new(character: Character) -> Self {
        let centre = (PANEL.top + PANEL.bottom) / 2.0;
        let reach = match character {
            Character::Monika => 0.46,
            Character::Natsuki => 0.43,
            Character::Yuri => 0.36,
            Character::Sayori => 0.31,
        };
        let mut pong = Self {
            ball: (0.0, 0.0),
            speed: (0.0, 0.0),
            mine: centre,
            hers: centre,
            aim: 0.0,
            reach,
            score: (0, 0),
            wait: 0.0,
            playing: false,
            turn: None,
        };
        pong.serve(true);
        pong
    }

    fn serve(&mut self, to_user: bool) {
        self.ball =
            ((PANEL.left + PANEL.right) / 2.0, PANEL.top + 0.15 + random(35) as f32 / 100.0);
        let slope = random(80) as f32 / 100.0 - 0.4;
        let x = if to_user { -START_SPEED } else { START_SPEED };
        self.speed = (x, slope * START_SPEED);
        self.wait = SERVE;
    }

    fn is_over(&self) -> bool {
        self.score.0.max(self.score.1) >= GOAL
    }

    fn hit(&mut self, paddle: f32) {
        let off = (self.ball.1 - paddle) / (PADDLE.1 / 2.0);
        let fast = (self.speed.0.abs() * 1.07).min(MAX_SPEED);
        self.speed = (-self.speed.0.signum() * fast, off.clamp(-1.0, 1.0) * fast * 0.8);
        self.aim = (random(90) as f32 / 100.0 - 0.45) * PADDLE.1;
    }

    /// One short step, so that the ball can't jump over a paddle.
    fn step(&mut self, dt: f32) {
        let before = self.ball.0;
        self.ball.0 += self.speed.0 * dt;
        self.ball.1 += self.speed.1 * dt;
        let (top, bottom) = (PANEL.top + BALL / 2.0, PANEL.bottom - BALL / 2.0);
        if self.ball.1 < top || self.ball.1 > bottom {
            self.ball.1 = self.ball.1.clamp(top, bottom);
            self.speed.1 = -self.speed.1;
        }
        // She only goes after a ball that comes her way.
        let target = if self.speed.0 > 0.0 { self.ball.1 + self.aim } else { 0.35 };
        let move_by = (target - self.hers).clamp(-self.reach * dt, self.reach * dt);
        self.hers = keep_in(self.hers + move_by);

        let meets = |paddle: f32| (self.ball.1 - paddle).abs() <= (PADDLE.1 + BALL) / 2.0;
        if self.speed.0 < 0.0 && before >= MINE_X && self.ball.0 < MINE_X && meets(self.mine) {
            self.hit(self.mine);
        } else if self.speed.0 > 0.0 && before <= HERS_X && self.ball.0 > HERS_X && meets(self.hers)
        {
            self.hit(self.hers);
        } else if self.ball.0 < PANEL.left {
            self.score.1 += 1;
            self.turn = Some(Turn::Good);
            self.serve(false);
        } else if self.ball.0 > PANEL.right {
            self.score.0 += 1;
            self.turn = Some(Turn::Bad);
            self.serve(true);
        }
    }
}

fn keep_in(y: f32) -> f32 {
    y.clamp(PANEL.top + PADDLE.1 / 2.0, PANEL.bottom - PADDLE.1 / 2.0)
}

impl Board for Pong {
    fn shapes(&self) -> Vec<Shape> {
        let mut shapes = panel();
        let x = (PANEL.left + PANEL.right) / 2.0;
        for i in 0..16 {
            shapes.push(fill(rect(x - 0.002, PANEL.top + 0.01 + i as f32 * 0.04, 0.004, 0.02), ink::PINK));
        }
        shapes.push(text(self.score.0.to_string(), (x - 0.08, 0.09), 6.0, ink::DEEP));
        shapes.push(text(self.score.1.to_string(), (x + 0.08, 0.09), 6.0, ink::DEEP));
        let (w, h) = PADDLE;
        shapes.push(fill(rect(MINE_X - w, self.mine - h / 2.0, w, h), ink::DARK));
        shapes.push(fill(rect(HERS_X, self.hers - h / 2.0, w, h), ink::DARK));
        if !self.is_over() {
            let (x, y) = self.ball;
            shapes.push(fill(rect(x - BALL / 2.0, y - BALL / 2.0, BALL, BALL), ink::DEEP));
            if !self.playing {
                let middle = ((PANEL.left + PANEL.right) / 2.0, PANEL.bottom - 0.08);
                shapes.push(text("Click to play", middle, 4.0, ink::DARK));
            }
        }
        shapes
    }

    fn spots(&self) -> Vec<(Rect, usize)> {
        if self.is_over() { Vec::new() } else { vec![(PANEL, 0)] }
    }

    fn click(&mut self, _: usize) {
        self.playing = !self.playing;
        // Time to get ready, also after a pause.
        self.wait = SERVE;
    }

    fn holds_pointer(&self) -> Option<Rect> {
        // Only as far as the paddle goes, so that it turns round as soon as the mouse does.
        let (top, bottom) = (keep_in(PANEL.top), keep_in(PANEL.bottom));
        self.is_moving().then_some(Rect { top, bottom, ..PANEL })
    }

    fn pause(&mut self) {
        self.playing = false;
    }

    fn tick(&mut self, dt: f32, pointer: Option<(f32, f32)>) {
        if !self.is_moving() {
            return;
        }
        if let Some((_, y)) = pointer {
            self.mine = keep_in(y);
        }
        self.wait -= dt;
        let mut left = if self.wait > 0.0 { 0.0 } else { dt };
        while left > 0.0 && !self.is_over() && self.wait <= 0.0 {
            self.step(left.min(0.008));
            left -= 0.008;
        }
    }

    fn is_moving(&self) -> bool {
        self.playing && !self.is_over()
    }

    fn status(&self) -> String {
        match (self.score, self.is_over()) {
            ((mine, hers), true) if mine > hers => format!("You win, {mine} to {hers}!"),
            ((mine, hers), true) => format!("She wins, {hers} to {mine}."),
            _ if self.playing => "Move your mouse up and down. Click or press Esc to pause.".into(),
            _ => format!("Click the board to play. First to {GOAL} wins."),
        }
    }

    fn result(&self) -> Option<String> {
        let (mine, hers) = self.score;
        let who = if mine > hers { "the user won" } else { "the user lost" };
        self.is_over().then(|| format!("{who}, {mine} to {hers}"))
    }

    fn take_turn(&mut self) -> Option<Turn> {
        self.turn.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_is_held_only_while_playing() {
        let mut pong = Pong::new(Character::Yuri);
        let start = pong.ball;
        pong.tick(5.0, Some((0.3, 0.1)));
        assert!(pong.ball == start && pong.holds_pointer().is_none(), "waits for a click");

        pong.click(pong.spots()[0].1);
        let held = pong.holds_pointer().expect("held");
        for y in [held.top, held.bottom] {
            pong.tick(0.01, Some((0.3, y)));
            assert!((pong.mine - y).abs() < 1e-4, "the paddle reaches both ends");
        }
        assert_eq!(pong.ball, start, "time to get ready");
        pong.tick(SERVE, None);
        pong.tick(0.1, None);
        assert_ne!(pong.ball, start);

        pong.pause();
        assert!(pong.holds_pointer().is_none() && !pong.is_moving());
        pong.click(0);
        pong.score.0 = GOAL;
        assert!(pong.holds_pointer().is_none() && pong.spots().is_empty(), "free at the end");
    }

    #[test]
    fn a_game_can_be_won_and_lost() {
        // A user who never misses, and one who isn't there.
        for plays in [true, false] {
            let mut pong = Pong::new(Character::Sayori);
            pong.click(0);
            for _ in 0..200_000 {
                let pointer = plays.then_some((0.0, pong.ball.1 + 0.05));
                let pointer = pointer.or(Some((0.0, if pong.ball.1 > 0.35 { 0.0 } else { 0.7 })));
                pong.tick(0.016, pointer);
                assert!((PANEL.top..=PANEL.bottom).contains(&pong.ball.1));
                if pong.is_over() {
                    break;
                }
            }
            let result = pong.result().expect("it ends");
            assert_eq!(result.starts_with("the user won"), plays, "{result}");
            assert!(!pong.is_moving() && pong.take_turn().is_some());
        }
    }
}
