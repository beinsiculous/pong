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
    release_aim: Option<Vec2>,
    combined_release_aim: Option<Vec2>,
    pressed: bool,
    down: bool,
    was_down: bool,
    continuous_hold: bool,
    held_across_stick_release: bool,
    stick_pressed: bool,
    stick_down: bool,
    stick_released: bool,
}

fn human(ctx: &GameContext, player: PlayerId) -> Command {
    let aim = Vec2::from(ctx.players.aim(player, AIM, JAW_AXIS_DEAD_ZONE, ctx.input));
    let release_aim = ctx
        .players
        .fresh_release_aim(player, AIM, JAW_AXIS_DEAD_ZONE, ctx.input)
        .map(|pair| Vec2::from(pair).normalize_or_zero())
        .filter(|vector| *vector != Vec2::ZERO);
    let combined_release_aim = ctx
        .players
        .combined_hold_release_aim(player, GameAction::Action1, AIM, JAW_AXIS_DEAD_ZONE, ctx.input)
        .map(|pair| Vec2::from(pair).normalize_or_zero())
        .filter(|vector| *vector != Vec2::ZERO);
    let movement = Vec2::new(
        ctx.players.move_x(player, ctx.input),
        ctx.players.move_y(player, ctx.input),
    );
    Command {
        movement: movement.clamp_length_max(1.0),
        aim: aim.normalize_or_zero(),
        release_aim,
        combined_release_aim,
        pressed: ctx.players.just_activated(player, GameAction::Action1, ctx.input),
        down: ctx.players.is_active(player, GameAction::Action1, ctx.input),
        was_down: ctx.players.was_active(player, GameAction::Action1, ctx.input),
        continuous_hold: ctx.players.is_combined_hold_continuous(player, GameAction::Action1, ctx.input),
        held_across_stick_release: ctx.players.is_held_across_aim_release(player, GameAction::Action1, ctx.input),
        stick_pressed: ctx.players.aim_hold_just_activated(player, ctx.input),
        stick_down: ctx.players.is_aim_hold_active(player, ctx.input),
        stick_released: ctx.players.aim_hold_just_released(player, ctx.input),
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
            input.pressed
                || (input.stick_pressed && input.stick_down)
                || input.movement.length() > 0.15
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
            ..Command::default()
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
            let previous = control.closed;
            let interrupted = control.interrupted;
            let replacement = control.replacement_flick.take();
            if !previous {
                control.pending_flick_throw = None;
            }
            let committed_flick_aim = control.pending_flick_throw.take();
            let deferred_button = std::mem::take(&mut control.button_reengage);
            let deferred_aim = control.reengage_aim.take();
            let deferred_active = std::mem::take(&mut control.stick_reengage)
                && (input.stick_down || input.stick_released);
            let stick_pressed = input.stick_pressed || deferred_active;
            let player_id = [PlayerId::P1, PlayerId::P2][index];
            control.stunned = (control.stunned - ctx.delta_time).max(0.0);
            control.protection = (control.protection - ctx.delta_time).max(0.0);
            let any_down = input.down || input.stick_down;
            let any_pressed = input.pressed || stick_pressed;
            if !any_down || any_pressed {
                control.blocked = false;
            }
            let grip_holding = !jaws_toggle
                && committed_flick_aim.is_none()
                && input.continuous_hold;
            let releasing_stick_grip = !cpu
                && previous
                && !grip_holding
                && (committed_flick_aim.is_some()
                    || (!jaws_toggle
                        && ((control.stick_closed && (input.stick_released || !input.stick_down))
                            || (!control.stick_closed
                                && (input.was_down || input.combined_release_aim.is_some())))));
            let toggle_carry_replay = (!cpu
                && jaws_toggle
                && previous
                && committed_flick_aim.is_none()
                && control.stunned <= 0.0)
                .then(|| {
                    let opened_at_start = deferred_button;
                    let initial_state = if opened_at_start {
                        (false, false)
                    } else {
                        (true, control.stick_closed)
                    };
                    let replay = ctx.players.toggle_state_after_release(
                        player_id,
                        GameAction::Action1,
                        initial_state,
                        ctx.input,
                    );
                    (opened_at_start, replay)
                });
            let toggle_opening = toggle_carry_replay
                .as_ref()
                .is_some_and(|&(opened_at_start, replay)| {
                    opened_at_start || replay.first_open_serial.is_some()
                });
            let toggle_open_replay = (!cpu
                && jaws_toggle
                && !previous
                && control.stunned <= 0.0)
                .then(|| {
                    let initial_state = if deferred_active && !control.blocked {
                        (true, true)
                    } else if deferred_button {
                        (true, false)
                    } else {
                        (false, false)
                    };
                    let replay = ctx.players.toggle_state_after_release(
                        player_id,
                        GameAction::Action1,
                        initial_state,
                        ctx.input,
                    );
                    let single_frame_flick = !deferred_button
                        && !control.blocked
                        && !input.stick_down
                        && replay.first_stick_open;
                    (replay, single_frame_flick)
                });
            let handoff_held = !cpu
                && input.down
                && input.stick_released
                && input.held_across_stick_release;
            let stick_closing = !cpu
                && (input.stick_down || (!previous && stick_pressed && !handoff_held))
                && !control.blocked;
            let hold_open_flick = !cpu
                && !jaws_toggle
                && !previous
                && control.stunned <= 0.0
                && stick_closing
                && !input.stick_down;
            let scheduling_open_flick = hold_open_flick
                || toggle_open_replay.is_some_and(|(_, flick)| flick);
            if releasing_stick_grip {
                if let Some(flick_aim) = committed_flick_aim {
                    control.aim = flick_aim;
                } else if !jaws_toggle {
                    // Hold mode follows the merged local + controller timeline so bridged handoffs
                    // and Grip-to-stick transitions throw along the direction active at the first gap.
                    if let Some(release_aim) = input.combined_release_aim {
                        control.aim = release_aim;
                    }
                }
            } else if toggle_opening {
                // Capture aim at the exact opening serial so later same-frame stick deflections
                // cannot redirect the throw before the jaws open.
                if let Some(&(_, replay)) = toggle_carry_replay.as_ref() {
                    if let Some(open_serial) = replay.first_open_serial {
                        let open_aim = Vec2::from(ctx.players.aim_at_serial(
                            player_id,
                            open_serial,
                            AIM,
                            JAW_AXIS_DEAD_ZONE,
                            ctx.input,
                        ))
                        .normalize_or_zero();
                        if open_aim != Vec2::ZERO {
                            control.aim = open_aim;
                        } else if replay.first_stick_open {
                            if let Some(release_aim) = input.release_aim {
                                control.aim = release_aim;
                            }
                        }
                    }
                }
            } else if scheduling_open_flick {
                let flick_release_aim = if jaws_toggle {
                    toggle_open_replay
                        .as_ref()
                        .and_then(|(replay, _)| replay.first_open_serial)
                        .map(|open_serial| {
                            Vec2::from(ctx.players.aim_at_serial(
                                player_id,
                                open_serial,
                                AIM,
                                JAW_AXIS_DEAD_ZONE,
                                ctx.input,
                            ))
                            .normalize_or_zero()
                        })
                        .filter(|vector| *vector != Vec2::ZERO)
                        .or(input.release_aim)
                } else {
                    input.combined_release_aim.or(input.release_aim)
                };
                if let Some(release_aim) = flick_release_aim {
                    control.aim = release_aim;
                } else if input.aim != Vec2::ZERO {
                    control.aim = input.aim;
                } else if deferred_active {
                    if let Some(saved_aim) = deferred_aim {
                        control.aim = saved_aim;
                    }
                }
            } else if input.aim != Vec2::ZERO {
                control.aim = input.aim;
            } else if deferred_active || deferred_button {
                if let Some(saved_aim) = deferred_aim {
                    control.aim = saved_aim;
                }
            } else if !cpu && input.stick_released && !input.stick_down {
                if let Some(release_aim) = input.release_aim {
                    control.aim = release_aim;
                }
            }
            if let Some(direction) = replacement {
                control.aim = direction;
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
            let travel = if control.stunned > 0.0 { control.recoil } else { input.movement * speed };
            let limit = Vec2::new(COURT_HALF_W - PADDLE_H / 2.0, PADDLE_MAX_Y);
            control.target = (start + travel * ctx.delta_time).clamp(-limit, limit);
            control.observed = body;
            if ctx.delta_time > 0.0 {
                velocities[index] = (control.target - start) / ctx.delta_time;
            }
            self.physics.set_kinematic_target(tong, control.target, Vec2::Y.angle_to(control.aim));

            if releasing_stick_grip {
                control.closed = false;
                control.stick_closed = false;
                if jaws_toggle && !cpu {
                    let replay = ctx.players.toggle_state_after_release(
                        player_id,
                        GameAction::Action1,
                        (deferred_button, false),
                        ctx.input,
                    );
                    control.stick_reengage =
                        replay.closed && replay.stick_closed && !control.blocked;
                    control.button_reengage = replay.closed && !replay.stick_closed;
                    control.reengage_aim = replay
                        .closed
                        .then_some(input.aim)
                        .filter(|aim| *aim != Vec2::ZERO);
                } else {
                    // A fresh gesture may have already engaged before this frame ran; close next frame
                    // after the throw leaves the jaws open for this step.
                    control.stick_reengage = input.stick_down && !control.blocked;
                    control.reengage_aim = control
                        .stick_reengage
                        .then_some(input.aim)
                        .filter(|aim| *aim != Vec2::ZERO);
                    control.button_reengage = false;
                }
            } else if control.stunned > 0.0 {
                control.closed = false;
                control.stick_closed = false;
                control.pending_flick_throw = None;
            } else if let Some((_, replay)) = toggle_carry_replay {
                if toggle_opening {
                    // Keep jaws open for this step so the carried patty throws, and defer any new hold.
                    control.closed = false;
                    control.stick_closed = false;
                    control.stick_reengage =
                        replay.closed && replay.stick_closed && !control.blocked;
                    control.button_reengage = replay.closed && !replay.stick_closed;
                    control.reengage_aim = replay
                        .closed
                        .then_some(input.aim)
                        .filter(|aim| *aim != Vec2::ZERO);
                } else {
                    control.stick_closed = replay.stick_closed && !control.blocked;
                    control.closed = if replay.stick_closed {
                        control.stick_closed
                    } else {
                        replay.closed
                    };
                }
            } else if let Some((replay, single_frame_flick)) = toggle_open_replay {
                if single_frame_flick {
                    control.closed = true;
                    control.stick_closed = true;
                    control.pending_flick_throw = Some(control.aim);
                    control.button_reengage = replay.closed && !replay.stick_closed;
                } else {
                    control.stick_closed = replay.stick_closed && !control.blocked;
                    control.closed = if replay.stick_closed {
                        control.stick_closed
                    } else {
                        replay.closed
                    };
                }
            } else {
                control.stick_closed = stick_closing;
                control.closed = (input.down && !control.blocked) || stick_closing;
                if hold_open_flick {
                    control.pending_flick_throw = Some(control.aim);
                }
            }
            if let Some(direction) = replacement.filter(|_| control.stunned <= 0.0) {
                control.closed = true;
                control.stick_closed = true;
                control.pending_flick_throw = Some(direction);
            }
            if interrupted {
                // A fresh press after a disconnect belongs to the next step, never a same-frame recatch.
                let (press, flick) = ctx.players.replacement_presses(player_id, GameAction::Action1, ctx.input, true);
                control.stick_reengage = input.stick_down;
                control.button_reengage = input.down || (jaws_toggle && press);
                control.replacement_flick = flick.map(|aim| Vec2::from(aim).normalize_or_zero());
                control.closed = false;
                control.stick_closed = false;
                control.pending_flick_throw = None;
            }
            if !cpu && (control.button_reengage || (control.closed && !control.stick_closed)) {
                if let Some(owner) = ctx.players.last_press_owner(player_id, GameAction::Action1, ctx.input) {
                    control.latch_owner = owner;
                }
            }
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
