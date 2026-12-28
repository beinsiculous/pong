use engine_core::prelude::*;
use crate::heading::DrawnTurn;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Side { Left, Right }

impl Side {
    /// The other side — the tong that conceded when this one scores.
    pub(crate) fn opposite(self) -> Side {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Jaw {
    Open,
    Closed,
}

impl Jaw {
    /// The clip a jaw resting in this position plays.
    pub(crate) fn clip(self) -> &'static str {
        match self {
            Jaw::Open => TONG_OPEN,
            Jaw::Closed => TONG_CLOSED,
        }
    }
}

/// One tong's control state: what his player asks of him, and how far his picture has turned.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TongControl {
    pub(crate) jaw: Jaw,
    pub(crate) aim: Vec2,
    pub(crate) turn: DrawnTurn,
    pub(crate) target: Vec2,
    pub(crate) observed: Vec2,
    pub(crate) held: Option<EntityId>,
    pub(crate) protection: f32,
    pub(crate) closed: bool,
    pub(crate) blocked: bool,
    /// True when the jaws are currently held closed by the right aim stick rather than Grip.
    pub(crate) stick_closed: bool,
    /// Set when an intra-frame release threw while a fresh aim-stick hold was already active,
    /// so the next frame closes and re-engages cleanly.
    pub(crate) stick_reengage: bool,
    /// Aim captured when `stick_reengage` was deferred so the next step keeps that direction.
    pub(crate) reengage_aim: Option<Vec2>,
    /// Set when Toggle mode sees a Grip press strictly after an intra-frame stick-release throw,
    /// so the press toggles jaws shut on the next frame instead of being dropped.
    pub(crate) button_reengage: bool,
    /// Aim saved when a single-frame flick closes open jaws so the next frame throws along that
    /// aim even if a new stick hold begins before the frame runs.
    pub(crate) pending_flick_throw: Option<Vec2>,
    pub(crate) interrupted: bool,
    pub(crate) latch_owner: PressOwner,
    pub(crate) replacement_flick: Option<Vec2>,
    /// Seconds left after a knock in which the jaws cannot close.
    pub(crate) stunned: f32,
    /// How it slides meanwhile, whatever its player steers.
    pub(crate) recoil: Vec2,
    /// Seconds the computer still hesitates. A person's tong never reads it.
    pub(crate) hesitation: f32,
}

impl TongControl {
    pub(crate) fn new(aim: Vec2) -> Self {
        Self {
            jaw: Jaw::Open,
            aim,
            turn: DrawnTurn::new(aim),
            target: Vec2::ZERO,
            observed: Vec2::ZERO,
            held: None,
            protection: 0.0,
            closed: false,
            blocked: false,
            stick_closed: false,
            stick_reengage: false,
            reengage_aim: None,
            button_reengage: false,
            pending_flick_throw: None,
            interrupted: false,
            latch_owner: PressOwner::Local,
            replacement_flick: None,
            stunned: 0.0,
            recoil: Vec2::ZERO,
            hesitation: 0.0,
        }
    }
}

/// Both tongs' controls, spawned facing each other across the court.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tongs {
    pub(crate) left: TongControl,
    pub(crate) right: TongControl,
}

impl Tongs {
    pub(crate) fn get(&self, side: Side) -> &TongControl {
        match side {
            Side::Left => &self.left,
            Side::Right => &self.right,
        }
    }

    pub(crate) fn get_mut(&mut self, side: Side) -> &mut TongControl {
        match side {
            Side::Left => &mut self.left,
            Side::Right => &mut self.right,
        }
    }
}

impl Default for Tongs {
    fn default() -> Self {
        Self {
            left: TongControl::new(Vec2::X),
            right: TongControl::new(Vec2::NEG_X),
        }
    }
}

// --- the clip states --------------------------------------------------------------------
// One name per subject: the states of each `ClipStateMachine` table, and the clips the
// synced sheets declare. A renamed clip needs a matching name here, or
// `transition_to` warns and the machine holds its ground. The tong's five clips
// are also his five states: `heading` swaps in the frames of the way he is turned
// under these plain names, and `jaw::clip_poses` turns the frame he is drawing back
// into the pose the collider wears.

