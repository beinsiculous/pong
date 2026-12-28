//! The whole game with fingers alone, through the engine's real frame.

use engine_core::prelude::*;
use engine_core::test_support::{row_centre, DrawCommand, GameHarness, PhoneScreen, TouchMatch};

use crate::gameplay::entity_position;
use crate::menu::{chaos_panel, difficulty_panel};
use crate::types::*;

pub(crate) const FRAME: f32 = 1.0 / 60.0;

pub(crate) fn harness() -> GameHarness<PongGame> {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let config = crate::game_config(assets.to_str().expect("the asset path is UTF-8"));
    let mut harness = GameHarness::new(PongGame::default(), config);
    harness.step(FRAME, &[]);
    harness
}

pub(crate) fn phone_match(screen: PhoneScreen) -> GameHarness<PongGame> {
    let mut run = harness();
    run.use_phone(screen);
    run.game_mut().settings.mode = GameMode::SinglePlayer;
    run.context(|game, ctx| game.start_match(ctx));
    run.game_mut().state = GameState::Playing;
    run.step(FRAME, &[]);
    run
}

/// How high player one's tong is.
fn place(harness: &GameHarness<PongGame>) -> f32 {
    let tong = harness.game().playfield.left_paddle.expect("a match has a left tong");
    harness.world().get::<Transform2D>(tong).expect("the tong has a transform").position.y
}

pub(crate) fn ball_position(harness: &GameHarness<PongGame>) -> Vec2 {
    let ball = harness.game().balls.primary.expect("primary ball exists");
    entity_position(harness.world(), ball).expect("primary ball has a position")
}

pub(crate) fn move_ball_to(harness: &mut GameHarness<PongGame>, position: Vec2) {
    let ball = harness.game().balls.primary.expect("primary ball exists");
    if let Some(transform) = harness.world_mut().get_mut::<Transform2D>(ball) {
        transform.position = position;
    }
    harness.game_mut().physics.reset_body(ball, position);
    harness.game_mut().physics.set_velocity(ball, Vec2::ZERO, 0.0);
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

#[test]
fn portrait_phone_score_stays_at_least_twelve_css_px_and_inside_the_view() {
    let mut run = harness();
    run.use_phone(PhoneScreen::Portrait);
    run.step(FRAME, &[]);
    let rows: [fn(&mut PongGame, &mut GameContext) -> Vec2; 3] = [
        |game, ctx| {
            row_centre(&title_layout("", ctx.window_size, game.title_art.as_ref(), &crate::constants::TITLE_MENU, ctx.touch.menu_scale()).panel, 0)
        },
        |_, ctx| row_centre(&difficulty_panel("", ctx.window_size, ctx.touch.menu_scale()), 0),
        |_, ctx| row_centre(&chaos_panel("", ctx.window_size, ctx.touch.menu_scale()), 0),
    ];
    for row_for in rows {
        let point = run.context(row_for);
        run.tap_window(point);
        run.steps(2, FRAME);
    }
    let (scale, view) = run.context(|_, ctx| (ctx.touch.menu_scale(), ctx.game_ui_bounds()));
    let score = run
        .ui_commands()
        .iter()
        .find_map(|command| match command {
            DrawCommand::Text { data, .. } if data.text.contains("0 : 0") => Some(data),
            _ => None,
        })
        .expect("score draws on portrait phone");
    assert!(score.height / scale >= 12.0, "score is {} CSS px", score.height / scale);
    let bounds = score.glyph_bounds().expect("score glyphs");
    assert!(bounds.left() >= view.left() && bounds.right() <= view.right());
    assert!(bounds.top() >= view.top() && bounds.bottom() <= view.top() + 44.0);
}

#[test]
fn opening_profile_retires_a_resting_move_finger_before_its_next_flick() {
    let mut run = harness();
    // The memory-only roster opens the storage warning instead of the full-screen creator.
    let saved = engine_core::test_support::SavedPlayers::new("tong");
    run.context(|game, context| {
        let candy = game.sheets.grips.sheet(crate::constants::TONG_LEFT.path);
        game.wardrobe = Some(crate::grips::load_for_roster(context, candy, saved.roster()));
    });
    run.use_phone(PhoneScreen::Landscape);
    run.steps(3, FRAME);
    let profile = run.ui_commands().iter().find_map(|command| match command {
        DrawCommand::Text { data, .. } if data.text.contains("Profile") => {
            Some(data.position + Vec2::new(4.0, data.height / 2.0))
        }
        _ => None,
    }).expect("Profile on the title");
    let movement = run.stick_bounds(false).expect("move stick").center();
    run.finger(1, TouchPhase::Started, movement);
    run.step(FRAME, &[]);
    run.tap_window(profile);
    assert!(run.game().wardrobe.as_ref().expect("wardrobe").is_open());
    assert!(run.input().touches().contacts().is_empty(), "the opening frame retires the resting finger");
    run.finger(1, TouchPhase::Moved, movement + Vec2::X * 50.0);
    run.step(FRAME, &[]);
    run.context(|_, context| {
        assert_eq!(context.players.move_x(PlayerId::P1, context.input), 0.0);
    });
}
