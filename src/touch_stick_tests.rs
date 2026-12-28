//! Twin-stick touch and analog remote-input gameplay tests for classic Tong.

use engine_core::prelude::*;
use engine_core::test_support::{InputEvent, PhoneScreen};

use crate::gameplay::entity_position;
use crate::touch_tests::{ball_position, harness, move_ball_to, phone_match, FRAME};
use crate::types::*;

#[test]
fn touching_every_edge_and_corner_of_both_sticks_stays_neutral_until_dragged() {
    let mut run = phone_match(PhoneScreen::Portrait);
    assert_eq!(run.touch_style(), Some(TouchStyle::Sticks));
    assert!(run.has_touch_sticks());

    let move_bounds = run.stick_bounds(false).expect("move stick bounds");
    let aim_bounds = run.stick_bounds(true).expect("aim stick bounds");
    let tong = run.game().playfield.left_paddle.expect("left tong");
    let start_pos = entity_position(run.world(), tong).expect("left tong position");
    let start_aim = run.game().tongs.left.aim;

    for (id_offset, bounds) in [(0, move_bounds), (10, aim_bounds)] {
        let inset = 1.0;
        let samples = [
            Vec2::new(bounds.x + inset, bounds.y + inset),
            Vec2::new(bounds.x + bounds.width - inset, bounds.y + inset),
            Vec2::new(bounds.x + inset, bounds.y + bounds.height - inset),
            Vec2::new(bounds.x + bounds.width - inset, bounds.y + bounds.height - inset),
            Vec2::new(bounds.x + bounds.width - inset, bounds.center().y),
            Vec2::new(bounds.x + inset, bounds.center().y),
        ];
        for (index, point) in samples.into_iter().enumerate() {
            let id = id_offset + index as u64;
            run.finger(id, TouchPhase::Started, point);
            run.step(FRAME, &[]);
            assert_eq!(entity_position(run.world(), tong).expect("tong pos"), start_pos);
            assert_eq!(run.game().tongs.left.aim, start_aim);
            assert!(!run.game().tongs.left.closed, "touchdown near edge must not close jaws");
            run.finger(id, TouchPhase::Ended, point);
            run.step(FRAME, &[]);
        }
    }
}

