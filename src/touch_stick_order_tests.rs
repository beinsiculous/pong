//! Chronological Toggle replay tests starting from open jaws in classic Tong.

use engine_core::prelude::*;
use engine_core::test_support::{InputEvent, PhoneScreen};

use crate::touch_tests::{move_ball_to, phone_match, FRAME};

fn remote_aim(action_mask: u32, aim_x: f32, aim_y: f32) -> InputEvent {
    InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId::P1,
        action_mask,
        move_x: 0.0,
        move_y: 0.0,
        aim_x,
        aim_y,
    }
}

#[test]
fn toggle_from_open_replays_repeated_stick_engagements_in_one_frame() {
    let mut batched = phone_match(PhoneScreen::Landscape);
    batched.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    batched.step(FRAME, &[
        remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0),
        remote_aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 1.0, 0.0),
        remote_aim(REMOTE_ACTION_1, 0.0, 0.0),
        remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
    ]);
    assert!(batched.game().tongs.left.closed, "second stick engagement closes jaws");
    assert!(batched.game().tongs.left.stick_closed, "second stick engagement owns jaws");
    batched.step(FRAME, &[remote_aim(0, 0.0, 0.0)]);
    assert!(!batched.game().tongs.left.closed, "lifting owning stick opens jaws");

    // Same sequence split across frames matches batched outcome.
    let mut split = phone_match(PhoneScreen::Landscape);
    split.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    split.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    split.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 1.0, 0.0)]);
    split.step(FRAME, &[remote_aim(REMOTE_ACTION_1, 0.0, 0.0)]);
    split.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    assert!(split.game().tongs.left.closed);
    assert!(split.game().tongs.left.stick_closed);
    split.step(FRAME, &[remote_aim(0, 0.0, 0.0)]);
    assert!(!split.game().tongs.left.closed);
}

#[test]
fn toggle_from_button_carry_throws_first_then_defers_second_stick_engagement() {
    let run = |batched: bool| {
        let mut harness = phone_match(PhoneScreen::Landscape);
        harness.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
        let tong_pos = harness.game().tongs.left.target;
        move_ball_to(&mut harness, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
        let ball = harness.game().balls.primary.expect("primary ball");
        harness.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space)]);
        harness.step(FRAME, &[InputEvent::KeyReleased(KeyCode::Space)]);
        assert!(harness.game().tongs.left.held.is_some());
        assert!(!harness.game().tongs.left.stick_closed);

        if batched {
            harness.step(FRAME, &[
                remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0),
                remote_aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 1.0, 0.0),
                remote_aim(REMOTE_ACTION_1, 0.0, 0.0),
                remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
            ]);
        } else {
            harness.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
            harness.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 1.0, 0.0)]);
        }
        assert!(harness.game().tongs.left.held.is_none(), "carry throws on Grip toggle");
        assert!(!harness.game().tongs.left.closed, "jaws stay open for the throw frame");
        let velocity = harness.world().get::<RigidBody>(ball).expect("ball body").velocity;
        assert!(velocity.x > 0.0 && velocity.y.abs() < 1.0, "expected +X throw, got {velocity:?}");

        if batched {
            harness.step(FRAME, &[]);
        } else {
            harness.step(FRAME, &[remote_aim(REMOTE_ACTION_1, 0.0, 0.0)]);
            harness.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
        }
        assert!(harness.game().tongs.left.closed, "second stick engagement closes jaws");
        assert!(harness.game().tongs.left.stick_closed, "second stick engagement owns jaws");
        assert!(
            harness.game().tongs.left.aim.y > 0.9 && harness.game().tongs.left.aim.x.abs() < 0.1,
            "expected +Y re-engaged aim, got {:?}",
            harness.game().tongs.left.aim,
        );
        harness.step(FRAME, &[remote_aim(0, 0.0, 0.0)]);
        assert!(!harness.game().tongs.left.closed, "lifting owning stick opens jaws");
    };
    run(true);
    run(false);
}

