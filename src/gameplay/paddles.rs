//! Independent movement and aim, shared by both humans and the CPU.
use super::{entity_position, jaws};
use crate::constants::*;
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
    use KeyCode::*;
    let keys = |left, right, down, up| {
        let key = |code| if ctx.input.is_key_pressed(code) { 1.0 } else { 0.0 };
        Vec2::new(key(right) - key(left), key(up) - key(down))
    };
    let pad = ctx
        .players
        .pad_of(player)
        .and_then(|id| ctx.input.gamepads().get_gamepad(id));
    let axis = |axis| pad.map_or(0.0, |pad| pad.axis_value(axis));
    let stick = Vec2::new(axis(GamepadAxis::RightStickX), axis(GamepadAxis::RightStickY));
    let mut aim = if player == PlayerId::P1 {
        keys(ArrowLeft, ArrowRight, ArrowDown, ArrowUp)
    } else {
        keys(KeyF, KeyH, KeyG, KeyT)
    };
    if stick.length() > JAW_AXIS_DEAD_ZONE {
        aim = stick;
    }
    let movement = if player == PlayerId::P1 {
        Vec2::new(
            ctx.players.move_x(player, ctx.input),
            ctx.players.move_y(player, ctx.input),
        )
    } else {
        // P2's engine defaults include the arrows, reserved here for P1's aim.
        let mut movement = keys(KeyJ, KeyL, KeyK, KeyI)
            + Vec2::new(axis(GamepadAxis::LeftStickX), axis(GamepadAxis::LeftStickY));
        if let Some(remote) = ctx.input.remote_players().player(player) {
            let direction = |negative, positive, analog: f32| {
                if analog != 0.0 {
                    analog
                } else {
                    (remote.is_action_active(positive) as i8 - remote.is_action_active(negative) as i8) as f32
                }
            };
            movement += Vec2::new(
                direction(GameAction::MoveLeft, GameAction::MoveRight, remote.move_x()),
                direction(GameAction::MoveDown, GameAction::MoveUp, remote.move_y()),
            );
        }
        movement
    };
    if aim == Vec2::ZERO && ctx.input.remote_players().player(player).is_some() {
        aim = movement;
    }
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

    fn cpu(&self, world: &World, position: Vec2) -> Command {
        let carrying = self.tongs.right.held.is_some();
        let target = if carrying {
            Vec2::new(GOAL_SENSOR_X, 0.0)
        } else {
            let Some(target) = self
                .balls
                .all()
                .into_iter()
                .filter_map(|ball| entity_position(world, ball))
                .min_by(|first, second| {
                    first
                        .distance_squared(position)
                        .total_cmp(&second.distance_squared(position))
                })
            else {
                return Command::default();
            };
            target
        };
        let offset = target - position;
        let aim = offset.normalize_or_zero();
        let distance = offset.length();
        let approach = if carrying {
            distance > CPU_SHOT_DISTANCE
        } else {
            (GRIP_REACH - GRIP_RADIUS..GRIP_REACH + GRIP_RADIUS).contains(&distance)
                && self.tongs.left.protection <= 0.0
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
        Command {
            movement: movement * self.settings.difficulty.ai_speed() / PADDLE_SPEED,
            aim,
            down: approach,
            pressed: approach,
        }
    }

    pub(super) fn update_paddles(&mut self, ctx: &mut GameContext) -> [Vec2; 2] {
        let mut velocities = [Vec2::ZERO; 2];
        let mut grabs = [false; 2];
        for (index, side) in [Side::Left, Side::Right].into_iter().enumerate() {
            let tong = self.playfield.paddle(side).unwrap();
            let body = entity_position(ctx.world, tong).unwrap_or_default();
            let cpu = self.is_cpu_tong(side);
            let input = if cpu {
                self.cpu(ctx.world, body)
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
            let limit = Vec2::new(COURT_HALF_W - PADDLE_H / 2.0, PADDLE_MAX_Y);
            control.target = (start + input.movement * speed * ctx.delta_time).clamp(-limit, limit);
            control.observed = body;
            if ctx.delta_time > 0.0 {
                velocities[index] = (control.target - start) / ctx.delta_time;
            }
            let axis = control.facing.oriented(Vec2::Y);
            let rotation = axis.perp_dot(control.aim).atan2(axis.dot(control.aim));
            self.physics.set_kinematic_target(tong, control.target, rotation);

            control.protection = (control.protection - ctx.delta_time).max(0.0);
            if !input.down || input.pressed {
                control.blocked = false;
            }
            let previous = control.closed;
            control.closed = if !cpu && self.settings.toggle_grip {
                previous ^ input.pressed
            } else {
                input.down && !control.blocked
            };
            grabs[index] = control.closed && !previous;
            let jaw = if control.closed { Jaw::Closed } else { Jaw::Open };
            jaws::drive_tong(ctx.world, tong, control, jaw, None);
            jaws::apply_tong_collider(ctx.world, tong);
            let shut = ctx
                .world
                .get::<ClipStateMachine>(tong)
                .and_then(|machine| Facing::split(machine.state()))
                .is_some_and(|(clip, _)| clip == TONG_CLOSED);
            if let Some(collider) = ctx.world.get_mut::<Collider>(tong) {
                if shut {
                    collider.shape = crate::jaw::tong_collider();
                }
                collider.is_sensor = !control.closed || !shut;
            }
        }
        self.update_grips(ctx, grabs);
        velocities
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gameplay::entity_y;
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