#[test]
fn right_stick_gradual_pull_below_gamepad_deadzone_aims_and_grabs_then_throws_in_hold_and_toggle() {
    for toggle in [false, true] {
        let mut run = phone_match(PhoneScreen::Landscape);
        run.context(|_, ctx| {
            ctx.settings.set_custom_value(
                "jaws",
                GameSettingValue::Text(if toggle { "toggle" } else { "hold" }.to_string()),
            );
        });
        let tong_pos = run.game().tongs.left.target;
        move_ball_to(&mut run, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
        run.step(FRAME, &[]);
        assert_eq!(run.game().tongs.left.aim, Vec2::X);

        let aim_bounds = run.stick_bounds(true).expect("aim stick");
        let center = aim_bounds.center();
        let side = aim_bounds.width.min(aim_bounds.height);
        let travel = side * (0.35 - 0.145);
        run.finger(1, TouchPhase::Started, center);
        run.finger(1, TouchPhase::Moved, center - Vec2::Y * (travel * 0.30));
        run.step(FRAME, &[]);

        assert!(run.game().tongs.left.aim.y > 0.99, "toggle={toggle}: gradual pull must steer aim up");
        assert!(run.game().tongs.left.held.is_some(), "toggle={toggle}: gradual pull must grab patty above");

        run.finger(1, TouchPhase::Moved, center);
        run.step(FRAME, &[]);
        assert!(run.game().tongs.left.held.is_some(), "toggle={toggle}: crossing center must keep grip");

        let down_left = Vec2::new(-0.8, 0.6).normalize();
        run.finger(1, TouchPhase::Moved, center + down_left * travel);
        run.step(FRAME, &[]);
        assert!(run.game().tongs.left.held.is_some(), "toggle={toggle}: reversing direction keeps grip");

        run.finger(1, TouchPhase::Ended, center + down_left * travel);
        run.step(FRAME, &[]);
        assert!(run.game().tongs.left.held.is_none(), "toggle={toggle}: lifting throws patty");
        assert!(!run.game().tongs.left.closed, "toggle={toggle}: jaws open on release");
        let expected_aim = Vec2::new(down_left.x, -down_left.y).normalize();
        assert!(run.game().tongs.left.aim.dot(expected_aim) > 0.99, "toggle={toggle}: threw along final aim");
    }
}

#[test]
fn grip_button_works_while_aim_stick_is_held_in_toggle_mode_and_timeout_opens_stick_closed_jaws() {
    let mut run = phone_match(PhoneScreen::Portrait);
    run.context(|_, ctx| {
        ctx.settings.set_custom_value("jaws", GameSettingValue::Text("toggle".to_string()));
    });
    let aim_bounds = run.stick_bounds(true).expect("aim stick");
    let center = aim_bounds.center();
    let travel = aim_bounds.width.min(aim_bounds.height) * (0.35 - 0.145);

    run.finger(1, TouchPhase::Started, center);
    run.finger(1, TouchPhase::Moved, center + Vec2::Y * travel);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.closed && run.game().tongs.left.stick_closed);

    let grip = run.control_for(GameAction::Action1);
    run.finger(2, TouchPhase::Started, grip);
    run.step(FRAME, &[]);
    assert!(!run.game().tongs.left.closed, "Grip must toggle open while stick is held");
    run.finger(2, TouchPhase::Ended, grip);
    run.finger(1, TouchPhase::Ended, center + Vec2::Y * travel);
    run.step(FRAME, &[]);

    run.finger(3, TouchPhase::Started, center);
    run.finger(3, TouchPhase::Moved, center + Vec2::X * travel);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.closed && run.game().tongs.left.stick_closed);
    run.step(FRAME, &[InputEvent::FocusLost]);
    assert!(run.game().pause.is_active(), "focus loss pauses a phone match");
    run.tap_control(GameAction::Menu);
    run.step(FRAME, &[]);
    assert!(!run.game().tongs.left.closed, "focus loss must release stick-closed Toggle jaws");
}

#[test]
fn fast_reversal_on_lift_and_intra_frame_release_reengage_throw_along_release_aim() {
    let mut run = phone_match(PhoneScreen::Landscape);
    let tong_pos = run.game().tongs.left.target;
    move_ball_to(&mut run, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
    run.step(FRAME, &[]);

    let aim_bounds = run.stick_bounds(true).expect("aim stick");
    let center = aim_bounds.center();
    let travel = aim_bounds.width.min(aim_bounds.height) * (0.35 - 0.145);

    run.finger(1, TouchPhase::Started, center);
    run.finger(1, TouchPhase::Moved, center + Vec2::X * travel);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.held.is_some());

    run.finger(1, TouchPhase::Ended, center - Vec2::Y * travel);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.held.is_none());
    assert!(run.game().tongs.left.aim.y > 0.99, "fast flick on lift aims upward before throwing");

    let _before_ball = ball_position(&run);
    move_ball_to(&mut run, tong_pos + Vec2::NEG_X * crate::constants::GRIP_REACH);
    run.step(FRAME, &[]);
    run.finger(2, TouchPhase::Started, center);
    run.finger(2, TouchPhase::Moved, center - Vec2::X * travel);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.held.is_some());

    run.finger(2, TouchPhase::Ended, center + Vec2::Y * travel);
    run.finger(3, TouchPhase::Started, center);
    run.finger(3, TouchPhase::Moved, center + Vec2::X * travel);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.held.is_none(), "intra-frame release must still throw");
    assert!(run.game().tongs.left.aim.y < -0.99, "throw uses released downward aim");
    run.finger(3, TouchPhase::Ended, center + Vec2::X * travel);
    run.step(FRAME, &[]);
}