#[test]
fn toggle_stick_carry_preserves_button_repress_established_before_stick_lift() {
    let run = |batched: bool| {
        let mut harness = phone_match(PhoneScreen::Landscape);
        harness.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
        let tong_pos = harness.game().tongs.left.target;
        move_ball_to(&mut harness, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
        let ball = harness.game().balls.primary.expect("primary ball");
        harness.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
        assert!(harness.game().tongs.left.held.is_some());
        assert!(harness.game().tongs.left.stick_closed);

        if batched {
            harness.step(FRAME, &[
                InputEvent::KeyPressed(KeyCode::Space),
                InputEvent::KeyReleased(KeyCode::Space),
                InputEvent::KeyPressed(KeyCode::Space),
                remote_aim(0, 0.0, 0.0),
            ]);
        } else {
            harness.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space)]);
            harness.step(FRAME, &[InputEvent::KeyReleased(KeyCode::Space)]);
        }
        assert!(harness.game().tongs.left.held.is_none(), "first Grip press throws");
        assert!(!harness.game().tongs.left.closed, "jaws stay open on throw frame");
        let velocity = harness.world().get::<RigidBody>(ball).expect("ball body").velocity;
        assert!(velocity.x > 0.0 && velocity.y.abs() < 1.0, "expected +X throw, got {velocity:?}");

        if batched {
            harness.step(FRAME, &[]);
        } else {
            harness.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space)]);
            harness.step(FRAME, &[remote_aim(0, 0.0, 0.0)]);
        }
        assert!(harness.game().tongs.left.closed, "second Grip press must re-close jaws");
        assert!(!harness.game().tongs.left.stick_closed, "button owns re-closed jaws");
        harness.step(FRAME, &[InputEvent::KeyReleased(KeyCode::Space)]);
        assert!(harness.game().tongs.left.closed, "button-owned toggle survives release");
    };
    run(true);
    run(false);
}

#[test]
fn toggle_held_button_repress_throws_at_press_aim_before_later_stick_deflection() {
    let mut harness = phone_match(PhoneScreen::Landscape);
    harness.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    let tong_pos = harness.game().tongs.left.target;
    move_ball_to(&mut harness, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
    let ball = harness.game().balls.primary.expect("primary ball");
    harness.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space)]);
    assert!(harness.game().tongs.left.held.is_some());

    harness.step(FRAME, &[
        InputEvent::KeyReleased(KeyCode::Space),
        InputEvent::KeyPressed(KeyCode::Space),
        remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
    ]);
    assert!(harness.game().tongs.left.held.is_none(), "Grip re-press must throw");
    assert!(!harness.game().tongs.left.closed, "jaws stay open on throw frame");
    let velocity = harness.world().get::<RigidBody>(ball).expect("ball body").velocity;
    assert!(
        velocity.x > 0.0 && velocity.y.abs() < 1.0,
        "expected +X throw before later +Y stick deflection, got {velocity:?}",
    );
    harness.step(FRAME, &[]);
    assert!(harness.game().tongs.left.closed, "later stick engagement closes next frame");
    assert!(harness.game().tongs.left.stick_closed, "later stick owns jaws");
    assert!(
        harness.game().tongs.left.aim.y > 0.9 && harness.game().tongs.left.aim.x.abs() < 0.1,
        "expected +Y re-engaged aim, got {:?}",
        harness.game().tongs.left.aim,
    );
}

