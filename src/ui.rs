//! All on-screen text: menu screens, the achievements page, and the in-match
//! HUD (score, banners, serve/game-over prompts). Menu screens draw inside
//! the engine's `MenuPanel` window chrome, styled from the chaos theme.
//!
//! Every player-facing string goes through `ctx.strings.tr(...)` — the title
//! menu's Language item cycles locales (English/Pirate; Pirate also swaps
//! the font via its locale file's `font` field).

use engine_core::prelude::*;
use crate::achievements::DISPLAY_SECTIONS;
use crate::menu::{achievements_panel, chaos_panel, difficulty_panel, format_panel, TitleItem, TITLE_ITEMS};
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

/// Up, left, down and right, the order a cluster of keys is named in: WASD.
const MOVEMENT: [GameAction; 4] =
    [GameAction::MoveUp, GameAction::MoveLeft, GameAction::MoveDown, GameAction::MoveRight];

/// Aim in the same order.
fn aiming() -> [GameAction; 4] {
    let [left, right, down, up] = crate::controls::AIM;
    [up, left, down, right]
}

/// The localized line under `key`, naming the controls as now bound: `{p1_move}`, `{p1_aim}`
/// and `{p1}` are player one's movement keys, aim keys and `Action1`, `{p1_name}` what they go by,
/// `{p2...}` player two's, and
/// `{pad...}` the gamepad's. Two players whose gamepads differ are both named, and one without a
/// gamepad is not.
pub(crate) fn control_prompt(ctx: &GameContext, players: &InputSettings, lone_player: bool, key: &str) -> String {
    let strings = &ctx.strings;
    let mut line = strings.tr(key).to_string();
    let seats = [(PlayerId::P1, "p1"), (PlayerId::P2, "p2")];
    for (player, name) in seats {
        line = line
            .replace(&format!("{{{name}_move}}"), &key_cluster(strings, players, player, MOVEMENT))
            .replace(&format!("{{{name}_aim}}"), &key_cluster(strings, players, player, aiming()))
            .replace(&format!("{{{name}_name}}"), &ctx.identities.label(player))
            .replace(&format!("{{{name}}}"), &players.prompt_label(player, GameAction::Action1));
    }
    let on_pads = |of: &dyn Fn(PlayerId) -> String| {
        let named: Vec<(String, String)> = seats
            .into_iter()
            .filter(|&(player, ..)| has_pad(players, lone_player, player))
            .map(|(player, _)| (ctx.identities.label(player), of(player)))
            .collect();
        match named.as_slice() {
            [(first, one), (second, other)] if one != other => format!("{first} {one}, {second} {other}"),
            _ => named.first().map(|(_, control)| control.clone()).unwrap_or_default(),
        }
    };
    line.replace("{pad_move}", &on_pads(&|player| pad_cluster(strings, players, player, MOVEMENT)))
        .replace("{pad_aim}", &on_pads(&|player| pad_cluster(strings, players, player, aiming())))
        .replace("{pad}", &on_pads(&|player| players.pad_prompt_label(player, GameAction::Action1)))
}

/// Whether `player` is a person in this match with a gamepad assigned.
fn has_pad(players: &InputSettings, lone_player: bool, player: PlayerId) -> bool {
    players.pad_of(player).is_some() && !(lone_player && player == PlayerId::P2)
}

/// Four direction keys as a person names them: "WASD", "Arrows", or one by one.
fn key_cluster(strings: &Strings, players: &InputSettings, player: PlayerId, actions: [GameAction; 4]) -> String {
    let labels = actions.map(|action| players.prompt_label(player, action));
    if labels == ["UP", "LEFT", "DOWN", "RIGHT"] {
        return strings.tr("help.arrows").to_string();
    }
    let separator = if labels.iter().all(|label| label.chars().count() == 1) { "" } else { " " };
    labels.join(separator)
}

/// Four gamepad directions the same way: a stick or the D-pad by its name when it is all four.
fn pad_cluster(strings: &Strings, players: &InputSettings, player: PlayerId, actions: [GameAction; 4]) -> String {
    use AxisDirection::{Negative, Positive};
    use GamepadAxis::{LeftStickX, LeftStickY, RightStickX, RightStickY};
    use GamepadButton::{DPadDown, DPadLeft, DPadRight, DPadUp};
    let stick = |x, y| [(y, Positive), (x, Negative), (y, Negative), (x, Positive)].map(|(axis, sign)| PlayerSource::PadAxis(axis, sign));
    let whole = [
        ("help.left_stick", stick(LeftStickX, LeftStickY)),
        ("help.right_stick", stick(RightStickX, RightStickY)),
        ("help.dpad", [DPadUp, DPadLeft, DPadDown, DPadRight].map(PlayerSource::PadButton)),
    ];
    let Some(bindings) = players.player(player) else { return String::new() };
    whole
        .iter()
        .find(|(_, sources)| actions.iter().zip(sources).all(|(&action, &source)| bindings.is_driven_by(action, source)))
        .map_or_else(
            || actions.map(|action| players.pad_prompt_label(player, action)).join(" "),
            |(name, _)| strings.tr(name).to_string(),
        )
}

