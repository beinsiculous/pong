//! Cross-device, deferred-flick, and Grip handoff tests for classic Tong.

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
fn hold_release_order_when_both_held_and_toggle_deferred_grip_press_and_mixed_device_handoff() {
    // Hold mode starting with BOTH Grip and stick held: [Grip up, stick up, Grip down] throws.
    let mut both = phone_match(PhoneScreen::Landscape);
    let tong_pos = both.game().tongs.left.target;
    move_ball_to(&mut both, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    both.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 0.0, 1.0)]);
    assert!(both.game().tongs.left.held.is_some());
    both.step(FRAME, &[
        remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
        remote_aim(0, 0.0, 0.0),
        remote_aim(REMOTE_ACTION_1, 0.0, 0.0),
    ]);
    assert!(both.game().tongs.left.held.is_none(), "Grip released before stick lift must throw");
    both.step(FRAME, &[]);
    assert!(both.game().tongs.left.closed, "re-pressed Grip closes jaws next frame");

    // Toggle mode: [stick up, Grip down, Grip up] throws on frame 1 and toggles shut on frame 2.
    let mut toggled = phone_match(PhoneScreen::Landscape);
    toggled.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    let tong_pos = toggled.game().tongs.left.target;
    move_ball_to(&mut toggled, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    toggled.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    assert!(toggled.game().tongs.left.held.is_some());
    toggled.step(FRAME, &[
        remote_aim(0, 0.0, 0.0),
        remote_aim(REMOTE_ACTION_1, 0.0, 0.0),
        remote_aim(0, 0.0, 0.0),
    ]);
    assert!(toggled.game().tongs.left.held.is_none());
    assert!(!toggled.game().tongs.left.closed);
    toggled.step(FRAME, &[]);
    assert!(toggled.game().tongs.left.closed, "post-throw Toggle tap must apply next frame");

    // Mixed-device handoff: Space before lifting on-screen aim stick keeps carrying; after throws.
    let mut keep = phone_match(PhoneScreen::Landscape);
    let aim_bounds = keep.stick_bounds(true).expect("aim stick");
    let center = aim_bounds.center();
    let travel = aim_bounds.width.min(aim_bounds.height) * (0.35 - 0.145);
    let tong_pos = keep.game().tongs.left.target;
    move_ball_to(&mut keep, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    keep.finger(1, TouchPhase::Started, center);
    keep.finger(1, TouchPhase::Moved, center - Vec2::Y * travel);
    keep.step(FRAME, &[]);
    assert!(keep.game().tongs.left.held.is_some());
    keep.step(FRAME, &[
        InputEvent::KeyPressed(KeyCode::Space),
        InputEvent::Touch(TouchEvent { id: 1, phase: TouchPhase::Ended, position: center - Vec2::Y * travel }),
    ]);
    assert!(keep.game().tongs.left.held.is_some(), "Space before stick lift must keep carry");

    let mut drop = phone_match(PhoneScreen::Landscape);
    let aim_bounds = drop.stick_bounds(true).expect("aim stick");
    let center = aim_bounds.center();
    let travel = aim_bounds.width.min(aim_bounds.height) * (0.35 - 0.145);
    let tong_pos = drop.game().tongs.left.target;
    move_ball_to(&mut drop, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    drop.finger(1, TouchPhase::Started, center);
    drop.finger(1, TouchPhase::Moved, center - Vec2::Y * travel);
    drop.step(FRAME, &[]);
    assert!(drop.game().tongs.left.held.is_some());
    drop.step(FRAME, &[
        InputEvent::Touch(TouchEvent { id: 1, phase: TouchPhase::Ended, position: center - Vec2::Y * travel }),
        InputEvent::KeyPressed(KeyCode::Space),
    ]);
    assert!(drop.game().tongs.left.held.is_none(), "Space after stick lift must throw");
}

#[test]
fn single_frame_flick_throws_along_committed_aim_even_when_next_hold_begins_next_frame() {
    for toggle in [false, true] {
        let mut run = phone_match(PhoneScreen::Landscape);
        if toggle {
            run.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
        }
        let tong_pos = run.game().tongs.left.target;
        move_ball_to(&mut run, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
        let ball = run.game().balls.primary.expect("primary ball");

        // Frame 1: engage +Y and release within one frame to catch.
        run.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0), remote_aim(0, 0.0, 0.0)]);
        assert!(run.game().tongs.left.held.is_some(), "toggle={toggle}: flick must grab");

        // Frame 2: hold a brand new gesture toward +X; the committed +Y throw still fires first.
        run.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
        assert!(run.game().tongs.left.held.is_none(), "toggle={toggle}: frame 2 must throw first");
        assert!(!run.game().tongs.left.closed, "toggle={toggle}: jaws open on throw frame");
        let velocity = run.world().get::<RigidBody>(ball).expect("ball body").velocity;
        assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "toggle={toggle}: threw {velocity:?}");

        // Frame 3: the still-held +X gesture closes and aims along +X.
        run.step(FRAME, &[]);
        assert!(run.game().tongs.left.closed, "toggle={toggle}: held second gesture closes frame 3");
        assert!(run.game().tongs.left.aim.x > 0.99, "toggle={toggle}: aimed +X on frame 3");
    }
}

