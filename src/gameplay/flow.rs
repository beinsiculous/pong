//! Match lifecycle: serving, game-over input, starting/leaving a match,
//! position resets, and hiding gameplay entities while menus are up.

use engine_core::prelude::*;
use crate::constants::*;
use crate::spawning::backdrop_color;
use crate::types::*;

impl PongGame {
    /// State transitions during a match: serve from `Serving`, restart or
    /// bail to the title screen from `GameOver`. Menu (Escape/pad Start)
    /// during Serving/Playing is handled by the pause gate upstream.
    pub(crate) fn handle_gameplay_input(&mut self, ctx: &mut GameContext) {
        let primary = ctx.players.for_match(self.settings.mode == GameMode::SinglePlayer).just_activated_first(CLASSIC_SEATS, GameAction::Action1, ctx.input);
        let menu = ctx.players.just_activated_first(CLASSIC_SEATS, GameAction::Menu, ctx.input);
        match &self.state {
            GameState::Serving => {
                if self.ready(ctx) {
                    self.serve(ctx.world);
                }
            }
            GameState::GameOver { .. } => {
                if primary {
                    self.start_match(ctx);
                } else if menu {
                    self.reset_to_title(ctx.world);
                }
            }
            _ => {}
        }
    }

    fn serve(&mut self, world: &mut World) {
        self.transient_visuals.retain(|entity| world.validate_entity(entity).is_ok());
        if self.settings.chaos.is_ridiculous() {
            let extra = self.spawn_another_ball(world);
            self.balls.extras.push(extra);
            for (ball, height) in self.balls.all().into_iter().zip([-32.0, 32.0]) {
                self.physics.reset_body(ball, Vec2::new(0.0, height));
            }
        }
        self.state = GameState::Playing;
    }

    /// A match starts from a menu, a game over or the pause menu's Restart: the board
    /// laid, and the song requested again or taken back to its top (`Music::restart`).
    pub(crate) fn start_match(&mut self, ctx: &mut GameContext) {
        if self.settings.mode == GameMode::Arena {
            self.start_arena(ctx);
            return;
        }
        self.start_game(ctx.world);
        self.music.restart(ctx);
        ctx.emit_room_cue(&RoomCue::identity(PlayerId::P1, "Player 1 — Left Tong", "#3DFA7E"));
        let first_watching = if self.settings.mode == GameMode::TwoPlayer { CLASSIC_SEATS } else { 1 };
        for cue in watching_cues(first_watching) {
            ctx.emit_room_cue(&cue);
        }
        if self.settings.mode == GameMode::TwoPlayer {
            ctx.emit_room_cue(&RoomCue::identity(PlayerId::P2, "Player 2 — Right Tong", "#F5C451"));
        }
    }

    /// Begin a fresh match with the current settings: zero the score, drop all
    /// transient state, put every meatball back to idling, and wait for the serve.
    pub(crate) fn start_game(&mut self, world: &mut World) {
        self.clear_dancers(world);
        self.score.reset();
        self.clear_transient_visuals(world);
        self.destroy_all_extra_balls(world);
        self.destroy_all_powerups(world);
        self.power_ups = PowerUpState::default();
        self.balls.before_boost.clear();
        self.balls.speed_mult.clear();
        self.apply_backdrop_theme(world);
        // A restart reuses the meatball already in play: one that was still toasted when
        // the last match ended — its boost long stopped — would otherwise stay toasted
        // for good, since only the timer's expiry un-toasts.
        for ball in self.balls.all() {
            super::settle(world, ball);
        }
        // The patty left over from a split may be the bare one, and he is the first again now.
        if let Some(sprite) = self.balls.primary.and_then(|ball| world.get_mut::<Sprite>(ball)) {
            sprite.texture_handle = self.sheets.meatball.texture.id;
        }
        self.reset_positions(world);
        self.state = GameState::Serving;
    }