/// Keep the score, kickoff tongs and both player badges visible on a short screen.
fn serve_panels(view: Rect, prompts: usize) -> [Rect; 2] {
    let center = view.center();
    let width = (view.width - 12.).clamp(24., 512.);
    let left = center.x - width * 0.5;
    let top = center.y - 42.;
    let bottom = center.y + 36.;
    let upper_height = (top - view.y - 40.).clamp(14., 132.);
    let lower_height = (view.bottom() - bottom - 8.).clamp(14., 29. * (prompts - 4) as f32 + 17.);
    [
        Rect::new(left, top - upper_height, width, upper_height),
        Rect::new(left, bottom, width, lower_height),
    ]
}

impl PongGame {
    pub(crate) fn menu_style(&self) -> MenuStyle {
        MenuStyle::from_theme(&self.current_theme())
    }

    pub(crate) fn draw_ui(&self, ctx: &mut GameContext) {
        if let Some(players) = self.wardrobe.as_ref().filter(|players| players.is_open()) {
            self.player_font
                .draw(ctx, |ctx| players.draw(ctx, |ui, preview, look| self.sheets.grips.preview(ui, preview, *look)));
        } else {
            self.draw_current_screen(ctx);
        }
        #[cfg(not(feature = "editor"))]
        {
            use engine_core::players_menu::{route_page_tab, TabUse};
            let controls = match self.state {
                GameState::Serving | GameState::Playing | GameState::GameOver { .. } => {
                    if self.settings.mode == GameMode::TwoPlayer {
                        TabUse::Actions(&[PlayerId::P1, PlayerId::P2])
                    } else {
                        TabUse::Actions(&[PlayerId::P1])
                    }
                }
                GameState::Arena => TabUse::Actions(self.arena.seats.local_players()),
                GameState::ChaosSelect { .. } if self.settings.mode == GameMode::Arena => {
                    self.arena.seats.lobby_tab_use(ctx.players)
                }
                _ => TabUse::Menu,
            };
            route_page_tab(ctx, &self.settings_menu, &self.pause, controls);
        }
    }

    fn draw_current_screen(&self, ctx: &mut GameContext) {
        match &self.state {
            GameState::TitleScreen { selection } => self.draw_title(ctx, *selection),
            GameState::DifficultySelect { selection } => self.draw_difficulty(ctx, *selection),
            GameState::FormatSelect { selection } => self.draw_format(ctx, *selection),
            GameState::ChaosSelect { selection } => self.draw_chaos(ctx, *selection),
            GameState::Achievements => self.draw_achievements(ctx),
            GameState::Arena => self.draw_arena(ctx),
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
                TitleItem::Arena => strings.tr("title.arena").to_string(),
                TitleItem::Achievements => strings.tr("title.achievements").to_string(),
                TitleItem::Players => strings.tr("players.profileTitle").to_string(),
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

        let layout = title_layout(&title, ctx.window_size, self.title_art.as_ref(), &crate::constants::TITLE_MENU, ctx.touch.menu_scale());
        draw_title_art(ctx.ui, ctx.window_size, &layout, self.title_art.as_ref());
        let panel = layout.panel;
        let mut y = panel.begin(ctx.ui, &style);
        for (i, item) in items.iter().enumerate() {
            y = panel.item(ctx.ui, y, item, i as u8 == selection, &style);
        }
        panel.hint(ctx.ui, ctx.touch.wording(&hint, ""), &style);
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

        let hint = ctx.strings.tr(ctx.touch.wording("ach.hint", "touch.back")).to_string();
        panel.hint(ctx.ui, &hint, &style);
    }

    fn draw_difficulty(&self, ctx: &mut GameContext, selection: u8) {
        let style = self.menu_style();
        let window_title = ctx.strings.tr("diff.window").to_string();
        let panel = difficulty_panel(&window_title, ctx.window_size, ctx.touch.menu_scale());
        let mut y = panel.begin(ctx.ui, &style);
        let items = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard];
        for (i, diff) in items.iter().enumerate() {
            let label = ctx.strings.tr(diff.label_key()).to_string();
            y = panel.item(ctx.ui, y, &label, i as u8 == selection, &style);
        }
        let hint = ctx.strings.tr(ctx.touch.wording("diff.hint", "touch.menu_back")).to_string();
        panel.hint(ctx.ui, &hint, &style);
    }