#[test]
fn fresh_grip_press_on_deferred_flick_throw_frame_is_preserved_in_hold_and_toggle() {
    for toggle in [false, true] {
        // Held Grip on deferred-throw frame: throws on frame 2, closes on frame 3.
        let mut held = phone_match(PhoneScreen::Landscape);
        if toggle {
            held.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
        }
        let tong_pos = held.game().tongs.left.target;
        move_ball_to(&mut held, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
        held.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0), remote_aim(0, 0.0, 0.0)]);
        assert!(held.game().tongs.left.held.is_some());
        held.step(FRAME, &[remote_aim(REMOTE_ACTION_1, 0.0, 0.0)]);
        assert!(held.game().tongs.left.held.is_none(), "toggle={toggle}: frame 2 throws");
        assert!(!held.game().tongs.left.closed);
        held.step(FRAME, &[]);
        assert!(held.game().tongs.left.closed, "toggle={toggle}: held Grip closes frame 3");

        // Tapped Grip on deferred-throw frame: Hold stays open, Toggle closes on frame 3.
        let mut tapped = phone_match(PhoneScreen::Landscape);
        if toggle {
            tapped.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
        }
        let tong_pos = tapped.game().tongs.left.target;
        move_ball_to(&mut tapped, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
        tapped.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0), remote_aim(0, 0.0, 0.0)]);
        assert!(tapped.game().tongs.left.held.is_some());
        tapped.step(FRAME, &[remote_aim(REMOTE_ACTION_1, 0.0, 0.0), remote_aim(0, 0.0, 0.0)]);
        assert!(tapped.game().tongs.left.held.is_none(), "toggle={toggle}: frame 2 throws");
        assert!(!tapped.game().tongs.left.closed);
        tapped.step(FRAME, &[]);
        assert_eq!(
            tapped.game().tongs.left.closed,
            toggle,
            "toggle={toggle}: tapped Grip outcome on frame 3"
        );
    }
}

#[test]
fn overlapping_grip_and_stick_handoffs_keep_possession_until_both_release() {
    // Order 1: start with both Grip and stick (+Y); [stick up, stick down (+X), Grip up] keeps carrying.
    let mut order_one = phone_match(PhoneScreen::Landscape);
    let tong_pos = order_one.game().tongs.left.target;
    move_ball_to(&mut order_one, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    order_one.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 0.0, 1.0)]);
    assert!(order_one.game().tongs.left.held.is_some());
    order_one.step(FRAME, &[
        remote_aim(REMOTE_ACTION_1, 0.0, 0.0),
        remote_aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 1.0, 0.0),
        remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0),
    ]);
    assert!(order_one.game().tongs.left.held.is_some(), "overlapping handoff must not throw");
    assert!(order_one.game().tongs.left.aim.x > 0.99);
    order_one.step(FRAME, &[remote_aim(0, 0.0, 0.0)]);
    assert!(order_one.game().tongs.left.held.is_none());

    // Order 2: start with stick only (+Y); [Grip down, stick up, stick down (+X), Grip up] keeps carrying.
    let mut order_two = phone_match(PhoneScreen::Landscape);
    let tong_pos = order_two.game().tongs.left.target;
    move_ball_to(&mut order_two, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    order_two.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    assert!(order_two.game().tongs.left.held.is_some());
    order_two.step(FRAME, &[
        remote_aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 0.0, 1.0),
        remote_aim(REMOTE_ACTION_1, 0.0, 0.0),
        remote_aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 1.0, 0.0),
        remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0),
    ]);
    assert!(order_two.game().tongs.left.held.is_some(), "stick-only overlapping handoff must not throw");
    assert!(order_two.game().tongs.left.aim.x > 0.99);
    order_two.step(FRAME, &[remote_aim(0, 0.0, 0.0)]);
    assert!(order_two.game().tongs.left.held.is_none());
}