pub(crate) const TONG_OPEN: &str = "open";
pub(crate) const TONG_CLOSING: &str = "closing";
pub(crate) const TONG_CLOSED: &str = "closed";
pub(crate) const TONG_OPENING: &str = "opening";
pub(crate) const TONG_SCORED_ON: &str = "scored_on";
pub(crate) const TONG_CLIPS: [&str; 5] = [TONG_OPEN, TONG_CLOSING, TONG_CLOSED, TONG_OPENING, TONG_SCORED_ON];
pub(crate) const MEATBALL_IDLE: &str = "idle";
pub(crate) const MEATBALL_TOASTED: &str = "toasted";
pub(crate) const MEATBALL_ON_FIRE: &str = "on_fire";
pub(crate) const PATTY_GRABBED: &str = "grabbed";
pub(crate) const PATTY_FLUNG: &str = "flung";
pub(crate) const PATTY_SMACKED: &str = "smacked";
/// The smack of a slow patty: the same clip, and he settles back to idling after it.
pub(crate) const PATTY_BUMPED: &str = "bumped";
pub(crate) const GRILL_IDLE: &str = "idle";
pub(crate) const GRILL_SCORE: &str = "score";
pub(crate) const PICKUP_IDLE: &str = "idle";
pub(crate) const PICKUP_COLLECT: &str = "collect";

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum GameMode { SinglePlayer, TwoPlayer, Arena }

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Difficulty { Easy, Medium, Hard }

impl Difficulty {
    pub(crate) fn ai_speed(self) -> f32 {
        match self {
            Difficulty::Easy => 180.0,
            Difficulty::Medium => 255.0,
            Difficulty::Hard => 380.0,
        }
    }

    /// How long the computer hesitates after a serve, and again to take aim before a throw.
    /// Without it a match against a person who is still finding the keys is over in seconds.
    pub(crate) fn reaction_seconds(self) -> f32 {
        match self {
            Difficulty::Easy => 0.9,
            Difficulty::Medium => 0.7,
            Difficulty::Hard => 0.45,
        }
    }

    /// Locale key for this difficulty's display name.
    pub(crate) fn label_key(self) -> &'static str {
        match self {
            Difficulty::Easy => "diff.easy",
            Difficulty::Medium => "diff.medium",
            Difficulty::Hard => "diff.hard",
        }
    }
}

