//! All on-screen text: menu screens, the achievements page, and the in-match
//! HUD (score, banners, serve/game-over prompts). Menu screens draw inside
//! the engine's `MenuPanel` window chrome, styled from the chaos theme.
//!
//! Every player-facing string goes through `ctx.strings.tr(...)` — the title
//! menu's Language item cycles locales (English/Pirate; Pirate also swaps
//! the font via its locale file's `font` field).

use engine_core::prelude::*;
use crate::achievements::DISPLAY_SECTIONS;
use crate::menu::{achievements_panel, chaos_panel, difficulty_panel, TitleItem, TITLE_ITEMS};
use crate::types::*;

/// Pixel height of the full achievements list (headers + rows + gaps).
pub(crate) fn achievements_content_height() -> f32 {
    DISPLAY_SECTIONS
        .iter()
        .map(|(_, ids)| 22.0 + ids.len() as f32 * 36.0 + 6.0)
        .sum()
}

/// How far the achievements page can scroll: content height minus the
/// window's item viewport (panel minus title block, unlocked line, hint).
pub(crate) fn achievements_max_scroll(window_size: Vec2) -> f32 {
    let rect = achievements_panel("", window_size).panel_rect();
    let viewport = (rect.height - 130.0).max(0.0);
    (achievements_content_height() - viewport).max(0.0)
}

/// The localized line under `key`, naming the controls as now bound: `{p1_move}` and
/// `{p2_move}` are each player's movement keys, `{p1}` and `{p2}` each player's `Action1`.
fn control_prompt(ctx: &GameContext, players: &InputSettings, key: &str) -> String {
    let mut line = ctx.strings.tr(key).to_string();
    for (player, name) in [(PlayerId::P1, "p1"), (PlayerId::P2, "p2")] {
        let label = |action| players.prompt_label(player, action);
        let movement =
            [GameAction::MoveUp, GameAction::MoveLeft, GameAction::MoveDown, GameAction::MoveRight].map(label);
        let separator = if movement.iter().all(|key| key.chars().count() == 1) { "" } else { " " };
        line = line
            .replace(&format!("{{{name}_move}}"), &movement.join(separator))
            .replace(&format!("{{{name}}}"), &label(GameAction::Action1));
    }
    line
}

impl PongGame {
    fn menu_style(&self) -> MenuStyle {
        MenuStyle::from_theme(&self.current_theme())
    }

    pub(crate) fn draw_ui(&self, ctx: &mut GameContext) {
        match &self.state {
            GameState::TitleScreen { selection } => self.draw_title(ctx, *selection),
            GameState::DifficultySelect { selection } => self.draw_difficulty(ctx, *selection),
            GameState::ChaosSelect { selection } => self.draw_chaos(ctx, *selection),
            GameState::Achievements => self.draw_achievements(ctx),
            _ => self.draw_gameplay_hud(ctx),
        }
    }

    fn draw_title(&self, ctx: &mut GameContext, selection: u8) {
        let style = self.menu_style();
        let strings = &ctx.strings;
        let title = strings.tr("title.window").to_string();
        // Same row list the input half dispatches on — keep them in sync
        // by construction (the wasm build has no Achievements row).
        let items: Vec<String> = TITLE_ITEMS
            .iter()
            .map(|item| match item {
                TitleItem::SinglePlayer => strings.tr("title.single").to_string(),
                TitleItem::TwoPlayer => strings.tr("title.two").to_string(),
                TitleItem::Achievements => strings.tr("title.achievements").to_string(),
                TitleItem::Settings => strings.tr("title.settings").to_string(),
                TitleItem::Language => format!(
                    "{}: {}",
                    strings.tr("title.language"),
                    strings.current_display_name()
                ),
                TitleItem::Exit => strings.tr("title.exit").to_string(),
            })
            .collect();
        let hint = strings.tr("title.hint").to_string();

        let layout = title_layout(&title, ctx.window_size, self.title_art.as_ref(), &crate::constants::TITLE_MENU);
        draw_title_art(ctx.ui, ctx.window_size, &layout, self.title_art.as_ref());
        let panel = layout.panel;
        let mut y = panel.begin(ctx.ui, &style);
        for (i, item) in items.iter().enumerate() {
            y = panel.item(ctx.ui, y, item, i as u8 == selection, &style);
        }
        panel.hint(ctx.ui, &hint, &style);
        if self.settings_menu.is_open() {
            self.settings_menu.draw_in_context(ctx, &style);
        }
    }

