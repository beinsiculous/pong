//! How a loose patty deflects from a jaw or the court.

use super::*;
use crate::knock::nearest_on_line;

impl Arena {
    /// A shut tong is a bat, whether or not it holds the other patty. Open ones let a patty through.
    pub(super) fn bounce_off_tongs(&mut self, patty: &mut Patty, events: &mut Vec<ArenaEvent>) {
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
            // A cancelled grip can leave a loose patty at rest. A bat must put it back in play.
            if patty.velocity == Vec2::ZERO {
                patty.fly(normal * self.paced(RALLY_SPEED));
                events.push(ArenaEvent::Batted { seat, position: patty.position });
                continue;
            }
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

    pub(super) fn bounce_off_rails(&mut self, patty: &mut Patty) {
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
}
