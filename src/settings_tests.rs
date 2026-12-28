//! The shared Settings menu as Tong carries it: opened from both menus, its preferences felt
//! in play and kept across a restart, and out of a Party Room guest's reach.

use std::path::PathBuf;

use engine_core::prelude::*;
use engine_core::test_support::{with_settings_saved_in, GameHarness, InputEvent};

use crate::gameplay::entity_y;
use crate::menu::{jaws_toggle, title_index, TitleItem};
use crate::types::{GameMode, GameState, PongGame, Side};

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
    harness.tap(KeyCode::ArrowDown);
    harness.tap(KeyCode::Enter);
}

fn highlight(harness: &mut GameHarness<PongGame>, item: TitleItem) {
    harness.game_mut().state = GameState::TitleScreen { selection: title_index(item) };
}

/// How far the left tong travels while `key` is held for ten frames.
fn left_tong_travel(harness: &mut GameHarness<PongGame>, key: KeyCode) -> f32 {
    tong_travel(harness, Side::Left, key)
}

fn tong_travel(harness: &mut GameHarness<PongGame>, side: Side, key: KeyCode) -> f32 {
    let height = |harness: &GameHarness<PongGame>| {
        entity_y(harness.world(), harness.game().playfield.paddle(side).expect("the tong stands"))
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
    for label in ["Tong Up", "Tong Down", "Tong Left"] {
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
    harness.rebind_in_settings("Tong Up", KeyCode::KeyU);
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::Escape);

    assert!(left_tong_travel(&mut harness, KeyCode::KeyU) > 0.0);
    assert_eq!(left_tong_travel(&mut harness, KeyCode::KeyW), 0.0);
}

#[test]
fn player_twos_remapped_key_moves_the_right_tong_and_a_reset_restores_tongs_own_keys() {
    let mut harness = in_a_match();
    assert!(tong_travel(&mut harness, Side::Right, KeyCode::KeyI) > 0.0);
    assert_eq!(tong_travel(&mut harness, Side::Right, KeyCode::ArrowUp), 0.0, "the arrows aim player one");

    open_from_pause(&mut harness);
    harness.tap(KeyCode::Tab);
    harness.tap(KeyCode::Tab);
    // The Controls tab opens on its player row; two more tabs come round to the first again.
    harness.tap(KeyCode::ArrowRight);
    harness.tap(KeyCode::Tab);
    harness.tap(KeyCode::Tab);
    harness.rebind_in_settings("Tong Up", KeyCode::KeyU);
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::Escape);
    assert!(tong_travel(&mut harness, Side::Right, KeyCode::KeyU) > 0.0);
    assert_eq!(tong_travel(&mut harness, Side::Right, KeyCode::KeyI), 0.0);

    harness.context(|_, ctx| ctx.players.reset_all_to_defaults());
    harness.step(FRAME, &[]);
    assert!(tong_travel(&mut harness, Side::Right, KeyCode::KeyI) > 0.0);
    assert_eq!(tong_travel(&mut harness, Side::Right, KeyCode::ArrowUp), 0.0);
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
        harness.rebind_in_settings("Tong Up", KeyCode::KeyU);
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
    assert!(left_tong_travel(&mut restarted, KeyCode::KeyU) > 0.0, "the saved key still moves the tong");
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
fn the_serve_prompt_names_the_keys_as_now_bound() {
    let mut harness = in_a_match();
    assert!(harness.draws_text("P1   WASD move   /   Arrows aim   /   SPACE or click"));
    assert!(harness.draws_text("P2   IJKL move   /   TFGH aim   /   ENTER"));
    open_from_pause(&mut harness);
    harness.rebind_in_settings("Work Jaws", KeyCode::KeyU);
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::Escape);
    harness.step(FRAME, &[]);
    assert!(harness.draws_text("P1   WASD move   /   Arrows aim   /   U or click"));
}

#[test]
fn the_jaws_choice_made_in_settings_survives_a_restart_and_a_new_match() {
    let directory = scratch("jaws");
    {
        let mut harness = booted(with_settings_saved_in(config(), &directory));
        harness.context(|_, ctx| assert!(!jaws_toggle(ctx.settings), "a hold is the default"));
        open_from_title(&mut harness);
        for _ in 0..3 {
            harness.tap(KeyCode::Tab);
        }
        assert!(harness.draws_text("Jaws"), "the Gameplay tab lists the choice");
        harness.tap(KeyCode::ArrowDown);
        harness.tap(KeyCode::ArrowRight);
        harness.context(|_, ctx| assert!(jaws_toggle(ctx.settings)));
    }
    let mut restarted = booted(with_settings_saved_in(config(), &directory));
    start_two_player_match(&mut restarted);
    restarted.context(|_, ctx| assert!(jaws_toggle(ctx.settings)));
    assert!(restarted.draws_text("Tap to grip, tap again to throw."));
    std::fs::remove_dir_all(&directory).ok();
}

