//! Goal detection and scoring: how a tong and a grill react to a hit and to a goal,
//! point awards, the between-points respawn, and the match win condition.

use super::{entity_position, ripple_grid};
use crate::constants::*;
use crate::effects;
use crate::spawning::{goal_fire_machine, spawn_effect};
use crate::types::*;
use engine_core::prelude::*;

/// One frame's collisions, sorted into the two things scoring does with them.
pub(crate) struct FrameCollisions {
    /// Balls that arrived on a tong this frame, with the side that returned them.
    pub(crate) paddle_hits: Vec<(EntityId, Side)>,
    /// Balls a goal sensor caught, with the side that gets the point.
    pub(crate) balls_scored: Vec<(EntityId, Side)>,
}

impl PongGame {
    pub(crate) fn check_goals(&mut self, ctx: &mut GameContext, collisions: &[CollisionData]) {
        let balls = self.balls.all();
        // Sensor-only jaws and carried patties can overlap without batting.
        let physical: Vec<_> = collisions
            .iter()
            .filter(|collision| {
                [Side::Left, Side::Right].into_iter().all(|side| {
                    let tong = self.playfield.paddle(side).unwrap();
                    !balls.iter().any(|&ball| {
                        collision.event.involves(ball, tong)
                            && (ctx
                                .world
                                .get::<Collider>(tong)
                                .is_none_or(|shape| shape.is_sensor)
                                || ctx
                                    .world
                                    .get::<Collider>(ball)
                                    .is_none_or(|shape| shape.is_sensor))
                    })
                })
            })
            .cloned()
            .collect();
        let mut found = self.handle_paddle_hits_and_collect_goals(&physical, &balls);
        self.spawn_paddle_hit_visuals(ctx, &found.paddle_hits);
        // A held sensor can move on a frame without a physics step.
        for ball in balls {
            if found.balls_scored.iter().any(|&(scored, _)| scored == ball) {
                continue;
            }
            let Some(position) = entity_position(ctx.world, ball) else {
                continue;
            };
            for side in [Side::Left, Side::Right] {
                let goal = if side == Side::Left {
                    self.playfield.left_goal
                } else {
                    self.playfield.right_goal
                };
                let Some(center) = goal.and_then(|id| entity_position(ctx.world, id)) else {
                    continue;
                };
                if (position - center)
                    .abs()
                    .cmple(Vec2::new(GOAL_SENSOR_W, GRATE_HEIGHT) * 0.5)
                    .all()
                {
                    found.balls_scored.push((ball, side.opposite()));
                }
            }
        }
        if found.balls_scored.is_empty() {
            return;
        }
        // Simultaneous winners play on to a clear lead.
        let scored = found.balls_scored;
        for &(ball, side) in &scored {
            self.score_ball(ctx, ball, side);
        }
        if self.balls.is_empty() {
            self.respawn_for_serve(ctx.world);
            for (_, side) in scored {
                self.react_to_goal_against(ctx.world, side.opposite());
            }
        }
    }

    /// React to this frame's collisions: a tong that really returned a ball reports
    /// the hit (and an Insane-mode one doubles that ball's speed), and any ball that
    /// crossed a goal sensor is reported with who gets the point.
    ///
    /// Reads no context of its own: what a hit looks like is the pass that draws it,
    /// and what is decided here is which events were hits at all.
    pub(crate) fn handle_paddle_hits_and_collect_goals(
        &mut self,
        collisions: &[CollisionData],
        all_balls: &[EntityId],
    ) -> FrameCollisions {
        let left_paddle = self.playfield.left_paddle.unwrap();
        let right_paddle = self.playfield.right_paddle.unwrap();
        let left_goal = self.playfield.left_goal.unwrap();
        let right_goal = self.playfield.right_goal.unwrap();

        let insane = self.settings.chaos.is_insane();
        let mut found = FrameCollisions {
            paddle_hits: Vec::new(),
            balls_scored: Vec::new(),
        };
        let mut bats: Vec<EntityId> = Vec::new();

        // Only a `started` is a hit. The engine reports a pair by diffing the step's
        // contact set against the last one, so a jaw whose collider is rebuilt under a
        // ball it already touches emits no new start — a rebuild never echoes a hit.
        for collision in collisions {
            if !collision.event.started {
                continue;
            }
            for &b in all_balls {
                let mut hit_paddle = false;
                for (tong, side) in [(left_paddle, Side::Left), (right_paddle, Side::Right)] {
                    if !collision.event.involves(b, tong) {
                        continue;
                    }
                    self.score.last_touch = Some(side);
                    found.paddle_hits.push((b, side));
                    hit_paddle = true;
                }
                if hit_paddle {
                    bats.push(b);
                }
                let already_scored = found.balls_scored.iter().any(|(bb, _)| *bb == b);
                if !already_scored {
                    if collision.event.involves(b, left_goal) {
                        found.balls_scored.push((b, Side::Right));
                    } else if collision.event.involves(b, right_goal) {
                        found.balls_scored.push((b, Side::Left));
                    }
                }
            }
        }

        // A bat supplies a new velocity, replacing any earlier boosted shot.
        for ball in bats {
            let factor = if insane { 2.0 } else { 1.0 };
            if insane {
                let multiplier = self.balls.speed_mult.entry(ball).or_insert(1.0);
                *multiplier = (*multiplier * factor).min(MAX_SPEED / SHOT_SPEED);
            }
            if let Some((velocity, angular)) = self.physics.get_body_velocity(ball) {
                let original = self.balls.before_boost.remove(&ball);
                let speed = original.unwrap_or_else(|| velocity.length()) * factor;
                let speed = self.boosted_speed(ball, speed);
                self.physics
                    .set_velocity(ball, velocity.normalize_or_zero() * speed, angular);
            }
        }

        found
    }

