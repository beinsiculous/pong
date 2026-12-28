//! Arena tests for mid-flick Toggle Grip presses and Hold-mode release aim ordering.

use super::sim::PattyState;
use super::tests::{hand_patty, in_a_match, rules, FRAME};
use super::*;
use engine_core::test_support::{GameHarness, InputEvent};

fn setup_local(toggled: bool) -> GameHarness<PongGame> {
    let mut harness = in_a_match(&[]);
    if toggled {
        harness.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    }
    let pos = rules(&mut harness).tongs[0].position;
    rules(&mut harness).patties[0].state = PattyState::Loose;
    rules(&mut harness).patties[0].position = pos + Vec2::X * crate::constants::GRIP_REACH;
    rules(&mut harness).patties[0].velocity = Vec2::ZERO;
    for other in 1..4 {
        rules(&mut harness).tongs[other].position = Vec2::new(-250.0, 60.0 * other as f32);
    }
    harness
}

#[test]
fn arena_toggle_grip_between_stick_engage_and_lift_leaves_jaws_open() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId::P1, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };

    let mut batched = setup_local(true);
    let pos = rules(&mut batched).tongs[0].position;
    rules(&mut batched).patties[0].position = pos + Vec2::Y * crate::constants::GRIP_REACH;
    batched.step(FRAME, &[
        aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
        InputEvent::KeyPressed(KeyCode::Space),
        aim(0, 0.0, 0.0),
    ]);
    assert_eq!(rules(&mut batched).tongs[0].jaws, super::sim::Jaws::Open);
    assert!(!rules(&mut batched).is_holding(0));
    batched.step(FRAME, &[]);
    assert_eq!(rules(&mut batched).tongs[0].jaws, super::sim::Jaws::Open);

    // Split across frames ends identically open with no throw.
    let mut split = setup_local(true);
    let pos = rules(&mut split).tongs[0].position;
    rules(&mut split).patties[0].position = pos + Vec2::Y * crate::constants::GRIP_REACH;
    split.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    split.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space)]);
    split.step(FRAME, &[aim(0, 0.0, 0.0)]);
    assert_eq!(rules(&mut split).tongs[0].jaws, super::sim::Jaws::Open);
    assert!(!rules(&mut split).is_holding(0));

    // Contrast: [stick engage +Y, stick lift, Space press] catches, throws +Y, and re-closes.
    let mut after_lift = setup_local(true);
    let pos = rules(&mut after_lift).tongs[0].position;
    rules(&mut after_lift).patties[0].position = pos + Vec2::Y * crate::constants::GRIP_REACH;
    after_lift.step(FRAME, &[
        aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
        aim(0, 0.0, 0.0),
        InputEvent::KeyPressed(KeyCode::Space),
    ]);
    assert!(rules(&mut after_lift).is_holding(0));
    after_lift.step(FRAME, &[]);
    let velocity = rules(&mut after_lift).patties[0].velocity;
    assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "expected +Y throw, got {velocity:?}");
    after_lift.step(FRAME, &[]);
    assert!(
        matches!(
            rules(&mut after_lift).tongs[0].jaws,
            super::sim::Jaws::Snapping { .. } | super::sim::Jaws::Shut | super::sim::Jaws::Holding
        ),
        "post-lift Space press must re-close next frame"
    );
}

