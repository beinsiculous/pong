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
