//! The shared Settings menu as Tong carries it: opened from both menus, its preferences felt
//! in play and kept across a restart, and out of a Party Room guest's reach.

use std::path::PathBuf;

use engine_core::prelude::*;
use engine_core::test_support::{with_settings_saved_in, GameHarness, InputEvent};

use crate::gameplay::entity_y;
use crate::menu::{title_index, TitleItem};
use crate::types::{GameMode, GameState, PongGame};

const FRAME: f32 = 1.0 / 60.0;

fn config() -> GameConfig {
    crate::game_config(&format!("{}/assets", env!("CARGO_MANIFEST_DIR")))
}

fn booted(config: GameConfig) -> GameHarness<PongGame> {
    let mut harness = GameHarness::new(PongGame::default(), config);
    harness.step(FRAME, &[]);
    harness
}

fn in_a_match() -> GameHarness<PongGame> {
    let mut harness = booted(config());
    start_two_player_match(&mut harness);
    harness
}

fn start_two_player_match(harness: &mut GameHarness<PongGame>) {
    harness.game_mut().settings.mode = GameMode::TwoPlayer;
    harness.context(|game, ctx| game.start_match(ctx));
    harness.step(FRAME, &[]);
}

fn open_from_title(harness: &mut GameHarness<PongGame>) {
    highlight(harness, TitleItem::Settings);
    harness.tap(KeyCode::Enter);
}

fn open_from_pause(harness: &mut GameHarness<PongGame>) {
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::ArrowDown);
    harness.tap(KeyCode::Enter);
}

fn highlight(harness: &mut GameHarness<PongGame>, item: TitleItem) {
    harness.game_mut().state = GameState::TitleScreen { selection: title_index(item) };
}

/// How far the left tong travels while `key` is held for ten frames.
fn left_tong_travel(harness: &mut GameHarness<PongGame>, key: KeyCode) -> f32 {
    let height = |harness: &GameHarness<PongGame>| {
        entity_y(harness.world(), harness.game().playfield.left_paddle.expect("the left tong stands"))
    };
    let before = height(harness);
    harness.step(FRAME, &[InputEvent::KeyPressed(key)]);
    harness.steps(9, FRAME);
    harness.step(FRAME, &[InputEvent::KeyReleased(key)]);
    height(harness) - before
}

/// A directory of this test's own, empty.
fn scratch(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("tong_settings_{name}_{}", std::process::id()));
    std::fs::remove_dir_all(&directory).ok();
    directory
}

#[test]
fn the_title_menu_opens_settings_with_tongs_own_action_names_and_escape_returns_to_it() {
    let mut harness = booted(config());
    open_from_title(&mut harness);
    assert!(harness.draws_text("SETTINGS"));

    harness.tap(KeyCode::Tab);
    harness.tap(KeyCode::Tab);
    for label in ["Tong Up", "Tong Down", "Work Jaw Left"] {
        assert!(harness.draws_text(label), "the Controls tab names {label}");
    }

    harness.tap(KeyCode::Escape);
    assert!(!harness.draws_text("SETTINGS"));
    assert_eq!(harness.game().state, GameState::TitleScreen { selection: title_index(TitleItem::Settings) });
}

#[test]
fn the_pause_menu_opens_settings_and_the_match_stays_frozen_beneath_it() {
    let mut harness = in_a_match();
    open_from_pause(&mut harness);
    assert!(harness.draws_text("SETTINGS"));

    assert_eq!(left_tong_travel(&mut harness, KeyCode::KeyW), 0.0, "the match is frozen");

    harness.tap(KeyCode::Escape);
    assert!(harness.draws_text("PAUSED"), "closing Settings returns to the pause menu");
    harness.tap(KeyCode::Escape);
    assert!(left_tong_travel(&mut harness, KeyCode::KeyW) > 0.0, "and resuming returns to the match");
}

#[test]
fn a_key_remapped_in_settings_moves_the_tong_and_the_old_key_no_longer_does() {
    let mut harness = in_a_match();
    open_from_pause(&mut harness);
    harness.rebind_in_settings("Tong Up", KeyCode::KeyI);
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::Escape);

    assert!(left_tong_travel(&mut harness, KeyCode::KeyI) > 0.0);
    assert_eq!(left_tong_travel(&mut harness, KeyCode::KeyW), 0.0);
}