#[test]
fn arena_hold_mode_release_aim_ignores_post_release_hardware_and_dpad_rotation() {
    let run_local = |events: &[InputEvent], expected_up: bool| {
        let mut harness = setup_local(false);
        harness.step(FRAME, &[
            InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickX, 1.0),
            InputEvent::GamepadButtonPressed(0, GamepadButton::A),
        ]);
        assert!(rules(&mut harness).is_holding(0));
        harness.step(FRAME, events);
        assert!(!rules(&mut harness).is_holding(0));
        let velocity = rules(&mut harness).patties[0].velocity;
        if expected_up {
            assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "expected +Y throw, got {velocity:?}");
        } else {
            assert!(velocity.x > 0.0 && velocity.y.abs() < 1.0, "expected +X throw, got {velocity:?}");
        }
    };

    run_local(&[
        InputEvent::GamepadButtonReleased(0, GamepadButton::A),
        InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickX, 0.0),
        InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickY, 1.0),
        InputEvent::GamepadButtonPressed(0, GamepadButton::A),
    ], false);
    run_local(&[
        InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickX, 0.0),
        InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickY, 1.0),
        InputEvent::GamepadButtonReleased(0, GamepadButton::A),
        InputEvent::GamepadButtonPressed(0, GamepadButton::A),
    ], true);

    // Remote P2 digital D-Pad aim: release-before-AimUp throws +X, AimUp-before-release throws +Y.
    let [_, aim_right, _, aim_up] = REMOTE_ACTION_CUSTOM;
    let run_remote = |events: &[InputEvent], expected_up: bool| {
        let mut harness = in_a_match(&[1]);
        let pos = rules(&mut harness).tongs[1].position;
        rules(&mut harness).patties[0].state = PattyState::Loose;
        rules(&mut harness).patties[0].position = pos + Vec2::X * crate::constants::GRIP_REACH;
        rules(&mut harness).patties[0].velocity = Vec2::ZERO;
        harness.step(FRAME, &[InputEvent::RemotePlayerUpdated {
            player: PlayerId(1),
            action_mask: REMOTE_ACTION_1 | aim_right,
            move_x: 0.0,
            move_y: 0.0,
        }]);
        assert!(rules(&mut harness).is_holding(1));
        harness.step(FRAME, events);
        assert!(!rules(&mut harness).is_holding(1));
        let velocity = rules(&mut harness).patties[0].velocity;
        if expected_up {
            assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "expected +Y throw, got {velocity:?}");
        } else {
            assert!(velocity.x > 0.0 && velocity.y.abs() < 1.0, "expected +X throw, got {velocity:?}");
        }
    };

    run_remote(&[
        InputEvent::RemotePlayerUpdated { player: PlayerId(1), action_mask: 0, move_x: 0.0, move_y: 0.0 },
        InputEvent::RemotePlayerUpdated { player: PlayerId(1), action_mask: REMOTE_ACTION_1 | aim_up, move_x: 0.0, move_y: 0.0 },
    ], false);
    run_remote(&[
        InputEvent::RemotePlayerUpdated { player: PlayerId(1), action_mask: REMOTE_ACTION_1 | aim_up, move_x: 0.0, move_y: 0.0 },
        InputEvent::RemotePlayerUpdated { player: PlayerId(1), action_mask: aim_up, move_x: 0.0, move_y: 0.0 },
        InputEvent::RemotePlayerUpdated { player: PlayerId(1), action_mask: REMOTE_ACTION_1 | aim_up, move_x: 0.0, move_y: 0.0 },
    ], true);
}