    /// Spawn paddle-hit visuals: a directional particle burst plus a grid
    /// ripple. Runs after the speed-boost pass so velocities are settled
    /// before positions are read. The burst keeps the paddle-side colour — every
    /// sprite is the art's own now, so this is the last place a side's colour shows.
    pub(crate) fn spawn_paddle_hit_visuals(&mut self, ctx: &mut GameContext, hits: &[(EntityId, Side)]) {
        let theme = self.current_theme();

        let mut hit_events: Vec<(Vec2, Vec4, Vec2)> = Vec::new();
        for &(ball, side) in hits {
            let paddle_color = if side == Side::Left {
                LEFT_COLOR
            } else {
                RIGHT_COLOR
            };
            let Some(ball_pos) = entity_position(ctx.world, ball) else {
                continue;
            };
            let Some(origin) = self
                .playfield
                .paddle(side)
                .and_then(|id| entity_position(ctx.world, id))
            else {
                continue;
            };
            let normal = (ball_pos - origin).normalize_or_zero();
            hit_events.push((ball_pos, paddle_color, normal));
        }
        for (pos, color, normal) in hit_events {
            let burst = effects::paddle_hit_burst(color, normal, &theme, self.sheets.white);
            ctx.particles.spawn_burst(pos, &burst);
            ripple_grid(ctx.world, pos, HIT_RIPPLE_STRENGTH, HIT_RIPPLE_RADIUS);
        }
        // Two balls hitting in one frame are two hits, as they are two bursts.
        for &(_, side) in hits {
            if let Some(tong) = self.playfield.paddle(side) {
                self.music.hit(ctx, tong);
            }
            if !self.is_cpu_tong(side) {
                let player = match side {
                    Side::Left => PlayerId::P1,
                    Side::Right => PlayerId::P2,
                };
                ctx.emit_room_cue(&RoomCue::haptic(player, "hit"));
            }
        }
    }

    /// A goal the sensor caught: mark where the ball died with the scorer's burst,
    /// then concede it.
    fn score_ball(&mut self, ctx: &mut GameContext, ball: EntityId, scorer: Side) {
        // Captured before the ball is destroyed, so the burst lands where it died.
        let crossed_at = entity_position(ctx.world, ball);
        if let Some(at) = crossed_at {
            let theme = self.current_theme();
            // Explosion takes the *scorer's* color — visual reward for the player.
            let explosion_color = match scorer {
                Side::Left => LEFT_COLOR,
                Side::Right => RIGHT_COLOR,
            };
            let explosion = effects::goal_explosion(explosion_color, &theme, self.sheets.white);
            ctx.particles.spawn_burst(at, &explosion);
            ripple_grid(ctx.world, at, 800.0, 180.0);
        }
        self.concede_goal(ctx, ball, scorer.opposite(), crossed_at);
    }

    /// The grill the patty landed on flares, and the tong that failed to defend it reacts.
    pub(crate) fn concede_goal(
        &mut self,
        ctx: &mut GameContext,
        ball: EntityId,
        conceded: Side,
        crossed_at: Option<Vec2>,
    ) {
        let fire_at = crossed_at.unwrap_or_default();
        let fire = spawn_effect(
            ctx.world,
            "Goal Fire",
            &MEATBALL,
            &self.sheets.meatball,
            fire_at,
            goal_fire_machine(),
            Some(GOAL_FIRE_LIFETIME),
        );
        // The patty that landed is the one that burns.
        let look = ctx.world.get::<Sprite>(ball).map(|sprite| sprite.texture_handle);
        if let (Some(look), Some(sprite)) = (look, ctx.world.get_mut::<Sprite>(fire)) {
            sprite.texture_handle = look;
        }
        self.transient_visuals.push(fire);

        self.react_to_goal_against(ctx.world, conceded);
        self.music.goal(ctx);
        ctx.emit_room_cue(&RoomCue::haptic(PlayerId::P1, "score"));
        if self.settings.mode == GameMode::TwoPlayer {
            ctx.emit_room_cue(&RoomCue::haptic(PlayerId::P2, "score"));
        }
        self.score.award_point(conceded.opposite());
        self.add_dancer(ctx.world, conceded.opposite());
        self.destroy_ball(ctx.world, ball);
    }