    fn draw_achievements(&self, ctx: &mut GameContext) {
        let style = self.menu_style();
        let total = ctx.achievements.total();
        let unlocked = ctx.achievements.unlocked_count();

        // Tall window covering most of the screen; the section list draws
        // left-aligned inside its bounds.
        let window_title = ctx.strings.tr("ach.window").to_string();
        let panel = achievements_panel(&window_title, ctx.window_size);
        let first_y = panel.begin(ctx.ui, &style);
        let rect = panel.panel_rect();

        let unlocked_word = ctx.strings.tr("ach.unlocked").to_string();
        ctx.ui.label_centered(
            &format!("{unlocked} / {total} {unlocked_word}"),
            Vec2::new(ctx.window_size.x / 2.0, first_y - 8.0),
        );

        let left = rect.x + 28.0;
        // Scroll window: rows outside [content_top, content_bottom] are
        // culled — immediate-mode text would otherwise overpaint the title
        // and hint (the panel does not clip).
        let content_top = first_y + 12.0;
        let content_bottom = rect.y + rect.height - 52.0;
        let mut y = first_y + 18.0 - self.achievements_scroll;

        let locked_color = Color::new(0.45, 0.45, 0.5, 1.0);
        let unlocked_color = Color::new(1.0, 0.85, 0.25, 1.0);
        let desc_color = Color::new(0.75, 0.75, 0.8, 1.0);
        let header_color = Color::new(0.6, 0.75, 1.0, 1.0);

        for (section_key, ids) in DISPLAY_SECTIONS {
            if y >= content_top && y <= content_bottom {
                let section = ctx.strings.tr(section_key).to_string();
                ctx.ui.label_styled(&section, Vec2::new(left, y), header_color, 16.0);
            }
            y += 22.0;
            for id in *ids {
                let is_unlocked = ctx.achievements.is_unlocked(id);
                // Registry always has entries for these ids (registered in `register_achievements`).
                let Some(ach) = ctx.achievements.get(id) else { continue };

                let (marker, name_color) = if is_unlocked {
                    ("[X]", unlocked_color)
                } else {
                    ("[ ]", locked_color)
                };

                let (name, desc) = if !is_unlocked && ach.hidden {
                    (
                        ctx.strings.tr("ach.hidden_name").to_string(),
                        ctx.strings.tr("ach.hidden_desc").to_string(),
                    )
                } else {
                    (ach.name.clone(), ach.description.clone())
                };

                if y >= content_top && y + 16.0 <= content_bottom {
                    ctx.ui.label_styled(
                        &format!("{marker} {name}"),
                        Vec2::new(left + 8.0, y),
                        name_color,
                        14.0,
                    );
                    ctx.ui.label_styled(&desc, Vec2::new(left + 52.0, y + 16.0), desc_color, 12.0);
                }
                y += 36.0;
            }
            y += 6.0;
        }

        // Overflow markers: show which directions still have content.
        let marker_x = rect.x + rect.width - 34.0;
        if self.achievements_scroll > 0.0 {
            ctx.ui.label_styled("^", Vec2::new(marker_x, content_top + 4.0), desc_color, 14.0);
        }
        if self.achievements_scroll < achievements_max_scroll(ctx.window_size) {
            ctx.ui.label_styled("v", Vec2::new(marker_x, content_bottom + 12.0), desc_color, 14.0);
        }

        let hint = ctx.strings.tr("ach.hint").to_string();
        panel.hint(ctx.ui, &hint, &style);
    }

