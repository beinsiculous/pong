//! Independent movement and aim, shared by both humans and the CPU.
use super::{entity_position, jaws};
use crate::constants::*;
use crate::controls::AIM;
use crate::jaw::JAW_AXIS_DEAD_ZONE;
use crate::types::*;
use engine_core::prelude::*;

#[derive(Default, Clone, Copy)]
struct Command {
    movement: Vec2,
    aim: Vec2,
    pressed: bool,
    down: bool,
}

fn human(ctx: &GameContext, player: PlayerId) -> Command {
    let aim = Vec2::from(ctx.players.aim(player, AIM, JAW_AXIS_DEAD_ZONE, ctx.input));
    let movement = Vec2::new(
        ctx.players.move_x(player, ctx.input),
        ctx.players.move_y(player, ctx.input),
    );
    Command {
        movement: movement.clamp_length_max(1.0),
        aim: aim.normalize_or_zero(),
        pressed: ctx.players.just_activated(player, GameAction::Action1, ctx.input),
        down: ctx.players.is_active(player, GameAction::Action1, ctx.input),
    }
}

impl PongGame {
    pub(crate) fn is_cpu_tong(&self, side: Side) -> bool {
        self.settings.mode == GameMode::SinglePlayer && side == Side::Right
    }

    pub(super) fn ready(&self, ctx: &GameContext) -> bool {
        [PlayerId::P1, PlayerId::P2].into_iter().any(|player| {
            if player == PlayerId::P2 && self.settings.mode == GameMode::SinglePlayer {
                return false;
            }
            let input = human(ctx, player);
            input.pressed || input.movement.length() > 0.15
        })
    }

    fn cpu_pace(&self) -> f32 {
        self.settings.difficulty.ai_speed() / PADDLE_SPEED
    }

    fn cpu(&self, world: &World, position: Vec2) -> Command {
        let carrying = self.tongs.right.held.is_some();
        let hesitates = self.tongs.right.hesitation > 0.0;
        if hesitates && !carrying {
            return Command::default();
        }
        let target = if carrying {
            Vec2::new(-GOAL_SENSOR_X, 0.0)
        } else {
            let Some((ball, target)) = self
                .balls
                .all()
                .into_iter()
                .filter_map(|ball| Some((ball, entity_position(world, ball)?)))
                .min_by(|first, second| {
                    first
                        .1
                        .distance_squared(position)
                        .total_cmp(&second.1.distance_squared(position))
                })
            else {
                return Command::default();
            };
            // A carried patty is knocked loose, never snatched: the computer's timing is perfect,
            // and a steal the moment the grace ends would leave a person nothing to answer.
            if self.tongs.left.held == Some(ball) {
                let charge = (self.tongs.left.target - position).normalize_or(Vec2::NEG_X);
                return Command { movement: charge * self.cpu_pace(), aim: charge, ..Command::default() };
            }
            target
        };
        let offset = target - position;
        let aim = offset.normalize_or_zero();
        let distance = offset.length();
        let approach = if carrying {
            distance > CPU_SHOT_DISTANCE
        } else {
            (GRIP_REACH - GRIP_RADIUS..GRIP_REACH + GRIP_RADIUS).contains(&distance)
        };
        let movement = if !carrying && distance < GRIP_REACH {
            if aim == Vec2::ZERO {
                Vec2::X
            } else {
                -aim
            }
        } else {
            aim
        };
        if carrying && !approach && hesitates {
            return Command { aim, down: true, ..Command::default() };
        }
        Command {
            movement: movement * self.cpu_pace(),
            aim,
            down: approach,
            pressed: approach,
        }
    }

    pub(super) fn update_paddles(&mut self, ctx: &mut GameContext) -> [Vec2; 2] {
        let mut velocities = [Vec2::ZERO; 2];
        let mut grabs = [false; 2];
        let jaws_toggle = crate::menu::jaws_toggle(ctx.settings);
        for (index, side) in [Side::Left, Side::Right].into_iter().enumerate() {
            let tong = self.playfield.paddle(side).unwrap();
            let body = entity_position(ctx.world, tong).unwrap_or_default();
            let cpu = self.is_cpu_tong(side);
            let input = if cpu {
                let command = self.cpu(ctx.world, body);
                let control = self.tongs.get_mut(side);
                // The aim it takes before a throw starts only once it stands still in range.
                if control.held.is_none() || command.movement == Vec2::ZERO {
                    control.hesitation = (control.hesitation - ctx.delta_time).max(0.0);
                }
                command
            } else {
                human(ctx, [PlayerId::P1, PlayerId::P2][index])
            };
            let control = self.tongs.get_mut(side);
            if input.aim != Vec2::ZERO {
                control.aim = input.aim;
            }
            let start = if control.observed == body {
                control.target
            } else {
                body
            };
            let speed = if control.held.is_some() {
                PADDLE_SPEED * CARRY_SPEED
            } else {
                PADDLE_SPEED
            };
            control.stunned = (control.stunned - ctx.delta_time).max(0.0);
            let travel = if control.stunned > 0.0 { control.recoil } else { input.movement * speed };
            let limit = Vec2::new(COURT_HALF_W - PADDLE_H / 2.0, PADDLE_MAX_Y);
            control.target = (start + travel * ctx.delta_time).clamp(-limit, limit);
            control.observed = body;
            if ctx.delta_time > 0.0 {
                velocities[index] = (control.target - start) / ctx.delta_time;
            }
            self.physics.set_kinematic_target(tong, control.target, Vec2::Y.angle_to(control.aim));

            control.protection = (control.protection - ctx.delta_time).max(0.0);
            if !input.down || input.pressed {
                control.blocked = false;
            }
            let previous = control.closed;
            control.closed = if control.stunned > 0.0 {
                false
            } else if !cpu && jaws_toggle {
                previous ^ input.pressed
            } else {
                input.down && !control.blocked
            };
            grabs[index] = control.closed && !previous;
            let jaw = if control.closed { Jaw::Closed } else { Jaw::Open };
            jaws::drive_tong(ctx.world, tong, control, jaw);
            jaws::apply_tong_collider(ctx.world, tong);
            let shut = ctx
                .world
                .get::<ClipStateMachine>(tong)
                .is_some_and(|machine| machine.state() == TONG_CLOSED);
            if let Some(collider) = ctx.world.get_mut::<Collider>(tong) {
                if shut {
                    collider.shape = crate::jaw::tong_collider();
                }
                collider.is_sensor = !control.closed || !shut;
            }
        }
        self.update_grips(ctx, grabs);
        self.knock_patties_loose(ctx);
        velocities
    }

