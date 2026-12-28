//! The arena through the engine's real frame: the room, the hand-overs, and the way in and out.

use engine_core::prelude::*;
use engine_core::test_support::{GameHarness, InputEvent};

use super::sim::*;
use crate::menu::{title_index, TitleItem};
use crate::types::*;

pub(super) const FRAME: f32 = 1.0 / 60.0;

fn guests(seats: &[u8]) -> InputEvent {
    InputEvent::RemoteSeatsChanged { seat_mask: seats.iter().map(|seat| 1 << seat).sum() }
}

fn steer(seat: u8, direction: Vec2) -> InputEvent {
    InputEvent::RemotePlayerUpdated { player: PlayerId(seat), action_mask: 0, move_x: direction.x, move_y: direction.y }
}

/// The free-for-all's lobby, with a guest in each of `seats`.
fn lobby(seats: &[u8]) -> GameHarness<PongGame> {
    lobby_for(Format::FreeForAll, seats)
}

fn lobby_for(format: Format, seats: &[u8]) -> GameHarness<PongGame> {
    let config = crate::game_config(&format!("{}/assets", env!("CARGO_MANIFEST_DIR")));
    let mut harness = GameHarness::new(PongGame::default(), config);
    harness.step(FRAME, &[]);
    harness.game_mut().state = GameState::TitleScreen { selection: title_index(TitleItem::Arena) };
    harness.tap(KeyCode::Enter);
    assert_eq!(harness.game().state, GameState::FormatSelect { selection: 0 });
    if format == Format::Teams {
        harness.tap(KeyCode::ArrowDown);
    }
    harness.tap(KeyCode::Enter);
    assert!(matches!(harness.game().state, GameState::ChaosSelect { .. }));
    assert_eq!(harness.game().settings.format, format);
    harness.step(FRAME, &[guests(seats)]);
    harness
}

pub(super) fn in_a_match(seats: &[u8]) -> GameHarness<PongGame> {
    let mut harness = lobby(seats);
    harness.tap(KeyCode::Enter);
    assert_eq!(harness.game().state, GameState::Arena);
    harness
}

pub(super) fn rules(harness: &mut GameHarness<PongGame>) -> &mut Arena {
    &mut harness.game_mut().arena.playing.as_mut().expect("a match is on").rules
}

fn positions(harness: &mut GameHarness<PongGame>) -> [Vec2; SEAT_COUNT] {
    rules(harness).tongs.map(|tong| tong.position)
}

#[test]
fn every_seat_of_a_full_room_moves_its_own_tong_and_no_other() {
    let mut harness = in_a_match(&[1, 2, 3]);
    for seat in 0..SEAT_COUNT {
        for direction in [Vec2::Y, Vec2::X] {
            let before = positions(&mut harness);
            let key = if direction == Vec2::Y { KeyCode::KeyW } else { KeyCode::KeyD };
            harness.step(FRAME, &[if seat == 0 { InputEvent::KeyPressed(key) } else { steer(seat as u8, direction) }]);
            harness.steps(5, FRAME);
            harness.step(FRAME, &[if seat == 0 { InputEvent::KeyReleased(key) } else { steer(seat as u8, Vec2::ZERO) }]);
            let after = positions(&mut harness);
            for other in 0..SEAT_COUNT {
                let moved = (after[other] - before[other]).dot(direction);
                assert_eq!(moved > 0.0, other == seat, "seat {seat} moved {other}: {before:?} to {after:?}");
            }
        }
    }
}

/// Hand `seat` the patty in the middle, with everyone else out of its way.
pub(super) fn hand_patty(harness: &mut GameHarness<PongGame>, seat: usize) {
    let rules = rules(harness);
    for (other, tong) in rules.tongs.iter_mut().enumerate() {
        tong.position = if other == seat { Vec2::ZERO } else { Vec2::new(-200.0, 60.0 * other as f32 - 200.0) };
    }
    rules.tongs[seat].jaws = Jaws::Holding;
    rules.patties[0].state = PattyState::Held { seat };
}

#[test]
fn a_phone_grips_aims_and_throws() {
    let mut harness = in_a_match(&[1]);
    hand_patty(&mut harness, 1);
    let press = |mask| InputEvent::RemotePlayerUpdated { player: PlayerId(1), action_mask: mask, move_x: 0.0, move_y: 0.0 };
    let [_, _, _, aim_up] = REMOTE_ACTION_CUSTOM;
    harness.step(FRAME, &[press(REMOTE_ACTION_1 | aim_up)]);
    harness.steps(3, FRAME);
    assert!(rules(&mut harness).is_holding(1));
    harness.step(FRAME, &[press(0)]);
    let velocity = rules(&mut harness).patties[0].velocity;
    assert!(velocity.y > 0.0 && velocity.x.abs() < 0.01, "{velocity:?}");
}

