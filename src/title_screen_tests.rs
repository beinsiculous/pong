//! The title art on this game's title screen: drawn there only, and laid out with
//! the menu inside the window on both row counts, from the synced art itself.

use engine_core::prelude::*;
use engine_core::test_support::{DrawCommand, GameHarness};

use crate::constants::{TITLE_MENU, WIN_H, WIN_W};
use crate::types::{PongGame, GameState};

/// The lowest row the art's content may reach and leave the menu room under it.
const CONTENT_BOTTOM_CEILING: f32 = 234.0;
/// Where the menu panel's top lands under this game's art.
const PANEL_TOP: f32 = 236.0;

fn harness() -> GameHarness<PongGame> {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let config = crate::game_config(assets.to_str().expect("the asset path is UTF-8"));
    let mut harness = GameHarness::new(PongGame::default(), config);
    harness.step(1.0 / 60.0, &[]);
    harness
}

#[test]
fn the_synced_art_and_the_menu_fit_the_window_with_the_menu_under_the_arts_content() {
    let harness = harness();
    let art = harness.game().title_art.expect("the synced title art loads");
    assert_eq!(art.content_bottom(), 218.0, "measured from the synced PNG: a new value means the art changed, so look at the title before updating it");
    assert!(art.content_bottom() <= CONTENT_BOTTOM_CEILING);
    let window = Vec2::new(WIN_W, WIN_H);
    for rows in [TITLE_MENU.fit_rows, TITLE_MENU.fit_rows - 1] {
        let layout = title_layout("", window, Some(&art), &TitleMenu { rows, ..TITLE_MENU }, 1.0);
        let art_box = layout.art.expect("the window has room for the art");
        assert!(art_box.x >= 0.0 && art_box.x + art_box.width <= window.x && art_box.y == 0.0, "{rows} rows");
        let panel = layout.panel.panel_rect();
        assert_eq!(panel.y, PANEL_TOP, "{rows} rows");
        assert!(panel.y + panel.height + TITLE_MENU.lines_below_panel <= window.y,
            "{rows} rows: the panel and the lines under it are inside the window: {panel:?}");
    }
}

#[test]
fn the_art_draws_on_the_title_screen_only_and_again_on_returning_to_it() {
    let mut harness = harness();
    let art = harness.game().title_art.expect("the synced title art loads");
    let draws_art = |harness: &GameHarness<PongGame>| {
        harness.ui_commands().iter().any(|command| {
            matches!(command, DrawCommand::Image { texture_id, .. } if *texture_id == art.texture_id())
        })
    };
    assert!(draws_art(&harness), "the title screen draws its art");

    harness.game_mut().state = GameState::DifficultySelect { selection: 1 };
    harness.step(1.0 / 60.0, &[]);
    assert!(!draws_art(&harness), "another menu does not");

    harness.game_mut().state = GameState::TitleScreen { selection: 0 };
    harness.step(1.0 / 60.0, &[]);
    assert!(draws_art(&harness), "back on the title screen, it draws again");
}

#[cfg(feature = "editor")]
#[test]
fn editor_stop_then_play_runs_two_clean_two_player_cycles() {
    use editor_integration::EditorGame;
    use engine_core::test_support::InputEvent;

    const FRAME: f32 = 1.0 / 60.0;
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let config = crate::game_config(assets.to_str().expect("the asset path is UTF-8"));
    let prefs = std::env::temp_dir().join("insiculous_pong_editor_stop_play_test.json");
    let editor = EditorGame::new(PongGame::default()).with_prefs_path(prefs);
    let mut harness = GameHarness::new(editor, config);
    harness.step(FRAME, &[]);

    // Rename the initial Ball in the editor to verify Stop/Play rebinding never
    // depends on editable display names.
    let initial_ball = harness.game().inner().balls.primary.expect("initial ball");
    if let Some(name) = harness.world_mut().get_mut::<Name>(initial_ball) {
        name.0 = "Custom Patty".to_string();
    }

    let tap = |harness: &mut GameHarness<EditorGame<PongGame>>, key: KeyCode| {
        harness.step(FRAME, &[InputEvent::KeyPressed(key)]);
        harness.step(FRAME, &[InputEvent::KeyReleased(key)]);
    };

    for cycle in 1..=2 {
        tap(&mut harness, KeyCode::F5);
        harness.steps(2, FRAME);
        assert_eq!(harness.game().inner().state, GameState::TitleScreen { selection: 0 }, "cycle {cycle}");
        tap(&mut harness, KeyCode::ArrowDown);
        tap(&mut harness, KeyCode::Enter);
        tap(&mut harness, KeyCode::Enter);
        harness.steps(4, FRAME);
        assert_eq!(harness.game().inner().state, GameState::Serving, "cycle {cycle} entered match");
        let primary = harness.game().inner().balls.primary.expect("primary ball");
        assert!(harness.world().validate_entity(&primary).is_ok());

        harness.step(
            FRAME,
            &[
                InputEvent::KeyPressed(KeyCode::ControlLeft),
                InputEvent::KeyPressed(KeyCode::ShiftLeft),
            ],
        );
        harness.step(FRAME, &[InputEvent::KeyPressed(KeyCode::KeyP)]);
        harness.step(
            FRAME,
            &[
                InputEvent::KeyReleased(KeyCode::KeyP),
                InputEvent::KeyReleased(KeyCode::ShiftLeft),
                InputEvent::KeyReleased(KeyCode::ControlLeft),
            ],
        );
        harness.step(FRAME, &[]);
        assert_eq!(harness.game().inner().state, GameState::TitleScreen { selection: 0 });
        assert!(harness.game().inner().balls.primary.is_some());
    }
}