#[test]
fn open_jaws_two_complete_flicks_in_one_frame_keep_first_flick_direction() {
    for toggle in [false, true] {
        let mut harness = phone_match(PhoneScreen::Landscape);
        if toggle {
            harness.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
        }
        let tong_pos = harness.game().tongs.left.target;
        move_ball_to(&mut harness, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
        let ball = harness.game().balls.primary.expect("primary ball");
        harness.step(FRAME, &[
            remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
            remote_aim(0, 0.0, 0.0),
            remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0),
            remote_aim(0, 0.0, 0.0),
        ]);
        assert!(harness.game().tongs.left.held.is_some(), "toggle={toggle}: first flick grabs");
        assert!(
            harness.game().tongs.left.aim.y > 0.9 && harness.game().tongs.left.aim.x.abs() < 0.1,
            "toggle={toggle}: expected +Y grab aim, got {:?}",
            harness.game().tongs.left.aim,
        );

        harness.step(FRAME, &[]);
        assert!(harness.game().tongs.left.held.is_none(), "toggle={toggle}: flick throws next frame");
        let velocity = harness.world().get::<RigidBody>(ball).expect("ball body").velocity;
        assert!(
            velocity.y > 0.0 && velocity.x.abs() < 1.0,
            "toggle={toggle}: expected +Y throw, got {velocity:?}",
        );
    }
}

#[test]
fn toggle_open_flick_followed_by_multiple_grip_taps_replays_final_parity() {
    for tap_count in [1usize, 2, 3] {
        let mut harness = phone_match(PhoneScreen::Landscape);
        harness.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
        let tong_pos = harness.game().tongs.left.target;
        move_ball_to(&mut harness, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
        let ball = harness.game().balls.primary.expect("primary ball");

        let mut events = vec![
            remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
            remote_aim(0, 0.0, 0.0),
        ];
        for _ in 0..tap_count {
            events.push(InputEvent::KeyPressed(KeyCode::Space));
            events.push(InputEvent::KeyReleased(KeyCode::Space));
        }
        harness.step(FRAME, &events);
        assert!(harness.game().tongs.left.held.is_some(), "tap_count={tap_count}: flick grabs");

        harness.step(FRAME, &[]);
        assert!(harness.game().tongs.left.held.is_none(), "tap_count={tap_count}: flick throws");
        let velocity = harness.world().get::<RigidBody>(ball).expect("ball body").velocity;
        assert!(
            velocity.y > 0.0 && velocity.x.abs() < 1.0,
            "tap_count={tap_count}: expected +Y throw, got {velocity:?}",
        );

        harness.step(FRAME, &[]);
        let expect_closed = tap_count % 2 == 1;
        assert_eq!(
            harness.game().tongs.left.closed,
            expect_closed,
            "tap_count={tap_count}: final jaw state mismatch",
        );
    }
}

#[test]
fn hold_mode_centered_stick_throws_along_held_arrow_up_on_lift() {
    let mut harness = phone_match(PhoneScreen::Landscape);
    let tong_pos = harness.game().tongs.left.target;
    move_ball_to(&mut harness, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
    let ball = harness.game().balls.primary.expect("primary ball");
    harness.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    assert!(harness.game().tongs.left.held.is_some());

    // Center stick without lifting and hold ArrowUp for two frames.
    harness.step(FRAME, &[
        remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 0.0),
        InputEvent::KeyPressed(KeyCode::ArrowUp),
    ]);
    harness.step(FRAME, &[]);
    assert!(
        harness.game().tongs.left.aim.y > 0.9 && harness.game().tongs.left.aim.x.abs() < 0.1,
        "expected displayed +Y aim, got {:?}",
        harness.game().tongs.left.aim,
    );

    // Lifting the centered stick throws upward along the displayed ArrowUp aim.
    harness.step(FRAME, &[remote_aim(0, 0.0, 0.0)]);
    assert!(harness.game().tongs.left.held.is_none());
    let velocity = harness.world().get::<RigidBody>(ball).expect("ball body").velocity;
    assert!(
        velocity.y > 0.0 && velocity.x.abs() < 1.0,
        "expected +Y throw, got {velocity:?}",
    );
}

#[test]
fn lifting_a_centered_stick_keeps_the_aim_of_a_released_key() {
    let mut run = phone_match(PhoneScreen::Landscape);
    let position = run.game().tongs.left.target;
    move_ball_to(&mut run, position + Vec2::X * crate::constants::GRIP_REACH);
    let ball = run.game().balls.primary.expect("primary ball");
    run.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    assert_eq!(run.game().tongs.left.held, Some(ball));
    run.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 0.0)]);
    run.step(FRAME, &[InputEvent::KeyPressed(KeyCode::ArrowUp)]);
    run.step(FRAME, &[InputEvent::KeyReleased(KeyCode::ArrowUp)]);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.aim.y > 0.99);
    run.step(FRAME, &[remote_aim(0, 0.0, 0.0)]);
    assert!(run.game().tongs.left.held.is_none());
    let velocity = run.world().get::<RigidBody>(ball).expect("ball body").velocity;
    assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "throw was {velocity:?}");
}