/// Where the left tong points in a rally after `key` was held for ten frames.
fn left_aim(harness: &mut GameHarness<PongGame>, key: KeyCode) -> Vec2 {
    // Moving serves, and nothing aims before the serve.
    harness.tap(KeyCode::KeyD);
    left_tong_travel(harness, key);
    harness.game().tongs.left.aim
}

#[test]
fn an_aim_key_rebound_in_settings_turns_the_tong_and_the_help_names_it() {
    let mut harness = in_a_match();
    open_from_pause(&mut harness);
    harness.rebind_in_settings("Aim Up", KeyCode::KeyU);
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::Escape);
    harness.step(FRAME, &[]);
    assert!(harness.draws_text("P1   WASD move   /   U LEFT DOWN RIGHT aim   /   SPACE or click"));

    assert_eq!(left_aim(&mut harness, KeyCode::ArrowDown), -Vec2::Y);
    assert_eq!(left_aim(&mut harness, KeyCode::ArrowUp), -Vec2::Y, "the old key aims nothing");
    assert_eq!(left_aim(&mut harness, KeyCode::KeyU), Vec2::Y);
}

#[test]
fn an_aim_key_given_to_another_action_takes_that_actions_key_in_return() {
    let mut harness = in_a_match();
    open_from_pause(&mut harness);
    harness.rebind_in_settings("Work Jaws", KeyCode::ArrowUp);
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::Escape);
    left_aim(&mut harness, KeyCode::ArrowDown);
    assert_eq!(left_aim(&mut harness, KeyCode::Space), Vec2::Y);
}

#[test]
fn the_controls_tab_resets_player_two_to_tongs_keys_and_not_the_engines_arrows() {
    let mut harness = in_a_match();
    open_from_pause(&mut harness);
    harness.tap(KeyCode::Tab);
    harness.tap(KeyCode::Tab);
    harness.tap(KeyCode::ArrowRight);
    harness.context(|_, ctx| {
        ctx.players.rebind_with_swap(PlayerId::P2, GameAction::MoveUp, PlayerSource::Keyboard(KeyCode::KeyU)).unwrap();
    });
    // The two resets are the last rows, and up from the first row comes round to them.
    harness.tap(KeyCode::ArrowUp);
    harness.tap(KeyCode::ArrowUp);
    harness.tap(KeyCode::Enter);
    assert!(harness.draws_text("P2 controls reset"));
    harness.context(|_, ctx| {
        assert_eq!(ctx.players.prompt_label(PlayerId::P2, GameAction::MoveUp), "I");
        assert_eq!(ctx.players.prompt_label(PlayerId::P1, crate::controls::AIM[3]), "UP", "player one still aims with it");
    });
}

#[test]
fn the_defaults_are_no_edit_of_the_players() {
    let mut harness = booted(config());
    harness.context(|_, ctx| {
        assert_eq!(ctx.players.prompt_label(PlayerId::P1, crate::controls::AIM[3]), "UP");
        assert!(ctx.players.collected_edit_ops().is_empty(), "{:?}", ctx.players.collected_edit_ops());
    });
}

#[test]
fn a_lone_players_help_names_the_key_that_aims_after_player_two_took_theirs() {
    let mut harness = in_a_match();
    harness.game_mut().settings.mode = GameMode::SinglePlayer;
    harness.context(|game, ctx| {
        ctx.players.rebind_with_swap(PlayerId::P2, crate::controls::AIM[3], PlayerSource::Keyboard(KeyCode::ArrowUp)).unwrap();
        game.start_match(ctx);
    });
    harness.step(FRAME, &[]);
    assert!(harness.draws_text("P1   WASD move   /   T LEFT DOWN RIGHT aim   /   SPACE or click"));
    assert_eq!(left_aim(&mut harness, KeyCode::KeyT), Vec2::Y);
}

