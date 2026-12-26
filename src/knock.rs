//! Tongs running into each other, and where that sends the patty one of them carried. The
//! two-player game and the arena share these rules, so there is no engine in them.

use glam::Vec2;

use crate::constants::{PADDLE_H, PADDLE_W};
use crate::jaw::{TONG_HINGE, TONG_PAD_HALF_WIDTH, TONG_PAD_OUTER_Y, TONG_TIP_OPEN};

/// How long after a knock neither tong can close: long enough for the patty to get away.
pub(crate) const KNOCK_STUN_SECONDS: f32 = 0.35;

/// How fast the two tongs of a knock slide apart while it lasts. Left where they met, they would
/// grip and knock the same patty over and over.
const RECOIL_SPEED: f32 = 260.0;

/// The velocity a tong at `position` leaves a collision with one at `other` with.
pub(crate) fn recoil(position: Vec2, other: Vec2, aim: Vec2) -> Vec2 {
    (position - other).normalize_or(-aim) * RECOIL_SPEED
}

/// How steeply a knocked patty crosses the court. The least of it still misses the grill straight
/// behind a tong at midfield, so a knock starts a rally instead of scoring by itself.
const SHALLOWEST_KNOCK: f32 = 0.6;
const STEEPEST_KNOCK: f32 = 1.1;

/// One tong's outline for a collision.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TongBody {
    pub(crate) position: Vec2,
    /// The way the tips point, one long.
    pub(crate) aim: Vec2,
    pub(crate) closed: bool,
}

impl TongBody {
    /// The outline's lines and how thick they are. An open jaw has a third line from tip to tip,
    /// so a rival's shut tong cannot slip between its arms.
    fn lines(self) -> (Vec<(Vec2, Vec2)>, f32) {
        let place = |point: Vec2| self.position + self.aim * point.y - self.aim.perp() * point.x;
        if self.closed {
            let half = Vec2::Y * (PADDLE_H - PADDLE_W) / 2.0;
            return (vec![(place(-half), place(half))], PADDLE_W / 2.0);
        }
        let hinge = place(TONG_HINGE);
        let [one, other] = [-1.0, 1.0].map(|side| place(Vec2::new(TONG_TIP_OPEN.x * side, TONG_PAD_OUTER_Y)));
        (vec![(hinge, one), (hinge, other), (one, other)], TONG_PAD_HALF_WIDTH)
    }

    pub(crate) fn touches(self, other: TongBody) -> bool {
        let (own, own_radius) = self.lines();
        let (theirs, their_radius) = other.lines();
        own.iter().any(|&one| theirs.iter().any(|&two| line_distance(one, two) < own_radius + their_radius))
    }
}

/// The point of `line` nearest `point`.
pub(crate) fn nearest_on_line(point: Vec2, line: (Vec2, Vec2)) -> Vec2 {
    let span = line.1 - line.0;
    let share = (point - line.0).dot(span) / span.length_squared().max(f32::EPSILON);
    line.0 + span * share.clamp(0.0, 1.0)
}

fn line_distance(one: (Vec2, Vec2), two: (Vec2, Vec2)) -> f32 {
    let side = |line: (Vec2, Vec2), point: Vec2| (line.1 - line.0).perp_dot(point - line.0);
    if side(one, two.0) * side(one, two.1) < 0.0 && side(two, one.0) * side(two, one.1) < 0.0 {
        return 0.0;
    }
    [(one.0, two), (one.1, two), (two.0, one), (two.1, one)]
        .into_iter()
        .map(|(point, line)| point.distance(nearest_on_line(point, line)))
        .fold(f32::INFINITY, f32::min)
}

/// Where a patty at `patty` goes when `rammer` knocks it from a tong that was headed `toward` its
/// grill: back up the court at a slant, away from the side it was struck on. As off a Pong
/// paddle, how far from the middle it was struck sets how steep. `even` picks a side for a blow
/// that is dead center.
pub(crate) fn knock_direction(patty: Vec2, rammer: Vec2, toward: Vec2, even: bool) -> Vec2 {
    let side = toward.perp();
    let across = (patty - rammer).dot(side);
    let sign = if across.abs() < 0.5 {
        if even { 1.0 } else { -1.0 }
    } else {
        across.signum()
    };
    let slant = (across.abs() / (PADDLE_H / 2.0) * STEEPEST_KNOCK).clamp(SHALLOWEST_KNOCK, STEEPEST_KNOCK);
    (side * sign * slant - toward).normalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tong(x: f32, y: f32, aim: Vec2, closed: bool) -> TongBody {
        TongBody { position: Vec2::new(x, y), aim, closed }
    }

    #[test]
    fn tongs_touch_where_they_are_drawn_and_not_before() {
        for closed in [false, true] {
            let one = tong(0.0, 0.0, Vec2::X, true);
            assert!(!one.touches(tong(79.0, 0.0, Vec2::NEG_X, closed)), "tip to tip, a pixel apart");
            assert!(one.touches(tong(77.0, 0.0, Vec2::NEG_X, closed)));
            assert!(one.touches(tong(10.0, 0.0, Vec2::Y, closed)), "one across the other");
        }
        let beside = |closed| tong(0.0, 0.0, Vec2::X, true).touches(tong(0.0, 30.0, Vec2::X, closed));
        assert!(beside(false) && !beside(true), "an open jaw is wider than a shut one");
    }

    #[test]
    fn a_knock_goes_back_up_the_court_away_from_the_blow_and_misses_the_grill_behind() {
        for toward in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            for across in [-39.0, -5.0, 0.0, 5.0, 39.0] {
                let direction = knock_direction(Vec2::ZERO, toward * 40.0 - toward.perp() * across, toward, true);
                assert!((direction.length() - 1.0).abs() < 0.001);
                let back = -direction.dot(toward);
                let slant = direction.dot(toward.perp());
                assert!(back > 0.0);
                assert!(slant.abs() / back >= SHALLOWEST_KNOCK - 0.001);
                assert!(across == 0.0 || slant.signum() == f32::signum(across));
            }
        }
        let flips = |even| knock_direction(Vec2::ZERO, Vec2::X, Vec2::X, even).y;
        assert!(flips(true) * flips(false) < 0.0);
    }
}
