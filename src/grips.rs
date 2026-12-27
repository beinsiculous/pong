//! The tongs' looks: what the Players menu offers, and the sheets behind it.
//!
//! One look is 20 MB on the graphics card and there are fourteen. The menu therefore deals in
//! sheet paths, and [`GripSheets`] holds only those on screen.

use std::cell::Cell;
use std::path::Path;

use crate::{
    constants::{TONG_CELL, TONG_LEFT, TONG_RIGHT},
    heading::Heading,
    types::*,
};
use engine_core::{
    assets::sprite_sheet::prepare_sheet,
    players::{Roster, Seat},
    players_menu::{matching_sheet, Base, Choice, Preview, SheetLook, Wardrobe},
    prelude::*,
};

const MUSTARD: Choice = Choice::new("mustard", "players.gear.mustard", "Mustard bow");
const BERRY: Choice = Choice::new("berry", "players.gear.berry", "Berry bow");
const BANDANA: Choice = Choice::new("bandana", "players.gear.bandana", "Bandana");
const KEY: Choice = Choice::new("key", "players.gear.key", "Wind-up key");
const BELL: Choice = Choice::new("bell", "players.gear.bell", "Bell");
const SWEATBANDS: Choice = Choice::new("sweatbands", "players.gear.sweatbands", "Sweatbands");

const fn worn(path: &'static str) -> SheetSpec {
    SheetSpec { path, ..TONG_LEFT }
}

const GRIPS: [SheetLook; 2] = [
    SheetLook {
        choice: Choice::new("candy", "players.look.candy", "Candy stripes"),
        bare: TONG_LEFT,
        gear: &[
            (MUSTARD, worn("sprites/ai_tong_candy_mustard_3d.png")),
            (BERRY, worn("sprites/ai_tong_candy_berry_3d.png")),
            (BANDANA, worn("sprites/ai_tong_candy_bandana_3d.png")),
            (KEY, worn("sprites/ai_tong_candy_key_3d.png")),
            (BELL, worn("sprites/ai_tong_candy_bell_3d.png")),
            (SWEATBANDS, worn("sprites/ai_tong_candy_sweatbands_3d.png")),
        ],
    },
    SheetLook {
        choice: Choice::new("ice", "players.look.ice", "Ice checks"),
        bare: TONG_RIGHT,
        gear: &[
            (MUSTARD, worn("sprites/ai_tong_ice_mustard_3d.png")),
            (BERRY, worn("sprites/ai_tong_ice_berry_3d.png")),
            (BANDANA, worn("sprites/ai_tong_ice_bandana_3d.png")),
            (KEY, worn("sprites/ai_tong_ice_key_3d.png")),
            (BELL, worn("sprites/ai_tong_ice_bell_3d.png")),
            (SWEATBANDS, worn("sprites/ai_tong_ice_sweatbands_3d.png")),
        ],
    },
];

/// The menu's own pose: he turns on the spot, which shows the gear from every side.
const POSE_TURN: &str = "turn";
const TURN_SECONDS: f32 = 4.0;
/// What the menu may hang over its panel, both sides together, in UI points.
const CELL_RIM: f32 = 12.0;

const POSES: [Choice; 6] = [
    Choice::new(TONG_OPEN, "players.pose.open", "Open"),
    Choice::new(TONG_CLOSING, "players.pose.closing", "Snap"),
    Choice::new(TONG_CLOSED, "players.pose.closed", "Grip"),
    Choice::new(TONG_OPENING, "players.pose.opening", "Release"),
    Choice::new(TONG_SCORED_ON, "players.pose.reaction", "Scored on"),
    Choice::new(POSE_TURN, "players.pose.turn", "Turn"),
];

#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn optional_asset(path: &str) -> bool {
    SheetLook::optional_asset(&GRIPS, path)
}

/// The looks held on the graphics card: the candy tong always, since every other look falls back
/// on him, and whatever else was last asked for.
pub(crate) struct GripSheets {
    candy: SpriteSheet,
    others: Vec<SpriteSheet>,
    /// Looks that would not load, which are not tried again: they are asked for every frame.
    refused: Vec<&'static str>,
    /// What the menu last asked to show, and what it last did: a look is loaded a frame after it
    /// is asked for, and the one before it stands in.
    asked: Cell<Option<&'static str>>,
    previewed: Cell<&'static str>,
}

impl Default for GripSheets {
    fn default() -> Self {
        Self::new(SpriteSheet::placeholder())
    }
}

impl GripSheets {
    pub(crate) fn new(candy: SpriteSheet) -> Self {
        Self { candy, others: Vec::new(), refused: Vec::new(), asked: Cell::new(None), previewed: Cell::new(TONG_LEFT.path) }
    }