#[test]
fn grip_release_to_stick_engage_in_one_frame_throws_first_then_reengages() {
    let mut run = phone_match(PhoneScreen::Landscape);
    let tong_pos = run.game().tongs.left.target;
    move_ball_to(&mut run, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    let ball = run.game().balls.primary.expect("primary ball");
    run.step(FRAME, &[remote_aim(REMOTE_ACTION_1, 0.0, 1.0)]);
    assert!(run.game().tongs.left.held.is_some());
    assert!(!run.game().tongs.left.stick_closed);

    run.step(FRAME, &[
        remote_aim(0, 0.0, 0.0),
        remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0),
    ]);
    assert!(run.game().tongs.left.held.is_none(), "broken Grip-to-stick hold must throw");
    assert!(!run.game().tongs.left.closed);
    let velocity = run.world().get::<RigidBody>(ball).expect("ball body").velocity;
    assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "must throw along carry aim, got {velocity:?}");

    run.step(FRAME, &[]);
    assert!(run.game().tongs.left.closed, "new stick hold engages on the following frame");
    assert!(run.game().tongs.left.aim.x > 0.99);
}

#[test]
fn grip_to_stick_and_space_bridged_handoffs_throw_along_final_gesture_aim() {
    // Grip carry aiming +X -> same-frame [stick +Y, Grip up, stick lift] throws +Y.
    let mut grip_to_stick = phone_match(PhoneScreen::Landscape);
    let tong_pos = grip_to_stick.game().tongs.left.target;
    move_ball_to(&mut grip_to_stick, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
    let ball = grip_to_stick.game().balls.primary.expect("primary ball");
    grip_to_stick.step(FRAME, &[remote_aim(REMOTE_ACTION_1, 1.0, 0.0)]);
    assert!(grip_to_stick.game().tongs.left.held.is_some());
    grip_to_stick.step(FRAME, &[
        remote_aim(REMOTE_ACTION_1 | REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
        remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
        remote_aim(0, 0.0, 0.0),
    ]);
    assert!(grip_to_stick.game().tongs.left.held.is_none());
    let velocity = grip_to_stick.world().get::<RigidBody>(ball).expect("ball body").velocity;
    assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "expected +Y throw, got {velocity:?}");

    // Stick carry aiming +Y -> same-frame [Space down, stick lift, stick +X, Space up, stick lift] throws +X.
    let mut space_bridged = phone_match(PhoneScreen::Landscape);
    let tong_pos = space_bridged.game().tongs.left.target;
    move_ball_to(&mut space_bridged, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    let ball = space_bridged.game().balls.primary.expect("primary ball");
    space_bridged.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    assert!(space_bridged.game().tongs.left.held.is_some());
    space_bridged.step(FRAME, &[
        InputEvent::KeyPressed(KeyCode::Space),
        remote_aim(0, 0.0, 0.0),
        remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0),
        InputEvent::KeyReleased(KeyCode::Space),
        remote_aim(0, 0.0, 0.0),
    ]);
    assert!(space_bridged.game().tongs.left.held.is_none());
    let velocity = space_bridged.world().get::<RigidBody>(ball).expect("ball body").velocity;
    assert!(velocity.x > 0.0 && velocity.y.abs() < 1.0, "expected +X throw, got {velocity:?}");
}

#[test]
fn toggle_mode_preserves_grip_and_stick_activation_order_within_and_across_frames() {
    let mut grip_first = phone_match(PhoneScreen::Landscape);
    grip_first.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    grip_first.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space), remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    assert!(grip_first.game().tongs.left.closed, "Grip before stick closes jaws");
    assert!(!grip_first.game().tongs.left.stick_closed, "Grip initiated the carry");

    let mut stick_first = phone_match(PhoneScreen::Landscape);
    stick_first.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    stick_first.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0), InputEvent::KeyPressed(KeyCode::Space)]);
    assert!(!stick_first.game().tongs.left.closed, "stick before Grip toggles open");

    let mut split_grip_first = phone_match(PhoneScreen::Landscape);
    split_grip_first.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    split_grip_first.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space)]);
    split_grip_first.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    assert!(split_grip_first.game().tongs.left.closed);

    let mut split_stick_first = phone_match(PhoneScreen::Landscape);
    split_stick_first.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    split_stick_first.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    split_stick_first.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space)]);
    assert!(!split_stick_first.game().tongs.left.closed);
}

