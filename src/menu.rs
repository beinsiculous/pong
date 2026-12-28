//! Menu screens: navigation and selection. Match lifecycle (starting the
//! game, theming) lives in `gameplay::flow`.

use engine_core::prelude::*;
use crate::arena::Format;
use crate::types::*;

/// The title menu's rows, in order. Both halves of the menu derive from
/// `TITLE_ITEMS` (row count, navigation bound, confirm dispatch, drawn
/// labels), so adding/removing a row is a one-list change. The web build
/// drops Achievements — the site's game page shows the board instead.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TitleItem {
    SinglePlayer,
    TwoPlayer,
    Arena,
    Achievements,
    Players,
    Settings,
    Language,
    Exit,
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) const TITLE_ITEMS: &[TitleItem] = &[
    TitleItem::SinglePlayer,
    TitleItem::TwoPlayer,
    TitleItem::Arena,
    TitleItem::Achievements,
    TitleItem::Players,
    TitleItem::Settings,
    TitleItem::Language,
    TitleItem::Exit,
];
#[cfg(target_arch = "wasm32")]
pub(crate) const TITLE_ITEMS: &[TitleItem] = &[
    TitleItem::SinglePlayer,
    TitleItem::TwoPlayer,
    TitleItem::Arena,
    TitleItem::Players,
    TitleItem::Settings,
    TitleItem::Language,
    TitleItem::Exit,
];

/// Row index of `item` in this build's title menu (0 if absent).
pub(crate) fn title_index(item: TitleItem) -> u8 {
    TITLE_ITEMS.iter().position(|i| *i == item).unwrap_or(0) as u8
}

// Panel layouts shared by the input half (mouse hit-testing here) and the
// drawing half (`ui.rs`) — the geometry must match or clicks land
// beside the drawn rows. Titles only affect the label, never the layout. The
// title screen's own layout is the engine's `title_layout`, shared the same way.
pub(crate) fn achievements_panel(title: &str, window_size: Vec2) -> MenuPanel {
    MenuPanel::new(title, window_size / 2.0, window_size.x - 120.0, 15)
}
pub(crate) fn difficulty_panel(title: &str, window_size: Vec2, menu_scale: f32) -> MenuPanel {
    MenuPanel::new(title, window_size / 2.0, 360.0, 3).scaled(menu_scale)
}
pub(crate) fn format_panel(title: &str, window_size: Vec2, menu_scale: f32) -> MenuPanel {
    MenuPanel::new(title, window_size / 2.0, 440.0, Format::ALL.len()).scaled(menu_scale)
}
pub(crate) fn chaos_panel(title: &str, window_size: Vec2, menu_scale: f32) -> MenuPanel {
    MenuPanel::new(title, window_size / 2.0, 400.0, 4).scaled(menu_scale)
}

const JAWS_SETTING: &str = "jaws";
const JAWS_HOLD: &str = "hold";
const JAWS_TOGGLE: &str = "toggle";

pub(crate) const TOUCH_CONTROLS_SETTING: &str = "touch_controls";
const TOUCH_CONTROLS_STICKS: &str = "sticks";
const TOUCH_CONTROLS_DPADS: &str = "dpads";

/// Whether one press grips and the next throws, rather than a hold and its release.
pub(crate) fn jaws_toggle(settings: &SettingsManager) -> bool {
    settings.custom_text(JAWS_SETTING, JAWS_HOLD) == JAWS_TOGGLE
}

#[cfg(test)]
pub(crate) fn choose_toggled_jaws(settings: &mut SettingsManager) {
    settings.set_custom_value(JAWS_SETTING, GameSettingValue::Text(JAWS_TOGGLE.to_string()));
}