#[test]
fn with_toggled_jaws_one_press_grips_until_the_next() {
    let mut harness = in_a_match(&[]);
    harness.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    harness.tap(KeyCode::Space);
    harness.steps(30, FRAME);
    assert_eq!(rules(&mut harness).tongs[0].jaws, Jaws::Shut);
    harness.tap(KeyCode::Space);
    assert_eq!(rules(&mut harness).tongs[0].jaws, Jaws::Open);
}

#[test]
fn the_computer_takes_a_leavers_tong_with_its_points_and_hands_it_back() {
    let mut harness = in_a_match(&[1, 2, 3]);
    rules(&mut harness).tongs[2].points = 3;
    let is_person = |harness: &GameHarness<PongGame>| harness.game().arena.seats.is_present(PlayerId(2));
    harness.step(FRAME, &[InputEvent::RemotePlayerCleared(PlayerId(2)), guests(&[1, 3])]);
    assert!(is_person(&harness), "a blink is not leaving");
    harness.steps((PARTY_SEAT_GRACE_SECONDS / FRAME) as usize + 2, FRAME);
    assert!(!is_person(&harness));
    assert!(harness.draws_text("CPU"));

    harness.step(FRAME, &[guests(&[1, 2, 3])]);
    assert!(is_person(&harness));
    assert!(rules(&mut harness).tongs[2].points >= 3, "the points stay with the tong");
}

#[test]
fn a_room_of_one_plays_three_computers_to_a_winner() {
    let mut harness = in_a_match(&[]);
    assert_eq!(harness.game().arena.seats.count(), 1);
    for _ in 0..60 * 400 {
        harness.step(FRAME, &[]);
        if rules(&mut harness).winners.is_some() {
            break;
        }
    }
    assert!(rules(&mut harness).winners.is_some(), "a host who does nothing still sees an end");
}

#[test]
fn only_the_hosts_machine_starts_restarts_and_leaves() {
    let mut harness = lobby(&[1]);
    harness.tap_remote(PlayerId::P2, REMOTE_ACTION_1);
    assert!(matches!(harness.game().state, GameState::ChaosSelect { .. }), "a guest cannot start a filling room");
    harness.tap_remote(PlayerId::P2, REMOTE_ACTION_CANCEL);
    assert!(matches!(harness.game().state, GameState::ChaosSelect { .. }), "nor leave it");
    harness.tap(KeyCode::Enter);
    assert_eq!(harness.game().state, GameState::Arena);

    rules(&mut harness).winners = Some(vec![1]);
    harness.steps(70, FRAME);
    assert!(harness.draws_text("P2 WINS!"));
    harness.tap_remote(PlayerId::P2, REMOTE_ACTION_1);
    assert!(rules(&mut harness).winners.is_some());
    harness.tap(KeyCode::Enter);
    assert!(rules(&mut harness).winners.is_none(), "a fresh match");
    rules(&mut harness).winners = Some(vec![0]);
    harness.steps(70, FRAME);
    harness.tap(KeyCode::Escape);
    assert_eq!(harness.game().state, GameState::TitleScreen { selection: 0 });
}

#[test]
fn leaving_the_arena_leaves_nothing_of_it_behind() {
    let mut harness = lobby(&[]);
    let before = harness.world().entities().len();
    harness.tap(KeyCode::Enter);
    assert!(harness.world().entities().len() > before);
    harness.tap(KeyCode::Escape);
    harness.context(|game, ctx| game.reset_to_title(ctx.world));
    harness.step(FRAME, &[]);
    assert_eq!(harness.world().entities().len(), before);
    assert!(harness.game().arena.playing.is_none());
}

#[test]
fn an_arena_match_unlocks_nothing() {
    let mut harness = in_a_match(&[1, 2, 3]);
    rules(&mut harness).tongs[0].points = ARENA_POINTS;
    harness.step(FRAME, &[]);
    assert_eq!(rules(&mut harness).winners, Some(vec![0]));
    harness.steps(5, FRAME);
    let unlocked = harness.context(|_, ctx| ctx.achievements.unlocked_count());
    assert_eq!(unlocked, 0);
}

