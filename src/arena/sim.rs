//! The arena's rules, with no engine in them: four tongs loose on a square court, the patties they
//! fight over, and the grills that turn a patty into a point.
//!
//! A grill belongs to a player or a team, and stands across the court from where its owner starts,
//! so nobody scores by grabbing the patty and turning around. Whoever puts the patty on a grill,
//! its owner gets the point.

use engine_core::prelude::{hash_u32, ChaosMode};
use glam::Vec2;

use crate::constants::{BALL_RADIUS, GRATE_HEIGHT, GRIP_REACH, PADDLE_H, PADDLE_W, STEAL_GRACE};
use crate::knock::{knock_direction, nearest_on_line, recoil, TongBody, KNOCK_STUN_SECONDS};

pub(crate) const SEAT_COUNT: usize = 4;
/// The points that win, for a player or for a team.
pub(crate) const ARENA_POINTS: u32 = crate::constants::WIN_SCORE;

/// The court is a square this far from its middle to each rail.
pub(crate) const ARENA_HALF: f32 = 280.0;
/// How far from the middle a grill's grate begins; it runs to the rail behind it.
pub(crate) const GRATE_DISTANCE: f32 = 212.0;
pub(crate) const GRATE_HALF_WIDTH: f32 = GRATE_HEIGHT / 2.0;
/// How far from the middle a tong starts.
const START_DISTANCE: f32 = 160.0;
const TONG_LIMIT: f32 = ARENA_HALF - PADDLE_H / 2.0;
const PATTY_LIMIT: f32 = ARENA_HALF - BALL_RADIUS;

const TONG_SPEED: f32 = 380.0;
const CARRY_SPEED: f32 = 0.68;
/// More forgiving than the two-player grip: a phone's press lands on a picture that arrives late.
const GRIP_RADIUS: f32 = 34.0;
/// How long after a press a patty that comes within reach is still caught.
const SNAP_SECONDS: f32 = 0.25;

/// The wait before a match's first serve: long enough to read the rule.
pub(crate) const OPENING_SECONDS: f32 = 4.0;
const SERVE_SECONDS: f32 = 1.0;
/// How much later the second patty is served, so the two never leave the middle as one.
const SECOND_PATTY_SECONDS: f32 = 1.5;
/// A loose patty's speed, served or knocked: slow enough to run down.
const RALLY_SPEED: f32 = 250.0;
/// Serves leave between these angles from straight at a side: at a corner, never at a grill.
const SERVE_ANGLES: [f32; 2] = [0.6, 0.95];
const THROW_SPEED: f32 = 520.0;
const HIT_SPEED_UP: f32 = 1.05;
const MAX_PATTY_SPEED: f32 = 560.0;
/// How much faster every patty goes in the Insane modes.
const INSANE_PACE: f32 = 1.4;

/// A patty nobody has touched for this long is taken back and served again.
pub(crate) const IDLE_PATTY_SECONDS: f32 = 12.0;
/// The least share of its speed a rail leaves a patty along each axis, so it can never bounce
/// between two rails for good.
const LEAST_CROSS_SHARE: f32 = 0.25;
/// Collisions are looked for at least this often along a patty's path.
const LONGEST_STEP: f32 = 6.0;

const CPU_SPEED: f32 = 0.6;
/// From this close to its grill the computer throws.
const CPU_THROW_DISTANCE: f32 = 150.0;
/// From this close it throws rather than be run into.
const CPU_ALARM_DISTANCE: f32 = 100.0;
/// How far off its mark the computer throws at most, as an angle: enough to miss the grate.
const CPU_AIM_ERROR: f32 = 0.45;
/// The fastest patty the computer can catch: a serve or a knock, but not a throw.
const CPU_CATCH_SPEED: f32 = 400.0;
/// How far ahead of a loose patty the computer runs.
const CPU_LEAD_SECONDS: f32 = 0.25;
/// Where a computer that is not chasing stands guard: this far from the middle, and this much
/// toward where it started, which spreads the guards without favoring a seat.
const CPU_GUARD_DISTANCE: f32 = 140.0;
const CPU_GUARD_SPACING: f32 = 45.0;

