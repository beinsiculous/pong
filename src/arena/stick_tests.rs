//! Twin-stick and analog remote-input gameplay tests for Arena mode.

use engine_core::prelude::*;
use engine_core::test_support::InputEvent;

use super::sim::{Jaws, PattyState};
use super::tests::{hand_patty, in_a_match, rules, FRAME};

#[test]
fn arena_hold_mode_respects_both_grip_and_aim_stick_release_orders() {
    let mut harness = in_a_match(&[1]);
    let axes = |mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId(1),
        action_mask: mask,
        move_x: 0.0,
        move_y: 0.0,
        aim_x,
        aim_y,
    };

    hand_patty(&mut harness, 1);
    harness.step(FRAME, &[axes(REMOTE_ACTION_1 | REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    harness.step(FRAME, &[axes(REMOTE_ACTION_1, 0.0, 0.0)]);
    assert!(rules(&mut harness).is_holding(1), "Grip still held prevents stick-release throw");
    harness.step(FRAME, &[axes(0, 0.0, 0.0)]);
    assert!(!rules(&mut harness).is_holding(1));
    assert!(rules(&mut harness).patties[0].velocity.y > 0.0);

    hand_patty(&mut harness, 1);
    harness.step(FRAME, &[axes(REMOTE_ACTION_1 | REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    harness.step(FRAME, &[axes(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    assert!(rules(&mut harness).is_holding(1), "aim stick still held keeps patty");
    harness.step(FRAME, &[axes(0, 0.0, 0.0)]);
    assert!(!rules(&mut harness).is_holding(1));
    assert!(rules(&mut harness).patties[0].velocity.x > 0.0);
}

#[test]
fn arena_single_frame_remote_flick_grabs_and_throws_and_toggle_simultaneous_input_stays_open() {
    let aim = |player, action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let mut harness = in_a_match(&[1]);
    let tong_position = rules(&mut harness).tongs[1].position;
    rules(&mut harness).patties[0].state = PattyState::Loose;
    rules(&mut harness).patties[0].position = tong_position + Vec2::Y * crate::constants::GRIP_REACH;
    rules(&mut harness).patties[0].velocity = Vec2::ZERO;
    for other in [0, 2, 3] {
        rules(&mut harness).tongs[other].position = Vec2::new(-250.0, 60.0 * other as f32);
    }

    harness.step(FRAME, &[aim(PlayerId(1), REMOTE_ACTION_AIM_HOLD, 0.0, 1.0), aim(PlayerId(1), 0, 0.0, 0.0)]);
    assert!(rules(&mut harness).is_holding(1));
    harness.step(FRAME, &[]);
    assert!(!rules(&mut harness).is_holding(1));
    assert!(rules(&mut harness).patties[0].velocity.y > 0.0);

    let mut toggle = in_a_match(&[]);
    toggle.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    toggle.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space), aim(PlayerId::P1, REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    assert!(
        matches!(rules(&mut toggle).tongs[0].jaws, Jaws::Snapping { .. } | Jaws::Shut | Jaws::Holding),
        "Grip before stick in Toggle mode must leave jaws closed"
    );

    let mut stick_first = in_a_match(&[]);
    stick_first.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    stick_first.step(FRAME, &[aim(PlayerId::P1, REMOTE_ACTION_AIM_HOLD, 0.0, 1.0), InputEvent::KeyPressed(KeyCode::Space)]);
    assert_eq!(rules(&mut stick_first).tongs[0].jaws, Jaws::Open);
    stick_first.steps(3, FRAME);
    assert_eq!(rules(&mut stick_first).tongs[0].jaws, Jaws::Open);

    let mut split_grip_first = in_a_match(&[]);
    split_grip_first.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    split_grip_first.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space)]);
    split_grip_first.step(FRAME, &[aim(PlayerId::P1, REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    assert!(matches!(rules(&mut split_grip_first).tongs[0].jaws, Jaws::Snapping { .. } | Jaws::Shut | Jaws::Holding));

    let mut split_stick_first = in_a_match(&[]);
    split_stick_first.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    split_stick_first.step(FRAME, &[aim(PlayerId::P1, REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    split_stick_first.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space)]);
    assert_eq!(rules(&mut split_stick_first).tongs[0].jaws, Jaws::Open);

    let mut carry = in_a_match(&[]);
    carry.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    hand_patty(&mut carry, 0);
    carry.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space), aim(PlayerId::P1, REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    assert!(!rules(&mut carry).is_holding(0), "Toggle Grip must throw before new stick closes in Arena");
    assert_eq!(rules(&mut carry).tongs[0].jaws, Jaws::Open);
    carry.step(FRAME, &[]);
    assert!(matches!(rules(&mut carry).tongs[0].jaws, Jaws::Snapping { .. } | Jaws::Shut | Jaws::Holding));
    assert!(rules(&mut carry).tongs[0].aim.x > 0.99);
}

#[test]
fn arena_open_jaw_reengage_uses_active_aim_and_toggle_grip_carry_survives_stick_lift() {
    let aim = |player, action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let mut harness = in_a_match(&[1]);
    let tong_position = rules(&mut harness).tongs[1].position;
    rules(&mut harness).patties[0].state = PattyState::Loose;
    rules(&mut harness).patties[0].position = tong_position + Vec2::X * crate::constants::GRIP_REACH;
    rules(&mut harness).patties[0].velocity = Vec2::ZERO;
    for other in [0, 2, 3] {
        rules(&mut harness).tongs[other].position = Vec2::new(-250.0, 60.0 * other as f32);
    }
    harness.step(FRAME, &[
        aim(PlayerId(1), REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
        aim(PlayerId(1), 0, 0.0, 0.0),
        aim(PlayerId(1), REMOTE_ACTION_AIM_HOLD, 1.0, 0.0),
    ]);
    assert!(rules(&mut harness).tongs[1].aim.x > 0.99);
    assert!(rules(&mut harness).is_holding(1));

    let mut toggle = in_a_match(&[]);
    toggle.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    hand_patty(&mut toggle, 0);
    toggle.step(FRAME, &[aim(PlayerId::P1, REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    toggle.step(FRAME, &[aim(PlayerId::P1, 0, 0.0, 0.0)]);
    assert!(rules(&mut toggle).is_holding(0));
    assert!(rules(&mut toggle).tongs[0].aim.y > 0.99);
    toggle.tap(KeyCode::Space);
    assert!(!rules(&mut toggle).is_holding(0));
}

#[test]
fn arena_two_releases_in_one_frame_and_deferred_flick_keep_committed_throw_aim() {
    let aim_event = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId(1), action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let mut harness = in_a_match(&[1]);
    let tong_position = rules(&mut harness).tongs[1].position;
    rules(&mut harness).patties[0].state = PattyState::Loose;
    rules(&mut harness).patties[0].position = tong_position + Vec2::Y * crate::constants::GRIP_REACH;
    rules(&mut harness).patties[0].velocity = Vec2::ZERO;
    harness.step(FRAME, &[aim_event(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    assert!(rules(&mut harness).is_holding(1));

    harness.step(FRAME, &[aim_event(0, 0.0, 0.0), aim_event(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0), aim_event(0, 0.0, 0.0)]);
    assert!(!rules(&mut harness).is_holding(1));
    assert!(rules(&mut harness).patties[0].velocity.y > 0.0);
    assert!(rules(&mut harness).patties[0].velocity.x.abs() < 1.0);

    let mut deferred = in_a_match(&[1]);
    let tong_position = rules(&mut deferred).tongs[1].position;
    rules(&mut deferred).patties[0].state = PattyState::Loose;
    rules(&mut deferred).patties[0].position = tong_position + Vec2::Y * crate::constants::GRIP_REACH;
    rules(&mut deferred).patties[0].velocity = Vec2::ZERO;
    deferred.step(FRAME, &[aim_event(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0), aim_event(0, 0.0, 0.0)]);
    assert!(rules(&mut deferred).is_holding(1));
    deferred.step(FRAME, &[aim_event(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0), aim_event(0, 0.0, 0.0)]);
    assert!(!rules(&mut deferred).is_holding(1));
    assert!(rules(&mut deferred).patties[0].velocity.y > 0.0);
    assert!(rules(&mut deferred).patties[0].velocity.x.abs() < 1.0);
}

#[test]
fn arena_neutral_frame_batch_keeps_first_throw_and_disconnect_clears_reengage() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId(1), action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let mut harness = in_a_match(&[1]);
    let pos = rules(&mut harness).tongs[1].position;
    rules(&mut harness).patties[0].state = PattyState::Loose;
    rules(&mut harness).patties[0].position = pos + Vec2::Y * crate::constants::GRIP_REACH;
    rules(&mut harness).patties[0].velocity = Vec2::ZERO;
    harness.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    harness.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 0.0, 0.0)]);
    harness.step(FRAME, &[aim(0, 0.0, 0.0), aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0), aim(0, 0.0, 0.0)]);
    assert!(!rules(&mut harness).is_holding(1));
    assert!(rules(&mut harness).patties[0].velocity.y > 0.0);
    assert!(rules(&mut harness).patties[0].velocity.x.abs() < 1.0);

    let mut grace = in_a_match(&[1]);
    let pos = rules(&mut grace).tongs[1].position;
    rules(&mut grace).patties[0].state = PattyState::Loose;
    rules(&mut grace).patties[0].position = pos + Vec2::Y * crate::constants::GRIP_REACH;
    rules(&mut grace).patties[0].velocity = Vec2::ZERO;
    grace.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    assert!(rules(&mut grace).is_holding(1));
    grace.step(FRAME, &[aim(0, 0.0, 0.0), aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    let pos = rules(&mut grace).tongs[1].position;
    rules(&mut grace).patties[0].state = PattyState::Loose;
    rules(&mut grace).patties[0].position = pos + Vec2::X * crate::constants::GRIP_REACH;
    rules(&mut grace).patties[0].velocity = Vec2::ZERO;
    grace.step(FRAME, &[InputEvent::RemotePlayerCleared(PlayerId(1))]);
    assert!(!rules(&mut grace).is_holding(1));
    assert_eq!(rules(&mut grace).tongs[1].jaws, Jaws::Open);
}

#[test]
fn arena_fresh_grip_press_after_stick_release_in_same_frame_throws_then_closes_next_frame() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId(1), action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let mut harness = in_a_match(&[1]);
    let pos = rules(&mut harness).tongs[1].position;
    rules(&mut harness).patties[0].state = PattyState::Loose;
    rules(&mut harness).patties[0].position = pos + Vec2::Y * crate::constants::GRIP_REACH;
    rules(&mut harness).patties[0].velocity = Vec2::ZERO;
    harness.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    assert!(rules(&mut harness).is_holding(1));

    harness.step(FRAME, &[aim(0, 0.0, 0.0), aim(REMOTE_ACTION_1, 0.0, 0.0)]);
    assert!(!rules(&mut harness).is_holding(1), "fresh Grip must not suppress stick release throw");
    assert_eq!(rules(&mut harness).tongs[1].jaws, Jaws::Open);
    assert!(rules(&mut harness).patties[0].velocity.y > 0.0);
    assert!(rules(&mut harness).patties[0].velocity.x.abs() < 1.0);

    harness.step(FRAME, &[]);
    assert!(
        matches!(rules(&mut harness).tongs[1].jaws, Jaws::Snapping { .. } | Jaws::Shut | Jaws::Holding),
        "held Grip closes on next frame, got {:?}",
        rules(&mut harness).tongs[1].jaws
    );
}

#[test]
fn arena_grip_press_before_stick_release_in_same_frame_keeps_carrying() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId(1), action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let mut harness = in_a_match(&[1]);
    let pos = rules(&mut harness).tongs[1].position;
    rules(&mut harness).patties[0].state = PattyState::Loose;
    rules(&mut harness).patties[0].position = pos + Vec2::Y * crate::constants::GRIP_REACH;
    rules(&mut harness).patties[0].velocity = Vec2::ZERO;
    harness.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    assert!(rules(&mut harness).is_holding(1));

    // Grip pressed before lifting the aim stick in one frame must keep holding the patty.
    harness.step(FRAME, &[
        aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 0.0, 1.0),
        aim(REMOTE_ACTION_1, 0.0, 0.0),
    ]);
    assert!(rules(&mut harness).is_holding(1), "Grip-then-lift handoff must not throw");
    assert_eq!(rules(&mut harness).tongs[1].jaws, Jaws::Holding);
}

#[test]
fn arena_hold_release_order_when_both_held_and_local_toggle_deferred_press() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId(1), action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let mut both = in_a_match(&[1]);
    let pos = rules(&mut both).tongs[1].position;
    rules(&mut both).patties[0].state = PattyState::Loose;
    rules(&mut both).patties[0].position = pos + Vec2::Y * crate::constants::GRIP_REACH;
    rules(&mut both).patties[0].velocity = Vec2::ZERO;
    both.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 0.0, 1.0)]);
    assert!(rules(&mut both).is_holding(1));
    both.step(FRAME, &[
        aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
        aim(0, 0.0, 0.0),
        aim(REMOTE_ACTION_1, 0.0, 0.0),
    ]);
    assert!(!rules(&mut both).is_holding(1), "Grip released before stick lift must throw");
    both.step(FRAME, &[]);
    assert!(matches!(rules(&mut both).tongs[1].jaws, Jaws::Snapping { .. } | Jaws::Shut | Jaws::Holding));

    // Local P1 Toggle mode: [stick up, Space down, Space up] throws then toggles shut next frame.
    let mut toggled = in_a_match(&[]);
    toggled.use_phone(engine_core::test_support::PhoneScreen::Landscape);
    toggled.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    let aim_bounds = toggled.stick_bounds(true).expect("aim stick");
    let center = aim_bounds.center();
    let travel = aim_bounds.width.min(aim_bounds.height) * (0.35 - 0.145);
    let pos = rules(&mut toggled).tongs[0].position;
    rules(&mut toggled).patties[0].state = PattyState::Loose;
    rules(&mut toggled).patties[0].position = pos + Vec2::Y * crate::constants::GRIP_REACH;
    rules(&mut toggled).patties[0].velocity = Vec2::ZERO;
    toggled.finger(1, TouchPhase::Started, center);
    toggled.finger(1, TouchPhase::Moved, center - Vec2::Y * travel);
    toggled.step(FRAME, &[]);
    assert!(rules(&mut toggled).is_holding(0));
    toggled.step(FRAME, &[
        InputEvent::Touch(TouchEvent { id: 1, phase: TouchPhase::Ended, position: center - Vec2::Y * travel }),
        InputEvent::KeyPressed(KeyCode::Space),
        InputEvent::KeyReleased(KeyCode::Space),
    ]);
    assert!(!rules(&mut toggled).is_holding(0));
    assert_eq!(rules(&mut toggled).tongs[0].jaws, Jaws::Open);
    toggled.step(FRAME, &[]);
    assert!(matches!(rules(&mut toggled).tongs[0].jaws, Jaws::Snapping { .. } | Jaws::Shut | Jaws::Holding));
}

#[test]
fn arena_single_frame_flick_throws_before_held_next_gesture_and_keeps_deferred_grip_press() {
    let aim = |player, action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };

    // Single-frame +Y flick followed by a held +X engagement on frame 2 still throws along +Y first.
    for toggle in [false, true] {
        let mut harness = if toggle { in_a_match(&[]) } else { in_a_match(&[1]) };
        let seat = if toggle { 0 } else { 1 };
        let player = PlayerId(seat as u8);
        if toggle {
            harness.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
        }
        let pos = rules(&mut harness).tongs[seat].position;
        rules(&mut harness).patties[0].state = PattyState::Loose;
        rules(&mut harness).patties[0].position = pos + Vec2::Y * crate::constants::GRIP_REACH;
        rules(&mut harness).patties[0].velocity = Vec2::ZERO;
        for other in 0..4 {
            if other != seat {
                rules(&mut harness).tongs[other].position = Vec2::new(-250.0, 60.0 * other as f32);
            }
        }
        harness.step(FRAME, &[aim(player, REMOTE_ACTION_AIM_HOLD, 0.0, 1.0), aim(player, 0, 0.0, 0.0)]);
        assert!(rules(&mut harness).is_holding(seat), "toggle={toggle}: flick catches on frame 1");

        harness.step(FRAME, &[aim(player, REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
        assert!(!rules(&mut harness).is_holding(seat), "toggle={toggle}: frame 2 must throw first");
        assert_eq!(rules(&mut harness).tongs[seat].jaws, Jaws::Open);
        let velocity = rules(&mut harness).patties[0].velocity;
        assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "toggle={toggle}: threw {velocity:?}");

        harness.step(FRAME, &[]);
        assert!(
            matches!(rules(&mut harness).tongs[seat].jaws, Jaws::Snapping { .. } | Jaws::Shut | Jaws::Holding),
            "toggle={toggle}: held +X gesture closes on frame 3"
        );
        assert!(rules(&mut harness).tongs[seat].aim.x > 0.99);
    }

    // Fresh Grip (held and tapped) on the deferred-throw frame in Hold and local Toggle modes.
    for toggle in [false, true] {
        for hold_grip in [true, false] {
            let mut harness = if toggle { in_a_match(&[]) } else { in_a_match(&[1]) };
            let seat = if toggle { 0 } else { 1 };
            let player = PlayerId(seat as u8);
            if toggle {
                harness.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
            }
            let pos = rules(&mut harness).tongs[seat].position;
            rules(&mut harness).patties[0].state = PattyState::Loose;
            rules(&mut harness).patties[0].position = pos + Vec2::Y * crate::constants::GRIP_REACH;
            rules(&mut harness).patties[0].velocity = Vec2::ZERO;
            for other in 0..4 {
                if other != seat {
                    rules(&mut harness).tongs[other].position = Vec2::new(-250.0, 60.0 * other as f32);
                }
            }
            harness.step(FRAME, &[aim(player, REMOTE_ACTION_AIM_HOLD, 0.0, 1.0), aim(player, 0, 0.0, 0.0)]);
            assert!(rules(&mut harness).is_holding(seat));

            if hold_grip {
                harness.step(FRAME, &[aim(player, REMOTE_ACTION_1, 0.0, 0.0)]);
            } else {
                harness.step(FRAME, &[aim(player, REMOTE_ACTION_1, 0.0, 0.0), aim(player, 0, 0.0, 0.0)]);
            }
            assert!(!rules(&mut harness).is_holding(seat));
            assert_eq!(rules(&mut harness).tongs[seat].jaws, Jaws::Open);

            harness.step(FRAME, &[]);
            let closed = matches!(
                rules(&mut harness).tongs[seat].jaws,
                Jaws::Snapping { .. } | Jaws::Shut | Jaws::Holding
            );
            assert_eq!(
                closed,
                toggle || hold_grip,
                "toggle={toggle} hold_grip={hold_grip}: unexpected jaws {:?}",
                rules(&mut harness).tongs[seat].jaws
            );
        }
    }
}

#[test]
fn arena_overlapping_grip_and_stick_handoffs_keep_possession_until_both_release() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId(1), action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };

    // Order 1: start with both Grip and stick (+Y); [stick up, stick down (+X), Grip up].
    let mut order_one = in_a_match(&[1]);
    let pos = rules(&mut order_one).tongs[1].position;
    rules(&mut order_one).patties[0].state = PattyState::Loose;
    rules(&mut order_one).patties[0].position = pos + Vec2::Y * crate::constants::GRIP_REACH;
    rules(&mut order_one).patties[0].velocity = Vec2::ZERO;
    order_one.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 0.0, 1.0)]);
    assert!(rules(&mut order_one).is_holding(1));
    order_one.step(FRAME, &[
        aim(REMOTE_ACTION_1, 0.0, 0.0),
        aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 1.0, 0.0),
        aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0),
    ]);
    assert!(rules(&mut order_one).is_holding(1), "overlapping handoff must not throw in Arena");
    assert!(rules(&mut order_one).tongs[1].aim.x > 0.99);
    order_one.step(FRAME, &[aim(0, 0.0, 0.0)]);
    assert!(!rules(&mut order_one).is_holding(1));

    // Order 2: start with stick only (+Y); [Grip down, stick up, stick down (+X), Grip up].
    let mut order_two = in_a_match(&[1]);
    let pos = rules(&mut order_two).tongs[1].position;
    rules(&mut order_two).patties[0].state = PattyState::Loose;
    rules(&mut order_two).patties[0].position = pos + Vec2::Y * crate::constants::GRIP_REACH;
    rules(&mut order_two).patties[0].velocity = Vec2::ZERO;
    order_two.step(FRAME, &[aim(REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    assert!(rules(&mut order_two).is_holding(1));
    order_two.step(FRAME, &[
        aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 0.0, 1.0),
        aim(REMOTE_ACTION_1, 0.0, 0.0),
        aim(REMOTE_ACTION_AIM_HOLD | REMOTE_ACTION_1, 1.0, 0.0),
        aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0),
    ]);
    assert!(rules(&mut order_two).is_holding(1), "stick-only overlapping handoff must not throw in Arena");
    assert!(rules(&mut order_two).tongs[1].aim.x > 0.99);
    order_two.step(FRAME, &[aim(0, 0.0, 0.0)]);
    assert!(!rules(&mut order_two).is_holding(1));
}

