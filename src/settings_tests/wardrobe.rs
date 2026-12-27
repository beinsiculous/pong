//! Exercise the live jaw, including the grip ownership the pause menu must not steal.
use super::*;
use crate::gameplay::entity_position;
use crate::types::TONG_CLOSING;
use InputEvent::*;
use KeyCode::*;

type Match = GameHarness<PongGame>;

const ICE_MUSTARD: &str = "sprites/ai_tong_ice_3d.png in sprites/ai_tong_mustard_3d.png";

fn paddle(run: &Match, side: Side) -> EntityId {
    run.game().playfield.paddle(side).unwrap()
}
/// The sheet on a tong, and the one laid over him if he wears anything.
fn grip(run: &Match, side: Side) -> String {
    let (tong, grips) = (paddle(run, side), &run.game().sheets.grips);
    let bare = grips.path_of(run.world().get::<Sprite>(tong).unwrap().texture_handle);
    match run.world().get::<WornSprite>(tong) {
        Some(worn) => format!("{bare} in {}", grips.path_of(worn.texture_handle)),
        None => bare.to_string(),
    }
}

fn change_bow(run: &mut Match, side: Side, direction: KeyCode, save: bool) {
    run.tap(ArrowDown);
    run.tap(Enter);
    assert!(run.game().wardrobe.as_ref().unwrap().is_open());
    if side == Side::Right {
        run.tap(ArrowRight);
    }
    run.tap(ArrowDown);
    run.tap(ArrowDown);
    run.tap(direction);
    if save {
        for _ in 0..4 {
            run.tap(ArrowUp);
        }
        run.tap(Enter);
        if run.game().wardrobe.as_ref().unwrap().is_open() {
            run.tap(Enter);
        }
    } else {
        run.tap(Escape);
    }
    assert!(!run.game().wardrobe.as_ref().unwrap().is_open());
    assert!(run.game().pause.is_active());
}

#[test]
fn both_players_can_change_bow_mid_grab_keep_the_same_aim_and_score() {
    for (side, other, approach, grasp, aim, home) in [
        (
            Side::Left,
            Side::Right,
            KeyD,
            Space,
            ArrowLeft,
            KeyA,
        ),
        (
            Side::Right,
            Side::Left,
            KeyJ,
            Enter,
            KeyH,
            KeyL,
        ),
    ] {
        let mut run = in_a_match();
        run.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
        run.step(FRAME, &[KeyPressed(approach)]);
        run.steps(23, FRAME);
        run.step(FRAME, &[KeyReleased(approach)]);
        run.step(FRAME, &[KeyPressed(grasp)]);
        let actor = paddle(&run, side);
        let patty = run.game().balls.primary.unwrap();
        assert_eq!(run.game().tongs.get(side).held, Some(patty));
        run.step(FRAME, &[KeyReleased(grasp), KeyPressed(Escape)]);
        run.step(FRAME, &[KeyReleased(Escape)]);
        let state = |run: &Match| {
            let control = run.game().tongs.get(side);
            let pose = run.world().get::<SpriteAnimation>(actor).unwrap();
            let transform = run.world().get::<Transform2D>(actor).unwrap();
            (
                (
                    control.aim,
                    control.target,
                    control.held,
                    control.protection,
                    control.jaw,
                    control.closed,
                ),
                pose.current_clip.clone(),
                pose.current_frame,
                pose.time_accumulator,
                run.world().get::<Sprite>(actor).unwrap().tex_region,
                transform.rotation,
                transform.position,
                entity_position(run.world(), patty),
                run.game().physics.get_body_velocity(patty),
                (run.game().score.left, run.game().score.right),
                grip(run, other),
            )
        };
        let before = state(&run);
        assert_eq!(before.1, Some(TONG_CLOSING.to_string()));
        let bare = grip(&run, side);
        change_bow(&mut run, side, ArrowRight, true);
        assert_eq!(state(&run), before);
        let tied = grip(&run, side);
        assert_ne!(tied, bare);
        run.tap(Escape);
        run.step(FRAME, &[KeyPressed(aim), KeyPressed(home)]);
        run.steps(60, FRAME);
        assert_eq!(
            (run.game().score.left, run.game().score.right),
            if side == Side::Left { (0, 1) } else { (1, 0) },
            "carried onto its own grill, it is the rival's point"
        );
        assert_eq!(grip(&run, side), tied);
        run.step(FRAME, &[KeyReleased(aim), KeyReleased(home)]);
        run.context(|game, ctx| game.start_match(ctx));
        assert_eq!(grip(&run, side), tied);
        run.tap(Escape);
        change_bow(&mut run, side, ArrowLeft, false);
        assert_eq!(grip(&run, side), tied);
        run.tap(Escape);
        run.tap(Escape);
        change_bow(&mut run, side, ArrowLeft, true);
        assert_eq!(grip(&run, side), bare);
    }
}