    pub(crate) fn reset_to_title(&mut self, world: &mut World) {
        self.leave_arena(world);
        self.clear_dancers(world);
        self.music.reset_movement();
        self.clear_transient_visuals(world);
        self.destroy_all_extra_balls(world);
        self.destroy_all_powerups(world);
        self.power_ups.speed_boost.stop();
        self.reset_positions(world);
        self.state = GameState::TitleScreen { selection: 0 };
    }

    /// Give the backdrop grid the chosen chaos mode's colour. The mode is picked after
    /// `init()` spawned the backdrop, so the colour it was born with is Normal's; this
    /// is the one themed surface left on the court, and it follows the pick from here.
    pub(crate) fn apply_backdrop_theme(&self, world: &mut World) {
        let color = backdrop_color(&self.current_theme());
        if let Some(backdrop) = self.playfield.backdrop {
            if let Some(grid) = world.get_mut::<GridBackdrop>(backdrop) {
                grid.color = color;
            }
        }
    }

    /// Drop every detached effect entity. An id the world has already dropped — a puff
    /// whose `collect` clip ran out, a fire whose lifetime expired — is skipped, so a
    /// stale list is a normal state rather than an error.
    pub(crate) fn clear_transient_visuals(&mut self, world: &mut World) {
        for entity in self.transient_visuals.drain(..) {
            world.remove_entity(&entity).ok();
        }
    }

    fn clear_dancers(&mut self, world: &mut World) {
        for dancer in self.playfield.dancers.drain(..) {
            world.remove_entity(&dancer).ok();
        }
    }

    pub(crate) fn reset_positions(&mut self, world: &mut World) {
        self.music.reset_movement();
        self.tongs = Tongs::default();
        self.tongs.right.hesitation = self.settings.difficulty.reaction_seconds();
        if let Some(ball) = self.balls.primary {
            self.physics.reset_body(ball, Vec2::ZERO);
            if let Some(transform) = world.get_mut::<Transform2D>(ball) {
                transform.position = Vec2::ZERO;
            }
            if let Some(collider) = world.get_mut::<Collider>(ball) {
                collider.is_sensor = false;
            }
        }
        for side in [Side::Left, Side::Right] {
            let Some(tong) = self.playfield.paddle(side) else {
                continue;
            };
            let control = self.tongs.get_mut(side);
            control.blocked = true;
            let start = -control.aim * PADDLE_X;
            control.target = start;
            control.observed = start;
            if let Some(transform) = world.get_mut::<Transform2D>(tong) {
                transform.position = start;
                transform.rotation = Vec2::Y.angle_to(control.aim);
            }
            self.physics
                .set_kinematic_target(tong, start, Vec2::Y.angle_to(control.aim));
        }
        self.lay_tong_jaws(world);
        // Register new bodies before the first kinematic target. Targets are not deferred.
        self.physics.update(world, 0.0);
    }