/// What the shared Settings menu shows for Tong, from the title and from the pause menu.
/// The fixed controls aim: `gameplay::paddles` reads them without going through a binding.
pub(crate) fn settings_descriptor() -> SettingsDescriptor {
    let [aim_left, aim_right, aim_down, aim_up] = crate::controls::AIM;
    SettingsDescriptor::new()
        .with_player_count(2)
        .with_actions([
            ActionLabel::new(GameAction::MoveUp, "settings.action.move_up", "Tong Up"),
            ActionLabel::new(GameAction::MoveDown, "settings.action.move_down", "Tong Down"),
            ActionLabel::new(GameAction::MoveLeft, "settings.action.move_left", "Tong Left"),
            ActionLabel::new(GameAction::MoveRight, "settings.action.move_right", "Tong Right"),
            ActionLabel::new(aim_up, "settings.action.aim_up", "Aim Up"),
            ActionLabel::new(aim_down, "settings.action.aim_down", "Aim Down"),
            ActionLabel::new(aim_left, "settings.action.aim_left", "Aim Left"),
            ActionLabel::new(aim_right, "settings.action.aim_right", "Aim Right"),
            ActionLabel::new(GameAction::Action1, "settings.action.jaws", "Work Jaws"),
        ])
        .with_custom_setting(CustomSettingSpec::cycle(
            JAWS_SETTING,
            "settings.jaws",
            "Jaws",
            vec![
                CustomSettingOption::new(JAWS_HOLD, "settings.jaws.hold", "Hold"),
                CustomSettingOption::new(JAWS_TOGGLE, "settings.jaws.toggle", "Toggle"),
            ],
            JAWS_HOLD,
        ))
        .with_custom_setting(CustomSettingSpec::cycle(
            TOUCH_CONTROLS_SETTING,
            "settings.touch_controls",
            "Touch Controls",
            vec![
                CustomSettingOption::new(TOUCH_CONTROLS_STICKS, "settings.touch_controls.sticks", "Twin Sticks"),
                CustomSettingOption::new(TOUCH_CONTROLS_DPADS, "settings.touch_controls.dpads", "D-Pads"),
            ],
            TOUCH_CONTROLS_STICKS,
        ))
        .with_default_bindings(crate::controls::default_bindings())
}

impl PongGame {
    pub(crate) fn update_title_input(&mut self, ctx: &mut GameContext, selection: u8) {
        if self.settings_menu.is_open() {
            if self.settings_menu.update(ctx).locale_changed {
                crate::achievements::register_all(ctx.achievements, ctx.strings);
            }
            return;
        }
        let input = MenuInput::read_first_seats(ctx.input, CLASSIC_SEATS);
        let mouse = title_layout("", ctx.window_size, self.title_art.as_ref(), &crate::constants::TITLE_MENU, ctx.touch.menu_scale())
            .panel
            .mouse_select(ctx.input);
        let selection = mouse.hovered.unwrap_or(selection);
        // An out-of-range stored selection (e.g. the shorter wasm menu)
        // clamps instead of panicking at the dispatch index below.
        let selection = selection.min(TITLE_ITEMS.len() as u8 - 1);
        let mut selection = input.navigate(selection, TITLE_ITEMS.len() as u8);
        if let Some(row) = mouse.clicked {
            selection = row;
        }
        self.state = GameState::TitleScreen { selection };

        if input.confirm || mouse.clicked.is_some() {
            // A Party Room guest steers these menus too, but the host's own preferences
            // answer to the devices on this machine only.
            let local_confirm = MenuInput::read_local_title_confirm(ctx.input) || mouse.clicked.is_some();
            match TITLE_ITEMS[selection as usize] {
                TitleItem::SinglePlayer => {
                    self.state = GameState::DifficultySelect { selection: 1 };
                }
                TitleItem::TwoPlayer => {
                    self.settings.mode = GameMode::TwoPlayer;
                    self.state = GameState::ChaosSelect { selection: 0 };
                }
                TitleItem::Arena => {
                    self.settings.mode = GameMode::Arena;
                    self.open_format_select();
                }
                TitleItem::Achievements => {
                    self.achievements_scroll = 0.0;
                    self.state = GameState::Achievements;
                }
                TitleItem::Players if local_confirm => {
                    self.open_players(ctx, engine_core::players_menu::Entry::Title);
                }
                TitleItem::Players => {}
                TitleItem::Settings if local_confirm => {
                    self.settings_menu.open();
                    // From this frame on, so the editor's own shortcuts never act behind it.
                    ctx.request_modal_input_capture();
                }
                TitleItem::Language if local_confirm => {
                    // Language: cycle locale, then re-register achievements
                    // so their names/descriptions pick up the new language
                    // (id-keyed insert — unlock state is untouched).
                    ctx.strings.cycle_locale();
                    ctx.settings.set_preferred_locale(Some(ctx.strings.current_locale().to_string()));
                    crate::achievements::register_all(ctx.achievements, ctx.strings);
                }
                TitleItem::Settings | TitleItem::Language => {}
                TitleItem::Exit => ctx.request_exit(),
            }
        }
    }