#[test]
fn arena_grip_release_to_stick_engage_in_one_frame_throws_first_then_reengages() {
    let aim = |action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player: PlayerId(1), action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let mut harness = in_a_match(&[1]);
    let pos = rules(&mut harness).tongs[1].position;
    rules(&mut harness).patties[0].state = PattyState::Loose;
    rules(&mut harness).patties[0].position = pos + Vec2::Y * crate::constants::GRIP_REACH;
    rules(&mut harness).patties[0].velocity = Vec2::ZERO;
    harness.step(FRAME, &[aim(REMOTE_ACTION_1, 0.0, 1.0)]);
    assert!(rules(&mut harness).is_holding(1));

    harness.step(FRAME, &[
        aim(0, 0.0, 0.0),
        aim(REMOTE_ACTION_AIM_HOLD, 1.0, 0.0),
    ]);
    assert!(!rules(&mut harness).is_holding(1), "broken Grip-to-stick hold must throw in Arena");
    assert_eq!(rules(&mut harness).tongs[1].jaws, Jaws::Open);
    let velocity = rules(&mut harness).patties[0].velocity;
    assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "must throw along carry aim, got {velocity:?}");

    harness.step(FRAME, &[]);
    assert!(
        matches!(rules(&mut harness).tongs[1].jaws, Jaws::Snapping { .. } | Jaws::Shut | Jaws::Holding),
        "new stick hold engages on the following frame in Arena"
    );
    assert!(rules(&mut harness).tongs[1].aim.x > 0.99);
}