#[test]
fn right_stick_drag_never_confirms_menus_and_single_frame_move_swipe_navigates() {
    let mut run = harness();
    run.use_phone(PhoneScreen::Portrait);
    run.step(FRAME, &[]);
    assert!(matches!(run.game().state, GameState::TitleScreen { selection: 0 }));

    let aim_bounds = run.stick_bounds(true).expect("aim stick");
    let center = aim_bounds.center();
    let travel = aim_bounds.width.min(aim_bounds.height) * (0.35 - 0.145);
    run.finger(1, TouchPhase::Started, center);
    run.finger(1, TouchPhase::Moved, center + Vec2::X * travel);
    run.step(FRAME, &[]);
    run.finger(1, TouchPhase::Ended, center + Vec2::X * travel);
    run.step(FRAME, &[]);
    assert!(matches!(run.game().state, GameState::TitleScreen { selection: 0 }));

    let move_bounds = run.stick_bounds(false).expect("move stick");
    let move_center = move_bounds.center();
    let move_travel = move_bounds.width.min(move_bounds.height) * (0.35 - 0.145);
    run.finger(2, TouchPhase::Started, move_center);
    run.finger(2, TouchPhase::Moved, move_center + Vec2::Y * move_travel);
    run.finger(2, TouchPhase::Ended, move_center + Vec2::Y * move_travel);
    run.step(FRAME, &[]);
    assert_eq!(run.game().state, GameState::TitleScreen { selection: 1 });
}

#[test]
fn switching_touch_controls_setting_rebuilds_placement_between_sticks_and_dpads() {
    let mut run = harness();
    run.use_phone(PhoneScreen::Portrait);
    run.step(FRAME, &[]);
    assert_eq!(run.touch_style(), Some(TouchStyle::Sticks));
    assert!(run.has_touch_sticks());

    run.context(|_, ctx| {
        ctx.settings.set_custom_value("touch_controls", GameSettingValue::Text("dpads".to_string()));
    });
    run.settle_touch();
    run.step(FRAME, &[]);
    assert_eq!(run.touch_style(), Some(TouchStyle::Dpads));
    assert!(!run.has_touch_sticks());

    run.context(|_, ctx| {
        ctx.settings.set_custom_value("touch_controls", GameSettingValue::Text("sticks".to_string()));
    });
    run.settle_touch();
    run.step(FRAME, &[]);
    assert_eq!(run.touch_style(), Some(TouchStyle::Sticks));
    assert!(run.has_touch_sticks());
}

#[test]
fn hold_mode_keeps_carrying_until_both_grip_button_and_aim_stick_release() {
    let mut run = phone_match(PhoneScreen::Landscape);
    let grip = run.control_for(GameAction::Action1);
    let aim_bounds = run.stick_bounds(true).expect("aim stick");
    let center = aim_bounds.center();
    let travel = aim_bounds.width.min(aim_bounds.height) * (0.35 - 0.145);

    let tong_pos = run.game().tongs.left.target;
    move_ball_to(&mut run, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
    run.finger(1, TouchPhase::Started, grip);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.held.is_some());

    run.finger(2, TouchPhase::Started, center);
    run.finger(2, TouchPhase::Moved, center - Vec2::Y * travel);
    run.step(FRAME, &[]);
    run.finger(2, TouchPhase::Ended, center - Vec2::Y * travel);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.held.is_some(), "Grip still held must prevent throwing");
    assert!(run.game().tongs.left.aim.y > 0.99);

    run.finger(1, TouchPhase::Ended, grip);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.held.is_none());
    assert!(run.game().tongs.left.aim.y > 0.99);

    move_ball_to(&mut run, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    run.step(FRAME, &[]);
    run.finger(3, TouchPhase::Started, center);
    run.finger(3, TouchPhase::Moved, center - Vec2::Y * travel);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.held.is_some());

    run.finger(4, TouchPhase::Started, grip);
    run.step(FRAME, &[]);
    run.finger(3, TouchPhase::Ended, center - Vec2::Y * travel);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.held.is_some());

    run.finger(4, TouchPhase::Ended, grip);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.held.is_none());

    move_ball_to(&mut run, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    run.step(FRAME, &[]);
    run.finger(5, TouchPhase::Started, grip);
    run.finger(6, TouchPhase::Started, center);
    run.finger(6, TouchPhase::Moved, center - Vec2::Y * travel);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.held.is_some());

    run.finger(5, TouchPhase::Ended, grip);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.held.is_some());

    run.finger(6, TouchPhase::Ended, center + Vec2::X * travel);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.held.is_none());
    assert!(run.game().tongs.left.aim.x > 0.99);
}