#[test]
fn toggle_carry_grip_before_stick_throws_then_reengages_and_picture_taps_keep_order() {
    // Carrying with Grip in Toggle mode: [Grip press, stick deflect +X] throws first, then re-engages +X.
    let mut carry = phone_match(PhoneScreen::Landscape);
    carry.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    let tong_pos = carry.game().tongs.left.target;
    move_ball_to(&mut carry, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
    let ball = carry.game().balls.primary.expect("primary ball");
    carry.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space)]);
    carry.step(FRAME, &[InputEvent::KeyReleased(KeyCode::Space)]);
    assert!(carry.game().tongs.left.held.is_some());
    carry.step(FRAME, &[
        InputEvent::KeyPressed(KeyCode::Space),
        remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
    ]);
    assert!(carry.game().tongs.left.held.is_none(), "Grip toggle must throw before new stick closes");
    assert!(!carry.game().tongs.left.closed);
    let velocity = carry.world().get::<RigidBody>(ball).expect("ball body").velocity;
    assert!(velocity.x > 0.0 && velocity.y.abs() < 1.0, "expected +X throw, got {velocity:?}");
    carry.step(FRAME, &[]);
    assert!(carry.game().tongs.left.closed, "deferred stick engagement closes on the next frame");
    assert!(carry.game().tongs.left.aim.y > 0.99);

    // Picture tap (synthetic touch click) before stick engagement keeps jaws closed.
    let mut tap_before = phone_match(PhoneScreen::Landscape);
    tap_before.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    let court_spot = Vec2::new(400.0, 100.0);
    tap_before.step(FRAME, &[
        InputEvent::Touch(TouchEvent { id: 9, phase: TouchPhase::Started, position: court_spot }),
        InputEvent::Touch(TouchEvent { id: 9, phase: TouchPhase::Ended, position: court_spot }),
        remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
    ]);
    assert!(tap_before.game().tongs.left.closed, "picture tap before stick closes jaws");

    // Picture tap after stick release within one frame throws then toggles closed next frame.
    let mut tap_after_release = phone_match(PhoneScreen::Landscape);
    tap_after_release.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    let tong_pos = tap_after_release.game().tongs.left.target;
    move_ball_to(&mut tap_after_release, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    tap_after_release.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    assert!(tap_after_release.game().tongs.left.held.is_some());
    tap_after_release.step(FRAME, &[
        remote_aim(0, 0.0, 0.0),
        InputEvent::Touch(TouchEvent { id: 10, phase: TouchPhase::Started, position: court_spot }),
        InputEvent::Touch(TouchEvent { id: 10, phase: TouchPhase::Ended, position: court_spot }),
    ]);
    assert!(tap_after_release.game().tongs.left.held.is_none());
    assert!(!tap_after_release.game().tongs.left.closed);
    tap_after_release.step(FRAME, &[]);
    assert!(tap_after_release.game().tongs.left.closed, "post-release picture tap applies next frame");
}