#[test]
fn arena_grip_to_stick_and_space_bridged_handoffs_throw_along_final_gesture_aim() {
    let aim = |player, action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };

    let mut grip_to_stick = in_a_match(&[1]);
    let pos = rules(&mut grip_to_stick).tongs[1].position;
    rules(&mut grip_to_stick).patties[0].state = PattyState::Loose;
    rules(&mut grip_to_stick).patties[0].position = pos + Vec2::X * crate::constants::GRIP_REACH;
    rules(&mut grip_to_stick).patties[0].velocity = Vec2::ZERO;
    grip_to_stick.step(FRAME, &[aim(PlayerId(1), REMOTE_ACTION_1, 1.0, 0.0)]);
    assert!(rules(&mut grip_to_stick).is_holding(1));
    grip_to_stick.step(FRAME, &[
        aim(PlayerId(1), REMOTE_ACTION_1 | REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
        aim(PlayerId(1), REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
        aim(PlayerId(1), 0, 0.0, 0.0),
    ]);
    assert!(!rules(&mut grip_to_stick).is_holding(1));
    let velocity = rules(&mut grip_to_stick).patties[0].velocity;
    assert!(velocity.y > 0.0 && velocity.x.abs() < 1.0, "expected +Y throw in Arena, got {velocity:?}");

    let mut space_bridged = in_a_match(&[]);
    let pos = rules(&mut space_bridged).tongs[0].position;
    rules(&mut space_bridged).patties[0].state = PattyState::Loose;
    rules(&mut space_bridged).patties[0].position = pos + Vec2::Y * crate::constants::GRIP_REACH;
    rules(&mut space_bridged).patties[0].velocity = Vec2::ZERO;
    for other in 1..4 {
        rules(&mut space_bridged).tongs[other].position = Vec2::new(-250.0, 60.0 * other as f32);
    }
    space_bridged.step(FRAME, &[aim(PlayerId::P1, REMOTE_ACTION_AIM_HOLD, 0.0, 1.0)]);
    assert!(rules(&mut space_bridged).is_holding(0));
    space_bridged.step(FRAME, &[
        InputEvent::KeyPressed(KeyCode::Space),
        aim(PlayerId::P1, 0, 0.0, 0.0),
        aim(PlayerId::P1, REMOTE_ACTION_AIM_HOLD, 1.0, 0.0),
        InputEvent::KeyReleased(KeyCode::Space),
        aim(PlayerId::P1, 0, 0.0, 0.0),
    ]);
    assert!(!rules(&mut space_bridged).is_holding(0));
    let velocity = rules(&mut space_bridged).patties[0].velocity;
    assert!(velocity.x > 0.0 && velocity.y.abs() < 1.0, "expected +X throw in Arena, got {velocity:?}");
}

#[test]
fn arena_toggle_grip_throw_ignores_later_stick_and_hold_grip_boundary_throws_then_reengages() {
    let aim = |player, action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };

    // Toggle-mode local P1 carrying aimed +X with Grip throws +X even when stick deflects +Y after Grip.
    let mut toggle = in_a_match(&[]);
    toggle.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    let pos = rules(&mut toggle).tongs[0].position;
    rules(&mut toggle).patties[0].state = PattyState::Loose;
    rules(&mut toggle).patties[0].position = pos + Vec2::X * crate::constants::GRIP_REACH;
    rules(&mut toggle).patties[0].velocity = Vec2::ZERO;
    for other in 1..4 {
        rules(&mut toggle).tongs[other].position = Vec2::new(-250.0, 60.0 * other as f32);
    }
    toggle.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space)]);
    toggle.step(FRAME, &[InputEvent::KeyReleased(KeyCode::Space)]);
    assert!(rules(&mut toggle).is_holding(0));
    toggle.step(FRAME, &[
        InputEvent::KeyPressed(KeyCode::Space),
        aim(PlayerId::P1, REMOTE_ACTION_AIM_HOLD, 0.0, 1.0),
    ]);
    assert!(!rules(&mut toggle).is_holding(0));
    assert_eq!(rules(&mut toggle).tongs[0].jaws, Jaws::Open);
    let velocity = rules(&mut toggle).patties[0].velocity;
    assert!(velocity.x > 0.0 && velocity.y.abs() < 1.0, "expected +X throw in Arena, got {velocity:?}");
    toggle.step(FRAME, &[]);
    assert!(
        matches!(rules(&mut toggle).tongs[0].jaws, Jaws::Snapping { .. } | Jaws::Shut | Jaws::Holding),
        "deferred stick engagement closes on the following step"
    );
    assert!(rules(&mut toggle).tongs[0].aim.y > 0.99);

    // Hold-mode remote guest carrying with Grip receives [neutral, Grip] in one frame.
    let mut hold_boundary = in_a_match(&[1]);
    let pos = rules(&mut hold_boundary).tongs[1].position;
    rules(&mut hold_boundary).patties[0].state = PattyState::Loose;
    rules(&mut hold_boundary).patties[0].position = pos + Vec2::X * crate::constants::GRIP_REACH;
    rules(&mut hold_boundary).patties[0].velocity = Vec2::ZERO;
    hold_boundary.step(FRAME, &[aim(PlayerId(1), REMOTE_ACTION_1, 1.0, 0.0)]);
    assert!(rules(&mut hold_boundary).is_holding(1));
    hold_boundary.step(FRAME, &[
        aim(PlayerId(1), 0, 0.0, 0.0),
        aim(PlayerId(1), REMOTE_ACTION_1, 1.0, 0.0),
    ]);
    assert!(!rules(&mut hold_boundary).is_holding(1));
    assert_eq!(rules(&mut hold_boundary).tongs[1].jaws, Jaws::Open);
    hold_boundary.step(FRAME, &[]);
    assert!(
        matches!(rules(&mut hold_boundary).tongs[1].jaws, Jaws::Snapping { .. } | Jaws::Shut | Jaws::Holding),
        "re-pressed Grip re-engages next step in Arena"
    );
}