    /// Draw both tongs the way they have turned, after the physics has turned their bodies.
    pub(crate) fn draw_turns(&mut self, ctx: &mut GameContext) {
        for side in [Side::Left, Side::Right] {
            let Some(tong) = self.playfield.paddle(side) else { continue };
            let control = self.tongs.get_mut(side);
            control.turn.swing(control.aim, ctx.delta_time);
            control.turn.draw(ctx.world, tong, self.sheets.grips.sheet(TONG_LEFT.path));
        }
        self.lay_gear(ctx.world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gameplay::entity_y;
    #[test]
    fn a_phone_aims_apart_from_moving_and_the_aim_stays_when_let_go() {
        use engine_core::test_support::{GameHarness, InputEvent};

        let asset_base = format!("{}/assets", env!("CARGO_MANIFEST_DIR"));
        let mut harness = GameHarness::new(PongGame::default(), crate::game_config(&asset_base));
        harness.game_mut().settings.mode = GameMode::TwoPlayer;
        harness.game_mut().state = GameState::Playing;
        harness.step(1.0 / 60.0, &[]);

        let [_, _, _, aim_up] = REMOTE_ACTION_CUSTOM;
        for action_mask in [REMOTE_ACTION_MOVE_LEFT | aim_up, REMOTE_ACTION_MOVE_LEFT] {
            let player = PlayerId::P2;
            harness.step(1.0 / 60.0, &[InputEvent::RemotePlayerUpdated { player, action_mask, move_x: 0.0, move_y: 0.0 }]);
            assert_eq!(harness.game_mut().tongs.get_mut(Side::Right).aim, Vec2::Y);
        }
    }

    #[test]
    fn remote_player_p2_steers_right_tong_and_stops_on_clear() {
        use engine_core::test_support::{GameHarness, InputEvent};

        let asset_base = format!("{}/assets", env!("CARGO_MANIFEST_DIR"));
        let mut harness = GameHarness::new(PongGame::default(), crate::game_config(&asset_base));
        harness.game_mut().settings.mode = GameMode::TwoPlayer;
        harness.game_mut().state = GameState::Playing;
        harness.step(1.0 / 60.0, &[]);

        let initial_right_y = entity_y(
            harness.world(),
            harness.game().playfield.right_paddle.expect("right paddle"),
        );

        harness.step(
            1.0 / 60.0,
            &[InputEvent::RemotePlayerUpdated {
                player: PlayerId::P2,
                action_mask: REMOTE_ACTION_MOVE_UP | REMOTE_ACTION_MOVE_LEFT,
                move_x: 0.0,
                move_y: 0.0,
            }],
        );
        // Step one more frame so the kinematic body target integrates into the transform.
        harness.step(1.0 / 60.0, &[]);
        let moved_right_y = entity_y(
            harness.world(),
            harness.game().playfield.right_paddle.expect("right paddle"),
        );
        assert!(
            moved_right_y > initial_right_y,
            "remote PlayerId::P2 MoveUp should raise right tong ({moved_right_y} <= {initial_right_y})"
        );

        harness.step(1.0 / 60.0, &[InputEvent::RemotePlayerCleared(PlayerId::P2)]);
        let settled_right_y = entity_y(
            harness.world(),
            harness.game().playfield.right_paddle.expect("right paddle"),
        );
        harness.step(1.0 / 60.0, &[]);
        let after_clear_y = entity_y(
            harness.world(),
            harness.game().playfield.right_paddle.expect("right paddle"),
        );
        assert!(
            (after_clear_y - settled_right_y).abs() < 0.01,
            "clearing remote P2 must stop the right tong immediately ({settled_right_y} -> {after_clear_y})"
        );
    }
}