/// Locale key for a chaos mode's display name (the engine's
/// `ChaosMode::label()` is fixed English; menus translate through this).
pub(crate) fn chaos_label_key(mode: ChaosMode) -> &'static str {
    match mode {
        ChaosMode::Normal => "chaos.normal",
        ChaosMode::Insane => "chaos.insane",
        ChaosMode::Ridiculous => "chaos.ridiculous",
        ChaosMode::Insiculous => "chaos.insiculous",
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum GameState {
    TitleScreen { selection: u8 },
    DifficultySelect { selection: u8 },
    /// Everyone for themselves, or two against two: asked before an arena's chaos screen.
    FormatSelect { selection: u8 },
    ChaosSelect { selection: u8 },
    Achievements,
    Serving,
    Playing,
    GameOver { left_wins: bool },
    /// The four-player arena, from its first serve to its result.
    Arena,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum PowerUpKind { SpeedBoost, MultiBall }

impl PowerUpKind {
    /// Editor-hierarchy display name for a spawned power-up entity.
    pub(crate) fn entity_name(self) -> &'static str {
        match self {
            PowerUpKind::SpeedBoost => "Power-Up (Speed Boost)",
            PowerUpKind::MultiBall => "Power-Up (Multi-Ball)",
        }
    }
}

/// Handles to the long-lived playfield entities, spawned once in `init()`.
#[derive(Default)]
pub(crate) struct Playfield {
    /// The court floor: a tilemap, not a sprite. Court art is never tinted, so it is
    /// not in the theme's colour writes (there are none left).
    pub(crate) court: Option<EntityId>,
    /// The strips that draw each wall. The walls' colliders are separate entities with
    /// no sprite, so nothing needs their handles.
    pub(crate) wall_strips: Vec<EntityId>,
    pub(crate) left_paddle: Option<EntityId>,
    pub(crate) right_paddle: Option<EntityId>,
    pub(crate) dancers: Vec<EntityId>,
    pub(crate) left_grill: Option<EntityId>,
    pub(crate) right_grill: Option<EntityId>,
    pub(crate) left_goal: Option<EntityId>,
    pub(crate) right_goal: Option<EntityId>,
}

impl Playfield {
    /// `side`'s own tong.
    pub(crate) fn paddle(&self, side: Side) -> Option<EntityId> {
        match side {
            Side::Left => self.left_paddle,
            Side::Right => self.right_paddle,
        }
    }

    /// The grill `side`'s tong starts in front of and defends: a patty there is the rival's point.
    pub(crate) fn grill(&self, side: Side) -> Option<EntityId> {
        match side {
            Side::Left => self.left_grill,
            Side::Right => self.right_grill,
        }
    }
}

/// Every ball currently in play. The primary ball always exists during a
/// match; extras come from Ridiculous mode and the multi-ball power-up.
/// When the primary is scored, an extra is promoted in its place.
#[derive(Default)]
pub(crate) struct Balls {
    pub(crate) primary: Option<EntityId>,
    pub(crate) extras: Vec<EntityId>,
    /// Per-ball speed multiplier (used by Insane mode — doubles on each
    /// paddle hit). Absent entries default to 1.0.
    pub(crate) speed_mult: HashMap<EntityId, f32>,
    /// Only velocities to which a flame actually added speed can lose it at expiry.
    pub(crate) before_boost: HashMap<EntityId, f32>,
}

impl Balls {
    /// Snapshot of every live ball, primary first.
    pub(crate) fn all(&self) -> Vec<EntityId> {
        self.primary.into_iter().chain(self.extras.iter().copied()).collect()
    }

    /// Forget a ball that is being destroyed. If it was the primary, an
    /// extra is promoted so the match keeps a primary while any ball lives.
    pub(crate) fn remove(&mut self, ball: EntityId) {
        self.before_boost.remove(&ball);
        self.speed_mult.remove(&ball);
        if self.primary == Some(ball) {
            self.primary = self.extras.pop();
        } else {
            self.extras.retain(|&b| b != ball);
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.primary.is_none() && self.extras.is_empty()
    }
}

/// Alternate exact midfield ties independently of who scored.
pub(crate) struct Scoreboard {
    pub(crate) left: u32,
    pub(crate) right: u32,
    pub(crate) tie_priority: Side,
    pub(crate) last_touch: Option<Side>,
}

impl Scoreboard {
    pub(crate) fn award_point(&mut self, side: Side) {
        match side {
            Side::Left => self.left += 1,
            Side::Right => self.right += 1,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.left = 0;
        self.right = 0;
        self.tie_priority = Side::Left;
        self.last_touch = None;
    }
}

impl Default for Scoreboard {
    fn default() -> Self {
        Self {
            left: 0,
            right: 0,
            tie_priority: Side::Left,
            last_touch: None,
        }
    }
}

/// Live power-up entities and their timers (tracking/collection mechanics
/// live in the engine's `Pickups`/`EffectTimer`; this holds Pong's usage).
pub(crate) struct PowerUpState {
    pub(crate) active: Pickups<PowerUpKind>,
    pub(crate) speed_boost: EffectTimer,
    pub(crate) spawn_timer: f32,
}

impl Default for PowerUpState {
    fn default() -> Self {
        Self {
            active: Pickups::new(),
            speed_boost: EffectTimer::default(),
            spawn_timer: crate::constants::POWERUP_INITIAL_DELAY,
        }
    }
}

/// What the player picked in the menus before the match started.
pub(crate) struct MatchSettings {
    pub(crate) mode: GameMode,
    pub(crate) difficulty: Difficulty,
    pub(crate) chaos: ChaosMode,
    /// Who plays whom in the arena.
    pub(crate) format: crate::arena::Format,
}

impl Default for MatchSettings {
    fn default() -> Self {
        Self {
            mode: GameMode::SinglePlayer,
            difficulty: Difficulty::Medium,
            chaos: ChaosMode::Normal,
            format: crate::arena::Format::FreeForAll,
        }
    }
}

/// The game's art: the 1x1 white texture the particle bursts draw with, and one
/// `SpriteSheet` per subject — its texture, how it is cut into cells, and its clips.
///
/// Every sheet's path, cell and measured anchor live beside each other in
/// `constants.rs`'s sheets block. Each sheet is copied from the art commit
/// pinned in `assets/sprites/sync.list`.
pub(crate) struct Sheets {
    /// White 1x1 texture for the particle bursts.
    pub(crate) white: u32,
    pub(crate) grips: crate::grips::GripSheets,
    pub(crate) meatball: SpriteSheet,
    /// The patty without his cheese: every one after the first.
    pub(crate) bare_patty: SpriteSheet,
    pub(crate) burger: SpriteSheet,
    pub(crate) grill_left: SpriteSheet,
    pub(crate) grill_right: SpriteSheet,
    pub(crate) pickup_flame: SpriteSheet,
    pub(crate) pickup_knife: SpriteSheet,
    pub(crate) court: SpriteSheet,
    pub(crate) court_edge: SpriteSheet,
}

impl Default for Sheets {
    fn default() -> Self {
        Self {
            white: 0,
            grips: crate::grips::GripSheets::default(),
            meatball: SpriteSheet::placeholder(),
            bare_patty: SpriteSheet::placeholder(),
            burger: SpriteSheet::placeholder(),
            grill_left: SpriteSheet::placeholder(),
            grill_right: SpriteSheet::placeholder(),
            pickup_flame: SpriteSheet::placeholder(),
            pickup_knife: SpriteSheet::placeholder(),
            court: SpriteSheet::placeholder(),
            court_edge: SpriteSheet::placeholder(),
        }
    }
}

pub struct PongGame {
    pub(crate) physics: PhysicsSystem,
    pub(crate) state: GameState,
    pub(crate) settings: MatchSettings,
    pub(crate) playfield: Playfield,
    pub(crate) tongs: Tongs,
    pub(crate) balls: Balls,
    /// The primary ball spawned in `init()`, restored by `on_play_stopped` without
    /// depending on editable display names.
    pub(crate) initial_primary_ball: Option<EntityId>,
    pub(crate) score: Scoreboard,
    pub(crate) power_ups: PowerUpState,
    pub(crate) sheets: Sheets,
    pub(crate) frame_count: u32,

    /// Every detached effect entity — a collected pickup's puff, a scored ball's fire.
    /// They are sprite-only and end themselves (a clip's `Despawn`, or `Lifetime`), so
    /// an id in here may already be gone from the world. A quick kickoff must
    /// leave the fire visible, so only match resets cut these effects short.
    pub(crate) transient_visuals: Vec<EntityId>,
    /// When true, every collider in the world is outlined in bright magenta
    /// lines. Toggle with F1. Useful for confirming collider geometry lines
    /// up with sprite art.
    pub(crate) debug_colliders: bool,
    /// Engine pause menu (Esc/Start toggles during a match), with the Settings menu in it.
    pub(crate) pause: PauseMenu,
    pub(crate) player_font: engine_core::players_menu::names::PlayerFont,
    pub(crate) wardrobe: Option<engine_core::players_menu::Wardrobe<crate::grips::Look>>,
    /// The same Settings menu, opened from the title screen.
    pub(crate) settings_menu: SettingsMenu,
    /// The title screen's art, loaded in `init`; `None` when it did not load, and the
    /// title keeps its plain centred menu.
    pub(crate) title_art: Option<TitleArt>,
    /// Scroll offset (px) of the achievements page — its content is taller
    /// than the window; W/S move it.
    pub(crate) achievements_scroll: f32,
    /// The song, its triggers and its telemetry.
    pub(crate) music: crate::music::Music,
    /// Who is in the four-player arena, and its match while one is on.
    pub(crate) arena: crate::arena::ArenaMode,
}

impl PongGame {
    /// Presentation tokens for the currently selected chaos mode.
    pub(crate) fn current_theme(&self) -> ChaosTheme {
        ChaosTheme::for_mode(self.settings.chaos)
    }
}

impl Default for PongGame {
    fn default() -> Self {
        Self {
            physics: PhysicsSystem::with_config(PhysicsConfig::top_down()),
            state: GameState::TitleScreen { selection: 0 },
            settings: MatchSettings::default(),
            playfield: Playfield::default(),
            tongs: Tongs::default(),
            balls: Balls::default(),
            initial_primary_ball: None,
            score: Scoreboard::default(),
            power_ups: PowerUpState::default(),
            sheets: Sheets::default(),
            frame_count: 0,
            transient_visuals: Vec::new(),
            debug_colliders: false,
            pause: PauseMenu::with_settings(crate::menu::settings_descriptor()).with_profile(),
            wardrobe: None,
            player_font: Default::default(),
            settings_menu: SettingsMenu::new(crate::menu::settings_descriptor()),
            title_art: None,
            achievements_scroll: 0.0,
            music: crate::music::Music::default(),
            arena: crate::arena::ArenaMode::default(),
        }
    }
}
