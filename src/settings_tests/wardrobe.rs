//! Exercise the live jaw, including the grip ownership the pause menu must not steal.
use super::*;
use engine_core::{
    players::{Outfit, Roster, Seat},
    test_support::{zap_and_boo, SavedPlayers},
};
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

/// From pause, give a tong a piece of gear.
fn change_bow(run: &mut Match, side: Side, bow: &str) {
    run.tap(ArrowDown);
    run.tap(Enter);
    assert!(run.game().wardrobe.as_ref().unwrap().is_open());
    let seat = if side == Side::Left { Seat::One } else { Seat::Two };
    run.dress_on_player_screen(Some(seat), &[["Gear", bow]]);
    assert!(!run.game().wardrobe.as_ref().unwrap().is_open());
    assert!(run.game().pause.is_active());
}

fn with_players(run: &mut Match, roster: Roster) {
    run.context(|game, ctx| {
        let candy = game.sheets.grips.sheet(crate::constants::TONG_LEFT.path);
        game.wardrobe = Some(crate::grips::load_for_roster(ctx, candy, roster));
    });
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
        change_bow(&mut run, side, "Mustard bow");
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
        change_bow(&mut run, side, "None");
        assert_eq!(grip(&run, side), bare);
    }
}

#[test]
fn a_right_grip_prepared_at_title_is_reserved_for_local_two_player_matches() {
    let mut run = booted(config());
    with_players(&mut run, zap_and_boo([Outfit::new("candy", None), Outfit::new("ice", None)]));
    highlight(&mut run, TitleItem::Players);
    run.tap(Enter);
    run.choose_on_player_screen("Continue");
    run.dress_on_player_screen(Some(Seat::Two), &[["Gear", "Mustard bow"]]);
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
    for name in ["Gear", "Bell"] {
        run.choose_on_player_screen(name);
    }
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
            ["P1", "INSANE", "SPEED BOOST"].map(|label| {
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

#[test]
fn a_first_match_waits_for_the_creator_and_saved_players_just_load() {
    let saved = SavedPlayers::new("tong");
    let launch = || {
        let mut run = booted(config());
        with_players(&mut run, saved.roster());
        for key in [ArrowDown, Enter, Enter] {
            run.tap(key);
        }
        run
    };
    let mut run = launch();
    assert!(run.player_screen_is_open());
    assert!(matches!(run.game().state, GameState::ChaosSelect { .. }));
    run.tap(Escape);
    assert!(matches!(run.game().state, GameState::ChaosSelect { .. }), "leaving starts nothing");
    run.tap(Enter);
    assert!(run.press_through_the_creator() > 2);
    assert_eq!(run.game().state, GameState::Serving);
    assert_eq!(launch().game().state, GameState::Serving);
}

#[test]
fn players_go_by_their_codes_and_colors_on_every_screen() {
    use engine_core::test_support::DrawCommand;
    let mut run = booted(config());
    with_players(&mut run, zap_and_boo([Outfit::new("ice", None), Outfit::new("candy", None)]));
    run.step(FRAME, &[]);
    assert_eq!(run.texts_naming_a_seat(), [""; 0]);
    for key in [ArrowDown, Enter, Enter] {
        run.tap(key);
    }
    for (label, player) in [("ZAP", PlayerId::P1), ("BOO", PlayerId::P2)] {
        let color = run.context(|_, ctx| ctx.identities.color(player).color());
        let is_colored = run.ui_commands().iter().any(|command| {
            matches!(command, DrawCommand::Text { data, .. } if data.text == label && data.color == color)
        });
        assert!(is_colored && run.draws_text(label), "{label}");
    }
    assert!(run.draws_text("0 : 0   "));
    assert_eq!(run.context(|_, ctx| ctx.identities.color(PlayerId::P2).id()), "mint");
    assert_eq!(run.texts_naming_a_seat(), [""; 0]);
    run.game_mut().state = GameState::GameOver { left_wins: false };
    run.step(FRAME, &[]);
    assert!(run.draws_text("BOO WINS!"));
    assert_eq!(run.texts_naming_a_seat(), [""; 0]);
}

#[test]
fn the_court_is_in_the_first_frame_after_the_creator() {
    let saved = SavedPlayers::new("pong-first-frame");
    let mut run = booted(config());
    with_players(&mut run, saved.roster());
    for key in [ArrowDown, Enter, Enter] {
        run.tap(key);
    }
    assert!(run.player_screen_is_open());
    for _ in 0..40 {
        run.step(FRAME, &[KeyPressed(Enter)]);
        if run.game().state == GameState::Serving {
            break;
        }
        run.step(FRAME, &[KeyReleased(Enter)]);
    }
    assert_eq!(run.game().state, GameState::Serving);
    assert!(run.world().get::<Sprite>(paddle(&run, Side::Left)).unwrap().visible);
}

#[test]
fn everything_listed_can_be_worn() {
    let listing = PongGame::default().list_wardrobe();
    assert_eq!(listing.looks.len(), 2);
    let mut run = booted(config());
    run.context(|game, ctx| game.open_players(ctx, engine_core::players_menu::Entry::Title));
    run.step(FRAME, &[]);
    run.choose_on_player_screen("Continue");
    for look in &listing.looks {
        run.choose_on_player_screen("Look");
        run.choose_on_player_screen(look.choice.label);
        for (gear, _) in &look.gear {
            run.choose_on_player_screen("Gear");
            run.choose_on_player_screen(gear.label);
        }
    }
}

#[test]
fn the_wardrobe_the_site_reads_can_be_written() {
    let folder = std::env::temp_dir().join(format!("pong-wardrobe-{}", std::process::id()));
    let written = PongGame::default().list_wardrobe().write(&folder.join("wardrobe.json"), std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/assets")), &Strings::default());
    std::fs::remove_dir_all(&folder).ok();
    written.expect("every listed sheet and clip");
}

#[test]
fn a_departing_guest_cannot_keep_a_toggle_carry_in_profile() {
    let mut run = in_a_match();
    run.context(|_, ctx| crate::menu::choose_toggled_jaws(ctx.settings));
    run.step(FRAME, &[KeyPressed(KeyJ)]);
    run.steps(23, FRAME);
    let guest = |action_mask| RemotePlayerUpdated { player: PlayerId::P2, action_mask, move_x: 0., move_y: 0. };
    run.step(FRAME, &[KeyReleased(KeyJ), guest(REMOTE_ACTION_1)]);
    assert!(run.game().tongs.right.held.is_some());
    run.step(FRAME, &[guest(0), KeyPressed(Escape)]);
    run.step(FRAME, &[KeyReleased(Escape)]);
    run.tap(ArrowDown);
    run.tap(Enter);
    assert!(run.game().wardrobe.as_ref().unwrap().is_open());
    assert!(run.game().tongs.right.held.is_some());
    run.step(FRAME, &[RemotePlayerCleared(PlayerId::P2)]);
    assert!(run.game().tongs.right.held.is_none());
    assert!(!run.game().tongs.right.closed);
}