#[test]
fn single_frame_aim_stick_flick_grabs_and_throws_in_hold_and_toggle_modes() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId::P1, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    for toggle in [false, true] {
        let mut run = phone_match(PhoneScreen::Landscape);
        if toggle {
            run.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
        }
        let tong_pos = run.game().tongs.left.target;
        let aim_bounds = run.stick_bounds(true).expect("aim stick");
        let center = aim_bounds.center();
        let travel = aim_bounds.width.min(aim_bounds.height) * (0.35 - 0.145);

        move_ball_to(&mut run, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
        run.step(FRAME, &[]);
        run.finger(1, TouchPhase::Started, center);
        run.finger(1, TouchPhase::Moved, center + Vec2::X * travel);
        run.finger(1, TouchPhase::Ended, center + Vec2::X * travel);
        run.step(FRAME, &[]);
        assert!(run.game().tongs.left.held.is_some(), "toggle={toggle}: frame 1 grabs");
        run.step(FRAME, &[]);
        assert!(run.game().tongs.left.held.is_none(), "toggle={toggle}: frame 2 throws");
        assert!(run.game().tongs.left.aim.x > 0.99);

        move_ball_to(&mut run, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
        run.step(FRAME, &[]);
        run.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0), aim(0, 0.0, 0.0)]);
        assert!(run.game().tongs.left.held.is_some(), "toggle={toggle}: remote frame 1 grabs");
        run.step(FRAME, &[]);
        assert!(run.game().tongs.left.held.is_none(), "toggle={toggle}: remote frame 2 throws");
        assert!(run.game().tongs.left.aim.y > 0.99);
    }
}

#[test]
fn open_jaw_release_and_reengage_in_one_frame_grabs_along_the_new_active_aim() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId::P1, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let mut run = phone_match(PhoneScreen::Landscape);
    let tong_pos = run.game().tongs.left.target;
    move_ball_to(&mut run, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
    run.step(FRAME, &[]);

    run.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0), aim(0, 0.0, 0.0), aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    assert!(run.game().tongs.left.aim.x > 0.99);
    assert!(run.game().tongs.left.held.is_some());
}

#[test]
fn toggle_mode_grip_closed_carry_survives_aim_stick_deflection_and_lift() {
    let mut run = phone_match(PhoneScreen::Landscape);
    run.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    let grip = run.control_for(GameAction::Action1);
    let aim_bounds = run.stick_bounds(true).expect("aim stick");
    let center = aim_bounds.center();
    let travel = aim_bounds.width.min(aim_bounds.height) * (0.35 - 0.145);

    let tong_pos = run.game().tongs.left.target;
    move_ball_to(&mut run, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
    run.finger(1, TouchPhase::Started, grip);
    run.step(FRAME, &[]);
    run.finger(1, TouchPhase::Ended, grip);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.held.is_some());

    run.finger(2, TouchPhase::Started, center);
    run.finger(2, TouchPhase::Moved, center - Vec2::Y * travel);
    run.step(FRAME, &[]);
    run.finger(2, TouchPhase::Ended, center - Vec2::Y * travel);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.held.is_some());
    assert!(run.game().tongs.left.aim.y > 0.99);

    run.finger(3, TouchPhase::Started, grip);
    run.step(FRAME, &[]);
    run.finger(3, TouchPhase::Ended, grip);
    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.held.is_none());
    assert!(run.game().tongs.left.aim.y > 0.99);
}