#[test]
fn hold_mode_grip_only_release_and_repress_in_one_frame_throws_then_recloses() {
    let mut harness = phone_match(PhoneScreen::Landscape);
    let tong_pos = harness.game().tongs.left.target;
    move_ball_to(&mut harness, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
    let ball = harness.game().balls.primary.expect("primary ball");
    harness.step(FRAME, &[remote_aim(REMOTE_ACTION_1, 0.0, 0.0)]);
    assert!(harness.game().tongs.left.held.is_some());

    harness.step(FRAME, &[
        remote_aim(0, 0.0, 0.0),
        remote_aim(REMOTE_ACTION_1, 0.0, 0.0),
    ]);
    assert!(harness.game().tongs.left.held.is_none(), "Grip-only release boundary must throw");
    assert!(!harness.game().tongs.left.closed);
    let velocity = harness.world().get::<RigidBody>(ball).expect("ball body").velocity;
    assert!(velocity.x > 0.0 && velocity.y.abs() < 1.0, "expected +X throw, got {velocity:?}");

    // Place the patty back in reach to verify the re-pressed Grip stays active and catches next step.
    move_ball_to(&mut harness, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
    harness.step(FRAME, &[]);
    assert!(harness.game().tongs.left.closed, "re-pressed Grip recloses next frame");
    assert!(harness.game().tongs.left.held.is_some(), "re-pressed Grip catches patty in reach");
}

#[test]
fn toggle_gamepad_throw_preserves_activation_aim_and_grip_beats_later_stick_lift() {
    // Default gamepad bindings: pressing A while aiming +X throws +X even when RightStickY swings +Y later.
    let mut a_first = phone_match(PhoneScreen::Landscape);
    a_first.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    let tong_pos = a_first.game().tongs.left.target;
    move_ball_to(&mut a_first, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
    let ball = a_first.game().balls.primary.expect("primary ball");
    a_first.step(FRAME, &[
        InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickX, 1.0),
        InputEvent::GamepadButtonPressed(0, GamepadButton::A),
    ]);
    a_first.step(FRAME, &[InputEvent::GamepadButtonReleased(0, GamepadButton::A)]);
    assert!(a_first.game().tongs.left.held.is_some());
    a_first.step(FRAME, &[
        InputEvent::GamepadButtonPressed(0, GamepadButton::A),
        InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickX, 0.0),
        InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickY, 1.0),
    ]);
    assert!(a_first.game().tongs.left.held.is_none());
    let velocity = a_first.world().get::<RigidBody>(ball).expect("ball body").velocity;
    assert!(velocity.x > 0.0 && velocity.y.abs() < 1.0, "expected +X throw, got {velocity:?}");

    let mut stick_first = phone_match(PhoneScreen::Landscape);
    stick_first.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    let tong_pos = stick_first.game().tongs.left.target;
    move_ball_to(&mut stick_first, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
    let ball = stick_first.game().balls.primary.expect("primary ball");
    stick_first.step(FRAME, &[
        InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickX, 1.0),
        InputEvent::GamepadButtonPressed(0, GamepadButton::A),
    ]);
    stick_first.step(FRAME, &[InputEvent::GamepadButtonReleased(0, GamepadButton::A)]);
    stick_first.step(FRAME, &[
        InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickX, 0.0),
        InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickY, 1.0),
        InputEvent::GamepadButtonPressed(0, GamepadButton::A),
    ]);
    let velocity = stick_first.world().get::<RigidBody>(ball).expect("ball body").velocity;
    assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "expected +Y throw, got {velocity:?}");

    // Stick-closed carry aimed +X: Grip press before same-frame stick reversal/lift throws +X.
    let mut grip_before_lift = phone_match(PhoneScreen::Landscape);
    grip_before_lift.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    let tong_pos = grip_before_lift.game().tongs.left.target;
    move_ball_to(&mut grip_before_lift, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
    let ball = grip_before_lift.game().balls.primary.expect("primary ball");
    grip_before_lift.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    assert!(grip_before_lift.game().tongs.left.held.is_some());
    grip_before_lift.step(FRAME, &[
        InputEvent::KeyPressed(KeyCode::Space),
        remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
        remote_aim(0, 0.0, 0.0),
    ]);
    let velocity = grip_before_lift.world().get::<RigidBody>(ball).expect("ball body").velocity;
    assert!(velocity.x > 0.0 && velocity.y.abs() < 1.0, "expected +X throw, got {velocity:?}");

    // Stick lift before same-frame Grip press throws +Y and re-closes next frame.
    let mut lift_before_grip = phone_match(PhoneScreen::Landscape);
    lift_before_grip.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    let tong_pos = lift_before_grip.game().tongs.left.target;
    move_ball_to(&mut lift_before_grip, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
    let ball = lift_before_grip.game().balls.primary.expect("primary ball");
    lift_before_grip.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    lift_before_grip.step(FRAME, &[
        remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
        remote_aim(0, 0.0, 0.0),
        InputEvent::KeyPressed(KeyCode::Space),
    ]);
    let velocity = lift_before_grip.world().get::<RigidBody>(ball).expect("ball body").velocity;
    assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "expected +Y throw, got {velocity:?}");
    lift_before_grip.step(FRAME, &[]);
    assert!(lift_before_grip.game().tongs.left.closed, "post-release Grip closes next frame");
}

