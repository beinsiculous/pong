//! The arena through the engine's real frame: the room, the hand-overs, and the way in and out.

use engine_core::prelude::*;
use engine_core::test_support::{GameHarness, InputEvent};

use super::sim::*;
use crate::menu::{title_index, TitleItem};
use crate::types::*;

const FRAME: f32 = 1.0 / 60.0;

fn guests(seats: &[u8]) -> InputEvent {
    InputEvent::RemoteSeatsChanged { seat_mask: seats.iter().map(|seat| 1 << seat).sum() }
}

fn steer(seat: u8, direction: Vec2) -> InputEvent {
    InputEvent::RemotePlayerUpdated { player: PlayerId(seat), action_mask: 0, move_x: direction.x, move_y: direction.y }
}

/// The lobby, with a guest in each of `seats`.
fn lobby(seats: &[u8]) -> GameHarness<PongGame> {
    let config = crate::game_config(&format!("{}/assets", env!("CARGO_MANIFEST_DIR")));
    let mut harness = GameHarness::new(PongGame::default(), config);
    harness.step(FRAME, &[]);
    harness.game_mut().state = GameState::TitleScreen { selection: title_index(TitleItem::Arena) };
    harness.tap(KeyCode::Enter);
    assert!(matches!(harness.game().state, GameState::ChaosSelect { .. }));
    harness.step(FRAME, &[guests(seats)]);
    harness
}

fn in_a_match(seats: &[u8]) -> GameHarness<PongGame> {
    let mut harness = lobby(seats);
    harness.tap(KeyCode::Enter);
    assert_eq!(harness.game().state, GameState::Arena);
    harness
}

fn rules(harness: &mut GameHarness<PongGame>) -> &mut Arena {
    &mut harness.game_mut().arena.playing.as_mut().expect("a match is on").rules
}

fn offsets(harness: &mut GameHarness<PongGame>) -> [f32; SEAT_COUNT] {
    rules(harness).bats.map(|bat| bat.offset)
}

#[test]
fn every_seat_of_a_full_room_slides_its_own_tong_and_no_other() {
    let mut harness = in_a_match(&[1, 2, 3]);
    for seat in 0..SEAT_COUNT as u8 {
        let before = offsets(&mut harness);
        let event = match seat {
            0 => InputEvent::KeyPressed(KeyCode::KeyW),
            _ => steer(seat, along(seat as usize)),
        };
        harness.step(FRAME, &[event]);
        harness.steps(5, FRAME);
        let release = if seat == 0 { InputEvent::KeyReleased(KeyCode::KeyW) } else { steer(seat, Vec2::ZERO) };
        harness.step(FRAME, &[release]);
        let after = offsets(&mut harness);
        for other in 0..SEAT_COUNT {
            assert_eq!(after[other] > before[other], other == seat as usize, "seat {seat} moved {other}: {before:?} to {after:?}");
        }
    }
}

#[test]
fn the_computer_takes_a_leavers_tong_with_its_lives_and_hands_it_back() {
    let mut harness = in_a_match(&[1, 2, 3]);
    rules(&mut harness).bats[2].lives = 3;
    let is_person = |harness: &GameHarness<PongGame>| harness.game().arena.seats.is_present(PlayerId(2));
    harness.step(FRAME, &[InputEvent::RemotePlayerCleared(PlayerId(2)), guests(&[1, 3])]);
    assert!(is_person(&harness), "a blink is not leaving");
    harness.steps((PARTY_SEAT_GRACE_SECONDS / FRAME) as usize + 2, FRAME);
    assert!(!is_person(&harness));
    assert!(harness.draws_text("CPU"));

    harness.step(FRAME, &[guests(&[1, 2, 3])]);
    assert!(is_person(&harness));
    assert!(rules(&mut harness).bats[2].lives <= 3, "the lives stay with the tong");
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
    assert!(harness.draws_text("PLAYER 2 WINS!"));
    harness.tap_remote(PlayerId::P2, REMOTE_ACTION_1);
    assert!(rules(&mut harness).winners.is_some());
    harness.tap(KeyCode::Enter);
    assert!(rules(&mut harness).winners.is_none(), "a fresh match");
    rules(&mut harness).winners = Some(vec![0, 3]);
    harness.steps(70, FRAME);
    assert!(harness.draws_text("SHARED WIN: P1 + P4"));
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
    for bat in &mut rules(&mut harness).bats[1..] {
        bat.lives = 0;
    }
    harness.step(FRAME, &[]);
    assert_eq!(rules(&mut harness).winners, Some(vec![0]));
    harness.steps(5, FRAME);
    let unlocked = harness.context(|_, ctx| ctx.achievements.unlocked_count());
    assert_eq!(unlocked, 0);
}