#[test]
fn arena_hold_narrowing_diagonal_and_toggle_post_release_order_match_event_sequence() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId::P1, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };

    // Hold mode local keyboard: releasing ArrowLeft before Space while keeping ArrowUp throws +Y.
    let mut local_narrowed = setup_local(false);
    local_narrowed.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space)]);
    assert!(rules(&mut local_narrowed).is_holding(0));
    local_narrowed.step(FRAME, &[InputEvent::KeyPressed(KeyCode::ArrowLeft), InputEvent::KeyPressed(KeyCode::ArrowUp)]);
    local_narrowed.step(FRAME, &[InputEvent::KeyReleased(KeyCode::ArrowLeft), InputEvent::KeyReleased(KeyCode::Space)]);
    let velocity = rules(&mut local_narrowed).patties[0].velocity;
    assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "expected +Y throw, got {velocity:?}");

    // Hold mode remote P2 D-pad narrowing diagonal to +Y throws +Y.
    let [aim_left, _, _, aim_up] = REMOTE_ACTION_CUSTOM;
    let mut remote_narrowed = in_a_match(&[1]);
    let pos = rules(&mut remote_narrowed).tongs[1].position;
    rules(&mut remote_narrowed).patties[0].state = PattyState::Loose;
    rules(&mut remote_narrowed).patties[0].position = pos - Vec2::X * crate::constants::GRIP_REACH;
    rules(&mut remote_narrowed).patties[0].velocity = Vec2::ZERO;
    remote_narrowed.step(FRAME, &[InputEvent::RemotePlayerUpdated {
        player: PlayerId(1), action_mask: REMOTE_ACTION_1, move_x: 0.0, move_y: 0.0,
    }]);
    assert!(rules(&mut remote_narrowed).is_holding(1));
    remote_narrowed.step(FRAME, &[InputEvent::RemotePlayerUpdated {
        player: PlayerId(1), action_mask: REMOTE_ACTION_1 | aim_left | aim_up, move_x: 0.0, move_y: 0.0,
    }]);
    remote_narrowed.step(FRAME, &[
        InputEvent::RemotePlayerUpdated { player: PlayerId(1), action_mask: REMOTE_ACTION_1 | aim_up, move_x: 0.0, move_y: 0.0 },
        InputEvent::RemotePlayerUpdated { player: PlayerId(1), action_mask: aim_up, move_x: 0.0, move_y: 0.0 },
    ]);
    let velocity = rules(&mut remote_narrowed).patties[0].velocity;
    assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "expected +Y throw, got {velocity:?}");

    // Toggle carry: [lift, new stick +Y, Space] ends open after throw and stays open after lift.
    let mut stick_then_grip = setup_local(true);
    stick_then_grip.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    stick_then_grip.step(FRAME, &[aim(0, 0.0, 0.0), aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0), InputEvent::KeyPressed(KeyCode::Space)]);
    assert_eq!(rules(&mut stick_then_grip).tongs[0].jaws, super::sim::Jaws::Open);
    stick_then_grip.step(FRAME, &[]);
    assert_eq!(rules(&mut stick_then_grip).tongs[0].jaws, super::sim::Jaws::Open);
    stick_then_grip.step(FRAME, &[aim(0, 0.0, 0.0)]);
    assert_eq!(rules(&mut stick_then_grip).tongs[0].jaws, super::sim::Jaws::Open);

    // Toggle carry: [lift, Space, new stick +Y] closes with button ownership and survives lift.
    let mut grip_then_stick = setup_local(true);
    grip_then_stick.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    grip_then_stick.step(FRAME, &[aim(0, 0.0, 0.0), InputEvent::KeyPressed(KeyCode::Space), aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    assert_eq!(rules(&mut grip_then_stick).tongs[0].jaws, super::sim::Jaws::Open);
    grip_then_stick.step(FRAME, &[]);
    assert!(matches!(rules(&mut grip_then_stick).tongs[0].jaws, super::sim::Jaws::Snapping { .. } | super::sim::Jaws::Shut | super::sim::Jaws::Holding));
    grip_then_stick.step(FRAME, &[aim(0, 0.0, 0.0)]);
    assert!(matches!(rules(&mut grip_then_stick).tongs[0].jaws, super::sim::Jaws::Snapping { .. } | super::sim::Jaws::Shut | super::sim::Jaws::Holding));
}

#[test]
fn arena_toggle_from_open_replays_repeated_stick_engagements_in_one_frame() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId::P1, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let mut batched = setup_local(true);
    batched.step(FRAME, &[
        aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0),
        aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 1.0, 0.0),
        aim(REMOTE_ACTION_1, 0.0, 0.0),
        aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
    ]);
    assert!(
        matches!(rules(&mut batched).tongs[0].jaws, super::sim::Jaws::Snapping { .. } | super::sim::Jaws::Shut | super::sim::Jaws::Holding),
        "second stick engagement must close jaws",
    );
    batched.step(FRAME, &[aim(0, 0.0, 0.0)]);
    assert_eq!(rules(&mut batched).tongs[0].jaws, super::sim::Jaws::Open, "lifting owning stick opens jaws");

    // Split across frames produces the same final state.
    let mut split = setup_local(true);
    split.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    split.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 1.0, 0.0)]);
    split.step(FRAME, &[aim(REMOTE_ACTION_1, 0.0, 0.0)]);
    split.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    assert!(matches!(rules(&mut split).tongs[0].jaws, super::sim::Jaws::Snapping { .. } | super::sim::Jaws::Shut | super::sim::Jaws::Holding));
    split.step(FRAME, &[aim(0, 0.0, 0.0)]);
    assert_eq!(rules(&mut split).tongs[0].jaws, super::sim::Jaws::Open);
}

