//! The arena's rules, with no engine in them: four counters, a bat on each, and patties that cost
//! whoever lets one past a life.
//!
//! Everything is worked out in a seat's own terms: `outward` is how far something is from the
//! middle toward that seat's counter, `along` is where it is on it. One set of rules then
//! serves all four sides, so no side can be favored by its own copy.

use engine_core::prelude::{hash_f32, hash_u32, ChaosMode};
use glam::Vec2;

pub(crate) const SEAT_COUNT: usize = 4;
pub(crate) const ARENA_LIVES: u32 = 5;

/// The court is a square this far from its middle to each counter.
pub(crate) const ARENA_HALF: f32 = 280.0;
/// The square posts that fill the corners, so that no patty is ever two seats' business.
pub(crate) const CORNER_SIZE: f32 = 70.0;
/// Where a counter's opening ends and the corner post begins.
pub(crate) const OPENING_HALF: f32 = ARENA_HALF - CORNER_SIZE;
/// How far a sealed counter's rail stands into the court.
pub(crate) const RAIL_DEPTH: f32 = 16.0;

/// The tong's art against its two-player size: a longer reach over a picture that arrives late.
pub(crate) const BAT_SCALE: f32 = 1.5;
pub(crate) const BAT_HALF_LENGTH: f32 = crate::constants::PADDLE_H * BAT_SCALE / 2.0;
const BAT_HALF_THICKNESS: f32 = crate::constants::PADDLE_W * BAT_SCALE / 2.0;
/// How far from the middle a bat's center line runs.
pub(crate) const BAT_DISTANCE: f32 = 250.0;
pub(crate) const BAT_TRAVEL: f32 = OPENING_HALF - BAT_HALF_LENGTH;
const BAT_SPEED: f32 = 430.0;
const PATTY_RADIUS: f32 = crate::constants::BALL_RADIUS;
/// A patty in a bat's hold, or just off it, sits here.
const CONTACT_DISTANCE: f32 = BAT_DISTANCE - BAT_HALF_THICKNESS - PATTY_RADIUS;
/// The steepest a bat's end sends a patty, from straight across.
const MAX_BOUNCE_ANGLE: f32 = 1.05;

const SERVE_SPEED: f32 = 250.0;
const SERVE_SPREAD: f32 = 0.35;
/// The wait before a match's first serve: long enough to read the rule.
pub(crate) const OPENING_SECONDS: f32 = 4.0;
const SERVE_SECONDS: f32 = 1.0;
/// How much later the second patty is served, so the two never leave the middle as one.
const SECOND_PATTY_SECONDS: f32 = 1.5;
/// Serves gain this share of their speed every minute, so a long match gets harder for all.
const SERVE_SPEED_PER_MINUTE: f32 = 0.35;
const HIT_SPEED_UP: f32 = 1.05;
const MAX_PATTY_SPEED: f32 = 560.0;
const INSANE_HIT_SPEED_UP: f32 = 1.14;
const INSANE_MAX_PATTY_SPEED: f32 = 700.0;

/// How long after a press a patty that arrives is still caught.
const SNAP_SECONDS: f32 = 0.25;
/// The jaws rest this long after closing on nothing, so holding on to the button is not a plan.
const SNAP_REST_SECONDS: f32 = 0.35;
/// A held patty throws itself after this, so nobody can hold up the match.
const HOLD_SECONDS: f32 = 1.5;
const CARRY_SPEED: f32 = 0.6;
const THROW_SPEED_UP: f32 = 1.2;
const THROW_ANGLE: f32 = 0.95;

/// A patty nobody has touched for this long is taken back and served again.
pub(crate) const IDLE_PATTY_SECONDS: f32 = 12.0;
/// The least share of its speed a rail or a post leaves a patty along each axis, so it can
/// never bounce between two rails for good.
const LEAST_CROSS_SHARE: f32 = 0.25;
/// Collisions are looked for at least this often along a patty's path.
const LONGEST_STEP: f32 = 6.0;

const CPU_SPEED: f32 = 0.55;
/// How far off its mark the computer aims at most: past the bat's end, so it does miss.
const CPU_AIM_ERROR: f32 = BAT_HALF_LENGTH * 1.3;
const CPU_DEAD_ZONE: f32 = 6.0;