#[test]
fn the_gamepad_help_names_the_controls_as_now_bound() {
    let mut harness = in_a_match();
    assert!(harness.draws_text("Pad   Left stick move   /   Right stick aim   /   A"));
    harness.context(|_, ctx| {
        let on_pad = |button| PlayerSource::PadButton(button);
        ctx.players.rebind_with_swap(PlayerId::P1, GameAction::Action1, on_pad(GamepadButton::RightBumper)).unwrap();
    });
    harness.step(FRAME, &[]);
    assert!(harness.draws_text("Pad   Left stick move   /   Right stick aim   /   P1 RB, P2 A"));

    harness.game_mut().settings.mode = GameMode::SinglePlayer;
    harness.context(|game, ctx| game.start_match(ctx));
    harness.step(FRAME, &[]);
    assert!(harness.draws_text("Pad   Left stick move   /   Right stick aim   /   RB"), "one player has one gamepad");

    harness.context(|_, ctx| ctx.players.assign_pad(PlayerId::P1, None));
    harness.step(FRAME, &[]);
    assert!(!harness.draws_text("Pad   Left stick move   /   Right stick aim   /   RB"), "a pad set to none is not named");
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

#[test]
fn a_swapped_out_key_restarts_a_match_for_two_and_not_for_one() {
    let mut harness = booted(config());
    let end = |harness: &mut GameHarness<PongGame>, mode: GameMode| {
        harness.context(|game, ctx| {
            // Player one's Up onto player two's Action1, which leaves W there.
            ctx.players
                .rebind_with_swap(PlayerId::P1, GameAction::MoveUp, PlayerSource::Keyboard(KeyCode::Enter))
                .expect("the swap is taken");
            game.settings.mode = mode;
            game.start_match(ctx);
            game.state = GameState::GameOver { left_wins: true };
        });
        harness.step(FRAME, &[]);
    };
    let is_over = |harness: &GameHarness<PongGame>| matches!(harness.game().state, GameState::GameOver { .. });

    end(&mut harness, GameMode::SinglePlayer);
    assert!(harness.draws_text("SPACE or A to play again"), "the pad's A, and not the W key");
    harness.tap(KeyCode::KeyW);
    assert!(is_over(&harness));
    harness.tap(KeyCode::Space);
    assert!(!is_over(&harness));

    end(&mut harness, GameMode::TwoPlayer);
    assert!(harness.draws_text("SPACE or W to play again"));
    harness.tap(KeyCode::KeyW);
    assert!(!is_over(&harness));
}

#[test]
fn the_score_keeps_its_plain_digits_in_every_language() {
    let mut harness = in_a_match();
    let english = harness.font_of("P1").expect("the score");
    harness.context(|_, ctx| ctx.strings.set_locale("pirate"));
    harness.tap(KeyCode::F12);
    assert_eq!(harness.font_of("P1"), Some(english));
    assert_ne!(harness.font_of("Haul the patty to yer rival's grill!").expect("the help"), english, "Pirate has a font of its own");
    harness.game_mut().state = GameState::GameOver { left_wins: true };
    harness.step(FRAME, &[]);
    let title = harness.context(|_, ctx| ctx.strings.tr("over.wins").replace("{player}", "P1"));
    assert_eq!(harness.font_of(&title), Some(english), "and so does the code of whoever won");
}

#[test]
fn touch_controls_preference_persists_across_restart_and_shows_in_settings() {
    let directory = scratch("touch_controls");
    {
        let mut harness = booted(with_settings_saved_in(config(), &directory));
        open_from_title(&mut harness);
        harness.tap(KeyCode::Tab);
        harness.tap(KeyCode::Tab);
        harness.tap(KeyCode::Tab);
        assert!(harness.draws_text("Touch Controls"));
        assert!(harness.draws_text("< Twin Sticks >"));
        harness.context(|_, ctx| {
            ctx.settings.set_custom_value("touch_controls", GameSettingValue::Text("dpads".to_string()));
        });
        harness.step(FRAME, &[]);
    }

    let mut restarted = booted(with_settings_saved_in(config(), &directory));
    restarted.use_phone(engine_core::test_support::PhoneScreen::Portrait);
    restarted.step(FRAME, &[]);
    assert_eq!(restarted.touch_style(), Some(TouchStyle::Dpads));
    assert!(!restarted.has_touch_sticks());
    std::fs::remove_dir_all(&directory).ok();
}

mod wardrobe;