#[test]
fn hold_mode_gamepad_disconnect_respects_overlapping_space_handoff() {
    let mut after = phone_match(PhoneScreen::Landscape);
    let tong_pos = after.game().tongs.left.target;
    move_ball_to(&mut after, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
    after.step(FRAME, &[
        InputEvent::GamepadButtonPressed(0, GamepadButton::A),
        remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0),
    ]);
    assert!(after.game().tongs.left.held.is_some());
    after.step(FRAME, &[
        remote_aim(0, 0.0, 0.0),
        InputEvent::KeyPressed(KeyCode::Space),
        InputEvent::GamepadDisconnected(0),
    ]);
    assert!(after.game().tongs.left.held.is_some(), "disconnect after Space handoff keeps carrying");

    let mut before = phone_match(PhoneScreen::Landscape);
    let tong_pos = before.game().tongs.left.target;
    move_ball_to(&mut before, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
    before.step(FRAME, &[
        InputEvent::GamepadButtonPressed(0, GamepadButton::A),
        remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0),
    ]);
    assert!(before.game().tongs.left.held.is_some());
    before.step(FRAME, &[
        remote_aim(0, 0.0, 0.0),
        InputEvent::GamepadDisconnected(0),
        InputEvent::KeyPressed(KeyCode::Space),
    ]);
    assert!(before.game().tongs.left.held.is_none(), "disconnect before Space press creates a gap and drops the patty");
}

#[test]
fn toggle_grip_between_stick_engage_and_lift_leaves_jaws_open_without_throwing() {
    let mut batched = phone_match(PhoneScreen::Landscape);
    batched.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    let tong_pos = batched.game().tongs.left.target;
    move_ball_to(&mut batched, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    batched.step(FRAME, &[
        remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
        InputEvent::KeyPressed(KeyCode::Space),
        remote_aim(0, 0.0, 0.0),
    ]);
    assert!(!batched.game().tongs.left.closed, "Grip between engage and lift toggles jaws open");
    assert!(batched.game().tongs.left.held.is_none(), "must not grab patty in reach");
    batched.step(FRAME, &[]);
    assert!(!batched.game().tongs.left.closed, "jaws stay open on the next frame");
    assert!(batched.game().tongs.left.held.is_none());

    // Contrast: [stick engage +Y, stick lift, Grip press] still executes the flick throw then re-closes.
    let mut after_lift = phone_match(PhoneScreen::Landscape);
    after_lift.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    let tong_pos = after_lift.game().tongs.left.target;
    move_ball_to(&mut after_lift, tong_pos + Vec2::Y * crate::constants::GRIP_REACH);
    let ball = after_lift.game().balls.primary.expect("primary ball");
    after_lift.step(FRAME, &[
        remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
        remote_aim(0, 0.0, 0.0),
        InputEvent::KeyPressed(KeyCode::Space),
    ]);
    assert!(after_lift.game().tongs.left.held.is_some());
    after_lift.step(FRAME, &[]);
    let velocity = after_lift.world().get::<RigidBody>(ball).expect("ball body").velocity;
    assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "expected +Y flick throw, got {velocity:?}");
    after_lift.step(FRAME, &[]);
    assert!(after_lift.game().tongs.left.closed, "post-lift Grip closes jaws after throw");
}