#[test]
fn two_releases_in_one_frame_keep_first_throw_direction_and_deferred_flick_keeps_grab_aim() {
    let aim_event = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId::P1, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let mut run = phone_match(PhoneScreen::Landscape);
    let tong_pos = run.game().tongs.left.target;
    move_ball_to(&mut run, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    run.step(FRAME, &[aim_event(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    let ball = run.game().tongs.left.held.expect("carrying patty upward");

    run.step(FRAME, &[aim_event(0, 0.0, 0.0), aim_event(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0), aim_event(0, 0.0, 0.0)]);
    assert!(run.game().tongs.left.held.is_none());
    assert!(run.game().tongs.left.aim.y > 0.99);
    let (velocity, _) = run.game().physics.get_body_velocity(ball).expect("ball velocity");
    assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0);

    let mut deferred = phone_match(PhoneScreen::Landscape);
    let tong_pos = deferred.game().tongs.left.target;
    move_ball_to(&mut deferred, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    deferred.step(FRAME, &[aim_event(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0), aim_event(0, 0.0, 0.0)]);
    let caught = deferred.game().tongs.left.held.expect("caught on frame 1");
    deferred.step(FRAME, &[aim_event(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0), aim_event(0, 0.0, 0.0)]);
    assert!(deferred.game().tongs.left.held.is_none());
    assert!(deferred.game().tongs.left.aim.y > 0.99);
    let (caught_velocity, _) = deferred.game().physics.get_body_velocity(caught).expect("caught velocity");
    assert!(caught_velocity.y > 0.0 && caught_velocity.x.abs() < 1.0);
}

#[test]
fn neutral_frame_batch_keeps_first_throw_and_suspend_clears_deferred_reengage() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId::P1, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let mut run = phone_match(PhoneScreen::Landscape);
    let tong_pos = run.game().tongs.left.target;
    move_ball_to(&mut run, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    run.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    let ball = run.game().tongs.left.held.expect("carrying patty");
    run.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 0.0, 0.0)]);
    run.step(FRAME, &[aim(0, 0.0, 0.0), aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0), aim(0, 0.0, 0.0)]);
    assert!(run.game().tongs.left.held.is_none());
    let (velocity, _) = run.game().physics.get_body_velocity(ball).expect("velocity");
    assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0);

    let mut interrupted = phone_match(PhoneScreen::Landscape);
    let aim_bounds = interrupted.stick_bounds(true).expect("aim stick");
    let center = aim_bounds.center();
    let travel = aim_bounds.width.min(aim_bounds.height) * (0.35 - 0.145);
    let tong_pos = interrupted.game().tongs.left.target;
    move_ball_to(&mut interrupted, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    interrupted.finger(1, TouchPhase::Started, center);
    interrupted.finger(1, TouchPhase::Moved, center - Vec2::Y * travel);
    interrupted.step(FRAME, &[]);
    assert!(interrupted.game().tongs.left.held.is_some());
    interrupted.finger(1, TouchPhase::Ended, center - Vec2::Y * travel);
    interrupted.finger(2, TouchPhase::Started, center);
    interrupted.finger(2, TouchPhase::Moved, center + Vec2::X * travel);
    interrupted.step(FRAME, &[]);
    assert!(interrupted.game().tongs.left.stick_reengage);
    interrupted.suspend();
    interrupted.resume();
    let target = interrupted.game().tongs.left.target;
    move_ball_to(&mut interrupted, target + Vec2::X * crate::constants::GRIP_REACH);
    interrupted.step(FRAME, &[]);
    assert!(interrupted.game().tongs.left.held.is_none());
    assert!(!interrupted.game().tongs.left.closed);
}