#[test]
fn arena_toggle_from_button_carry_throws_first_then_defers_second_stick_engagement() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId::P1, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let run = |batched: bool| {
        let mut harness = setup_local(true);
        harness.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space)]);
        harness.step(FRAME, &[InputEvent::KeyReleased(KeyCode::Space)]);
        assert!(rules(&mut harness).is_holding(0));

        if batched {
            harness.step(FRAME, &[
                aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0),
                aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 1.0, 0.0),
                aim(REMOTE_ACTION_1, 0.0, 0.0),
                aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
            ]);
        } else {
            harness.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
            harness.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 1.0, 0.0)]);
        }
        assert!(!rules(&mut harness).is_holding(0));
        assert_eq!(rules(&mut harness).tongs[0].jaws, super::sim::Jaws::Open);
        let velocity = rules(&mut harness).patties[0].velocity;
        assert!(velocity.x > 0.0 && velocity.y.abs() < 1.0, "expected +X throw, got {velocity:?}");

        if batched {
            harness.step(FRAME, &[]);
        } else {
            harness.step(FRAME, &[aim(REMOTE_ACTION_1, 0.0, 0.0)]);
            harness.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
        }
        assert!(matches!(
            rules(&mut harness).tongs[0].jaws,
            super::sim::Jaws::Snapping { .. } | super::sim::Jaws::Shut | super::sim::Jaws::Holding
        ));
        let reengaged_aim = rules(&mut harness).tongs[0].aim;
        assert!(reengaged_aim.y > 0.9 && reengaged_aim.x.abs() < 0.1, "got {reengaged_aim:?}");
        harness.step(FRAME, &[aim(0, 0.0, 0.0)]);
        assert_eq!(rules(&mut harness).tongs[0].jaws, super::sim::Jaws::Open);
    };
    run(true);
    run(false);
}

#[test]
fn arena_toggle_stick_carry_preserves_button_repress_established_before_stick_lift() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId::P1, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let run = |batched: bool| {
        let mut harness = setup_local(true);
        harness.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
        assert!(rules(&mut harness).is_holding(0));

        if batched {
            harness.step(FRAME, &[
                InputEvent::KeyPressed(KeyCode::Space),
                InputEvent::KeyReleased(KeyCode::Space),
                InputEvent::KeyPressed(KeyCode::Space),
                aim(0, 0.0, 0.0),
            ]);
        } else {
            harness.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space)]);
            harness.step(FRAME, &[InputEvent::KeyReleased(KeyCode::Space)]);
        }
        assert!(!rules(&mut harness).is_holding(0));
        assert_eq!(rules(&mut harness).tongs[0].jaws, super::sim::Jaws::Open);
        let velocity = rules(&mut harness).patties[0].velocity;
        assert!(velocity.x > 0.0 && velocity.y.abs() < 1.0, "expected +X throw, got {velocity:?}");

        if batched {
            harness.step(FRAME, &[]);
        } else {
            harness.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space)]);
            harness.step(FRAME, &[aim(0, 0.0, 0.0)]);
        }
        assert!(matches!(
            rules(&mut harness).tongs[0].jaws,
            super::sim::Jaws::Snapping { .. } | super::sim::Jaws::Shut | super::sim::Jaws::Holding
        ));
        harness.step(FRAME, &[InputEvent::KeyReleased(KeyCode::Space)]);
        assert!(matches!(
            rules(&mut harness).tongs[0].jaws,
            super::sim::Jaws::Snapping { .. } | super::sim::Jaws::Shut | super::sim::Jaws::Holding
        ));
    };
    run(true);
    run(false);
}