/// The way out through a seat's counter: left, right, top, bottom, which is players one to four.
pub(crate) const OUTWARD: [Vec2; SEAT_COUNT] = [Vec2::NEG_X, Vec2::X, Vec2::Y, Vec2::NEG_Y];

/// The way along a seat's counter: up for the two sides, right for the top and bottom.
pub(crate) fn along(seat: usize) -> Vec2 {
    if seat < 2 { Vec2::Y } else { Vec2::X }
}

/// What a person asks of their tong this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct SeatInput {
    /// Where they steer, right and up positive.
    pub(crate) steer: Vec2,
    /// Where they aim a held patty, when they have a second stick to do it with.
    pub(crate) aim: Vec2,
    pub(crate) grip_pressed: bool,
    pub(crate) grip_held: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Jaws {
    Open,
    /// Closing: a patty that arrives now is caught.
    Snapping { left: f32 },
    /// Closed on nothing, and useless for a moment.
    Resting { left: f32 },
    /// Holding a patty, for this long so far.
    Holding { seconds: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bat {
    /// Where on its counter the bat stands, from the middle.
    pub(crate) offset: f32,
    pub(crate) lives: u32,
    pub(crate) jaws: Jaws,
    /// Where a held patty would go: the angle from straight across, along the counter.
    pub(crate) aim: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum PattyState {
    /// Waiting in the middle.
    Serving { left: f32 },
    Flying,
    Held { seat: usize },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Patty {
    pub(crate) position: Vec2,
    pub(crate) velocity: Vec2,
    pub(crate) state: PattyState,
    pub(crate) last_touch: Option<usize>,
    idle_seconds: f32,
}

impl Patty {
    fn serving(left: f32) -> Self {
        Self { position: Vec2::ZERO, velocity: Vec2::ZERO, state: PattyState::Serving { left }, last_touch: None, idle_seconds: 0.0 }
    }
}

/// What happened in a step, for the picture, the sound and the phones.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ArenaEvent {
    Batted { seat: usize, position: Vec2 },
    Caught { seat: usize },
    Thrown { seat: usize, position: Vec2 },
    /// `seat` let a patty past; `scorer` is another seat that touched it last.
    LifeLost { seat: usize, scorer: Option<usize>, position: Vec2 },
    Eliminated { seat: usize },
}

/// One match.
#[derive(Debug, Clone)]
pub(crate) struct Arena {
    pub(crate) bats: [Bat; SEAT_COUNT],
    pub(crate) patties: Vec<Patty>,
    /// Everyone who won, once the match is over: one, or all who went out together last.
    pub(crate) winners: Option<Vec<usize>>,
    chaos: ChaosMode,
    seconds: f32,
    /// The seat the last serve went to; the next goes to the next one still in.
    served: usize,
    dice: u32,
}

impl Arena {
    /// A fresh match. `match_number` decides who is served first and every roll after it.
    pub(crate) fn new(chaos: ChaosMode, match_number: u32) -> Self {
        let bat = Bat { offset: 0.0, lives: ARENA_LIVES, jaws: Jaws::Open, aim: 0.0 };
        let mut patties = vec![Patty::serving(OPENING_SECONDS)];
        if chaos.is_ridiculous() {
            patties.push(Patty::serving(OPENING_SECONDS + SECOND_PATTY_SECONDS));
        }
        Self {
            bats: [bat; SEAT_COUNT],
            patties,
            winners: None,
            chaos,
            seconds: 0.0,
            served: match_number as usize % SEAT_COUNT,
            dice: hash_u32(match_number.wrapping_add(1)),
        }
    }

    /// Whether the first serve is still to come.
    pub(crate) fn is_opening(&self) -> bool {
        self.seconds < OPENING_SECONDS
    }

    pub(crate) fn is_alive(&self, seat: usize) -> bool {
        self.bats[seat].lives > 0
    }

    /// Where a bat's center is on the court.
    pub(crate) fn bat_position(&self, seat: usize) -> Vec2 {
        OUTWARD[seat] * BAT_DISTANCE + along(seat) * self.bats[seat].offset
    }

    pub(crate) fn is_holding(&self, seat: usize) -> bool {
        matches!(self.bats[seat].jaws, Jaws::Holding { .. })
    }

    /// Where `seat` would throw from here: a direction one long.
    pub(crate) fn throw_direction(&self, seat: usize) -> Vec2 {
        direction_from(seat, self.bats[seat].aim)
    }

    fn roll(&mut self) -> f32 {
        self.dice = self.dice.wrapping_add(1);
        hash_f32(self.dice ^ (self.dice << 13))
    }

    /// Play `seconds` on. A seat whose input is `None` is the computer's.
    pub(crate) fn step(&mut self, seconds: f32, inputs: &[Option<SeatInput>; SEAT_COUNT]) -> Vec<ArenaEvent> {
        let mut events = Vec::new();
        if self.winners.is_some() || seconds <= 0.0 {
            return events;
        }
        self.seconds += seconds;
        for (seat, input) in inputs.iter().enumerate() {
            if self.is_alive(seat) {
                let input = input.unwrap_or_else(|| self.cpu_input(seat));
                self.move_bat(seat, input, seconds);
                self.work_jaws(seat, input, seconds, &mut events);
            }
        }
        // Every patty finishes the frame before any life is counted, so two lost together are
        // lost together whatever order they are held in.
        let mut lost = [0; SEAT_COUNT];
        for index in 0..self.patties.len() {
            if let Some(seat) = self.advance_patty(index, seconds, &mut events) {
                lost[seat] += 1;
            }
        }
        self.take_lives(lost, &mut events);
        events
    }

    fn move_bat(&mut self, seat: usize, input: SeatInput, seconds: f32) {
        let steer = input.steer.dot(along(seat)).clamp(-1.0, 1.0);
        let aim = input.aim.dot(along(seat)).clamp(-1.0, 1.0);
        let holding = self.is_holding(seat);
        let bat = &mut self.bats[seat];
        let speed = if holding { BAT_SPEED * CARRY_SPEED } else { BAT_SPEED };
        bat.offset = (bat.offset + steer * speed * seconds).clamp(-BAT_TRAVEL, BAT_TRAVEL);
        bat.aim = if aim != 0.0 { aim } else { steer } * THROW_ANGLE;
    }

    fn work_jaws(&mut self, seat: usize, input: SeatInput, seconds: f32, events: &mut Vec<ArenaEvent>) {
        self.bats[seat].jaws = match self.bats[seat].jaws {
            Jaws::Open if input.grip_pressed => Jaws::Snapping { left: SNAP_SECONDS },
            Jaws::Open => Jaws::Open,
            Jaws::Snapping { left } if left > seconds => Jaws::Snapping { left: left - seconds },
            Jaws::Snapping { .. } => Jaws::Resting { left: SNAP_REST_SECONDS },
            Jaws::Resting { left } if left > seconds => Jaws::Resting { left: left - seconds },
            Jaws::Resting { .. } => Jaws::Open,
            Jaws::Holding { seconds: held } if input.grip_held && held + seconds < HOLD_SECONDS => {
                Jaws::Holding { seconds: held + seconds }
            }
            Jaws::Holding { .. } => {
                self.throw(seat, events);
                Jaws::Open
            }
        };
    }

    fn throw(&mut self, seat: usize, events: &mut Vec<ArenaEvent>) {
        let direction = self.throw_direction(seat);
        let fastest = self.fastest();
        for patty in &mut self.patties {
            if patty.state == (PattyState::Held { seat }) {
                let speed = (patty.velocity.length() * THROW_SPEED_UP).min(fastest);
                patty.velocity = direction * speed;
                patty.state = PattyState::Flying;
                patty.idle_seconds = 0.0;
                events.push(ArenaEvent::Thrown { seat, position: patty.position });
            }
        }
    }

    fn fastest(&self) -> f32 {
        if self.chaos.is_insane() { INSANE_MAX_PATTY_SPEED } else { MAX_PATTY_SPEED }
    }

    /// The computer follows the patty nearest its counter, a little wide of the mark, and
    /// drifts home when none is coming. It never grips.
    fn cpu_input(&self, seat: usize) -> SeatInput {
        let coming = self
            .patties
            .iter()
            .filter(|patty| patty.state == PattyState::Flying && patty.velocity.dot(OUTWARD[seat]) > 0.0)
            .max_by(|one, other| one.position.dot(OUTWARD[seat]).total_cmp(&other.position.dot(OUTWARD[seat])));
        let mark = coming.map_or(0.0, |patty| {
            // Steady until the patty is next struck, so the bat commits to its mistake.
            let seed = (patty.velocity.x.to_bits() ^ patty.velocity.y.to_bits().rotate_left(11)) ^ seat as u32;
            patty.position.dot(along(seat)) + (hash_f32(seed) * 2.0 - 1.0) * CPU_AIM_ERROR
        });
        let gap = mark - self.bats[seat].offset;
        let steer = if gap.abs() < CPU_DEAD_ZONE { 0.0 } else { gap.signum() * CPU_SPEED };
        SeatInput { steer: along(seat) * steer, ..SeatInput::default() }
    }

    /// Move one patty through the frame. Returns the seat that let it past, if one did.
    fn advance_patty(&mut self, index: usize, seconds: f32, events: &mut Vec<ArenaEvent>) -> Option<usize> {
        let mut patty = self.patties[index];
        let mut beaten = None;
        match patty.state {
            PattyState::Serving { left } if left > seconds => patty.state = PattyState::Serving { left: left - seconds },
            PattyState::Serving { .. } => patty = self.serve(),
            PattyState::Held { seat } => {
                patty.position = OUTWARD[seat] * CONTACT_DISTANCE + along(seat) * self.bats[seat].offset;
            }
            PattyState::Flying => {
                patty.idle_seconds += seconds;
                let steps = (patty.velocity.length() * seconds / LONGEST_STEP).ceil().max(1.0) as u32;
                for _ in 0..steps {
                    patty.position += patty.velocity * seconds / steps as f32;
                    self.bounce_off_posts(&mut patty);
                    beaten = (0..SEAT_COUNT).find(|&seat| self.meet_counter(seat, &mut patty, events));
                    if beaten.is_some() || patty.state != PattyState::Flying {
                        break;
                    }
                }
                if let Some(seat) = beaten {
                    let scorer = patty.last_touch.filter(|&scorer| scorer != seat);
                    events.push(ArenaEvent::LifeLost { seat, scorer, position: patty.position });
                    patty = Patty::serving(SERVE_SECONDS);
                } else if patty.idle_seconds > IDLE_PATTY_SECONDS {
                    patty = Patty::serving(SERVE_SECONDS);
                }
            }
        }
        self.patties[index] = patty;
        beaten
    }

    /// Send a patty from the middle toward the next seat still in.
    fn serve(&mut self) -> Patty {
        let next = (1..=SEAT_COUNT).map(|step| (self.served + step) % SEAT_COUNT).find(|&seat| self.is_alive(seat));
        self.served = next.unwrap_or(self.served);
        let angle = (self.roll() * 2.0 - 1.0) * SERVE_SPREAD;
        let speed = SERVE_SPEED * (1.0 + SERVE_SPEED_PER_MINUTE * self.seconds / 60.0);
        Patty {
            velocity: -direction_from(self.served, angle) * speed.min(self.fastest()),
            state: PattyState::Flying,
            ..Patty::serving(0.0)
        }
    }

    /// Meet `seat`'s counter: the bat or the rail there, or nothing. True when the patty got past.
    fn meet_counter(&mut self, seat: usize, patty: &mut Patty, events: &mut Vec<ArenaEvent>) -> bool {
        let (out, side) = (OUTWARD[seat], along(seat));
        let distance = patty.position.dot(out);
        if patty.velocity.dot(out) <= 0.0 {
            return false;
        }
        if !self.is_alive(seat) {
            let face = ARENA_HALF - RAIL_DEPTH - PATTY_RADIUS;
            if distance > face {
                patty.position -= out * (distance - face);
                patty.velocity = self.keep_crossing(patty.velocity - 2.0 * patty.velocity.dot(out) * out);
            }
            return false;
        }
        let across = patty.position.dot(side) - self.bats[seat].offset;
        let reach = BAT_HALF_LENGTH + PATTY_RADIUS;
        if (CONTACT_DISTANCE..=BAT_DISTANCE).contains(&distance) && across.abs() <= reach {
            patty.last_touch = Some(seat);
            patty.idle_seconds = 0.0;
            patty.position -= out * (distance - CONTACT_DISTANCE);
            if matches!(self.bats[seat].jaws, Jaws::Snapping { .. }) {
                self.bats[seat].jaws = Jaws::Holding { seconds: 0.0 };
                patty.state = PattyState::Held { seat };
                events.push(ArenaEvent::Caught { seat });
            } else {
                let speed_up = if self.chaos.is_insane() { INSANE_HIT_SPEED_UP } else { HIT_SPEED_UP };
                let speed = (patty.velocity.length() * speed_up).min(self.fastest());
                patty.velocity = direction_from(seat, across / reach * MAX_BOUNCE_ANGLE) * speed;
                events.push(ArenaEvent::Batted { seat, position: patty.position });
            }
            return false;
        }
        distance > ARENA_HALF
    }

    fn bounce_off_posts(&mut self, patty: &mut Patty) {
        for corner in [Vec2::new(1.0, 1.0), Vec2::new(1.0, -1.0), Vec2::new(-1.0, 1.0), Vec2::new(-1.0, -1.0)] {
            let toward = patty.position * corner;
            let nearest = toward.max(Vec2::splat(OPENING_HALF));
            let gap = toward - nearest;
            if gap.length() >= PATTY_RADIUS {
                continue;
            }
            // Inside the post there is no nearest edge to push from: leave by the shallower side.
            let normal = if gap == Vec2::ZERO {
                if toward.x < toward.y { Vec2::NEG_X } else { Vec2::NEG_Y }
            } else {
                gap.normalize()
            };
            let depth = if gap == Vec2::ZERO { toward.min_element() - OPENING_HALF + PATTY_RADIUS } else { PATTY_RADIUS - gap.length() };
            let normal = normal * corner;
            patty.position += normal * depth;
            let into = patty.velocity.dot(normal);
            if into < 0.0 {
                patty.velocity = self.keep_crossing(patty.velocity - 2.0 * into * normal);
            }
        }
    }

    /// `velocity` at the same speed, with at least [`LEAST_CROSS_SHARE`] of it along each axis.
    fn keep_crossing(&mut self, velocity: Vec2) -> Vec2 {
        let speed = velocity.length();
        let least = speed * LEAST_CROSS_SHARE;
        let roll = self.roll();
        let widen = |amount: f32| {
            if amount.abs() >= least {
                amount
            } else if amount != 0.0 {
                least.copysign(amount)
            } else if roll < 0.5 {
                -least
            } else {
                least
            }
        };
        Vec2::new(widen(velocity.x), widen(velocity.y)).normalize_or(Vec2::X) * speed
    }

    /// Apply a frame's losses together, then judge the match once.
    fn take_lives(&mut self, lost: [u32; SEAT_COUNT], events: &mut Vec<ArenaEvent>) {
        let before: Vec<usize> = (0..SEAT_COUNT).filter(|&seat| self.is_alive(seat)).collect();
        for &seat in &before {
            self.bats[seat].lives = self.bats[seat].lives.saturating_sub(lost[seat]);
            if !self.is_alive(seat) {
                self.throw(seat, events);
                self.bats[seat].jaws = Jaws::Open;
                events.push(ArenaEvent::Eliminated { seat });
            }
        }
        let alive: Vec<usize> = before.iter().copied().filter(|&seat| self.is_alive(seat)).collect();
        self.winners = match alive.len() {
            0 => Some(before),
            1 => Some(alive),
            _ => None,
        };
    }
}

/// The direction `angle` from straight across the court, leaving `seat`'s counter.
fn direction_from(seat: usize, angle: f32) -> Vec2 {
    -OUTWARD[seat] * angle.cos() + along(seat) * angle.sin()
}

#[cfg(test)]
#[path = "sim_tests.rs"]
mod tests;