#[test]
fn a_right_grip_prepared_at_title_is_reserved_for_local_two_player_matches() {
    let mut run = booted(config());
    highlight(&mut run, TitleItem::Players);
    for key in [
        Enter, ArrowRight, ArrowDown, ArrowDown, ArrowDown, ArrowDown, ArrowRight, ArrowUp,
        ArrowUp, ArrowUp, ArrowUp, ArrowUp, ArrowUp, Enter, Enter,
    ] {
        run.tap(key);
    }
    assert_eq!(
        run.game().state,
        GameState::TitleScreen {
            selection: title_index(TitleItem::Players)
        }
    );
    assert!(!run.game().wardrobe.as_ref().unwrap().is_open());
    run.game_mut().settings.mode = GameMode::SinglePlayer;
    run.context(|game, ctx| game.start_match(ctx));
    run.step(FRAME, &[]);
    let bare = grip(&run, Side::Left);
    assert_eq!(grip(&run, Side::Right), bare);
    start_two_player_match(&mut run);
    let ice = grip(&run, Side::Right);
    assert_ne!(ice, bare);
    assert_eq!(ice, ICE_MUSTARD);
    run.tap(Escape);
    run.tap(ArrowDown);
    run.tap(Enter);
    assert!(run.game().wardrobe.as_ref().unwrap().is_open());
    run.tap(ArrowDown);
    run.tap(ArrowRight);
    run.step(
        FRAME,
        &[RemotePlayerUpdated {
            player: PlayerId::P2,
            action_mask: 0,
            move_x: 0.,
            move_y: 0.,
        }],
    );
    assert!(!run.game().wardrobe.as_ref().unwrap().is_open());
    assert_eq!(grip(&run, Side::Left), bare);
    assert_eq!(grip(&run, Side::Right), bare);
    run.step(FRAME, &[RemotePlayerCleared(PlayerId::P2)]);
    assert_eq!(grip(&run, Side::Right), ice);
}

#[test]
fn kickoff_controls_clear_both_player_badges_and_the_court() {
    use engine_core::test_support::DrawCommand;
    for (width, height) in [(480, 360), (640, 480), (800, 600), (1024, 768)] {
        let mut run = booted(config().with_size(width, height));
        start_two_player_match(&mut run);
        let center = height as f32 * 0.5;
        for expected in ["move", "patty", "pause", "to grip"] {
            let lines = run
                .ui_commands()
                .iter()
                .filter_map(|command| match command {
                    DrawCommand::Text { data, .. } if data.text.contains(expected) => {
                        data.glyph_bounds()
                    }
                    _ => None,
                });
            assert!(lines.clone().next().is_some(), "{expected}");
            for line in lines {
                assert!(line.left() >= 6. && line.right() <= width as f32 - 6.);
                assert!(line.top() >= 40. && line.bottom() < height as f32);
                assert!(line.bottom() <= center - 42. || line.top() >= center + 36.);
            }
        }
    }
}

#[test]
fn the_boost_and_chaos_banner_follow_the_score_into_the_scene_panel() {
    use engine_core::test_support::DrawCommand;
    let mut run = in_a_match();
    run.context(|game, ctx| {
        game.state = GameState::Playing;
        game.settings.chaos = ChaosMode::Insane;
        game.power_ups.speed_boost.start(3.);
        let mut centers = |origin| {
            ctx.ui.begin_frame(ctx.input, ctx.window_size);
            ctx.clip_engine_ui(Rect::from_pos_size(origin, Vec2::new(480., 360.)));
            game.draw_ui(ctx);
            ctx.ui.end_frame();
            ["P1   ", "INSANE", "SPEED BOOST"].map(|label| {
                ctx.ui
                    .draw_list()
                    .commands()
                    .iter()
                    .find_map(|command| match command {
                        DrawCommand::Text { data, .. } if data.text.contains(label) => {
                            data.glyph_bounds().map(|bounds| bounds.center())
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("missing {label}"))
            })
        };
        let offset = Vec2::new(181., 73.);
        let before = centers(Vec2::ZERO);
        let after = centers(offset);
        for (start, end) in before.into_iter().zip(after) {
            assert!((end - start).distance(offset) < 1.);
        }
    });
}

#[test]
fn the_first_match_uses_distinct_guest_grips_or_their_saved_bows() {
    use crate::constants::{TONG_LEFT, TONG_RIGHT};
    const CANDY_BERRY: &str = "sprites/ai_tong_candy_3d.png in sprites/ai_tong_berry_3d.png";
    use engine_core::players::{Outfit, Roster, Seat};
    for saved in [false, true] {
        let mut run = booted(config());
        let expected = if saved {
            let mut roster = Roster::default();
            let mut draft = roster.players().clone();
            let pip = draft
                .create("Pip", Outfit::new("ice", Some("mustard")))
                .unwrap();
            let rue = draft
                .create("Rue", Outfit::new("candy", Some("berry")))
                .unwrap();
            draft.select(Seat::One, Some(pip)).unwrap();
            draft.select(Seat::Two, Some(rue)).unwrap();
            roster.apply(&draft).unwrap();
            run.context(|game, ctx| {
                let candy = game.sheets.grips.sheet(TONG_LEFT.path);
                game.wardrobe = Some(crate::grips::load_for_roster(ctx, candy, roster));
            });
            [ICE_MUSTARD, CANDY_BERRY]
        } else {
            [TONG_LEFT.path, TONG_RIGHT.path]
        };
        for key in [ArrowDown, Enter, Enter] {
            run.tap(key);
        }
        assert_eq!([grip(&run, Side::Left), grip(&run, Side::Right)], expected);
    }
}