#[test]
fn centered_touch_lift_respects_a_newer_key_in_both_jaw_modes() {
    for mode in ["hold", "toggle"] {
        let mut run = phone_match(PhoneScreen::Portrait);
        run.context(|_, context| {
            context.settings.set_custom_value("jaws", GameSettingValue::Text(mode.to_owned()));
        });
        let position = run.game().tongs.left.target;
        move_ball_to(&mut run, position + Vec2::X * crate::constants::GRIP_REACH);
        let ball = run.game().balls.primary.expect("patty");
        let center = run.stick_bounds(true).expect("aim").center();
        run.finger(2, TouchPhase::Started, center);
        run.finger(2, TouchPhase::Moved, center + Vec2::X * 40.0);
        run.step(FRAME, &[]);
        assert_eq!(run.game().tongs.left.held, Some(ball));
        run.finger(2, TouchPhase::Moved, center);
        run.step(FRAME, &[]);
        run.tap(KeyCode::ArrowUp);
        run.step(FRAME, &[]);
        assert!(run.game().tongs.left.aim.y > 0.99);
        run.finger(2, TouchPhase::Ended, center);
        run.step(FRAME, &[]);
        let velocity = run.world().get::<RigidBody>(ball).expect("ball body").velocity;
        assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "{mode}: {velocity:?}");
    }
}

#[test]
fn cancelling_aim_drops_the_patty_without_a_shot_and_keeps_the_move_finger() {
    for mode in ["hold", "toggle"] {
        let mut run = phone_match(PhoneScreen::Landscape);
        run.context(|_, context| {
            context.settings.set_custom_value("jaws", GameSettingValue::Text(mode.to_owned()));
        });
        let position = run.game().tongs.left.target;
        move_ball_to(&mut run, position + Vec2::X * crate::constants::GRIP_REACH);
        let ball = run.game().balls.primary.expect("patty");
        let center = run.stick_bounds(true).expect("aim").center();
        let movement = run.stick_bounds(false).expect("move").center();
        run.finger(1, TouchPhase::Started, movement);
        run.finger(2, TouchPhase::Started, center);
        run.finger(2, TouchPhase::Moved, center + Vec2::X * 40.0);
        run.step(FRAME, &[]);
        assert_eq!(run.game().tongs.left.held, Some(ball));
        run.finger(1, TouchPhase::Moved, movement - Vec2::X * 50.0);
        run.finger(2, TouchPhase::Cancelled, center);
        run.step(FRAME, &[]);
        assert!(run.game().tongs.left.held.is_none());
        assert!(run.game().tongs.left.target.x < position.x);
        let velocity = run.world().get::<RigidBody>(ball).expect("body").velocity;
        assert_eq!(velocity, Vec2::ZERO, "{mode}");
        run.finger(2, TouchPhase::Started, center);
        run.step(FRAME, &[]);
        assert!(!run.game().tongs.left.closed);
    }
}

#[test]
fn a_lost_seat_drops_a_carried_patty_without_launching_it() {
    for clear in [true, false] {
        let mut run = phone_match(PhoneScreen::Landscape);
        let position = run.game().tongs.left.target;
        move_ball_to(&mut run, position + Vec2::X * crate::constants::GRIP_REACH);
        let ball = run.game().balls.primary.expect("patty");
        run.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
        assert_eq!(run.game().tongs.left.held, Some(ball));
        if clear {
            run.step(FRAME, &[InputEvent::RemotePlayerCleared(PlayerId::P1)]);
        } else {
            run.steps(32, FRAME);
        }
        assert!(run.game().tongs.left.held.is_none());
        assert_eq!(run.world().get::<RigidBody>(ball).expect("body").velocity, Vec2::ZERO);
    }
}