/// The part of a grill that scores is the grate that is drawn, on each side that has one.
#[test]
fn the_grills_stand_where_the_rules_have_them() {
    for (format, sides) in [(Format::FreeForAll, [true; 4]), (Format::Teams, [true, true, false, false])] {
        let mut harness = lobby_for(format, &[]);
        harness.tap(KeyCode::Enter);
        let grills = harness.game().arena.playing.as_ref().expect("a match is on").cast.grills;
        assert_eq!(grills.map(|grill| grill.is_some()), sides);
        for (side, grill) in grills.into_iter().enumerate() {
            let Some(grill) = grill else { continue };
            let position = harness.world().get::<Transform2D>(grill).expect("it stands").position;
            assert!(position.dot(along(side)).abs() < 0.01);
            let distance = position.dot(OUTWARD[side]);
            assert!(distance - 48.0 <= GRATE_DISTANCE && distance + 48.0 <= crate::constants::WIN_H / 2.0 + 0.01, "{distance}");
        }
    }
}

#[test]
fn a_team_match_names_the_team_that_won() {
    let mut harness = lobby_for(Format::Teams, &[1, 2, 3]);
    harness.tap(KeyCode::Enter);
    assert!(harness.draws_text("Get the patty onto your team's grill!"));
    for seat in [1, 3] {
        rules(&mut harness).tongs[seat].points = ARENA_POINTS;
    }
    harness.step(FRAME, &[]);
    harness.steps(2, FRAME);
    assert!(harness.draws_text("TEAM 2 WINS!"));
}

#[test]
fn backing_out_goes_one_screen_at_a_time_and_remembers_the_format() {
    let mut harness = lobby_for(Format::Teams, &[]);
    harness.tap(KeyCode::KeyJ);
    assert_eq!(harness.game().arena.seats.count(), 2, "a partner at this keyboard");
    harness.tap(KeyCode::Escape);
    assert_eq!(harness.game().state, GameState::FormatSelect { selection: 1 });
    assert_eq!(harness.game().arena.seats.count(), 2, "who stays while the host changes the format");
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::Enter);
    assert_eq!(harness.game().state, GameState::FormatSelect { selection: 1 }, "still on teams");
    harness.tap(KeyCode::Enter);
    assert_eq!(harness.game().arena.seats.count(), 1, "leaving for the title let the partner go");
    harness.tap(KeyCode::Escape);
    harness.tap_remote(PlayerId::P2, REMOTE_ACTION_1);
    assert_eq!(harness.game().state, GameState::FormatSelect { selection: 1 }, "the host chooses");
    harness.tap(KeyCode::Escape);
    assert_eq!(harness.game().state, GameState::TitleScreen { selection: title_index(TitleItem::Arena) });
}

#[test]
fn a_phone_that_comes_back_to_a_finished_match_is_told_how_it_ended() {
    let role = |format, winners: Option<&[usize]>| {
        let mut harness = lobby_for(format, &[2]);
        harness.tap(KeyCode::Enter);
        if winners.is_some() {
            rules(&mut harness).winners = winners.map(<[usize]>::to_vec);
            harness.step(FRAME, &[]);
        }
        let playing = harness.game().arena.playing.as_ref().expect("a match is on");
        format!("{:?}", super::arrival_cue(&SeatIdentities::default(), PlayerId(2), playing))
    };
    assert!(role(Format::FreeForAll, None).contains(super::TONG_NAMES[2]));
    assert!(role(Format::FreeForAll, Some(&[2])).contains("You win!"));
    assert!(role(Format::FreeForAll, Some(&[0])).contains("P1 wins"));
    assert!(role(Format::Teams, None).contains("Top Tong, Team 1"));
    assert!(role(Format::Teams, Some(&[0, 2])).contains("Your team wins"));
    assert!(role(Format::Teams, Some(&[1, 3])).contains("Team 2 wins"));
}

#[test]
fn a_guests_win_stays_theirs_after_they_leave() {
    let mut harness = in_a_match(&[1, 2, 3]);
    rules(&mut harness).tongs[1].points = ARENA_POINTS;
    harness.step(FRAME, &[]);
    harness.step(FRAME, &[InputEvent::RemoteSeatsChanged { seat_mask: 0 }]);
    harness.steps((PARTY_SEAT_GRACE_SECONDS / FRAME) as usize + 5, FRAME);
    assert!(harness.draws_text("P2 WINS!"));
}