    fn find(&self, path: &str) -> Option<&SpriteSheet> {
        std::iter::once(&self.candy).chain(&self.others).find(|sheet| sheet.path == path)
    }

    /// The sheet at `path`, or the candy tong's when it is not held.
    pub(crate) fn sheet(&self, path: &str) -> &SpriteSheet {
        self.find(path).unwrap_or(&self.candy)
    }

    /// Load a look unless it is already held. One that will not load is left out.
    pub(crate) fn load(&mut self, assets: &mut AssetManager, path: &'static str) {
        if self.find(path).is_some() || self.refused.contains(&path) {
            return;
        }
        match assets.load_sprite_sheet(path) {
            Ok(sheet) if matching_sheet(assets, &self.candy, &sheet) => return self.others.push(sheet),
            Ok(sheet) => {
                assets.unload_texture(sheet.texture);
                log::warn!("tong: {path} is not laid out like the candy tong");
            }
            Err(error) => log::warn!("tong: {path} did not load: {error}"),
        }
        self.refused.push(path);
    }

    /// Hold these looks, and the one the open menu shows, and let every other go.
    fn hold(&mut self, assets: &mut AssetManager, wanted: impl IntoIterator<Item = &'static str>) {
        let wanted: Vec<_> = wanted.into_iter().chain(self.asked.take()).collect();
        self.others.retain(|sheet| {
            let is_wanted = wanted.contains(&sheet.path.as_str());
            if !is_wanted {
                assets.unload_texture(sheet.texture);
            }
            is_wanted
        });
        for path in wanted {
            self.load(assets, path);
        }
    }

    #[cfg(test)]
    pub(crate) fn held(&self) -> Vec<&str> {
        std::iter::once(&self.candy).chain(&self.others).map(|sheet| sheet.path.as_str()).collect()
    }

    /// The look a tong wears, by the texture on him.
    #[cfg(test)]
    pub(crate) fn path_of(&self, texture: u32) -> &str {
        let worn = std::iter::once(&self.candy).chain(&self.others).find(|sheet| sheet.texture.id == texture);
        &worn.expect("a tong wears a look that is held").path
    }

    pub(crate) fn preview(&self, ui: &mut UIContext, mut preview: Preview<'_>, path: &'static str) {
        self.asked.set(Some(path));
        if self.find(path).is_some() {
            self.previewed.set(path);
        }
        let sheet = self.sheet(self.previewed.get());
        let (pose, heading) = if preview.pose.id == POSE_TURN {
            (TONG_OPEN, there_and_back(preview.seconds, preview.frame_offset))
        } else {
            (preview.pose.id, Heading::nearest(0.0))
        };
        // His cell is a few pixels too wide for the panel at twice its size, and its rim is empty.
        preview.bounds = Rect::centered(preview.bounds.center(), preview.bounds.size() + Vec2::splat(CELL_RIM));
        preview.draw(ui, sheet, &heading.clip_name(pose), TONG_CELL);
    }
}

/// Tips up round to tips down and back, a heading at a time under manual steps.
fn there_and_back(seconds: f32, steps: i32) -> Heading {
    let turns = seconds / TURN_SECONDS + steps as f32 / 32.0;
    Heading::nearest((1.0 - (turns.rem_euclid(1.0) * 2.0 - 1.0).abs()) * std::f32::consts::PI)
}

pub(crate) fn load(ctx: &mut GameContext, candy: &SpriteSheet, slug: &'static str) -> Wardrobe<&'static str> {
    let roster = if cfg!(any(test, feature = "editor")) || !ctx.settings.has_game_slot() {
        Roster::default()
    } else {
        Roster::for_game(slug)
    };
    load_for_roster(ctx, candy, roster)
}

/// Offer every look whose sheet is there and laid out like the candy tong's, without loading any.
pub(crate) fn load_for_roster(ctx: &mut GameContext, candy: &SpriteSheet, roster: Roster) -> Wardrobe<&'static str> {
    let base = Path::new(ctx.assets.base_path()).to_path_buf();
    let filter = prepare_sheet(&base, candy.path.as_str()).map(|found| found.filter).unwrap_or_default();
    let bases = GRIPS.iter().map(|grip| Base {
        choice: grip.choice,
        gear: grip.gear.iter().map(|(choice, _)| *choice).collect(),
    });
    Wardrobe::load(roster, bases, &POSES, |outfit| {
        let grip = GRIPS.iter().find(|grip| grip.choice.id == outfit.base)?;
        let path = match &outfit.accessory {
            None => grip.bare.path,
            Some(id) => grip.gear.iter().find(|(choice, _)| choice.id == id)?.1.path,
        };
        let found = prepare_sheet(&base, path).ok()?;
        let sheet = found.sheet;
        (found.filter == filter && sheet.grid == candy.grid && sheet.clips == candy.clips).then_some(path)
    })
    .expect("the candy tong is required, and the menu has poses")
    .with_guest_base(Seat::Two, GRIPS[1].choice)
}