    fn react_to_goal_against(&mut self, world: &mut World, conceded: Side) {
        if let Some(grill) = self.playfield.grill(conceded) {
            set_clip_state(world, grill, GRILL_SCORE);
        }
        if let Some(tong) = self.playfield.paddle(conceded) {
            set_clip_state(world, tong, TONG_SCORED_ON);
        }
    }

    /// All balls gone — clear transient match state and spawn a fresh primary ball at
    /// center for the next serve. The grill fire keeps its own lifetime across kickoff.
    pub(crate) fn respawn_for_serve(&mut self, world: &mut World) {
        self.destroy_all_powerups(world);
        self.power_ups.speed_boost.stop();
        self.score.last_touch = None;
        self.balls.speed_mult.clear();
        self.balls.primary = Some(self.spawn_ball(world, "Patty"));
        self.reset_positions(world);
        self.state = GameState::Serving;
    }

    pub(crate) fn check_win_condition(&mut self, ctx: &mut GameContext) {
        if !matches!(self.state, GameState::Playing | GameState::Serving) {
            return;
        }

        let winner = if self.score.left >= WIN_SCORE && self.score.left > self.score.right {
            Some(true)
        } else if self.score.right >= WIN_SCORE && self.score.right > self.score.left {
            Some(false)
        } else {
            None
        };

        if let Some(left_wins) = winner {
            self.destroy_all_extra_balls(ctx.world);
            self.destroy_all_powerups(ctx.world);
            self.power_ups.speed_boost.stop();
            self.unlock_win_achievements(ctx, left_wins);
            self.state = GameState::GameOver { left_wins };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game with a jaw at each end and a ball in play. The collision pass reads
    /// nothing off these entities but their ids, so none of them needs a component —
    /// only the ids have to be the ones the events name.
    fn playing() -> (PongGame, EntityId, EntityId) {
        let mut game = PongGame::default();
        let ball = EntityId::new();
        let left_tong = EntityId::new();
        game.playfield.left_paddle = Some(left_tong);
        game.playfield.right_paddle = Some(EntityId::new());
        game.playfield.left_goal = Some(EntityId::new());
        game.playfield.right_goal = Some(EntityId::new());
        game.balls.primary = Some(ball);
        (game, ball, left_tong)
    }

    /// One contact event between a ball and a tong, as the drained slice carries them.
    fn contact(ball: EntityId, tong: EntityId, started: bool, stopped: bool) -> CollisionData {
        CollisionData {
            event: CollisionEvent {
                entity_a: ball,
                entity_b: tong,
                started,
                stopped,
            },
            contacts: Vec::new(),
        }
    }

    #[test]
    fn test_only_a_started_contact_is_a_hit() {
        let (mut game, ball, tong) = playing();

        // The ball arrives: a hit, credited to the tong that returned it.
        let arrived = [contact(ball, tong, true, false)];
        let found = game.handle_paddle_hits_and_collect_goals(&arrived, &[ball]);
        assert_eq!(found.paddle_hits, vec![(ball, Side::Left)]);
        assert_eq!(game.score.last_touch, Some(Side::Left));

        // The pair going on touching (the engine reports it every step, neither started
        // nor stopped) and the pair parting are not hits, and credit nobody.
        game.score.last_touch = None;
        let ongoing = [contact(ball, tong, false, false)];
        let found = game.handle_paddle_hits_and_collect_goals(&ongoing, &[ball]);
        assert!(found.paddle_hits.is_empty(), "an ongoing contact is not a hit");
        let parted = [contact(ball, tong, false, true)];
        let found = game.handle_paddle_hits_and_collect_goals(&parted, &[ball]);
        assert!(found.paddle_hits.is_empty(), "and neither is the pair parting");
        assert_eq!(game.score.last_touch, None);

        // A hit and its bounce in one frame — two physics sub-steps — is still one
        // hit, and the next arrival is another.
        let hit_and_gone = [contact(ball, tong, true, false), contact(ball, tong, false, true)];
        let found = game.handle_paddle_hits_and_collect_goals(&hit_and_gone, &[ball]);
        assert_eq!(found.paddle_hits, vec![(ball, Side::Left)]);
        let returned = [contact(ball, tong, true, false)];
        let found = game.handle_paddle_hits_and_collect_goals(&returned, &[ball]);
        assert_eq!(
            found.paddle_hits,
            vec![(ball, Side::Left)],
            "the return after it is a hit too"
        );
    }
}