    fn draw_format(&self, ctx: &mut GameContext, selection: u8) {
        let style = self.menu_style();
        let title = ctx.strings.tr("arena.format").to_string();
        let panel = format_panel(&title, ctx.window_size, ctx.touch.menu_scale());
        let mut y = panel.begin(ctx.ui, &style);
        for (index, key) in ["arena.free", "arena.teams"].into_iter().enumerate() {
            let label = ctx.strings.tr(key).to_string();
            y = panel.item(ctx.ui, y, &label, index as u8 == selection, &style);
        }
        let hint = ctx.strings.tr(["arena.free.desc", "arena.teams.desc"][selection as usize]).to_string();
        panel.hint(ctx.ui, &hint, &style);
    }

    fn draw_chaos(&self, ctx: &mut GameContext, selection: u8) {
        let style = self.menu_style();
        let window_title = ctx.strings.tr("chaos.window").to_string();
        let panel = chaos_panel(&window_title, self.chaos_menu_window(ctx), ctx.touch.menu_scale());
        let mut y = panel.begin(ctx.ui, &style);
        for (i, mode) in ChaosMode::ALL.iter().enumerate() {
            let label = ctx.strings.tr(chaos_label_key(*mode)).to_string();
            y = panel.item(ctx.ui, y, &label, i as u8 == selection, &style);
        }

        let in_arena = self.settings.mode == GameMode::Arena;
        let hint_key = match ChaosMode::ALL[selection as usize] {
            ChaosMode::Normal if in_arena => "arena.normal.desc",
            ChaosMode::Insane if in_arena => "arena.insane.desc",
            ChaosMode::Normal => "chaos.normal.desc",
            ChaosMode::Insane => "chaos.insane.desc",
            ChaosMode::Ridiculous => "chaos.ridiculous.desc",
            ChaosMode::Insiculous => "chaos.insiculous.desc",
        };
        let hint = ctx.strings.tr(hint_key).to_string();
        panel.hint(ctx.ui, &hint, &style);
        if self.settings.mode == GameMode::Arena {
            self.draw_arena_lobby(ctx);
        }
    }

