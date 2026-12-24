//! The whole game with fingers alone, through the engine's real frame.

use engine_core::prelude::*;
use engine_core::test_support::{row_centre, GameHarness, TouchMatch};

use crate::menu::{chaos_panel, difficulty_panel};
use crate::types::*;

fn harness() -> GameHarness<PongGame> {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let config = crate::game_config(assets.to_str().expect("the asset path is UTF-8"));
    let mut harness = GameHarness::new(PongGame::default(), config);
    harness.step(1.0 / 60.0, &[]);
    harness
}

/// How high player one's tong is.
fn place(harness: &GameHarness<PongGame>) -> f32 {
    let tong = harness.game().playfield.left_paddle.expect("a match has a left tong");
    harness.world().get::<Transform2D>(tong).expect("the tong has a transform").position.y
}

#[test]
fn a_match_starts_steers_pauses_resumes_and_restarts_by_touch_alone() {
    let walk = TouchMatch::<PongGame> {
        rows: vec![
            |game, ctx| row_centre(&title_layout("", ctx.window_size, game.title_art.as_ref(), &crate::constants::TITLE_MENU, ctx.touch.menu_scale()).panel, 0),
            |_, ctx| row_centre(&difficulty_panel("", ctx.window_size, ctx.touch.menu_scale()), 0),
            |_, ctx| row_centre(&chaos_panel("", ctx.window_size, ctx.touch.menu_scale()), 0),
        ],
        in_a_match: |game| matches!(game.state, GameState::Serving | GameState::Playing),
        pause: |game| &game.pause,
        mark: |game| game.score.right = 5,
        is_marked: |game| game.score.right == 5,
        steers: (GameAction::MoveUp, place),
    };
    GameHarness::play_a_match_by_touch(harness, &walk);
}
