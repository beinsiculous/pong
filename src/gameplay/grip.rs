//! Resolve both fresh closes against the same snapshot before moving any patty.
use super::entity_position;
use crate::constants::*;
use crate::types::*;
use engine_core::prelude::*;

const SIDES: [Side; 2] = [Side::Left, Side::Right];

impl PongGame {
    pub(super) fn update_grips(&mut self, ctx: &mut GameContext, grabs: [bool; 2]) {
        let balls = self.balls.all();
        let mut candidates = Vec::new();
        for (index, side) in SIDES.into_iter().enumerate() {
            if !grabs[index] {
                continue;
            }
            let control = self.tongs.get(side);
            let opponent = self.tongs.get(side.opposite());
            for &ball in &balls {
                if opponent.held == Some(ball) && opponent.protection > 0.0 {
                    continue;
                }
                let Some(position) = entity_position(ctx.world, ball) else {
                    continue;
                };
                let distance = position.distance(control.target + control.aim * GRIP_REACH);
                if distance <= GRIP_RADIUS {
                    candidates.push((distance, side, ball));
                }
            }
        }
        let priority = self.score.tie_priority;
        candidates.sort_by(|first, second| {
            first
                .0
                .total_cmp(&second.0)
                .then_with(|| (first.1 != priority).cmp(&(second.1 != priority)))
        });
        if let [first, second, ..] = candidates.as_slice() {
            if first.0 == second.0 && first.2 == second.2 {
                self.score.tie_priority = priority.opposite();
            }
        }
        let mut contacts = Vec::new();
        for (_, side, ball) in candidates {
            if self.tongs.get(side).held.is_some() || contacts.iter().any(|&(taken, _)| taken == ball) {
                continue;
            }
            let opponent = self.tongs.get_mut(side.opposite());
            if opponent.held == Some(ball) {
                opponent.held = None;
                opponent.closed = false;
                opponent.blocked = true;
            }
            let control = self.tongs.get_mut(side);
            self.balls.before_boost.remove(&ball);
            control.held = Some(ball);
            control.protection = STEAL_GRACE;
            contacts.push((ball, side));
        }
        for side in SIDES {
            let control = self.tongs.get(side);
            let Some(ball) = control.held else { continue };
            let closed = control.closed;
            let aim = control.aim;
            let extent = Vec2::new(COURT_HALF_W, COURT_HALF_H) - Vec2::splat(BALL_RADIUS);
            let position = (control.target + aim * GRIP_REACH).clamp(-extent, extent);
            if let Some(transform) = ctx.world.get_mut::<Transform2D>(ball) {
                transform.position = position;
            }
            if let Some(collider) = ctx.world.get_mut::<Collider>(ball) {
                collider.is_sensor = closed;
            }
            self.physics.reset_body(ball, position);
            if !closed {
                let speed = self.shot_speed(ball);
                self.physics.set_velocity(ball, aim * speed, 0.0);
                self.tongs.get_mut(side).held = None;
                self.tongs.get_mut(side).protection = 0.0;
                contacts.push((ball, side));
            }
        }
        self.spawn_paddle_hit_visuals(ctx, &contacts);
    }
}