#[test]
fn arena_toggle_held_button_repress_throws_at_press_aim_before_later_stick_deflection() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId::P1, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let mut harness = setup_local(true);
    harness.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space)]);
    assert!(rules(&mut harness).is_holding(0));

    harness.step(FRAME, &[
        InputEvent::KeyReleased(KeyCode::Space),
        InputEvent::KeyPressed(KeyCode::Space),
        aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
    ]);
    assert!(!rules(&mut harness).is_holding(0));
    assert_eq!(rules(&mut harness).tongs[0].jaws, super::sim::Jaws::Open);
    let velocity = rules(&mut harness).patties[0].velocity;
    assert!(
        velocity.x > 0.0 && velocity.y.abs() < 1.0,
        "expected +X throw before later +Y stick deflection, got {velocity:?}",
    );
    harness.step(FRAME, &[]);
    assert!(matches!(
        rules(&mut harness).tongs[0].jaws,
        super::sim::Jaws::Snapping { .. } | super::sim::Jaws::Shut | super::sim::Jaws::Holding
    ));
    let reengaged_aim = rules(&mut harness).tongs[0].aim;
    assert!(reengaged_aim.y > 0.9 && reengaged_aim.x.abs() < 0.1, "got {reengaged_aim:?}");
    harness.step(FRAME, &[aim(0, 0.0, 0.0)]);
    assert_eq!(rules(&mut harness).tongs[0].jaws, super::sim::Jaws::Open);
}

#[test]
fn arena_open_jaws_two_complete_flicks_in_one_frame_keep_first_flick_direction() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId::P1, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    for toggle in [false, true] {
        let mut harness = setup_local(toggle);
        let pos = rules(&mut harness).tongs[0].position;
        rules(&mut harness).patties[0].position = pos + Vec2::Y * crate::constants::GRIP_REACH;
        harness.step(FRAME, &[
            aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
            aim(0, 0.0, 0.0),
            aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0),
            aim(0, 0.0, 0.0),
        ]);
        assert!(rules(&mut harness).is_holding(0), "toggle={toggle}: first flick grabs");
        let grab_aim = rules(&mut harness).tongs[0].aim;
        assert!(
            grab_aim.y > 0.9 && grab_aim.x.abs() < 0.1,
            "toggle={toggle}: expected +Y grab aim, got {grab_aim:?}",
        );

        harness.step(FRAME, &[]);
        assert!(!rules(&mut harness).is_holding(0), "toggle={toggle}: flick throws next frame");
        let velocity = rules(&mut harness).patties[0].velocity;
        assert!(
            velocity.y > 0.0 && velocity.x.abs() < 1.0,
            "toggle={toggle}: expected +Y throw, got {velocity:?}",
        );
    }
}

#[test]
fn arena_toggle_open_flick_followed_by_multiple_grip_taps_replays_final_parity() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId::P1, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    for tap_count in [1usize, 2, 3] {
        let mut harness = setup_local(true);
        let pos = rules(&mut harness).tongs[0].position;
        rules(&mut harness).patties[0].position = pos + Vec2::Y * crate::constants::GRIP_REACH;

        let mut events = vec![
            aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
            aim(0, 0.0, 0.0),
        ];
        for _ in 0..tap_count {
            events.push(InputEvent::KeyPressed(KeyCode::Space));
            events.push(InputEvent::KeyReleased(KeyCode::Space));
        }
        harness.step(FRAME, &events);
        assert!(rules(&mut harness).is_holding(0), "tap_count={tap_count}: flick grabs");

        harness.step(FRAME, &[]);
        assert!(!rules(&mut harness).is_holding(0), "tap_count={tap_count}: flick throws");
        let velocity = rules(&mut harness).patties[0].velocity;
        assert!(
            velocity.y > 0.0 && velocity.x.abs() < 1.0,
            "tap_count={tap_count}: expected +Y throw, got {velocity:?}",
        );

        harness.step(FRAME, &[]);
        let is_closed = matches!(
            rules(&mut harness).tongs[0].jaws,
            super::sim::Jaws::Snapping { .. } | super::sim::Jaws::Shut | super::sim::Jaws::Holding
        );
        assert_eq!(
            is_closed,
            tap_count % 2 == 1,
            "tap_count={tap_count}: final jaw state mismatch",
        );
    }
}