#[test]
fn preferences_and_a_remapped_key_survive_a_restart_and_apply_before_play() {
    let directory = scratch("restart");
    {
        let mut harness = booted(with_settings_saved_in(config(), &directory));
        open_from_title(&mut harness);
        // The first Audio row is the per-game override switch, the second the master volume.
        harness.tap(KeyCode::ArrowDown);
        harness.tap(KeyCode::ArrowLeft);
        harness.rebind_in_settings("Tong Up", KeyCode::KeyI);
        harness.context(|_, ctx| {
            ctx.settings.set_muted(true);
            ctx.settings.set_bloom_enabled(false);
            ctx.settings.set_screen_shake(ScreenShakeLevel::Off);
        });
        harness.step(FRAME, &[]);
    }

    let mut restarted = booted(with_settings_saved_in(config(), &directory));
    assert!((restarted.audio().master_volume() - 0.95).abs() < 1e-3, "the saved volume reached the mixer");
    restarted.context(|_, ctx| {
        let effective = ctx.settings.effective();
        assert!(effective.muted && !effective.bloom_enabled);
        assert_eq!(ctx.settings.screen_shake_multiplier(), 0.0);
    });
    start_two_player_match(&mut restarted);
    assert!(left_tong_travel(&mut restarted, KeyCode::KeyI) > 0.0, "the saved key still moves the tong");
    std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn the_title_language_row_is_remembered_across_a_restart() {
    let directory = scratch("language");
    {
        let mut harness = booted(with_settings_saved_in(config(), &directory));
        highlight(&mut harness, TitleItem::Language);
        harness.tap(KeyCode::Enter);
    }
    let mut restarted = booted(with_settings_saved_in(config(), &directory));
    restarted.context(|_, ctx| assert_eq!(ctx.strings.current_locale(), "pirate"));
    std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn a_party_room_guest_can_neither_open_settings_nor_change_the_language() {
    let mut harness = booted(config());
    for item in [TitleItem::Settings, TitleItem::Language] {
        highlight(&mut harness, item);
        harness.tap_remote(PlayerId::P2, REMOTE_ACTION_1);
        assert!(!harness.draws_text("SETTINGS"));
        harness.context(|_, ctx| assert_eq!(ctx.strings.current_locale(), "en"));
    }
    highlight(&mut harness, TitleItem::SinglePlayer);
    harness.tap_remote(PlayerId::P2, REMOTE_ACTION_1);
    assert_eq!(harness.game().state, GameState::DifficultySelect { selection: 1 }, "the guest's press does arrive");

    start_two_player_match(&mut harness);
    harness.tap_remote(PlayerId::P2, REMOTE_ACTION_MENU);
    assert!(!harness.draws_text("PAUSED"), "nor reach Settings by pausing the host");
}

#[test]
fn a_party_room_guest_cannot_steer_settings_the_host_has_open() {
    let mut harness = in_a_match();
    open_from_pause(&mut harness);
    harness.tap(KeyCode::ArrowDown);
    let before = harness.context(|_, ctx| (ctx.settings.effective(), ctx.players.action_summary(PlayerId::P1, GameAction::MoveUp)));

    let every_button = REMOTE_ACTION_KNOWN_MASK;
    for buttons in [REMOTE_ACTION_MOVE_LEFT, REMOTE_ACTION_MOVE_DOWN, REMOTE_ACTION_1, REMOTE_ACTION_CANCEL, every_button] {
        harness.tap_remote(PlayerId::P2, buttons);
    }
    assert!(harness.draws_text("SETTINGS"), "still open");
    let after = harness.context(|_, ctx| (ctx.settings.effective(), ctx.players.action_summary(PlayerId::P1, GameAction::MoveUp)));
    assert_eq!(after, before);
}

#[test]
fn the_serve_prompt_names_the_key_as_now_bound() {
    let mut harness = in_a_match();
    assert!(harness.draws_text("Press SPACE or ENTER to serve"));
    open_from_pause(&mut harness);
    harness.rebind_in_settings("Serve", KeyCode::KeyI);
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::Escape);
    harness.step(FRAME, &[]);
    assert!(harness.draws_text("Press I or ENTER to serve"));
}

#[test]
fn walking_the_settings_rows_plays_no_pause_menu_notes() {
    let mut harness = in_a_match();
    open_from_pause(&mut harness);
    let notes = harness.game().music.game.jam_units();
    harness.tap(KeyCode::ArrowDown);
    harness.tap(KeyCode::ArrowDown);
    assert_eq!(harness.game().music.game.jam_units(), notes);
}

#[test]
fn f1_pressed_inside_settings_leaves_the_collider_overlay_alone() {
    let mut harness = in_a_match();
    let before = harness.game().debug_colliders;
    open_from_pause(&mut harness);
    harness.tap(KeyCode::F1);
    assert_eq!(harness.game().debug_colliders, before);
}