#[test]
fn a_replacement_toggle_tap_after_a_disconnect_is_deferred_once() {
    let mut run = phone_match(PhoneScreen::Landscape);
    run.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    run.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    assert!(run.game().tongs.left.closed);
    run.step(FRAME, &[
        InputEvent::RemotePlayerCleared(PlayerId::P1),
        InputEvent::KeyPressed(KeyCode::Space),
        InputEvent::KeyReleased(KeyCode::Space),
    ]);
    assert!(!run.game().tongs.left.closed);
    run.steps(2, FRAME);
    assert!(run.game().tongs.left.closed);
    assert!(!run.game().tongs.left.stick_closed);
}

#[test]
fn a_neutral_toggle_guest_loses_the_latch_only_on_departure() {
    let mut run = phone_match(PhoneScreen::Landscape);
    run.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    run.step(FRAME, &[remote_aim(REMOTE_ACTION_1, 0.0, 0.0)]);
    run.step(FRAME, &[remote_aim(0, 0.0, 0.0)]);
    run.steps(32, FRAME);
    assert!(run.game().tongs.left.closed);
    run.step(FRAME, &[InputEvent::RemotePlayerCleared(PlayerId::P1)]);
    assert!(!run.game().tongs.left.closed);
}

#[test]
fn a_replacement_flick_after_an_interruption_closes_then_releases() {
    for toggle in [false, true] {
        let mut run = phone_match(PhoneScreen::Landscape);
        if toggle {
            run.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
        }
        run.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
        run.step(FRAME, &[
            InputEvent::RemotePlayerCleared(PlayerId::P1),
            remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
            remote_aim(0, 0.0, 0.0),
        ]);
        assert!(!run.game().tongs.left.closed);
        run.step(FRAME, &[]);
        assert!(run.game().tongs.left.closed);
        assert_eq!(run.game().tongs.left.aim, Vec2::Y);
        run.step(FRAME, &[]);
        assert!(!run.game().tongs.left.closed);
    }
}

#[test]
fn returning_to_the_landing_point_after_a_long_drag_never_reverses_a_throw() {
    for screen in [PhoneScreen::Portrait, PhoneScreen::Landscape] {
        let mut run = phone_match(screen);
        let position = run.game().tongs.left.target;
        move_ball_to(&mut run, position + Vec2::Y * crate::constants::GRIP_REACH);
        let center = run.stick_bounds(true).unwrap().center();
        run.finger(2, TouchPhase::Started, center);
        run.finger(2, TouchPhase::Moved, center - Vec2::Y * 80.0);
        run.step(FRAME, &[]);
        let ball = run.game().tongs.left.held.expect("carried after the long drag");
        run.finger(2, TouchPhase::Moved, center);
        run.step(FRAME, &[]);
        assert_eq!(run.game().tongs.left.aim, Vec2::Y);
        assert_eq!(run.game().tongs.left.held, Some(ball));
        run.finger(2, TouchPhase::Ended, center);
        run.step(FRAME, &[]);
        assert!(run.world().get::<RigidBody>(ball).unwrap().velocity.y > 0.0);
    }
}

#[test]
fn rotation_pauses_only_local_matches() {
    use crate::types::GameMode;
    for (mode, guests, should_pause) in [
        (GameMode::SinglePlayer, 0, true),
        (GameMode::SinglePlayer, 2, true),
        (GameMode::TwoPlayer, 2, false),
        (GameMode::TwoPlayer, 4, true),
    ] {
        let mut run = phone_match(PhoneScreen::Landscape);
        run.game_mut().settings.mode = mode;
        run.step(FRAME, &[InputEvent::RemoteSeatsChanged { seat_mask: guests }]);
        run.use_phone(PhoneScreen::Portrait);
        run.step(FRAME, &[]);
        assert_eq!(run.game().pause.is_active(), should_pause);
    }
}