/// The sheets a tong and what he wears are from.
fn worn(harness: &GameHarness<PongGame>, seat: usize) -> Vec<String> {
    let game = harness.game();
    let tong = game.arena.playing.as_ref().expect("a match is on").cast.tongs[seat];
    let bare = harness.world().get::<Sprite>(tong).expect("a tong is drawn").texture_handle;
    let gear = harness.world().get::<WornSprite>(tong).map(|worn| worn.texture_handle);
    std::iter::once(bare).chain(gear).map(|texture| game.sheets.grips.path_of(texture).to_owned()).collect()
}

#[test]
fn guests_play_in_their_own_tongs_and_everyone_else_in_the_plain_one_of_their_side() {
    let mut harness = lobby(&[2]);
    harness.context(|_, ctx| {
        let look = r#"{"base":"ice","accessory":"berry"}"#;
        assert!(ctx.identities.set_guest(PlayerId(2), engine_core::players::PlayerIdentity::from_text("em", "lemon", look)));
    });
    harness.tap(KeyCode::Enter);
    harness.steps(3, FRAME);
    assert_eq!(worn(&harness, 0), [crate::constants::TONG_LEFT.path]);
    assert_eq!(worn(&harness, 1), [crate::constants::TONG_RIGHT.path]);
    let dressed = worn(&harness, 2);
    assert_eq!((dressed.len(), dressed[0].as_str()), (2, crate::constants::TONG_RIGHT.path), "not the plain tong of that seat");
    assert!(dressed[1].contains("berry"), "{dressed:?}");
    assert_eq!(worn(&harness, 3), [crate::constants::TONG_RIGHT.path]);
    assert!(harness.draws_text("EM") && harness.draws_text("P2"));

    rules(&mut harness).winners = Some(vec![2]);
    harness.steps(70, FRAME);
    assert!(harness.draws_text("EM WINS!"));
    harness.tap(KeyCode::Escape);
    harness.steps(3, FRAME);
    assert_eq!(harness.game().sheets.grips.held(), [crate::constants::TONG_LEFT.path], "the arena's outfits are let go with it");
}