    /// Gameplay sprites only render during a match — menus get the bare court. The
    /// backdrop grid follows the same rule: it belongs to the match the way the tongs
    /// do, and it is the only thing here that is not a sprite.
    pub(crate) fn update_entity_visibility(&self, ctx: &mut GameContext) {
        let in_arena = self.state == GameState::Arena;
        let visible = !in_arena && !matches!(
            self.state,
            GameState::TitleScreen { .. }
                | GameState::DifficultySelect { .. }
                | GameState::FormatSelect { .. }
                | GameState::ChaosSelect { .. }
                | GameState::Achievements
        );
        let entities = [self.playfield.left_paddle, self.playfield.right_paddle].into_iter().flatten()
            .chain(self.balls.all())
            .chain(self.playfield.wall_strips.iter().copied())
            .chain(self.playfield.left_grill)
            .chain(self.playfield.right_grill)
            .chain(self.power_ups.active.entities());
        set_sprites_visible(ctx.world, self.transient_visuals.iter().copied(), visible || in_arena);
        set_sprites_visible(ctx.world, entities, visible);
        if let Some(backdrop) = self.playfield.backdrop {
            if let Some(grid) = ctx.world.get_mut::<GridBackdrop>(backdrop) {
                grid.visible = visible || in_arena;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spawning::{goal_fire_machine, spawn_effect};

    /// A one-cell sheet carrying the meatball's clip names, so the machines that run
    /// against it select a clip the engine knows.
    fn meatball_sheet() -> SpriteSheet {
        SpriteSheet {
            texture: TextureHandle { id: 1 },
            grid: SheetGrid::new(1, 1),
            clips: vec![
                (MEATBALL_IDLE.to_string(), AnimationClip::new(vec![0], 10.0)),
                (MEATBALL_TOASTED.to_string(), AnimationClip::new(vec![0], 10.0)),
                (MEATBALL_ON_FIRE.to_string(), AnimationClip::new(vec![0], 10.0)),
            ],
            path: String::new(),
        }
    }

    /// The state `score_ball` leaves behind: a fresh meatball served, and the fire its
    /// point lit.
    fn scored_goal() -> (PongGame, World, EntityId) {
        let mut world = World::new();
        let mut game = PongGame::default();
        game.sheets.meatball = meatball_sheet();
        game.balls.primary = Some(game.spawn_ball(&mut world, "Ball"));
        game.state = GameState::Serving;

        let fire = spawn_effect(
            &mut world, "Goal Fire", &MEATBALL, &game.sheets.meatball, Vec2::ZERO,
            goal_fire_machine(), Some(GOAL_FIRE_LIFETIME));
        game.transient_visuals.push(fire);
        (game, world, fire)
    }

    #[test]
    fn test_a_goal_fire_outlasts_an_immediate_kickoff() {
        let (mut game, mut world, fire) = scored_goal();

        // A goal calls `respawn_for_serve` in the same frame it scores; the fire is not
        // that function's to clear.
        game.respawn_for_serve(&mut world);
        assert!(world.entities().contains(&fire), "the fire burns on through Serving");
        assert_eq!(game.state, GameState::Serving);

        game.serve(&mut world);
        assert!(world.entities().contains(&fire));
        LifetimeSystem.update(&mut world, GOAL_FIRE_LIFETIME + 0.1);
        assert!(!world.entities().contains(&fire));
        game.serve(&mut world);
        assert!(game.transient_visuals.is_empty());
    }

    #[test]
    fn test_a_goal_fire_expires_on_its_own_with_another_ball_still_live() {
        let (mut game, mut world, fire) = scored_goal();
        let extra = game.spawn_ball(&mut world, "Ball 2");
        game.balls.extras.push(extra);

        // A test may own an engine system the game must not: the frame tail already
        // runs lifetimes, and a second one would halve every lifetime in play.
        let mut lifetimes = LifetimeSystem;
        lifetimes.update(&mut world, GOAL_FIRE_LIFETIME - 0.1);
        assert!(world.entities().contains(&fire), "still burning just before its time");

        lifetimes.update(&mut world, 0.2);
        assert!(!world.entities().contains(&fire), "the fire ends itself");
        assert!(world.entities().contains(&extra), "and takes nothing else with it");
    }

    #[test]
    fn test_starting_a_match_gives_the_backdrop_the_chosen_modes_colour() {
        use crate::spawning::spawn_backdrop;
        let mut world = World::new();
        let mut game = PongGame::default();
        // Spawned as `init()` spawns it: with whatever mode the game booted in.
        let born_with = game.current_theme();
        game.playfield.backdrop = Some(spawn_backdrop(&mut world, &born_with));

        game.settings.chaos = ChaosMode::Insane;
        game.start_game(&mut world);

        let grid = world.get::<GridBackdrop>(game.playfield.backdrop.expect("backdrop")).expect("grid");
        assert_eq!(grid.color, backdrop_color(&game.current_theme()), "the pick reaches the grid");
        assert_ne!(grid.color, backdrop_color(&born_with), "and it is not the boot mode's colour");
    }

    #[test]
    fn test_clearing_the_transient_visuals_tolerates_an_effect_that_already_despawned() {
        let (mut game, mut world, fire) = scored_goal();
        world.remove_entity(&fire).ok();

        // The list is allowed to be stale: an effect ends itself, and the game only
        // finds out when it tries to clear it.
        game.clear_transient_visuals(&mut world);

        assert!(game.transient_visuals.is_empty());
    }
}
