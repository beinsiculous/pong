//! Insiculous Pong — game crate.
//!
//! The library owns the whole game (`PongGame` + its `Game` impl) so both
//! entry points stay thin: `main.rs` (native window, filesystem saves,
//! optional editor) and `web_entry.rs` (wasm-bindgen start: fetch assets,
//! then the same `run_game`). This split also keeps `editor_integration`
//! behind the `editor` feature in both entry points — `main.rs` for the native
//! window, `web_entry.rs` for the browser's editor bundle.

mod achievements;
mod arena;
mod constants;
mod controls;
#[cfg(test)]
mod title_screen_tests;
mod effects;
mod gameplay;
mod heading;
mod jaw;
mod knock;
mod menu;
mod music;
#[cfg(test)]
mod music_tests;
#[cfg(test)]
mod settings_tests;
mod power_ups;
mod spawning;
#[cfg(test)]
mod touch_stick_handoff_tests;
#[cfg(test)]
mod touch_stick_order_tests;
#[cfg(test)]
mod touch_stick_tests;
#[cfg(test)]
mod touch_tests;
mod types;
mod interruption;
mod wardrobe;
mod grips;
mod player_labels;
mod ui;

#[cfg(target_arch = "wasm32")]
mod web_entry;

use engine_core::prelude::*;
use constants::*;
use spawning::*;
use types::*;

pub use types::PongGame;

/// The shared `GameConfig` for every target. Entry points add their own
/// platform extras on top (native: save paths anchored to the game dir;
/// web: localStorage keys per the engine's `docs/WEB_SAVES.md` contract).
///
/// `asset_base` must be an ANCHORED base: native callers pass an absolute
/// path (`main.rs` derives it from `game_root!()` so the cwd never
/// matters); the web entry passes the deploy URL base. Passing a bare
/// relative path like `"assets"` would silently resolve against the
/// current working directory.
pub fn game_config(asset_base: &str) -> GameConfig {
    GameConfig::new("Tong")
        .with_size(WIN_W as u32, WIN_H as u32)
        .with_clear_color(0.0, 0.0, 0.0, 1.0)
        .with_fps(60)
        // The art is 1x with nearest filtering, so snapping every sprite's origin to a
        // whole device pixel is what keeps it crisp at this window size (D1).
        .with_pixel_snap(true)
        .with_min_playfield_size()
        .with_startup_splashes(STARTUP_CARDS)
        .with_window_icon(WINDOW_ICON)
        .with_asset_base_path(asset_base)
        .with_touch_controls(
            TouchControls::new(TouchLayout::MoveAimAction)
                .with_style(TouchStyle::Sticks)
                .with_style_setting(menu::TOUCH_CONTROLS_SETTING)
                .with_aim_stick_hold(true)
                .with_button(GameAction::Action1, "Grip"),
        )
        .with_default_bindings(controls::default_bindings())
}

/// Required sheets must load at boot. The wardrobe handles missing optional grips.
fn load_sheet(assets: &mut AssetManager, spec: &SheetSpec) -> SpriteSheet {
    assets
        .load_sprite_sheet(spec.path)
        .expect("every Tong sheet ships with the game")
}

impl Game for PongGame {
    fn register_achievements(&self, achievements: &mut AchievementManager, strings: &Strings) {
        // Names and descriptions come from the locale tables; the title menu's Language item
        // re-registers on a locale switch.
        achievements::register_all(achievements, strings);
    }

    fn list_wardrobe(&self) -> engine_core::players_menu::WardrobeListing {
        grips::listing()
    }

