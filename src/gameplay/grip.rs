//! Resolve both fresh closes against the same snapshot before moving any patty.
use super::entity_position;
use crate::constants::*;
use crate::knock::{knock_direction, recoil, TongBody, KNOCK_STUN_SECONDS};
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
                // The computer never steals, not even by reaching for another patty beside it.
                if opponent.held == Some(ball) && (opponent.protection > 0.0 || self.is_cpu_tong(side)) {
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
                opponent.stick_closed = false;
                opponent.stick_reengage = false;
                opponent.reengage_aim = None;
                opponent.button_reengage = false;
                opponent.pending_flick_throw = None;
                opponent.blocked = true;
            }
            let control = self.tongs.get_mut(side);
            self.balls.before_boost.remove(&ball);
            control.held = Some(ball);
            control.protection = STEAL_GRACE;
            control.hesitation = self.settings.difficulty.reaction_seconds();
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
                let hesitation = self.settings.difficulty.reaction_seconds();
                let control = self.tongs.get_mut(side);
                control.held = None;
                control.protection = 0.0;
                // Or the computer would catch its own throw while it is still in reach.
                control.hesitation = hesitation;
                contacts.push((ball, side));
            }
        }
        self.spawn_paddle_hit_visuals(ctx, &contacts);
    }

    /// Two tongs that run into each other jolt open, and a patty either one carried flies back up
    /// the court like a Pong ball. A fresh grip keeps its patty for the same grace a steal waits.
    pub(super) fn knock_patties_loose(&mut self, ctx: &mut GameContext) {
        let [left, right] = SIDES.map(|side| {
            let control = self.tongs.get(side);
            TongBody { position: control.target, aim: control.aim, closed: control.closed }
        });
        if !left.touches(right) {
            return;
        }
        let mut knocked = Vec::new();
        for (side, rammer, toward) in [(Side::Left, right, Vec2::X), (Side::Right, left, Vec2::NEG_X)] {
            let control = self.tongs.get(side);
            let Some(ball) = control.held.filter(|_| control.protection <= 0.0) else { continue };
            let Some(position) = entity_position(ctx.world, ball) else { continue };
            let even = self.frame_count.is_multiple_of(2);
            let speed = self.boosted_speed(ball, BALL_INITIAL_SPEED);
            if let Some(collider) = ctx.world.get_mut::<Collider>(ball) {
                collider.is_sensor = false;
            }
            self.physics.set_velocity(ball, knock_direction(position, rammer.position, toward, even) * speed, 0.0);
            self.tongs.get_mut(side).held = None;
            knocked.push((ball, side.opposite()));
        }
        if knocked.is_empty() {
            return;
        }
        for (side, own, other) in [(Side::Left, left, right), (Side::Right, right, left)] {
            let control = self.tongs.get_mut(side);
            // With two patties in play the other tong may still be inside its own grace.
            if control.held.is_some() {
                continue;
            }
            control.closed = false;
            control.stick_closed = false;
            control.stick_reengage = false;
            control.reengage_aim = None;
            control.button_reengage = false;
            control.pending_flick_throw = None;
            control.blocked = true;
            control.stunned = KNOCK_STUN_SECONDS;
            control.recoil = recoil(own.position, other.position, own.aim);
            if let Some(collider) = self.playfield.paddle(side).and_then(|tong| ctx.world.get_mut::<Collider>(tong)) {
                collider.is_sensor = true;
            }
        }
        self.spawn_paddle_hit_visuals(ctx, &knocked);
    }
}