    fn draw_gameplay_hud(&self, ctx: &mut GameContext) {
        let view = ctx.game_ui_bounds();
        let panel = Color::new(0.075, 0.06, 0.12, 0.94);
        let cream = Color::new(1.0, 0.96, 0.82, 1.0);
        let named = |player| (ctx.identities.label(player), ctx.identities.color(player).color());
        let [(left, left_color), (right, right_color)] = match self.settings.mode {
            GameMode::SinglePlayer => ["hud.you", "hud.cpu"].map(|key| (ctx.strings.tr(key).to_string(), cream)),
            GameMode::TwoPlayer | GameMode::Arena => [PlayerId::P1, PlayerId::P2].map(named),
        };
        let score_parts = [
            (left, left_color),
            (format!("   {} : {}   ", self.score.left, self.score.right), cream),
            (right, right_color),
        ];
        // The Pirate font makes a 1 look like an apostrophe. Names and scores share the plain face.
        let score_target_size = ctx.touch.hud_font_size(18., 12.);
        let scaled = ctx.touch.menu_scale() > 1.0;
        self.player_font.draw(ctx, |ctx| {
            let widths = score_parts.each_ref().map(|(text, _)| ctx.ui.measure_text_styled(text, score_target_size).x);
            let natural_width: f32 = widths.iter().sum();
            let plate_width = if scaled {
                (natural_width + 20.).max(192.).min(view.width - 16.)
            } else {
                192.
            };
            let plate_height = if scaled {
                (score_target_size + 12.).max(30.)
            } else {
                30.
            };
            let score = Rect::new(
                view.center().x - plate_width * 0.5,
                view.y + 4.,
                plate_width,
                plate_height,
            );
            ctx.ui.rect_rounded(score, panel, 8.);
            let shrink = ((score.width - 12.) / natural_width.max(1.)).min(1.);
            let mut x = score.center().x - natural_width * shrink * 0.5;
            for ((text, color), width) in score_parts.iter().zip(widths) {
                let part = Rect::new(x, score.y, width * shrink, score.height);
                ctx.ui.label_in_bounds_styled(text, part, TextAlign::Center, *color, score_target_size * shrink, 0.);
                x += part.width;
            }
            self.draw_player_labels(ctx, panel, cream, plate_width);
        });

        let theme = self.current_theme();
        if let Some(banner) = theme.banner_text {
            let color = Color::new(
                theme.banner_color.x,
                theme.banner_color.y,
                theme.banner_color.z,
                theme.banner_color.w,
            );
            let banner_size = ctx.touch.hud_font_size(16., 12.);
            ctx.ui.label_centered_styled(
                banner,
                Vec2::new(view.center().x, view.bottom() - (20. + banner_size)),
                color,
                banner_size,
            );
        }

        if self.power_ups.speed_boost.active() {
            let boost_text = format!(
                "{} {:.1}s",
                ctx.strings.tr("hud.speed_boost"),
                self.power_ups.speed_boost.remaining(),
            );
            let boost_size = ctx.touch.hud_font_size(16., 12.);
            ctx.ui.label_centered_styled(
                &boost_text,
                Vec2::new(view.center().x, view.y + 68.),
                cream,
                boost_size,
            );
        }

        let lone_player = self.settings.mode == GameMode::SinglePlayer;
        match &self.state {
            GameState::Serving => {
                let grip = if crate::menu::jaws_toggle(ctx.settings) {
                    "help.toggle"
                } else {
                    "help.hold"
                };
                let controls_line = match ctx.touch.style() {
                    Some(TouchStyle::Sticks) => "touch.sticks",
                    Some(TouchStyle::Dpads | TouchStyle::Swipes) => "touch.pads",
                    None => "help.p1",
                };
                let mut lines = vec!["serve.prompt", controls_line];
                if self.settings.mode == GameMode::TwoPlayer {
                    lines.push("help.p2");
                }
                let names_a_pad = !(lone_player && ctx.touch.is_shown());
                if names_a_pad && [PlayerId::P1, PlayerId::P2].into_iter().any(|player| has_pad(ctx.players, lone_player, player)) {
                    lines.push("help.pad");
                }
                lines.extend([grip, "help.bat", ctx.touch.wording("serve.pause", "touch.serve")]);
                let text_size = if ctx.touch.is_shown() { 24. } else { 18. };
                let [upper, lower] = serve_panels(view, lines.len());
                for (area, prompts) in [(upper, &lines[..4]), (lower, &lines[4..])] {
                    ctx.ui.rect_rounded(area, panel, 12.);
                    let height = (area.height - 10.) / prompts.len() as f32;
                    for (index, key) in prompts.iter().enumerate() {
                        let line = control_prompt(ctx, ctx.players, lone_player, key);
                        let row = Rect::new(
                            area.x,
                            area.y + 5. + index as f32 * height,
                            area.width,
                            height,
                        );
                        let write = |ctx: &mut GameContext| {
                            let width = ctx.ui.measure_text_styled(&line, text_size).x;
                            let size = height.min(text_size * ((area.width - 20.) / width.max(1.)).min(1.));
                            ctx.ui.label_in_bounds_styled(&line, row, TextAlign::Center, cream, size, 0.);
                        };
                        // A line that names the players is in the face their codes are always in.
                        if !lone_player && ["help.p1", "help.p2", "help.pad"].contains(key) {
                            self.player_font.draw(ctx, write);
                        } else {
                            write(ctx);
                        }
                    }
                }
            }
            GameState::GameOver { left_wins } => {
                let msg_key = match (self.settings.mode, *left_wins) {
                    (GameMode::SinglePlayer, true) => "over.you_win",
                    (GameMode::SinglePlayer, false) => "over.cpu_wins",
                    (GameMode::TwoPlayer | GameMode::Arena, true) => "over.wins",
                    (GameMode::TwoPlayer | GameMode::Arena, false) => "over.wins",
                };
                let winner = ctx.identities.label(if *left_wins { PlayerId::P1 } else { PlayerId::P2 });
                let msg = ctx.strings.tr(msg_key).replace("{player}", &winner);
                let again = match ctx.touch.label(GameAction::Action1) {
                    Some(button) => ctx.strings.tr("touch.again").replace("{button}", button),
                    None => control_prompt(ctx, &ctx.players.for_match(lone_player), lone_player, "over.again"),
                };
                let hint = ctx.strings.tr(ctx.touch.wording("over.hint", "touch.over_hint")).to_string();
                let style = self.menu_style();
                let panel = MenuPanel::new(&msg, view.center(), 340.0, 1).scaled(ctx.touch.menu_scale());
                let mut y = 0.;
                if lone_player {
                    y = panel.begin(ctx.ui, &style);
                } else {
                    self.player_font.draw(ctx, |ctx| y = panel.begin(ctx.ui, &style));
                }
                panel.line(ctx.ui, y, &again, &style);
                panel.hint(ctx.ui, &hint, &style);
            }
            _ => {}
        }

        self.draw_pause(ctx);
    }

    pub(crate) fn draw_pause(&self, ctx: &mut GameContext) {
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