    fn init(&mut self, ctx: &mut GameContext) {
        crate::gameplay::register_patty_motion();
        // Resolve against the configured asset base so the same relative
        // path works natively (game dir) and on the web (VFS keys).
        let font_path = std::path::Path::new(ctx.assets.base_path()).join("fonts/font.ttf");
        if let Ok(font) = ctx.ui.load_font_file(&font_path.to_string_lossy()) {
            ctx.ui.set_default_font(font);
            self.player_font = engine_core::players_menu::names::PlayerFont::capture(ctx.ui);
        }

        let tex = ctx.assets.create_solid_color(1, 1, [255, 255, 255, 255]).unwrap();
        self.sheets.white = tex.id;
        self.title_art = TitleArt::load(ctx.assets, TITLE_ART);

        let candy = load_sheet(ctx.assets, &TONG_LEFT);
        self.wardrobe = Some(grips::load(ctx, &candy, "tong"));
        self.sheets.grips = grips::GripSheets::new(candy);
        self.sheets.burger = load_sheet(ctx.assets, &BURGER);
        self.sheets.meatball = load_sheet(ctx.assets, &MEATBALL);
        self.sheets.bare_patty = load_sheet(ctx.assets, &BARE_PATTY);
        self.sheets.grill_left = load_sheet(ctx.assets, &GRILL_LEFT);
        self.sheets.grill_right = load_sheet(ctx.assets, &GRILL_RIGHT);
        self.sheets.pickup_flame = load_sheet(ctx.assets, &PICKUP_FLAME);
        self.sheets.pickup_knife = load_sheet(ctx.assets, &PICKUP_KNIFE);
        self.sheets.court = load_sheet(ctx.assets, &COURT_TILE);
        self.sheets.court_edge = load_sheet(ctx.assets, &COURT_EDGE);

        // The court first: the floor everything else stands on.
        self.playfield.court = Some(spawn_court(ctx.world, &self.sheets.court));

        // Walls: one continuous collider each, drawn by a row of 64 px strips.
        let wall_y = WIN_H / 2.0 - WALL_INSET;
        self.playfield.wall_strips.extend(spawn_wall_strips(
            ctx.world, &self.sheets.court_edge, &COURT_EDGE, "Top Wall Strip", wall_y));
        self.playfield.wall_strips.extend(spawn_wall_strips(
            ctx.world, &self.sheets.court_edge, &COURT_EDGE, "Bottom Wall Strip", -wall_y));
        spawn_wall(ctx.world, "Top Wall", wall_y);
        spawn_wall(ctx.world, "Bottom Wall", -wall_y);

        let candy = self.sheets.grips.sheet(TONG_LEFT.path);
        self.playfield.left_paddle = Some(spawn_paddle(
            ctx.world, "Left Paddle", -PADDLE_X, &TONG_LEFT, candy, Vec2::X));
        self.playfield.right_paddle = Some(spawn_paddle(
            ctx.world, "Right Paddle", PADDLE_X, &TONG_LEFT, candy, Vec2::NEG_X));
        self.playfield.left_grill = Some(spawn_grill(
            ctx.world, "Left Grill", -GRILL_X, &GRILL_LEFT, &self.sheets.grill_left));
        self.playfield.right_grill = Some(spawn_grill(
            ctx.world, "Right Grill", GRILL_X, &GRILL_RIGHT, &self.sheets.grill_right));
        let primary_ball = self.spawn_ball(ctx.world, "Ball");
        self.balls.primary = Some(primary_ball);
        self.initial_primary_ball = Some(primary_ball);

        self.playfield.left_goal = Some(spawn_goal_sensor(ctx.world, "Left Goal", -GOAL_SENSOR_X));
        self.playfield.right_goal = Some(spawn_goal_sensor(ctx.world, "Right Goal", GOAL_SENSOR_X));

        controls::settle(ctx.players);
        self.music.start(ctx);
        log::info!("tong: init complete");
    }

    fn update(&mut self, ctx: &mut GameContext) {
        self.frame_count = self.frame_count.wrapping_add(1);
        self.music.update(ctx);
        self.drop_interrupted_grips(ctx);

        if self.update_players(ctx) {
            if self.pause.is_active() {
                ctx.time_scale = self.pause.time_scale();
                self.emit_collider_overlay(ctx);
            }
            // The last press on the creator starts the match, whose pieces were hidden until now.
            self.update_entity_visibility(ctx);
            self.draw_ui(ctx);
            return;
        }
        match self.state.clone() {
            GameState::TitleScreen { selection } => self.update_title_input(ctx, selection),
            GameState::DifficultySelect { selection } => self.update_difficulty_input(ctx, selection),
            GameState::FormatSelect { selection } => self.update_format_input(ctx, selection),
            GameState::ChaosSelect { selection } => self.update_chaos_input(ctx, selection),
            GameState::Achievements => self.update_achievements_input(ctx),
            GameState::Arena => self.update_arena(ctx),
            _ => self.update_gameplay(ctx),
        }

        // After the menus: loading a save, or resetting from it, can leave aim unbound.
        controls::settle(ctx.players);
        if !self.pause.is_active() {
            self.draw_turns(ctx);
        }
        self.update_entity_visibility(ctx);
        self.draw_ui(ctx);
    }

    fn on_play_stopped(&mut self, ctx: &mut GameContext) {
        self.pause.close();
        self.settings_menu.close();
        if let Some(wardrobe) = &mut self.wardrobe {
            wardrobe.close(ctx);
        }
        self.arena.forget_match();
        self.physics.clear();
        self.music.reset_movement();
        self.playfield.dancers.clear();
        self.transient_visuals.clear();
        self.balls.extras.clear();
        self.balls.before_boost.clear();
        self.balls.speed_mult.clear();
        // A Ridiculous match may have promoted an extra ball into `primary`;
        // restore the original primary ball entity ID from `init()` without
        // relying on editable `Name` components.
        let world_entities = ctx.world.entities();
        self.balls.primary = self
            .initial_primary_ball
            .filter(|entity| world_entities.contains(entity));
        self.power_ups = PowerUpState::default();
        self.tongs = Tongs::default();
        self.score.reset();
        self.state = GameState::TitleScreen { selection: 0 };
    }
}