#[test]
fn whoever_takes_the_winners_seat_does_not_take_the_winners_tong() {
    let mut harness = lobby(&[2]);
    let who = engine_core::players::PlayerIdentity::from_text;
    harness.context(|_, ctx| ctx.identities.set_guest(PlayerId(2), who("em", "lemon", r#"{"base":"ice","accessory":"berry"}"#)));
    harness.tap(KeyCode::Enter);
    rules(&mut harness).winners = Some(vec![2]);
    harness.steps(2, FRAME);
    let winner = worn(&harness, 2);
    harness.context(|_, ctx| ctx.identities.set_guest(PlayerId(2), who("jo", "sky", r#"{"base":"candy","accessory":"bell"}"#)));
    harness.steps(3, FRAME);
    assert_eq!(worn(&harness, 2), winner);
    assert!(harness.draws_text("EM") && !harness.draws_text("JO"));
}

/// The teams' lobby says who plays with whom by the letters on their badges.
#[test]
fn the_team_lobby_names_the_partners() {
    let mut harness = lobby_for(Format::Teams, &[2]);
    harness.context(|_, ctx| ctx.identities.set_guest(PlayerId(2), engine_core::players::PlayerIdentity::from_text("em", "", "")));
    harness.step(FRAME, &[]);
    assert!(harness.draws_text("P1 + EM play P2 + P4. The CPU plays every empty seat."));
}

/// A party's players wear what they chose, so its pause menu has a row for them too.
#[test]
fn a_pause_offers_the_profile() {
    let mut harness = in_a_match(&[1]);
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::ArrowDown);
    harness.tap(KeyCode::Enter);
    assert!(harness.game().wardrobe.as_ref().expect("the outfits load").is_open());
}

#[cfg(feature = "editor")]
type InEditor = GameHarness<editor_integration::EditorGame<PongGame>>;

/// The game in the real editor, not yet playing. Each test names its own preferences file.
#[cfg(feature = "editor")]
fn in_the_editor(test: &str) -> InEditor {
    let config = crate::game_config(&format!("{}/assets", env!("CARGO_MANIFEST_DIR")));
    let prefs = std::env::temp_dir().join(format!("insiculous_pong_editor_{test}_test.json"));
    let editor = editor_integration::EditorGame::new(PongGame::default()).with_prefs_path(prefs);
    let mut harness = GameHarness::new(editor, config);
    harness.step(FRAME, &[]);
    harness
}

/// Press Play and start a match of four: two at the keyboard, two on phones.
#[cfg(feature = "editor")]
fn play_a_match_of_four(harness: &mut InEditor) {
    harness.tap(KeyCode::F5);
    harness.steps(2, FRAME);
    for _ in 0..title_index(TitleItem::Arena) {
        harness.tap(KeyCode::ArrowDown);
    }
    harness.tap(KeyCode::Enter);
    harness.tap(KeyCode::Enter);
    harness.step(FRAME, &[guests(&[2, 3])]);
    harness.tap(KeyCode::KeyJ);
    assert_eq!(harness.game().inner().arena.seats.count(), 4, "the partner joined");
    harness.tap(KeyCode::Enter);
    assert_eq!(harness.game().inner().state, GameState::Arena);
}

#[cfg(feature = "editor")]
#[test]
fn stop_in_the_editor_puts_the_arena_away_and_the_next_play_starts_afresh() {
    let mut harness = in_the_editor("stop_arena");
    for cycle in 1..=2 {
        play_a_match_of_four(&mut harness);

        let modifiers = [KeyCode::ControlLeft, KeyCode::ShiftLeft];
        harness.step(FRAME, &modifiers.map(InputEvent::KeyPressed));
        harness.tap(KeyCode::KeyP);
        harness.step(FRAME, &modifiers.map(InputEvent::KeyReleased));
        harness.step(FRAME, &[]);
        assert_eq!(harness.game().inner().state, GameState::TitleScreen { selection: 0 }, "cycle {cycle}");
        assert!(harness.game().inner().arena.playing.is_none(), "cycle {cycle}: the match is gone");
    }
}

#[cfg(feature = "editor")]
#[test]
fn a_badge_stays_with_its_tong_when_the_editors_camera_pans_and_zooms() {
    use engine_core::test_support::DrawCommand;

    let labels = |harness: &InEditor| -> Vec<Vec2> {
        harness.ui_commands().iter().filter_map(|command| match command {
            DrawCommand::Text { data, .. } if data.text == "P2" => data.glyph_bounds().map(|bounds| bounds.center()),
            _ => None,
        }).collect()
    };
    // Every grill's label is drawn first; the badge behind the tong follows, and then its card.
    let badge = |harness: &InEditor| labels(harness)[1];
    let mut harness = in_the_editor("badge");
    harness.set_window_size(Vec2::new(1600.0, 1000.0));
    play_a_match_of_four(&mut harness);

    // Everyone stands still before the off, so only the editor's camera moves a badge here.
    let pointer = Vec2::new(800.0, 450.0);
    let drag = Vec2::new(60.0, -35.0);
    let before = badge(&harness);
    harness.step(FRAME, &[InputEvent::MouseMoved(pointer.x, pointer.y), InputEvent::MouseButtonPressed(MouseButton::Middle)]);
    let dragged = pointer + drag;
    harness.step(FRAME, &[InputEvent::MouseMoved(dragged.x, dragged.y)]);
    harness.step(FRAME, &[InputEvent::MouseButtonReleased(MouseButton::Middle)]);
    let panned = badge(&harness);
    assert!(panned.distance(before + drag) < 2.0, "the badge went from {before} to {panned}, not by {drag}");

    harness.step(FRAME, &[InputEvent::MouseWheelScrolled(1.0)]);
    // The zoom eases in, and is done long before the off.
    harness.steps(60, FRAME);
    let zoomed = badge(&harness);
    let expected = dragged + (panned - dragged) * 1.1;
    assert!(zoomed.distance(expected) < 2.0, "the badge went from {panned} to {zoomed}, not to {expected}");
}

#[test]
fn opening_profile_preserves_a_frozen_local_arena_carry() {
    let mut run = in_a_match(&[1]);
    run.use_phone(engine_core::test_support::PhoneScreen::Portrait);
    run.step(FRAME, &[]);
    let grip = run.control_for(GameAction::Action1);
    run.finger(7, TouchPhase::Started, grip);
    hand_patty(&mut run, 0);
    run.step(FRAME, &[]);
    assert!(rules(&mut run).is_holding(0));
    run.tap(KeyCode::Escape);
    run.tap(KeyCode::ArrowDown);
    run.tap(KeyCode::Enter);
    assert!(run.game().wardrobe.as_ref().unwrap().is_open());
    run.finger(7, TouchPhase::Cancelled, grip);
    run.step(FRAME, &[]);
    assert!(rules(&mut run).is_holding(0));
    run.tap(KeyCode::Escape);
    assert!(!run.game().wardrobe.as_ref().unwrap().is_open());
    assert!(rules(&mut run).is_holding(0));
}