    pub(crate) fn update_achievements_input(&mut self, ctx: &mut GameContext) {
        let input = MenuInput::read_first_seats(ctx.input, CLASSIC_SEATS);
        // The page is taller than the window: W/S (or a pad) scroll it.
        const SCROLL_STEP: f32 = 36.0;
        if input.down {
            self.achievements_scroll += SCROLL_STEP;
        }
        if input.up {
            self.achievements_scroll -= SCROLL_STEP;
        }
        self.achievements_scroll = self
            .achievements_scroll
            .clamp(0.0, crate::ui::achievements_max_scroll(ctx.window_size));
        // Whole-window dismiss: clicks on headers/margins count too, not
        // just the row bands (the page is one big info sheet).
        let click_dismiss = achievements_panel("", ctx.window_size).clicked_inside(ctx.input);
        if input.back || input.confirm || click_dismiss {
            self.state = GameState::TitleScreen {
                selection: title_index(TitleItem::Achievements),
            };
        }
    }

    pub(crate) fn update_difficulty_input(&mut self, ctx: &mut GameContext, selection: u8) {
        let input = MenuInput::read_first_seats(ctx.input, CLASSIC_SEATS);
        let mouse = difficulty_panel("", ctx.window_size, ctx.touch.menu_scale()).mouse_select(ctx.input);
        let selection = mouse.hovered.unwrap_or(selection);
        let mut selection = input.navigate(selection, 3);
        if let Some(row) = mouse.clicked {
            selection = row;
        }
        self.state = GameState::DifficultySelect { selection };

        if input.back {
            self.state = GameState::TitleScreen { selection: 0 };
        } else if input.confirm || mouse.clicked.is_some() {
            self.settings.mode = GameMode::SinglePlayer;
            self.settings.difficulty = match selection {
                0 => Difficulty::Easy,
                1 => Difficulty::Medium,
                _ => Difficulty::Hard,
            };
            self.state = GameState::ChaosSelect { selection: 0 };
        }
    }

    /// Ask for the arena's format, on the row of the last one chosen.
    fn open_format_select(&mut self) {
        let row = Format::ALL.iter().position(|&format| format == self.settings.format).unwrap_or(0);
        self.state = GameState::FormatSelect { selection: row as u8 };
    }

    /// Everyone for themselves, or two against two. The host's to choose, like the lobby after it.
    pub(crate) fn update_format_input(&mut self, ctx: &mut GameContext, selection: u8) {
        let input = MenuInput::read_local(ctx.input);
        let mouse = format_panel("", ctx.window_size, ctx.touch.menu_scale()).mouse_select(ctx.input);
        let mut selection = input.navigate(mouse.hovered.unwrap_or(selection), Format::ALL.len() as u8);
        if let Some(row) = mouse.clicked {
            selection = row;
        }
        self.state = GameState::FormatSelect { selection };

        if input.back {
            self.arena.seats.forget_local_partner();
            self.state = GameState::TitleScreen { selection: title_index(TitleItem::Arena) };
        } else if input.confirm || mouse.clicked.is_some() {
            self.settings.format = Format::ALL[selection as usize];
            self.state = GameState::ChaosSelect { selection: 0 };
        }
    }

    /// The window the chaos menu is laid out in: all of it, or what the arena's lobby leaves.
    pub(crate) fn chaos_menu_window(&self, ctx: &GameContext) -> Vec2 {
        match self.settings.mode {
            GameMode::Arena => window_above_party_lobby(ctx.window_size, ctx.touch.menu_scale()),
            _ => ctx.window_size,
        }
    }

    pub(crate) fn update_chaos_input(&mut self, ctx: &mut GameContext, selection: u8) {
        let is_lobby = self.settings.mode == GameMode::Arena;
        if is_lobby {
            self.arena.seats.update(ctx.input, ctx.players, true);
        }
        // A party's room is filling here, so one guest's early press must not start or leave it.
        let input = if is_lobby { MenuInput::read_local(ctx.input) } else { MenuInput::read_first_seats(ctx.input, CLASSIC_SEATS) };
        let mouse = chaos_panel("", self.chaos_menu_window(ctx), ctx.touch.menu_scale()).mouse_select(ctx.input);
        let count = ChaosMode::ALL.len() as u8;
        let selection = mouse.hovered.unwrap_or(selection);
        let mut selection = input.navigate(selection, count);
        if let Some(row) = mouse.clicked {
            selection = row;
        }
        self.state = GameState::ChaosSelect { selection };

        if input.back && is_lobby {
            self.open_format_select();
        } else if input.back {
            self.state = GameState::TitleScreen { selection: 0 };
        } else if input.confirm || mouse.clicked.is_some() {
            self.settings.chaos = ChaosMode::ALL[selection as usize];
            // Mirror the runtime selection into the engine context so any
            // code reading ctx.chaos_mode agrees with self.settings.chaos.
            ctx.chaos_mode = self.settings.chaos;
            self.start_when_players_are_ready(ctx);
        }
    }
}