#[test]
fn fresh_grip_press_after_stick_release_in_same_frame_throws_then_closes_next_frame() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId::P1, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let mut run = phone_match(PhoneScreen::Landscape);
    let tong_pos = run.game().tongs.left.target;
    move_ball_to(&mut run, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    run.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    let ball = run.game().tongs.left.held.expect("carrying patty");

    run.step(FRAME, &[aim(0, 0.0, 0.0), aim(REMOTE_ACTION_1, 0.0, 0.0)]);
    assert!(run.game().tongs.left.held.is_none(), "fresh Grip must not suppress stick release throw");
    assert!(!run.game().tongs.left.closed);
    let (velocity, _) = run.game().physics.get_body_velocity(ball).expect("velocity");
    assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0);

    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.closed, "held Grip closes jaws on the next frame");
}

#[test]
fn grip_press_before_stick_release_in_same_frame_keeps_carrying() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId::P1, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let mut run = phone_match(PhoneScreen::Landscape);
    let tong_pos = run.game().tongs.left.target;
    move_ball_to(&mut run, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    run.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    assert!(run.game().tongs.left.held.is_some());

    // Grip pressed before lifting the aim stick in one frame must keep holding the patty.
    run.step(FRAME, &[
        aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 0.0, 1.0),
        aim(REMOTE_ACTION_1, 0.0, 0.0),
    ]);
    assert!(run.game().tongs.left.held.is_some(), "Grip-then-lift handoff must not throw");
    assert!(run.game().tongs.left.closed);
}

#[test]
fn move_stick_skips_startup_card_while_aim_stick_does_not() {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let config = crate::game_config(assets.to_str().expect("the asset path is UTF-8"));
    let mut run = engine_core::test_support::GameHarness::with_startup_splashes(PongGame::default(), config);
    run.use_phone(PhoneScreen::Landscape);
    // Advance past card 1's 0.25s fade-in so presses are eligible to skip it.
    run.steps(20, FRAME);
    assert!(run.startup_holds_game(), "startup card starts active");

    let move_bounds = run.stick_bounds(false).expect("move stick bounds");
    let aim_bounds = run.stick_bounds(true).expect("aim stick bounds");
    let move_travel = move_bounds.width.min(move_bounds.height) * (0.35 - 0.145);
    let aim_travel = aim_bounds.width.min(aim_bounds.height) * (0.35 - 0.145);

    // Pulling the aim stick past dead zone sets AIM_HOLD without skipping card 1.
    run.finger(1, TouchPhase::Started, aim_bounds.center());
    run.finger(1, TouchPhase::Moved, aim_bounds.center() + Vec2::X * aim_travel);
    run.step(FRAME, &[]);
    run.finger(1, TouchPhase::Ended, aim_bounds.center() + Vec2::X * aim_travel);
    run.step(FRAME, &[]);
    // Advance past a card's fade-in again; if card 1 had skipped, a second pull would end card 2.
    run.steps(20, FRAME);
    run.finger(1, TouchPhase::Started, aim_bounds.center());
    run.finger(1, TouchPhase::Moved, aim_bounds.center() - Vec2::X * aim_travel);
    run.step(FRAME, &[]);
    run.finger(1, TouchPhase::Ended, aim_bounds.center() - Vec2::X * aim_travel);
    run.steps(2, FRAME);
    assert!(run.startup_holds_game(), "two aim-stick pulls must not skip the two startup cards");

    // Dragging the move stick past threshold skips card 1 onto card 2, and holding it through
    // card 2's fade-in must not skip card 2.
    run.finger(2, TouchPhase::Started, move_bounds.center());
    run.finger(2, TouchPhase::Moved, move_bounds.center() - Vec2::Y * move_travel);
    run.step(FRAME, &[]);
    run.steps(20, FRAME);
    assert!(run.startup_holds_game(), "holding move stick must not skip card 2");
    run.finger(2, TouchPhase::Ended, move_bounds.center() - Vec2::Y * move_travel);
    run.step(FRAME, &[]);
    run.finger(3, TouchPhase::Started, move_bounds.center());
    run.finger(3, TouchPhase::Moved, move_bounds.center() - Vec2::Y * move_travel);
    // One frame enters handoff; the next starts the game.
    run.steps(2, FRAME);
    assert!(!run.startup_holds_game(), "second move-stick push skips past card 2 to the game");
}