#[test]
fn hold_mode_gamepad_release_aim_ignores_post_release_rotation() {
    let run_case = |events: &[InputEvent], expected_up: bool| {
        let mut harness = phone_match(PhoneScreen::Landscape);
        let tong_pos = harness.game().tongs.left.target;
        move_ball_to(&mut harness, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
        let ball = harness.game().balls.primary.expect("primary ball");
        harness.step(FRAME, &[
            InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickX, 1.0),
            InputEvent::GamepadButtonPressed(0, GamepadButton::A),
        ]);
        assert!(harness.game().tongs.left.held.is_some());
        harness.step(FRAME, events);
        assert!(harness.game().tongs.left.held.is_none());
        let velocity = harness.world().get::<RigidBody>(ball).expect("ball body").velocity;
        if expected_up {
            assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "expected +Y throw, got {velocity:?}");
        } else {
            assert!(velocity.x > 0.0 && velocity.y.abs() < 1.0, "expected +X throw, got {velocity:?}");
        }
    };

    run_case(&[
        InputEvent::GamepadButtonReleased(0, GamepadButton::A),
        InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickX, 0.0),
        InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickY, 1.0),
        InputEvent::GamepadButtonPressed(0, GamepadButton::A),
    ], false);
    run_case(&[
        InputEvent::GamepadButtonReleased(0, GamepadButton::A),
        InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickX, 0.0),
        InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickY, 1.0),
    ], false);
    run_case(&[
        InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickX, 0.0),
        InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickY, 1.0),
        InputEvent::GamepadButtonReleased(0, GamepadButton::A),
        InputEvent::GamepadButtonPressed(0, GamepadButton::A),
    ], true);
}

#[test]
fn hold_narrowing_diagonal_and_toggle_post_release_order_match_event_sequence() {
    // Hold mode: releasing ArrowLeft before Space while keeping ArrowUp throws +Y.
    let mut narrowed = phone_match(PhoneScreen::Landscape);
    let tong_pos = narrowed.game().tongs.left.target;
    move_ball_to(&mut narrowed, tong_pos + Vec2::X * crate::constants::GRIP_REACH);
    let ball = narrowed.game().balls.primary.expect("primary ball");
    narrowed.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space)]);
    assert!(narrowed.game().tongs.left.held.is_some());
    narrowed.step(FRAME, &[InputEvent::KeyPressed(KeyCode::ArrowLeft), InputEvent::KeyPressed(KeyCode::ArrowUp)]);
    narrowed.step(FRAME, &[InputEvent::KeyReleased(KeyCode::ArrowLeft), InputEvent::KeyReleased(KeyCode::Space)]);
    let velocity = narrowed.world().get::<RigidBody>(ball).expect("ball body").velocity;
    assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "expected +Y throw, got {velocity:?}");

    // Toggle carry: [lift, new stick +Y, Space] ends open after the throw and stays open on lift.
    let mut stick_then_grip = phone_match(PhoneScreen::Landscape);
    stick_then_grip.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    stick_then_grip.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    stick_then_grip.step(FRAME, &[
        remote_aim(0, 0.0, 0.0),
        remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
        InputEvent::KeyPressed(KeyCode::Space),
    ]);
    assert!(!stick_then_grip.game().tongs.left.closed);
    stick_then_grip.step(FRAME, &[]);
    assert!(!stick_then_grip.game().tongs.left.closed, "Grip after new stick toggles jaws open");
    stick_then_grip.step(FRAME, &[remote_aim(0, 0.0, 0.0)]);
    assert!(!stick_then_grip.game().tongs.left.closed);

    // Toggle carry: [lift, Space, new stick +Y] closes with button ownership and survives lift.
    let mut grip_then_stick = phone_match(PhoneScreen::Landscape);
    grip_then_stick.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    grip_then_stick.step(FRAME, &[remote_aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    grip_then_stick.step(FRAME, &[
        remote_aim(0, 0.0, 0.0),
        InputEvent::KeyPressed(KeyCode::Space),
        remote_aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
    ]);
    assert!(!grip_then_stick.game().tongs.left.closed);
    grip_then_stick.step(FRAME, &[]);
    assert!(grip_then_stick.game().tongs.left.closed, "Grip before new stick owns jaws");
    grip_then_stick.step(FRAME, &[remote_aim(0, 0.0, 0.0)]);
    assert!(grip_then_stick.game().tongs.left.closed, "button ownership survives stick lift");
}