#[test]
fn the_rails_and_posts_stand_only_where_the_rules_have_them() {
    let mut harness = in_a_match(&[]);
    let cast = &harness.game().arena.playing.as_ref().expect("a match is on").cast;
    let size = |entity: EntityId| harness.world().get::<Transform2D>(entity).expect("it stands").scale * RENDER_UNIT;
    for (&rail, &post) in cast.rails.iter().zip(&cast.posts) {
        assert!((size(rail) - Vec2::new(2.0 * OPENING_HALF, RAIL_DEPTH)).length() < 0.01);
        assert!((size(post) - Vec2::splat(CORNER_SIZE)).length() < 0.01);
    }
    let rails = cast.rails;
    rules(&mut harness).bats[1].lives = 0;
    harness.step(FRAME, &[]);
    let shown = rails.map(|rail| harness.world().get::<Sprite>(rail).expect("a rail has art").visible);
    assert_eq!(shown, [false, true, false, false], "a rail seals the counter of whoever is out");
}

#[test]
fn a_phone_that_comes_back_to_a_finished_match_is_told_how_it_ended() {
    let role = |winners: Option<&[usize]>| format!("{:?}", super::arrival_cue(PlayerId(2), winners));
    assert!(role(None).contains(super::TONG_NAMES[2]));
    assert!(role(Some(&[2])).contains("You win!"));
    assert!(role(Some(&[0])).contains("Player 1 wins"));
}

#[test]
fn a_guests_win_stays_theirs_after_they_leave() {
    let mut harness = in_a_match(&[1, 2, 3]);
    for seat in [0, 2, 3] {
        rules(&mut harness).bats[seat].lives = 0;
    }
    harness.step(FRAME, &[]);
    harness.step(FRAME, &[InputEvent::RemoteSeatsChanged { seat_mask: 0 }]);
    harness.steps((PARTY_SEAT_GRACE_SECONDS / FRAME) as usize + 5, FRAME);
    assert!(harness.draws_text("PLAYER 2 WINS!"));
}

/// The outfits are for the one- and two-player modes: the pause menu has no row for them here, so
/// its second row is Settings.
#[test]
fn a_pause_offers_no_outfits_and_everyone_keeps_the_plain_art() {
    let mut harness = in_a_match(&[1]);
    let tongs = harness.game().arena.playing.as_ref().expect("a match is on").cast.tongs;
    let plain = harness.game().sheets.plain_tongs.each_ref().map(|sheet| sheet.texture.id);
    assert_ne!(plain[0], plain[1]);
    let worn = tongs.map(|tong| harness.world().get::<Sprite>(tong).expect("a tong is drawn").texture_handle);
    assert_eq!(worn, [plain[0], plain[1], plain[0], plain[1]]);
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::ArrowDown);
    harness.tap(KeyCode::Enter);
    assert!(harness.game().pause.settings_open());
    assert!(!harness.game().wardrobe.as_ref().expect("the outfits load").is_open());
}

#[cfg(feature = "editor")]
#[test]
fn stop_in_the_editor_puts_the_arena_away_and_the_next_play_starts_afresh() {
    use editor_integration::EditorGame;

    let config = crate::game_config(&format!("{}/assets", env!("CARGO_MANIFEST_DIR")));
    let prefs = std::env::temp_dir().join("insiculous_pong_editor_stop_arena_test.json");
    let editor = EditorGame::new(PongGame::default()).with_prefs_path(prefs);
    let mut harness = GameHarness::new(editor, config);
    harness.step(FRAME, &[]);

    for cycle in 1..=2 {
        harness.tap(KeyCode::F5);
        harness.steps(2, FRAME);
        for _ in 0..title_index(TitleItem::Arena) {
            harness.tap(KeyCode::ArrowDown);
        }
        harness.tap(KeyCode::Enter);
        harness.step(FRAME, &[guests(&[2, 3])]);
        harness.tap(KeyCode::KeyJ);
        assert_eq!(harness.game().inner().arena.seats.count(), 4, "cycle {cycle}: the partner joined");
        harness.tap(KeyCode::Enter);
        assert_eq!(harness.game().inner().state, GameState::Arena, "cycle {cycle}");

        let modifiers = [KeyCode::ControlLeft, KeyCode::ShiftLeft];
        harness.step(FRAME, &modifiers.map(InputEvent::KeyPressed));
        harness.tap(KeyCode::KeyP);
        harness.step(FRAME, &modifiers.map(InputEvent::KeyReleased));
        harness.step(FRAME, &[]);
        assert_eq!(harness.game().inner().state, GameState::TitleScreen { selection: 0 }, "cycle {cycle}");
        assert!(harness.game().inner().arena.playing.is_none(), "cycle {cycle}: the match is gone");
    }
}
