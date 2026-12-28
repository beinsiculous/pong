//! The in-match update loop, split by responsibility:
//!
//! - [`paddles`] — player input and CPU AI paddle movement
//! - [`jaws`] — the jaws' intent and the collider the frame wears
//! - [`balls`] — ball velocity maintenance, extra-ball spawning/teardown
//! - [`patties`] — what a patty's face says about how he moves
//! - [`scoring`] — goal detection, point awards, win condition
//! - [`flow`] — match lifecycle (serve, game over, reset, entity visibility)

mod balls;
mod flow;
mod grip;
mod jaws;
mod paddles;
mod patties;
mod scoring;

pub(crate) use jaws::drive_tong;
pub(crate) use patties::{act_out, register_patty_motion, settle, PattyMotion};

use engine_core::prelude::*;
use crate::constants::*;
use crate::types::*;

pub(crate) fn entity_position(world: &World, entity: EntityId) -> Option<Vec2> {
    world.get::<Transform2D>(entity).map(|t| t.position)
}

#[cfg(test)]
pub(crate) fn entity_y(world: &World, entity: EntityId) -> f32 {
    world.get::<Transform2D>(entity).map(|t| t.position.y).unwrap_or(0.0)
}

impl PongGame {
    pub(crate) fn update_gameplay(&mut self, ctx: &mut GameContext) {
        if self.balls.primary.is_none()
            || self.playfield.left_paddle.is_none()
            || self.playfield.right_paddle.is_none()
        {
            return;
        }

        // F1 toggles the collider debug overlay. Magenta outlines render on
        // top of sprites so any sprite-vs-collider mismatch is obvious.
        if ctx.input.is_key_just_pressed(KeyCode::F1) && !self.pause.settings_open() {
            self.debug_colliders = !self.debug_colliders;
        }

        if matches!(self.state, GameState::Serving | GameState::Playing) && self.pause_holds(ctx, self.classic_seats()) {
            return;
        }

        self.handle_gameplay_input(ctx);
        if self.state != GameState::Playing {
            self.emit_collider_overlay(ctx);
            return;
        }
        let tongs = [
            self.playfield.left_paddle.unwrap(),
            self.playfield.right_paddle.unwrap(),
        ];
        let before = tongs.map(|tong| entity_position(ctx.world, tong).unwrap_or_default());
        let requested_speeds = self.update_paddles(ctx);
        self.physics.update(ctx.world, ctx.delta_time);
        for (index, tong) in tongs.into_iter().enumerate() {
            let displacement = entity_position(ctx.world, tong).unwrap_or_default() - before[index];
            self.music
                .movement(ctx, index, tong, displacement, requested_speeds[index]);
        }

        // Drain this frame's collision events once (take = the buffer is
        // consumed, not borrowed). Every consumer below shares this Vec, and
        // no borrow of `self.physics` is held while reacting.
        let collisions: Vec<CollisionData> = self.physics.take_collision_events();

        self.bound_patties(ctx.world);
        self.act_out_patties(ctx.world);
        self.check_goals(ctx, &collisions);
        self.check_powerup_collisions(ctx, &collisions);
        self.update_powerup_spawns(ctx);
        self.update_speed_boost(ctx);
        self.check_win_condition(ctx);

        self.emit_collider_overlay(ctx);
    }

    /// The pause gate: whether the rest of this frame belongs to the pause menu. While it is up the
    /// whole match is frozen — no physics step, no input, no timers; the overlay is drawn in the
    /// UI pass.
    fn classic_seats(&self) -> usize {
        if self.settings.mode == GameMode::TwoPlayer { CLASSIC_SEATS } else { 1 }
    }

    pub(crate) fn pause_holds(&mut self, ctx: &mut GameContext, capacity: usize) -> bool {
        let action = self.pause.update_for_match(ctx, capacity);
        if self.pause.take_players_request() {
            self.open_players(ctx, engine_core::players_menu::Entry::Pause(self.human_seats()));
        }
        ctx.time_scale = self.pause.time_scale();
        if self.pause.take_locale_changed() {
            crate::achievements::register_all(ctx.achievements, ctx.strings);
        }
        match action {
            PauseAction::Restart => { self.start_match(ctx); return true; }
            PauseAction::QuitToTitle => { self.reset_to_title(ctx.world); return true; }
            PauseAction::ExitGame => { ctx.request_exit(); return true; }
            // Skip the rest of the frame so the resuming keypress can't
            // leak into gameplay; the world unfreezes next frame.
            PauseAction::Resumed => {
                self.music.follow_pause(ctx, false);
                return true;
            }
            PauseAction::Idle => {}
        }
        self.music.follow_pause(ctx, self.pause.is_active() && !self.pause.settings_open());
        if self.pause.is_active() {
            for side in [Side::Left, Side::Right] {
                let control = self.tongs.get_mut(side);
                control.stick_reengage = false;
                control.button_reengage = false;
                control.pending_flick_throw = None;
                control.replacement_flick = None;
            }
            if let Some(playing) = &mut self.arena.playing {
                for state in &mut playing.jaw_state {
                    state.stick_reengage = false;
                    state.button_reengage = false;
                    state.pending_flick_throw = None;
                    state.replacement_flick = None;
                }
            }
            // The frozen scene stays visible under the pause overlay, and
            // so do the collider outlines.
            self.emit_collider_overlay(ctx);
        }
        self.pause.is_active()
    }

    /// Outline every collider in bright magenta while F1 is on: the only line-buffer
    /// work the game owns, drawn last, over the art.
    pub(crate) fn emit_collider_overlay(&self, ctx: &mut GameContext) {
        if self.debug_colliders {
            debug::draw_colliders(
                ctx.world, ctx.lines, DEBUG_COLLIDER_COLOR, DEBUG_COLLIDER_EMISSIVE);
        }
    }
}

#[cfg(test)]
mod scramble_tests;