/// The way out through each side: left, right, top, bottom, where players one to four start.
pub(crate) const OUTWARD: [Vec2; SEAT_COUNT] = [Vec2::NEG_X, Vec2::X, Vec2::Y, Vec2::NEG_Y];

/// The way along a side: up for the left and right, right for the top and bottom.
pub(crate) fn along(side: usize) -> Vec2 {
    if side < 2 { Vec2::Y } else { Vec2::X }
}

/// Who plays whom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    /// Everyone has a grill of their own.
    FreeForAll,
    /// Players one and three against two and four, with a grill for each pair.
    Teams,
}

impl Format {
    pub(crate) const ALL: [Format; 2] = [Format::FreeForAll, Format::Teams];

    /// The side of the court `seat` scores on: the one facing its own, or its team's.
    pub(crate) fn grill_side(self, seat: usize) -> usize {
        match self {
            Format::FreeForAll => seat ^ 1,
            Format::Teams => team(seat) ^ 1,
        }
    }

    pub(crate) fn are_allies(self, one: usize, other: usize) -> bool {
        one == other || (self == Format::Teams && team(one) == team(other))
    }

    /// Everyone who scores when a patty lands on the grill at `side`. A side with nobody has none.
    pub(crate) fn owners(self, side: usize) -> impl Iterator<Item = usize> {
        (0..SEAT_COUNT).filter(move |&seat| self.grill_side(seat) == side)
    }
}

/// The team a seat plays for in [`Format::Teams`]: zero or one.
pub(crate) fn team(seat: usize) -> usize {
    seat % 2
}

