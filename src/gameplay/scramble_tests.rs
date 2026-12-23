use super::*;
use engine_core::test_support::{GameHarness, InputEvent::*};
use KeyCode::*;

const FRAME: f32 = 1.0 / 60.0;
fn kickoff() -> GameHarness<PongGame> {
    let mut harness = GameHarness::new(
        PongGame::default(),
        crate::game_config(concat!(env!("CARGO_MANIFEST_DIR"), "/assets")),
    );
    harness.step(FRAME, &[]);
    harness.context(|game, ctx| {
        game.settings.mode = GameMode::TwoPlayer;
        game.start_match(ctx);
    });
    harness
}

fn approach() -> GameHarness<PongGame> {
    let mut harness = kickoff();
    harness.step(FRAME, &[KeyPressed(KeyD)]);
    harness.steps(23, FRAME);
    harness.step(FRAME, &[KeyReleased(KeyD)]);
    harness
}

#[test]
fn open_passes_through_closed_bats() {
    for closed in [false, true] {
        let mut harness = kickoff();
        if closed {
            harness.step(FRAME, &[KeyPressed(Space)]);
            harness.steps(25, FRAME);
        }
        harness.step(FRAME, &[KeyPressed(KeyD)]);
        harness.steps(31, FRAME);
        let position = entity_position(harness.world(), harness.game().balls.primary.unwrap()).unwrap();
        if closed {
            assert!(position.x > 40.0, "{position:?}");
            assert_eq!(harness.game().music.counts.hits, 1);
        } else {
            assert_eq!(position, Vec2::ZERO);
            assert_eq!(harness.game().music.counts.hits, 0);
        }
    }
}

#[test]
fn hold_carry_scores_home_and_dancers_clear_on_restart() {
    let mut harness = approach();
    harness.step(FRAME, &[MouseButtonPressed(MouseButton::Left)]);
    assert_eq!(harness.game().tongs.left.held, harness.game().balls.primary);
    harness.step(FRAME, &[KeyPressed(ArrowLeft), KeyPressed(KeyA)]);
    harness.steps(60, FRAME);
    assert_eq!((harness.game().score.left, harness.game().score.right), (1, 0));
    let dancer = harness.game().playfield.dancers[0];
    assert!(harness.world().get::<SpriteAnimation>(dancer).is_some());
    assert!(harness.game().tongs.left.held.is_none());
    harness.context(|game, ctx| game.start_match(ctx));
    assert!(harness.world().validate_entity(&dancer).is_err());
}

#[test]
fn toggle_aim_persists_without_moving_second_player_and_second_tap_shoots() {
    let mut harness = approach();
    harness.game_mut().settings.toggle_grip = true;
    harness.step(FRAME, &[KeyPressed(Space)]);
    harness.step(FRAME, &[KeyReleased(Space), KeyPressed(ArrowLeft)]);
    harness.step(FRAME, &[KeyReleased(ArrowLeft)]);
    assert_eq!(harness.game().tongs.left.held, harness.game().balls.primary);
    assert_eq!(harness.game().tongs.right.target, Vec2::new(PADDLE_X, 0.0));
    harness.step(FRAME, &[KeyPressed(Space)]);
    assert!(harness.game().tongs.left.held.is_none());
    harness.steps(30, FRAME);
    assert_eq!(harness.game().score.left, 1);
}

#[test]
fn both_sticks_are_independent_on_each_pad() {
    let mut harness = kickoff();
    harness.step(
        FRAME,
        &[
            GamepadAxisUpdated(0, GamepadAxis::LeftStickX, 1.0),
            GamepadAxisUpdated(0, GamepadAxis::RightStickY, -1.0),
            GamepadAxisUpdated(1, GamepadAxis::LeftStickY, 1.0),
            GamepadAxisUpdated(1, GamepadAxis::RightStickX, 1.0),
            GamepadButtonPressed(1, GamepadButton::A),
        ],
    );
    let tongs = harness.game().tongs;
    assert!(tongs.left.target.x > -PADDLE_X && tongs.right.target.y > 0.0);
    assert_eq!(tongs.left.aim, -Vec2::Y);
    assert_eq!(tongs.right.aim, Vec2::X);
    assert!(tongs.right.closed && !tongs.left.closed);
}