impl PongGame {
    /// Hold the looks this frame shows and put each on its tong, without touching the clip or the
    /// frame he is on.
    pub(crate) fn dress_tongs(&mut self, ctx: &mut GameContext) {
        let Some(players) = &self.wardrobe else { return };
        let worn = [0, 1].map(|index| *players.equipped(index));
        // The arena's tongs are plain, and the two outfits wait behind it.
        let wanted = if self.arena.is_playing() { [TONG_LEFT.path, TONG_RIGHT.path] } else { worn };
        self.sheets.grips.hold(ctx.assets, wanted);
        for (paddle, path) in [self.playfield.left_paddle, self.playfield.right_paddle].into_iter().zip(worn) {
            if let Some(sprite) = paddle.and_then(|entity| ctx.world.get_mut::<Sprite>(entity)) {
                sprite.texture_handle = self.sheets.grips.sheet(path).texture.id;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_sheet() -> impl Iterator<Item = &'static SheetSpec> {
        GRIPS.iter().flat_map(|grip| std::iter::once(&grip.bare).chain(grip.gear.iter().map(|(_, sheet)| sheet)))
    }

    #[test]
    fn every_look_is_laid_out_like_the_candy_tong_and_only_he_is_required() {
        let mut assets = AssetManager::headless(Default::default());
        assets.set_base_path(concat!(env!("CARGO_MANIFEST_DIR"), "/assets"));
        let candy = crate::load_sheet(&mut assets, &TONG_LEFT);
        assert!(!optional_asset(crate::constants::COURT_TILE.path));
        assert_eq!(every_sheet().count(), 14);
        for spec in every_sheet() {
            let sidecar = spec.path.replace(".png", ".sheet.ron");
            for path in [spec.path, &sidecar] {
                assert_eq!(optional_asset(path), spec.path != TONG_LEFT.path, "{path}");
            }
            let sheet = crate::load_sheet(&mut assets, spec);
            assert!(matching_sheet(&assets, &candy, &sheet), "{}", spec.path);
        }
        for step in 0..32 {
            let heading = Heading::nearest(step as f32 / 32.0 * std::f32::consts::TAU);
            assert_eq!(heading.clips(&candy).len(), TONG_CLIPS.len(), "{heading:?}");
        }
    }

    #[test]
    fn only_the_looks_asked_for_are_held() {
        let mut assets = AssetManager::headless(Default::default());
        assets.set_base_path(concat!(env!("CARGO_MANIFEST_DIR"), "/assets"));
        let mut grips = GripSheets::new(crate::load_sheet(&mut assets, &TONG_LEFT));
        for spec in every_sheet() {
            grips.asked.set(Some(spec.path));
            grips.hold(&mut assets, [TONG_LEFT.path, TONG_RIGHT.path]);
            assert_eq!(grips.sheet(spec.path).path, spec.path);
            assert!(grips.held().len() <= 3 && assets.texture_count() == grips.held().len(), "{:?}", grips.held());
        }
        grips.hold(&mut assets, [TONG_LEFT.path, TONG_LEFT.path]);
        assert_eq!(grips.held(), [TONG_LEFT.path]);
        assert_eq!(assets.texture_count(), 1);
    }

    #[test]
    fn a_look_that_will_not_load_is_tried_once_and_he_wears_candy() {
        let mut assets = AssetManager::headless(Default::default());
        assets.set_base_path(concat!(env!("CARGO_MANIFEST_DIR"), "/assets"));
        let mut grips = GripSheets::new(crate::load_sheet(&mut assets, &TONG_LEFT));
        // One is not there and the other is laid out like something else.
        let wrong = [crate::constants::MEATBALL.path, "sprites/no_such_tong.png"];
        for _ in 0..3 {
            grips.hold(&mut assets, wrong);
            assert_eq!((grips.refused.as_slice(), assets.texture_count()), (wrong.as_slice(), 1));
        }
        assert_eq!(grips.sheet(wrong[0]).path, TONG_LEFT.path);
    }

    #[test]
    fn the_turn_pose_shows_every_heading_and_steps_one_at_a_time() {
        let up = Heading::nearest(0.0);
        assert_eq!(there_and_back(0.0, 0), up);
        assert_eq!(there_and_back(TURN_SECONDS, 0), up);
        for step in 0..=16 {
            assert_eq!(there_and_back(0.0, step).clip_name(TONG_OPEN), format!("open_{step:02}"));
            assert_eq!(there_and_back(0.0, -step), there_and_back(0.0, step));
        }
    }
}
