//! Ball housekeeping: keeping every ball at its intended speed, spawning
//! extra balls (multi-ball power-up), and tearing balls down.

use super::entity_position;
use crate::constants::*;
use crate::types::*;
use engine_core::prelude::*;

/// Direction for a freshly served ball: fixed horizontal sign, pseudo-random
/// vertical spread derived from the frame counter. `salt` decorrelates
/// multiple balls served on the same frame.
pub(crate) fn serve_direction(frame: u32, salt: u32, dir_x: f32) -> Vec2 {
    let hash = frame.wrapping_mul(2654435761).wrapping_add(salt);
    let t = ((hash >> 16) as f32) / 65535.0;
    Vec2::new(dir_x, t * 1.2 - 0.6).normalize()
}

impl PongGame {
    pub(super) fn shot_speed(&mut self, ball: EntityId) -> f32 {
        let speed = SHOT_SPEED * self.balls.speed_mult.get(&ball).copied().unwrap_or(1.0);
        self.boosted_speed(ball, speed)
    }

    pub(super) fn bound_patties(&mut self, world: &mut World) {
        let limit = Vec2::new(COURT_HALF_W, COURT_HALF_H) - Vec2::splat(BALL_RADIUS);
        for ball in self.balls.all() {
            let Some(transform) = world.get_mut::<Transform2D>(ball) else {
                continue;
            };
            let position = transform.position;
            let Some((mut velocity, _)) = self.physics.get_body_velocity(ball) else {
                continue;
            };
            if !position.is_finite() || !velocity.is_finite() {
                transform.position = Vec2::ZERO;
                self.physics.reset_body(ball, Vec2::ZERO);
                continue;
            }
            let inside = position.clamp(-limit, limit);
            if inside != position {
                transform.position = inside;
                self.physics.reset_body(ball, inside);
                for axis in 0..2 {
                    if inside[axis] != position[axis] && position[axis] * velocity[axis] > 0.0 {
                        velocity[axis] *= -1.0;
                    }
                }
            }
            self.physics
                .set_velocity(ball, velocity.clamp_length_max(MAX_SPEED), 0.0);
        }
    }

    /// Multi-ball power-up: spawn a new ball at the source ball's position,
    /// fired toward the opposite side — the meatball visibly splits.
    pub(crate) fn spawn_extra_ball(&mut self, ctx: &mut GameContext, source_ball: EntityId) {
        let pos = entity_position(ctx.world, source_ball).unwrap_or(Vec2::ZERO);
        let source_vx = self
            .physics
            .get_body_velocity(source_ball)
            .map(|(v, _)| v.x)
            .unwrap_or(BALL_INITIAL_SPEED);

        let split = [Side::Left, Side::Right]
            .into_iter()
            .map(|side| self.tongs.get(side))
            .find(|tong| tong.held == Some(source_ball))
            .map(|tong| tong.aim.perp() * (BALL_SIZE + 2.0))
            .unwrap_or_default();
        let name = self.next_extra_ball_name();
        let entity = self.spawn_ball(ctx.world, &name);
        if let Some(transform) = ctx.world.get_mut::<Transform2D>(entity) {
            transform.position = pos + split;
        }

        // Use the same direction formula as the initial serve so multi-ball
        // spawns have real vertical spread instead of a shallow mirror of the
        // source ball's trajectory. Fires opposite the source for gameplay.
        let dir_x = if source_vx >= 0.0 { -1.0 } else { 1.0 };
        let dir = serve_direction(self.frame_count, 0xB5297A4D, dir_x);
        let speed = self.boosted_speed(entity, BALL_INITIAL_SPEED);
        self.physics.set_velocity(entity, dir * speed, 0.0);

        self.balls.extras.push(entity);
    }

    /// Destroy one ball and drop all bookkeeping for it (promoting an extra
    /// to primary if needed).
    pub(crate) fn destroy_ball(&mut self, world: &mut World, ball: EntityId) {
        for side in [Side::Left, Side::Right] {
            let control = self.tongs.get_mut(side);
            if control.held == Some(ball) {
                control.held = None;
                control.protection = 0.0;
            }
        }
        self.balls.remove(ball);
        self.physics.destroy_entity(world, ball);
    }

    pub(crate) fn destroy_all_extra_balls(&mut self, world: &mut World) {
        while let Some(ball) = self.balls.extras.pop() {
            self.destroy_ball(world, ball);
        }
    }
}