    fn draw_difficulty(&self, ctx: &mut GameContext, selection: u8) {
        let style = self.menu_style();
        let window_title = ctx.strings.tr("diff.window").to_string();
        let panel = difficulty_panel(&window_title, ctx.window_size);
        let mut y = panel.begin(ctx.ui, &style);
        let items = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard];
        for (i, diff) in items.iter().enumerate() {
            let label = ctx.strings.tr(diff.label_key()).to_string();
            y = panel.item(ctx.ui, y, &label, i as u8 == selection, &style);
        }
        let hint = ctx.strings.tr("diff.hint").to_string();
        panel.hint(ctx.ui, &hint, &style);
    }

    fn draw_chaos(&self, ctx: &mut GameContext, selection: u8) {
        let style = self.menu_style();
        let window_title = ctx.strings.tr("chaos.window").to_string();
        let panel = chaos_panel(&window_title, ctx.window_size);
        let mut y = panel.begin(ctx.ui, &style);
        for (i, mode) in ChaosMode::ALL.iter().enumerate() {
            let label = ctx.strings.tr(chaos_label_key(*mode)).to_string();
            y = panel.item(ctx.ui, y, &label, i as u8 == selection, &style);
        }

        let hint_key = match ChaosMode::ALL[selection as usize] {
            ChaosMode::Normal => "chaos.normal.desc",
            ChaosMode::Insane => "chaos.insane.desc",
            ChaosMode::Ridiculous => "chaos.ridiculous.desc",
            ChaosMode::Insiculous => "chaos.insiculous.desc",
        };
        let hint = ctx.strings.tr(hint_key).to_string();
        panel.hint(ctx.ui, &hint, &style);
    }

    fn draw_gameplay_hud(&self, ctx: &mut GameContext) {
        let cx = ctx.window_size.x / 2.0;
        let cy = ctx.window_size.y / 2.0;

        let score_text = match self.settings.mode {
            GameMode::SinglePlayer => format!(
                "{} {}  :  {} {}",
                ctx.strings.tr("hud.you"), self.score.left,
                self.score.right, ctx.strings.tr("hud.cpu"),
            ),
            GameMode::TwoPlayer => format!(
                "{} {}  :  {} {}",
                ctx.strings.tr("hud.p1"), self.score.left,
                self.score.right, ctx.strings.tr("hud.p2"),
            ),
        };
        // y is the text BASELINE: the top wall spans screen y 0..20 and the
        // bottom wall (window_h-20)..window_h, so keep glyphs clear of both.
        let panel = Color::new(0.075, 0.06, 0.12, 0.94);
        let cream = Color::new(1.0, 0.96, 0.82, 1.0);
        ctx.ui
            .rect_rounded(Rect::new(cx - 96.0, 4.0, 192.0, 30.0), panel, 8.0);
        ctx.ui
            .label_centered_styled(&score_text, Vec2::new(cx, 25.0), cream, 18.0);

        let theme = self.current_theme();
        if let Some(banner) = theme.banner_text {
            let color = Color::new(
                theme.banner_color.x,
                theme.banner_color.y,
                theme.banner_color.z,
                theme.banner_color.w,
            );
            ctx.ui
                .label_centered_styled(banner, Vec2::new(cx, ctx.window_size.y - 36.0), color, 16.0);
        }

        if self.power_ups.speed_boost.active() {
            let boost_text = format!(
                "{} {:.1}s",
                ctx.strings.tr("hud.speed_boost"),
                self.power_ups.speed_boost.remaining(),
            );
            ctx.ui.label_centered(&boost_text, Vec2::new(cx, 68.0));
        }

        match &self.state {
            GameState::Serving => {
                let grip = if crate::menu::jaws_toggle(ctx.settings) {
                    "help.toggle"
                } else {
                    "help.hold"
                };
                let mut lines = vec!["serve.prompt", "help.p1"];
                if self.settings.mode == GameMode::TwoPlayer {
                    lines.push("help.p2");
                }
                lines.extend(["help.pad", grip, "help.bat", "serve.pause"]);
                ctx.ui
                    .rect_rounded(Rect::new(cx - 256.0, cy - 174.0, 512.0, 132.0), panel, 12.0);
                let lower_height = 29.0 * (lines.len() - 4) as f32 + 17.0;
                ctx.ui
                    .rect_rounded(Rect::new(cx - 256.0, cy + 36.0, 512.0, lower_height), panel, 12.0);
                for (index, key) in lines.into_iter().enumerate() {
                    let y = if index < 4 {
                        cy - 145.0 + index as f32 * 29.0
                    } else {
                        cy + 62.0 + (index - 4) as f32 * 29.0
                    };
                    let line = control_prompt(ctx, &ctx.players.for_match(self.settings.mode == GameMode::SinglePlayer), key);
                    ctx.ui.label_centered_styled(&line, Vec2::new(cx, y), cream, 18.0);
                }
            }
            GameState::GameOver { left_wins } => {
                let msg_key = match (self.settings.mode, *left_wins) {
                    (GameMode::SinglePlayer, true) => "over.you_win",
                    (GameMode::SinglePlayer, false) => "over.cpu_wins",
                    (GameMode::TwoPlayer, true) => "over.p1_wins",
                    (GameMode::TwoPlayer, false) => "over.p2_wins",
                };
                let msg = ctx.strings.tr(msg_key).to_string();
                let again = control_prompt(ctx, &ctx.players.for_match(self.settings.mode == GameMode::SinglePlayer), "over.again");
                let hint = ctx.strings.tr("over.hint").to_string();
                let style = self.menu_style();
                let panel = MenuPanel::new(&msg, Vec2::new(cx, cy), 340.0, 1);
                let y = panel.begin(ctx.ui, &style);
                panel.line(ctx.ui, y, &again, &style);
                panel.hint(ctx.ui, &hint, &style);
            }
            _ => {}
        }

        if self.pause.is_active() {
            let style = self.menu_style();
            let text = |key: &str| ctx.strings.tr(key).to_string();
            let title = text("pause.title");
            let items = ["pause.resume", "pause.restart", "pause.quit_title", "pause.exit_game"].map(text);
            let hint = text("pause.hint");
            let labels = PauseMenuLabels {
                title: &title,
                items: items.each_ref().map(String::as_str),
                hint: &hint,
            };
            self.pause.draw_labeled_with_settings(ctx, &style, &labels);
        }
    }
}