#[test]
fn tied_grab_has_one_owner_and_steals_need_a_fresh_close() {
    let mut harness = kickoff();
    harness.step(FRAME, &[KeyPressed(KeyD), KeyPressed(KeyJ)]);
    harness.steps(23, FRAME);
    harness.step(
        FRAME,
        &[
            KeyReleased(KeyD),
            KeyReleased(KeyJ),
            KeyPressed(Space),
            KeyPressed(Enter),
        ],
    );
    let ball = harness.game().balls.primary;
    assert_eq!(harness.game().tongs.left.held, ball);
    assert_eq!(harness.game().tongs.right.held, None);
    harness.steps(30, FRAME);
    assert_eq!(harness.game().tongs.left.held, ball);
    harness.step(FRAME, &[KeyReleased(Enter)]);
    harness.step(FRAME, &[KeyPressed(Enter)]);
    harness.steps(30, FRAME);
    assert_eq!(harness.game().tongs.right.held, ball);
    assert_eq!(harness.game().tongs.left.held, None);
}

#[test]
fn off_target_rebounds_without_scoring() {
    let mut harness = kickoff();
    let ball = harness.game().balls.primary.unwrap();
    harness.context(|game, _| {
        game.state = GameState::Playing;
        game.physics.reset_body(ball, Vec2::new(380.0, 180.0));
        game.physics.set_velocity(ball, Vec2::X * SHOT_SPEED, 0.0);
    });
    harness.steps(5, FRAME);
    assert_eq!(harness.game().score.right, 0);
    assert!(harness.game().physics.get_body_velocity(ball).unwrap().0.x < 0.0);
}

#[test]
fn every_cpu_can_finish_an_uncontested_rally() {
    for difficulty in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
        let mut harness = kickoff();
        harness.game_mut().settings.mode = GameMode::SinglePlayer;
        harness.game_mut().settings.difficulty = difficulty;
        harness.game_mut().state = GameState::Playing;
        for _ in 0..280 {
            harness.step(FRAME, &[]);
            if harness.game().score.right == 1 {
                break;
            }
        }
        assert_eq!(harness.game().score.right, 1, "{difficulty:?}");
    }
}

#[test]
fn settings_cycle_and_restart_preserves_the_choice() {
    let mut harness = kickoff();
    harness.game_mut().state = GameState::Settings { selection: 0 };
    harness.step(FRAME, &[KeyPressed(Space)]);
    assert!(harness.game().settings.toggle_grip);
    harness.context(|game, ctx| game.start_match(ctx));
    harness.step(FRAME, &[KeyPressed(KeyW)]);
    assert!(!harness.game().tongs.left.closed);
    assert!(harness.game().settings.toggle_grip);
}

#[test]
fn separated_multiball_keeps_the_surviving_patty_live() {
    let mut harness = kickoff();
    harness.game_mut().settings.chaos = ChaosMode::Ridiculous;
    harness.step(FRAME, &[KeyPressed(KeyD)]);
    let balls = harness.game().balls.all();
    assert_eq!(balls.len(), 2);
    let positions: Vec<_> = balls
        .iter()
        .map(|&ball| entity_position(harness.world(), ball).unwrap())
        .collect();
    assert!(positions[0].distance(positions[1]) > BALL_SIZE);
    harness.context(|game, _| game.physics.reset_body(balls[0], Vec2::new(-GOAL_SENSOR_X, 0.0)));
    harness.step(FRAME, &[]);
    assert_eq!(harness.game().score.left, 1);
    assert_eq!(harness.game().balls.primary, Some(balls[1]));
    assert_eq!(harness.game().state, GameState::Playing);
}