#[test]
fn only_disconnect_of_the_latching_device_drops_a_toggle_carry() {
    for pad in [false, true] {
        let mut run = phone_match(PhoneScreen::Landscape);
        run.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
        let position = run.game().tongs.left.target;
        move_ball_to(&mut run, position + Vec2::X * crate::constants::GRIP_REACH);
        let (down, up) = if pad {
            (InputEvent::GamepadButtonPressed(0, GamepadButton::A), InputEvent::GamepadButtonReleased(0, GamepadButton::A))
        } else {
            (InputEvent::KeyPressed(KeyCode::Space), InputEvent::KeyReleased(KeyCode::Space))
        };
        run.step(FRAME, &[down]);
        run.step(FRAME, &[up]);
        assert!(run.game().tongs.left.held.is_some());
        run.step(FRAME, &[InputEvent::GamepadDisconnected(0)]);
        assert_eq!(run.game().tongs.left.held.is_none(), pad);
    }
}

#[test]
fn a_centered_replacement_never_invents_a_direction_and_pause_discards_a_flick() {
    for direction in [0.0, 1.0] {
        let mut run = phone_match(PhoneScreen::Landscape);
        run.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
        run.step(FRAME, &[
            InputEvent::RemotePlayerCleared(PlayerId::P1),
            remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, direction),
            remote_aim(0, 0.0, 0.0),
        ]);
        assert_eq!(run.game().tongs.left.replacement_flick.is_some(), direction > 0.0);
        run.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Escape)]);
        assert!(run.game().pause.is_active());
        assert!(run.game().tongs.left.replacement_flick.is_none());
    }
}

#[test]
fn a_new_button_after_latched_pad_loss_waits_one_frame() {
    let mut run = phone_match(PhoneScreen::Landscape);
    run.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    run.step(FRAME, &[InputEvent::GamepadButtonPressed(0, GamepadButton::A)]);
    run.step(FRAME, &[InputEvent::GamepadButtonReleased(0, GamepadButton::A)]);
    assert!(run.game().tongs.left.closed);
    run.step(FRAME, &[
        InputEvent::GamepadDisconnected(0),
        InputEvent::KeyPressed(KeyCode::Space),
        InputEvent::KeyReleased(KeyCode::Space),
        InputEvent::GamepadDisconnected(1),
    ]);
    assert!(!run.game().tongs.left.closed);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.closed);
}

#[test]
fn rotating_during_a_carry_drops_before_pause() {
    let mut run = phone_match(PhoneScreen::Landscape);
    let position = run.game().tongs.left.target;
    move_ball_to(&mut run, position + Vec2::X * crate::constants::GRIP_REACH);
    let center = run.stick_bounds(true).unwrap().center();
    run.finger(1, TouchPhase::Started, center);
    run.finger(1, TouchPhase::Moved, center + Vec2::X * 80.);
    run.step(FRAME, &[]);
    let ball = run.game().tongs.left.held.unwrap();
    run.use_phone(PhoneScreen::Portrait);
    run.step(FRAME, &[]);
    assert!(run.game().pause.is_active());
    assert!(run.game().tongs.left.held.is_none());
    assert_eq!(run.world().get::<RigidBody>(ball).unwrap().velocity, Vec2::ZERO);
}

#[test]
fn switching_from_hold_to_toggle_keeps_the_departing_guests_ownership() {
    let mut run = phone_match(PhoneScreen::Landscape);
    run.step(FRAME, &[remote_aim(REMOTE_ACTION_1, 0., 0.)]);
    run.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    run.step(FRAME, &[remote_aim(0, 0., 0.)]);
    assert!(run.game().tongs.left.closed);
    run.step(FRAME, &[InputEvent::RemotePlayerCleared(PlayerId::P1)]);
    assert!(!run.game().tongs.left.closed);
}