#[test]
fn arena_hold_mode_centered_stick_throws_along_held_arrow_up_on_lift() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId::P1, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let mut harness = setup_local(false);
    harness.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    assert!(rules(&mut harness).is_holding(0));

    harness.step(FRAME, &[
        aim(REMOTE_ACTION_AIM_HOLD, 0.0, 0.0),
        InputEvent::KeyPressed(KeyCode::ArrowUp),
    ]);
    harness.step(FRAME, &[]);
    let displayed = rules(&mut harness).tongs[0].aim;
    assert!(displayed.y > 0.9 && displayed.x.abs() < 0.1, "expected +Y aim, got {displayed:?}");

    harness.step(FRAME, &[aim(0, 0.0, 0.0)]);
    assert!(!rules(&mut harness).is_holding(0));
    let velocity = rules(&mut harness).patties[0].velocity;
    assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "expected +Y throw, got {velocity:?}");
}

#[test]
fn centered_guest_keeps_the_last_button_aim_and_drops_on_disconnect() {
    let axes = |action_mask, aim_x| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId(1), action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y: 0.0,
    };
    for disconnect in [false, true] {
        let mut harness = in_a_match(&[1]);
        hand_patty(&mut harness, 1);
        harness.step(FRAME, &[axes(REMOTE_ACTION_AIM_HOLD, 1.0)]);
        harness.step(FRAME, &[axes(REMOTE_ACTION_AIM_HOLD, 0.0)]);
        harness.step(FRAME, &[axes(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_CUSTOM[3], 0.0)]);
        harness.step(FRAME, &[axes(REMOTE_ACTION_AIM_HOLD, 0.0)]);
        harness.step(FRAME, &[]);
        assert!(rules(&mut harness).is_holding(1));
        harness.step(FRAME, &[if disconnect { InputEvent::RemotePlayerCleared(PlayerId(1)) } else { axes(0, 0.0) }]);
        assert!(!rules(&mut harness).is_holding(1));
        let velocity = rules(&mut harness).patties[0].velocity;
        if disconnect {
            assert_eq!(velocity, Vec2::ZERO);
        } else {
            assert!(velocity.y > 0.0 && velocity.x.abs() < 0.01, "{velocity:?}");
        }
    }
}

#[test]
fn a_guest_can_flick_again_after_cancellation_then_yield_to_the_cpu() {
    let mut run = in_a_match(&[1]);
    let guest = PlayerId(1);
    let axes = |action_mask, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: guest, action_mask, move_x: 0.0, move_y: 0.0, aim_x: 0.0, aim_y,
    };
    hand_patty(&mut run, 1);
    run.step(FRAME, &[axes(REMOTE_ACTION_AIM_HOLD, 1.0)]);
    run.step(FRAME, &[
        InputEvent::RemoteGripCancelled(guest), axes(REMOTE_ACTION_AIM_HOLD, 1.0), axes(0, 0.0),
    ]);
    assert!(!rules(&mut run).is_holding(1));
    run.step(FRAME, &[]);
    assert!(rules(&mut run).tongs[1].is_gripping());
    run.step(FRAME, &[]);
    assert!(!rules(&mut run).tongs[1].is_gripping());
    run.step(FRAME, &[InputEvent::RemoteSeatsChanged { seat_mask: 0 }]);
    run.steps((PARTY_SEAT_GRACE_SECONDS / FRAME) as usize + 2, FRAME);
    assert!(!run.game().arena.seats.is_present(guest));
    assert_eq!(run.input().remote_players().interrupted_actions(guest), 0);
}