#[test]
fn each_grill_gets_one_animated_burger_per_point() {
    let mut harness = kickoff();
    for sign in [-1.0, 1.0, -1.0] {
        harness.context(|game, _| {
            game.state = GameState::Playing;
            game.physics.reset_body(game.balls.primary.unwrap(), Vec2::new(sign * GOAL_SENSOR_X, 0.0));
        });
        harness.step(FRAME, &[]);
    }
    harness.steps(8, FRAME);
    let dancers = &harness.game().playfield.dancers;
    assert_eq!(dancers.len(), 3);
    for (&dancer, (horizontal, clip)) in dancers.iter().zip([
        (-370.0, "dance"), (370.0, "dance_right"), (-330.0, "dance"),
    ]) {
        let position = entity_position(harness.world(), dancer).unwrap();
        assert_eq!(position, Vec2::new(horizontal, -282.0));
        let animation = harness.world().get::<SpriteAnimation>(dancer).unwrap();
        assert_eq!(animation.current_clip.as_deref(), Some(clip));
        assert!(animation.current_frame > 0);
    }
}

#[test]
fn winning_point_leaves_a_full_row_until_title_return() {
    let mut harness = kickoff();
    for _ in 0..WIN_SCORE {
        harness.context(|game, _| {
            game.state = GameState::Playing;
            game.physics
                .reset_body(game.balls.primary.unwrap(), Vec2::new(GOAL_SENSOR_X, 0.0));
        });
        harness.step(FRAME, &[]);
    }
    assert_eq!(harness.game().state, GameState::GameOver { left_wins: false });
    assert_eq!(harness.game().playfield.dancers.len(), WIN_SCORE as usize);
    harness.step(FRAME, &[KeyPressed(Escape)]);
    assert!(harness.game().playfield.dancers.is_empty());
}

#[test]
fn aiming_alone_does_not_move_either_tong() {
    let mut harness = kickoff();
    harness.game_mut().state = GameState::Playing;
    harness.step(FRAME, &[KeyPressed(ArrowUp), KeyPressed(KeyG)]);
    harness.steps(10, FRAME);
    let tongs = harness.game().tongs;
    assert_eq!(tongs.left.aim, Vec2::Y);
    assert_eq!(tongs.right.aim, -Vec2::Y);
    assert_eq!(tongs.left.target, -Vec2::X * PADDLE_X);
    assert_eq!(tongs.right.target, Vec2::X * PADDLE_X);
}

#[test]
fn boost_expiry_restores_the_speed_before_clamping_and_preserves_direction() {
    let mut harness = kickoff();
    harness.context(|game, ctx| {
        let ball = game.balls.primary.unwrap();
        game.power_ups.speed_boost.start(FRAME / 2.0);
        let speed = game.boosted_speed(ball, 950.0);
        assert_eq!(speed, MAX_SPEED);
        game.physics.set_velocity(ball, Vec2::Y * speed, 0.0);
        game.update_speed_boost(ctx);
        assert_eq!(game.physics.get_body_velocity(ball).unwrap().0, Vec2::Y * 950.0);
    });
}

#[test]
fn hold_release_throws_on_the_last_diagonal_without_horizontal_speed_pinning() {
    let mut harness = approach();
    harness.step(FRAME, &[KeyPressed(Space)]);
    harness.step(FRAME, &[KeyPressed(ArrowLeft), KeyPressed(ArrowUp)]);
    harness.step(
        FRAME,
        &[KeyReleased(ArrowLeft), KeyReleased(ArrowUp), KeyReleased(Space)],
    );
    let game = harness.game();
    let velocity = game
        .physics
        .get_body_velocity(game.balls.primary.unwrap())
        .unwrap()
        .0;
    assert!(velocity.distance(Vec2::new(-1.0, 1.0).normalize() * SHOT_SPEED) < 0.1);
}

#[test]
fn no_grab_or_bat_leaks_through_a_held_menu_confirmation() {
    let mut harness = kickoff();
    harness.game_mut().state = GameState::ChaosSelect { selection: 0 };
    harness.step(FRAME, &[KeyPressed(Space)]);
    harness.step(FRAME, &[KeyPressed(KeyD)]);
    harness.steps(26, FRAME);
    let game = harness.game();
    assert_eq!(game.state, GameState::Playing);
    assert!(!game.tongs.left.closed);
    assert_eq!(game.tongs.left.held, None);
    assert_eq!(game.music.counts.hits, 0);
}