#[test]
fn arena_toggle_grip_beats_stick_lift_gamepad_aim_and_disconnect_handoff() {
    let aim = |player, action_mask, aim_x, aim_y| InputEvent::RemotePlayerAxesUpdated {
        player, action_mask, move_x: 0.0, move_y: 0.0, aim_x, aim_y,
    };
    let setup = |toggled: bool| {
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
    };

    // Toggle stick-closed carry aimed +X: Grip press before stick reversal/lift throws +X.
    let mut grip_first = setup(true);
    grip_first.step(FRAME, &[aim(PlayerId::P1, REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    assert!(rules(&mut grip_first).is_holding(0));
    grip_first.step(FRAME, &[InputEvent::KeyPressed(KeyCode::Space), aim(PlayerId::P1, REMOTE_ACTION_AIM_HOLD, 0.0, 1.0), aim(PlayerId::P1, 0, 0.0, 0.0)]);
    assert!(rules(&mut grip_first).patties[0].velocity.x > 0.0 && rules(&mut grip_first).patties[0].velocity.y.abs() < 1.0);

    // Toggle default gamepad carry aimed +X: A press before RightStickY +Y throws +X.
    let mut pad_throw = setup(true);
    pad_throw.step(FRAME, &[InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickX, 1.0), InputEvent::GamepadButtonPressed(0, GamepadButton::A)]);
    pad_throw.step(FRAME, &[InputEvent::GamepadButtonReleased(0, GamepadButton::A)]);
    pad_throw.step(FRAME, &[InputEvent::GamepadButtonPressed(0, GamepadButton::A), InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickX, 0.0), InputEvent::GamepadAxisUpdated(0, GamepadAxis::RightStickY, 1.0)]);
    assert!(rules(&mut pad_throw).patties[0].velocity.x > 0.0 && rules(&mut pad_throw).patties[0].velocity.y.abs() < 1.0);

    // Hold mode: [stick lift, Space press, GamepadDisconnected(0)] preserves possession.
    let mut disconnect = setup(false);
    disconnect.step(FRAME, &[InputEvent::GamepadButtonPressed(0, GamepadButton::A), aim(PlayerId::P1, REMOTE_ACTION_AIM_HOLD, 1.0, 0.0)]);
    disconnect.step(FRAME, &[aim(PlayerId::P1, 0, 0.0, 0.0), InputEvent::KeyPressed(KeyCode::Space), InputEvent::GamepadDisconnected(0)]);
    assert!(rules(&mut disconnect).is_holding(0));
}