/// What a person asks of their tong this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct SeatInput {
    /// Where they move, right and up positive.
    pub(crate) steer: Vec2,
    /// Where they point the tips; zero keeps the last aim.
    pub(crate) aim: Vec2,
    pub(crate) grip_pressed: bool,
    pub(crate) grip_held: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Jaws {
    Open,
    /// Just pressed: a patty that comes within reach now is caught.
    Snapping { left: f32 },
    /// Shut on nothing: it bats.
    Shut,
    Holding,
    /// Jolted open by a knock, and sliding away from it.
    Stunned { left: f32, recoil: Vec2 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Tong {
    pub(crate) position: Vec2,
    /// The way the tips point, one long.
    pub(crate) aim: Vec2,
    pub(crate) jaws: Jaws,
    pub(crate) points: u32,
    /// Seconds left in which nobody can take or knock loose what it just gripped.
    grace: f32,
    /// How far wide the computer will throw what it holds, from -1 to 1: rolled at each grip.
    wobble: f32,
}

impl Tong {
    fn grip_point(&self) -> Vec2 {
        self.position + self.aim * GRIP_REACH
    }

    fn body(&self) -> TongBody {
        TongBody { position: self.position, aim: self.aim, closed: matches!(self.jaws, Jaws::Shut | Jaws::Holding) }
    }

    /// Whether the jaws are shut, or on their way.
    pub(crate) fn is_gripping(&self) -> bool {
        matches!(self.jaws, Jaws::Snapping { .. } | Jaws::Shut | Jaws::Holding)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum PattyState {
    /// Waiting in the middle.
    Serving { left: f32 },
    Loose,
    Held { seat: usize },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Patty {
    pub(crate) position: Vec2,
    pub(crate) velocity: Vec2,
    pub(crate) state: PattyState,
    idle_seconds: f32,
}

impl Patty {
    fn serving(left: f32) -> Self {
        Self { position: Vec2::ZERO, velocity: Vec2::ZERO, state: PattyState::Serving { left }, idle_seconds: 0.0 }
    }

    fn holder(&self) -> Option<usize> {
        match self.state {
            PattyState::Held { seat } => Some(seat),
            _ => None,
        }
    }

    fn fly(&mut self, velocity: Vec2) {
        self.velocity = velocity;
        self.state = PattyState::Loose;
        self.idle_seconds = 0.0;
    }
}

/// What happened in a step, for the picture, the sound and the phones.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ArenaEvent {
    Batted { seat: usize, position: Vec2 },
    Caught { seat: usize },
    Thrown { seat: usize, position: Vec2 },
    /// A collision with `by` shook the patty out of `seat`'s grip.
    Knocked { seat: usize, by: usize, position: Vec2 },
    /// A patty landed on the grill at `side`.
    Scored { side: usize, position: Vec2 },
}

/// One match.
#[derive(Debug, Clone)]
pub(crate) struct Arena {
    pub(crate) tongs: [Tong; SEAT_COUNT],
    pub(crate) patties: Vec<Patty>,
    pub(crate) format: Format,
    /// The winner, or the winning pair, once the match is over.
    pub(crate) winners: Option<Vec<usize>>,
    chaos: ChaosMode,
    seconds: f32,
    /// The side the last serve leaned toward; the next leans toward the next one.
    served: usize,
    dice: u32,
}

impl Arena {
    /// A fresh match. `match_number` decides where the first serve goes and every roll after it.
    pub(crate) fn new(chaos: ChaosMode, format: Format, match_number: u32) -> Self {
        let tongs = OUTWARD.map(|outward| Tong {
            position: outward * START_DISTANCE,
            aim: -outward,
            jaws: Jaws::Open,
            points: 0,
            grace: 0.0,
            wobble: 0.0,
        });
        let mut patties = vec![Patty::serving(OPENING_SECONDS)];
        if chaos.is_ridiculous() {
            patties.push(Patty::serving(OPENING_SECONDS + SECOND_PATTY_SECONDS));
        }
        Self {
            tongs,
            patties,
            format,
            winners: None,
            chaos,
            seconds: 0.0,
            served: match_number as usize % SEAT_COUNT,
            // Never zero, which xorshift cannot leave.
            dice: hash_u32(match_number.wrapping_add(1)) | 1,
        }
    }

    /// Whether the first serve is still to come.
    pub(crate) fn is_opening(&self) -> bool {
        self.seconds < OPENING_SECONDS
    }

    pub(crate) fn is_holding(&self, seat: usize) -> bool {
        self.tongs[seat].jaws == Jaws::Holding
    }

    fn roll(&mut self) -> f32 {
        // Xorshift: hashing a counter instead gives neighboring rolls a pattern, which favored seats.
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        (self.dice >> 8) as f32 / (1 << 24) as f32
    }

    /// Play `seconds` on. A seat whose input is `None` is the computer's.
    ///
    /// Each part finishes for every seat before the next begins, so no seat gains by its number.
    pub(crate) fn step(&mut self, seconds: f32, inputs: &[Option<SeatInput>; SEAT_COUNT]) -> Vec<ArenaEvent> {
        let mut events = Vec::new();
        if self.winners.is_some() || seconds <= 0.0 {
            return events;
        }
        self.seconds += seconds;
        let is_person: [bool; SEAT_COUNT] = std::array::from_fn(|seat| inputs[seat].is_some());
        let inputs: [SeatInput; SEAT_COUNT] = std::array::from_fn(|seat| inputs[seat].unwrap_or_else(|| self.cpu_input(seat)));
        for (seat, input) in inputs.into_iter().enumerate() {
            self.move_tong(seat, input, seconds);
        }
        // A throw or a steal starts from where the tips are now.
        for index in 0..self.patties.len() {
            if let Some(seat) = self.patties[index].holder() {
                self.patties[index].position = self.held_position(seat);
            }
        }
        for (seat, input) in inputs.into_iter().enumerate() {
            self.work_jaws(seat, input, seconds, &mut events);
        }
        self.catch_patties(&is_person, &mut events);
        self.knock_patties_loose(&mut events);
        for index in 0..self.patties.len() {
            self.advance_patty(index, seconds, &mut events);
        }
        // Not before the last patty has moved: a jaw that opened as its own patty scored would
        // let the next one through, or not, by their order in the list.
        for seat in 0..SEAT_COUNT {
            if self.tongs[seat].jaws == Jaws::Holding && !self.patties.iter().any(|patty| patty.holder() == Some(seat)) {
                self.tongs[seat].jaws = Jaws::Open;
            }
        }
        self.judge();
        events
    }

    fn move_tong(&mut self, seat: usize, input: SeatInput, seconds: f32) {
        let holding = self.is_holding(seat);
        let tong = &mut self.tongs[seat];
        let recoil = match tong.jaws {
            Jaws::Stunned { recoil, .. } => Some(recoil),
            _ => None,
        };
        let speed = if holding { TONG_SPEED * CARRY_SPEED } else { TONG_SPEED };
        let travel = recoil.unwrap_or(input.steer.clamp_length_max(1.0) * speed) * seconds;
        tong.position = (tong.position + travel).clamp(Vec2::splat(-TONG_LIMIT), Vec2::splat(TONG_LIMIT));
        tong.aim = input.aim.try_normalize().unwrap_or(tong.aim);
        tong.grace = (tong.grace - seconds).max(0.0);
    }

    fn work_jaws(&mut self, seat: usize, input: SeatInput, seconds: f32, events: &mut Vec<ArenaEvent>) {
        self.tongs[seat].jaws = match self.tongs[seat].jaws {
            Jaws::Stunned { left, recoil } if left > seconds => Jaws::Stunned { left: left - seconds, recoil },
            Jaws::Open if input.grip_pressed => Jaws::Snapping { left: SNAP_SECONDS },
            Jaws::Open | Jaws::Stunned { .. } => Jaws::Open,
            Jaws::Holding if !input.grip_held => {
                self.throw(seat, events);
                Jaws::Open
            }
            _ if !input.grip_held => Jaws::Open,
            Jaws::Snapping { left } if left > seconds => Jaws::Snapping { left: left - seconds },
            Jaws::Snapping { .. } | Jaws::Shut => Jaws::Shut,
            Jaws::Holding => Jaws::Holding,
        };
    }

    fn throw(&mut self, seat: usize, events: &mut Vec<ArenaEvent>) {
        let velocity = self.tongs[seat].aim * self.paced(THROW_SPEED);
        for patty in self.patties.iter_mut().filter(|patty| patty.holder() == Some(seat)) {
            patty.fly(velocity);
            events.push(ArenaEvent::Thrown { seat, position: patty.position });
        }
    }

    /// Give each patty to the nearest snapping jaw. A rival's grip can be stolen from once its
    /// grace is over; a partner's cannot, and the computer never steals, not even by reaching for
    /// another patty beside it.
    fn catch_patties(&mut self, is_person: &[bool; SEAT_COUNT], events: &mut Vec<ArenaEvent>) {
        let mut reaches = Vec::new();
        for seat in 0..SEAT_COUNT {
            if !matches!(self.tongs[seat].jaws, Jaws::Snapping { .. }) {
                continue;
            }
            for index in 0..self.patties.len() {
                let patty = self.patties[index];
                let is_free = match patty.state {
                    PattyState::Serving { .. } => false,
                    PattyState::Loose => true,
                    PattyState::Held { seat: holder } => {
                        is_person[seat] && !self.format.are_allies(seat, holder) && self.tongs[holder].grace <= 0.0
                    }
                };
                let distance = patty.position.distance(self.tongs[seat].grip_point());
                if is_free && distance <= GRIP_RADIUS {
                    reaches.push((distance, self.roll(), seat, index));
                }
            }
        }
        reaches.sort_by(|one, other| one.0.total_cmp(&other.0).then(one.1.total_cmp(&other.1)));
        let mut taken = Vec::new();
        for (_, _, seat, index) in reaches {
            if self.is_holding(seat) || taken.contains(&index) {
                continue;
            }
            if let Some(holder) = self.patties[index].holder() {
                self.tongs[holder].jaws = self.stunned_by(holder, seat);
            }
            taken.push(index);
            self.tongs[seat].jaws = Jaws::Holding;
            self.tongs[seat].grace = STEAL_GRACE;
            self.tongs[seat].wobble = self.roll() * 2.0 - 1.0;
            self.patties[index].state = PattyState::Held { seat };
            self.patties[index].idle_seconds = 0.0;
            events.push(ArenaEvent::Caught { seat });
        }
    }

    /// Rivals who run into each other jolt open, and what either carried flies loose.
    fn knock_patties_loose(&mut self, events: &mut Vec<ArenaEvent>) {
        let before = self.tongs;
        for index in 0..self.patties.len() {
            let Some(seat) = self.patties[index].holder().filter(|&seat| before[seat].grace <= 0.0) else { continue };
            let mut struck = None;
            for other in 0..SEAT_COUNT {
                if !self.format.are_allies(seat, other) && before[seat].body().touches(before[other].body()) {
                    let distance = before[other].position.distance(before[seat].position);
                    let rival = (distance, self.roll(), other);
                    if struck.is_none_or(|nearest: (f32, f32, usize)| (rival.0, rival.1) < (nearest.0, nearest.1)) {
                        struck = Some(rival);
                    }
                }
            }
            let Some((_, _, by)) = struck else { continue };
            let position = self.held_position(seat);
            let toward = OUTWARD[self.format.grill_side(seat)];
            let even = self.roll() < 0.5;
            self.patties[index].position = position;
            let velocity = knock_direction(position, before[by].position, toward, even) * self.paced(RALLY_SPEED);
            self.patties[index].fly(velocity);
            events.push(ArenaEvent::Knocked { seat, by, position });
            for (tong, other) in [(seat, by), (by, seat)] {
                let keeps_its_own = tong == by && self.is_holding(by) && before[by].grace > 0.0;
                if !keeps_its_own {
                    self.tongs[tong].jaws = self.stunned_by(tong, other);
                }
            }
        }
        // A tong that was struck while it carried the other patty has let go of it above, in its
        // own turn: both tongs of a collision are judged from where they stood before it.
        debug_assert!(self.patties.iter().filter_map(Patty::holder).all(|seat| self.is_holding(seat)));
    }

    fn stunned_by(&self, seat: usize, other: usize) -> Jaws {
        let tong = self.tongs[seat];
        Jaws::Stunned { left: KNOCK_STUN_SECONDS, recoil: recoil(tong.position, self.tongs[other].position, tong.aim) }
    }

    fn held_position(&self, seat: usize) -> Vec2 {
        self.tongs[seat].grip_point().clamp(Vec2::splat(-PATTY_LIMIT), Vec2::splat(PATTY_LIMIT))
    }

    /// A patty's `speed` in this match's mode.
    fn paced(&self, speed: f32) -> f32 {
        if self.chaos.is_insane() { speed * INSANE_PACE } else { speed }
    }

    fn advance_patty(&mut self, index: usize, seconds: f32, events: &mut Vec<ArenaEvent>) {
        let mut patty = self.patties[index];
        match patty.state {
            PattyState::Serving { left } if left > seconds => patty.state = PattyState::Serving { left: left - seconds },
            PattyState::Serving { .. } => patty = self.serve(),
            PattyState::Held { seat } => patty.position = self.held_position(seat),
            PattyState::Loose => {
                patty.idle_seconds += seconds;
                let steps = (patty.velocity.length() * seconds / LONGEST_STEP).ceil().max(1.0) as u32;
                for _ in 0..steps {
                    patty.position += patty.velocity * seconds / steps as f32;
                    self.bounce_off_tongs(&mut patty, events);
                    self.bounce_off_rails(&mut patty);
                    if self.grill_under(patty.position).is_some() {
                        break;
                    }
                }
                if patty.idle_seconds > IDLE_PATTY_SECONDS && self.grill_under(patty.position).is_none() {
                    patty = Patty::serving(SERVE_SECONDS);
                }
            }
        }
        if let Some(side) = self.grill_under(patty.position) {
            for owner in self.format.owners(side) {
                self.tongs[owner].points += 1;
            }
            events.push(ArenaEvent::Scored { side, position: patty.position });
            patty = Patty::serving(SERVE_SECONDS);
        }
        self.patties[index] = patty;
    }

    /// The side whose grate `position` is on, if somebody owns the grill there.
    fn grill_under(&self, position: Vec2) -> Option<usize> {
        (0..SEAT_COUNT).find(|&side| {
            position.dot(OUTWARD[side]) >= GRATE_DISTANCE
                && position.dot(along(side)).abs() <= GRATE_HALF_WIDTH
                && self.format.owners(side).next().is_some()
        })
    }

    /// Send a patty from the middle toward a corner, leaning to the next side in turn.
    fn serve(&mut self) -> Patty {
        self.served = (self.served + 1) % SEAT_COUNT;
        let [least, most] = SERVE_ANGLES;
        let angle = (least + self.roll() * (most - least)) * if self.roll() < 0.5 { 1.0 } else { -1.0 };
        let direction = OUTWARD[self.served] * angle.cos() + along(self.served) * angle.sin();
        Patty { velocity: direction * self.paced(RALLY_SPEED), state: PattyState::Loose, ..Patty::serving(0.0) }
    }

    /// A shut tong is a bat, whether or not it holds the other patty. Open ones let a patty through.
    fn bounce_off_tongs(&mut self, patty: &mut Patty, events: &mut Vec<ArenaEvent>) {
        for seat in 0..SEAT_COUNT {
            let tong = self.tongs[seat];
            if !tong.body().closed {
                continue;
            }
            let half = tong.aim * (PADDLE_H - PADDLE_W) / 2.0;
            let nearest = nearest_on_line(patty.position, (tong.position - half, tong.position + half));
            let gap = patty.position - nearest;
            let reach = PADDLE_W / 2.0 + BALL_RADIUS;
            if gap.length() >= reach {
                continue;
            }
            let normal = gap.try_normalize().unwrap_or(tong.aim.perp());
            patty.position = nearest + normal * reach;
            let into = patty.velocity.dot(normal);
            // A tong swung into a slow patty's back catches up with it without a bounce.
            if into >= 0.0 {
                continue;
            }
            let speed = (patty.velocity.length() * HIT_SPEED_UP).min(self.paced(MAX_PATTY_SPEED));
            let bounced = (patty.velocity - 2.0 * into * normal).normalize_or(normal);
            patty.fly(bounced * speed);
            events.push(ArenaEvent::Batted { seat, position: patty.position });
        }
    }

    fn bounce_off_rails(&mut self, patty: &mut Patty) {
        let inside = patty.position.clamp(Vec2::splat(-PATTY_LIMIT), Vec2::splat(PATTY_LIMIT));
        if inside == patty.position {
            return;
        }
        let mut velocity = patty.velocity;
        for axis in 0..2 {
            if inside[axis] != patty.position[axis] && velocity[axis] * inside[axis] > 0.0 {
                velocity[axis] = -velocity[axis];
            }
        }
        patty.position = inside;
        patty.velocity = self.keep_crossing(velocity);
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

    /// End the match once somebody has the points and the lead. Two patties can bring two seats
    /// there in one frame; they play on until one is ahead.
    fn judge(&mut self) {
        let best = self.tongs.iter().map(|tong| tong.points).max().unwrap_or(0);
        let leaders: Vec<usize> = (0..SEAT_COUNT).filter(|&seat| self.tongs[seat].points == best).collect();
        if best >= ARENA_POINTS && leaders.iter().all(|&seat| self.format.are_allies(seat, leaders[0])) {
            self.winners = Some(leaders);
        }
    }

    /// The computer carries to its grill and throws from close by, a little wide. Against a
    /// carrier the nearest one charges and the rest guard the carrier's grill. It knocks patties
    /// loose and never steals, which with its timing nobody could answer.
    fn cpu_input(&self, seat: usize) -> SeatInput {
        let tong = self.tongs[seat];
        let go = |goal: Vec2| ((goal - tong.position) / 12.0).clamp_length_max(1.0) * CPU_SPEED;
        if self.is_holding(seat) {
            let offset = OUTWARD[self.format.grill_side(seat)] * (GRATE_DISTANCE + 24.0) - tong.position;
            let aim = Vec2::from_angle(tong.wobble * CPU_AIM_ERROR).rotate(offset.normalize_or(tong.aim));
            let is_chased = (0..SEAT_COUNT).any(|other| {
                !self.format.are_allies(seat, other) && self.tongs[other].position.distance(tong.position) < CPU_ALARM_DISTANCE
            });
            // A throw from its own half would only hand the patty over.
            let is_over_middle = tong.position.dot(offset) >= 0.0;
            let throws = offset.length() <= CPU_THROW_DISTANCE || (is_chased && is_over_middle);
            return SeatInput { steer: go(tong.position + offset), aim, grip_pressed: false, grip_held: !throws };
        }
        let nearest = self
            .patties
            .iter()
            .filter(|patty| !matches!(patty.state, PattyState::Serving { .. }))
            .min_by(|one, other| one.position.distance(tong.position).total_cmp(&other.position.distance(tong.position)));
        let Some(patty) = nearest else {
            return SeatInput { steer: go(OUTWARD[seat] * START_DISTANCE), aim: -OUTWARD[seat], ..SeatInput::default() };
        };
        let facing = patty.position - tong.position;
        let guard = |side: usize| OUTWARD[side] * CPU_GUARD_DISTANCE + OUTWARD[seat] * CPU_GUARD_SPACING;
        if let Some(holder) = patty.holder() {
            let distance = |other: usize| self.tongs[other].position.distance(self.tongs[holder].position);
            let goal = if self.format.are_allies(seat, holder) {
                // Clear the way: stand ahead of the partner, at their grill.
                guard(self.format.grill_side(holder))
            } else if (0..SEAT_COUNT).all(|other| self.format.are_allies(other, holder) || distance(seat) <= distance(other)) {
                self.tongs[holder].position
            } else {
                guard(self.format.grill_side(holder))
            };
            return SeatInput { steer: go(goal), aim: facing, ..SeatInput::default() };
        }
        // One of a team goes for the patty and the other covers the rivals' grill, or the two would
        // chase it on top of each other.
        let is_partners = (0..SEAT_COUNT).any(|other| {
            other != seat && self.format.are_allies(seat, other) && self.tongs[other].position.distance(patty.position) < facing.length()
        });
        if is_partners {
            return SeatInput { steer: go(guard(self.format.grill_side(seat) ^ 1)), aim: facing, ..SeatInput::default() };
        }
        let is_slow = patty.velocity.length() <= self.paced(CPU_CATCH_SPEED);
        let reachable = is_slow && (GRIP_REACH - GRIP_RADIUS..GRIP_REACH + GRIP_RADIUS).contains(&facing.length());
        // Too close for the tips to reach: back away from it.
        let goal = if facing.length() < GRIP_REACH / 2.0 {
            tong.position - facing.normalize_or(tong.aim) * GRIP_REACH
        } else {
            patty.position + patty.velocity * CPU_LEAD_SECONDS
        };
        SeatInput { steer: go(goal), aim: facing, grip_pressed: reachable, grip_held: reachable }
    }
}

#[cfg(test)]
#[path = "sim_tests.rs"]
mod tests;
